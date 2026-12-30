//! Message display utilities for pretty-printing PFCP messages.
//!
//! Converts PFCP messages to YAML and JSON formats for debugging and logging.
//! IE order in the output matches the binary message (wire format).

use crate::ie::{is_grouped_ie, Ie, IeIterator, IeType};
use crate::message::header::Header;
use crate::message::Message;
use serde_json::{json, Map, Value};

// ============================================================================
// Public API
// ============================================================================

/// Trait for displaying PFCP messages in various formats.
pub trait MessageDisplay {
    /// Converts the message to YAML format.
    fn to_yaml(&self) -> Result<String, serde_yaml_ng::Error>;

    /// Converts the message to compact JSON format.
    fn to_json(&self) -> Result<String, serde_json::Error>;

    /// Converts the message to pretty-printed JSON format.
    fn to_json_pretty(&self) -> Result<String, serde_json::Error>;
}

impl<T: Message> MessageDisplay for T {
    fn to_yaml(&self) -> Result<String, serde_yaml_ng::Error> {
        serde_yaml_ng::to_string(&message_to_value(self))
    }

    fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(&message_to_value(self))
    }

    fn to_json_pretty(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(&message_to_value(self))
    }
}

impl MessageDisplay for Box<dyn Message> {
    fn to_yaml(&self) -> Result<String, serde_yaml_ng::Error> {
        serde_yaml_ng::to_string(&message_to_value(self.as_ref()))
    }

    fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(&message_to_value(self.as_ref()))
    }

    fn to_json_pretty(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(&message_to_value(self.as_ref()))
    }
}

// ============================================================================
// Layer 2: Message → Value
// ============================================================================

/// Convert any message to a JSON value. Single source of truth.
/// IE order matches the binary message (wire format).
fn message_to_value(msg: &dyn Message) -> Value {
    let mut map = Map::new();

    map.insert("message_type".into(), json!(msg.msg_name()));
    map.insert("sequence".into(), json!(*msg.sequence()));
    map.insert("version".into(), json!(msg.version()));

    if let Some(seid) = msg.seid() {
        map.insert("seid".into(), json!(format!("0x{:016x}", seid)));
        map.insert("seid_decimal".into(), json!(*seid));
    }

    let all = msg.all_ies();
    if !all.is_empty() {
        let ie_array: Vec<Value> = all.iter().map(|ie| ie_to_value(ie)).collect();
        map.insert("information_elements".into(), Value::Array(ie_array));
    }

    Value::Object(map)
}

// ============================================================================
// Layer 2b: Lenient (best-effort) decode for diagnostic display
// ============================================================================

/// Decodes a raw PFCP message leniently for diagnostic display.
///
/// `rs_pfcp::message::parse()` is strict by design: a missing mandatory IE
/// or a malformed top-level IE fails the whole message, which is the right
/// behavior for code that builds or validates messages to actually send.
/// But it means a diagnostic tool (e.g. `pcap-reader`) gets nothing to show
/// for a message that is mostly fine but trips one of those checks.
///
/// This function never fails. It decodes only the fixed header via
/// [`Header::unmarshal`] (the one part with no fallback — without it there
/// are no reliable byte boundaries at all) and then walks the IE tree via
/// an internal helper which — same as the strict display path — recurses
/// into grouped IEs and resyncs past a single malformed IE at any nesting
/// level instead of aborting the whole walk.
///
/// Intended as a fallback for display/inspection tooling when strict
/// `message::parse()` fails — not a substitute for it. It does not perform
/// mandatory-IE or semantic validation.
pub fn describe_lossy(data: &[u8]) -> Value {
    let mut map = Map::new();

    let header = match Header::unmarshal(data) {
        Ok(header) => header,
        Err(e) => {
            map.insert("_error".into(), json!(format!("{e}")));
            add_fallback_payload(&mut map, data);
            return Value::Object(map);
        }
    };

    map.insert(
        "message_type".into(),
        json!(format!("{:?}", header.message_type)),
    );
    map.insert("version".into(), json!(header.version));
    map.insert("sequence".into(), json!(*header.sequence_number));
    if header.has_seid {
        map.insert("seid".into(), json!(format!("0x{:016x}", header.seid.0)));
    }

    let body = &data[(header.len() as usize).min(data.len())..];
    let ie_array: Vec<Value> = IeIterator::new(body).map(ie_result_to_value).collect();
    if !ie_array.is_empty() {
        map.insert("information_elements".into(), Value::Array(ie_array));
    }

    Value::Object(map)
}

/// Converts one [`IeIterator`] item to a `Value`, whether it decoded
/// successfully or not. Used both by [`describe_lossy`]'s top-level walk and
/// by [`ie_to_value`]'s grouped-IE fallback, so a single malformed IE never
/// hides its well-formed siblings at any nesting level.
fn ie_result_to_value(result: Result<Ie, crate::error::PfcpError>) -> Value {
    match result {
        Ok(ie) => ie_to_value(&ie),
        Err(e) => {
            let mut obj = Map::new();
            obj.insert("_error".into(), json!(format!("{e}")));
            Value::Object(obj)
        }
    }
}

// ============================================================================
// Layer 1: IE → Value
// ============================================================================

/// Compact: single-value IEs rendered as `{TypeName: value}`.
/// Detailed: multi-field IEs rendered as `{type: TypeName, field: ..., ...}`.
enum IeDisplayResult {
    Compact(Value),
    Detailed(Map<String, Value>),
}

/// Convert a single IE to a JSON value.
///
/// If there's no rich per-field decoder for this IE type (or it fails), a
/// grouped IE (per [`is_grouped_ie`]) is rendered as a recursive tree of its
/// children via [`IeIterator`] rather than an opaque hex dump — so a single
/// malformed child (or a grouped type with no dedicated decoder yet) still
/// exposes whatever structure could be decoded. True scalar IEs, which have
/// no further structure to recurse into, fall back to a raw payload dump.
fn ie_to_value(ie: &Ie) -> Value {
    let type_name = format!("{:?}", ie.ie_type);

    match rich_display(ie) {
        Some(IeDisplayResult::Compact(v)) => {
            let mut obj = Map::new();
            obj.insert(type_name, v);
            Value::Object(obj)
        }
        Some(IeDisplayResult::Detailed(fields)) => {
            let mut obj = Map::new();
            obj.insert("type".into(), json!(type_name));
            obj.extend(fields);
            Value::Object(obj)
        }
        None => {
            let mut obj = Map::new();
            obj.insert("type".into(), json!(type_name));
            obj.insert("length".into(), json!(ie.len()));
            if is_grouped_ie(ie.ie_type) {
                let children: Vec<Value> = IeIterator::new(&ie.payload)
                    .map(ie_result_to_value)
                    .collect();
                obj.insert("children".into(), Value::Array(children));
            } else {
                add_fallback_payload(&mut obj, &ie.payload);
            }
            Value::Object(obj)
        }
    }
}

/// Try to produce rich display for known IE types.
fn rich_display(ie: &Ie) -> Option<IeDisplayResult> {
    match ie.ie_type {
        // Compact: single-value IEs
        IeType::Cause => display_cause(&ie.payload),
        IeType::OffendingIe => display_offending_ie(&ie.payload),
        IeType::ReportType => display_report_type(&ie.payload),
        IeType::Timer => display_timer(&ie.payload),
        IeType::PdnType => display_pdn_type(&ie.payload),
        IeType::ApnDnn => display_apn_dnn(&ie.payload),
        IeType::UserPlaneInactivityTimer => display_user_plane_inactivity_timer(&ie.payload),
        IeType::EthernetInactivityTimer => display_ethernet_inactivity_timer(&ie.payload),
        IeType::GroupId => display_group_id(&ie.payload),
        IeType::CpFunctionFeatures => display_cp_function_features(&ie.payload),
        IeType::UpFunctionFeatures => display_up_function_features(&ie.payload),
        IeType::PfcpsmReqFlags => display_pfcpsm_req_flags(&ie.payload),
        IeType::PfcpseReqFlags => display_pfcpse_req_flags(&ie.payload),
        // Detailed: multi-field IEs
        IeType::NodeId => display_node_id(&ie.payload),
        IeType::RecoveryTimeStamp => display_recovery_timestamp(&ie.payload),
        IeType::Fseid => display_fseid(&ie.payload),
        IeType::CreatePdr => display_create_pdr(&ie.payload),
        IeType::CreatedPdr => display_created_pdr(&ie.payload),
        IeType::CreateFar => display_create_far(&ie.payload),
        IeType::UsageReportWithinSessionReportRequest => display_usage_report(&ie.payload),
        IeType::SourceIpAddress => display_source_ip_address(&ie.payload),
        IeType::Snssai => display_snssai(&ie.payload),
        IeType::UserId => display_user_id(&ie.payload),
        IeType::AlternativeSmfIpAddress => display_alternative_smf_ip_address(&ie.payload),
        IeType::FqCsid => display_fq_csid(&ie.payload),
        IeType::EthernetPduSessionInformation => display_ethernet_pdu_info(&ie.payload),
        IeType::EthernetContextInformation => display_ethernet_context(&ie.payload),
        IeType::Uri => display_uri(&ie.payload),
        _ => None,
    }
}

/// Fallback: hex dump for small payloads, size for large ones.
fn add_fallback_payload(obj: &mut Map<String, Value>, payload: &[u8]) {
    if payload.len() <= 32 {
        let hex = payload
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<Vec<_>>()
            .join(" ");
        obj.insert("payload_hex".into(), json!(hex));
    } else {
        obj.insert("payload_size".into(), json!(payload.len()));
    }
}

// ============================================================================
// IE-specific display functions
// ============================================================================

fn display_node_id(payload: &[u8]) -> Option<IeDisplayResult> {
    let node_id = crate::ie::node_id::NodeId::unmarshal(payload).ok()?;
    let mut map = Map::new();
    match &node_id {
        crate::ie::node_id::NodeId::IPv4(ip) => {
            map.insert("node_type".into(), json!("IPv4"));
            map.insert("address".into(), json!(ip.to_string()));
        }
        crate::ie::node_id::NodeId::IPv6(ip) => {
            map.insert("node_type".into(), json!("IPv6"));
            map.insert("address".into(), json!(ip.to_string()));
        }
        crate::ie::node_id::NodeId::FQDN(fqdn) => {
            map.insert("node_type".into(), json!("FQDN"));
            map.insert("address".into(), json!(fqdn));
        }
    }
    Some(IeDisplayResult::Detailed(map))
}

fn display_cause(payload: &[u8]) -> Option<IeDisplayResult> {
    let cause = crate::ie::cause::Cause::unmarshal(payload).ok()?;
    Some(IeDisplayResult::Compact(json!(format!(
        "{:?}",
        cause.value
    ))))
}

fn display_recovery_timestamp(payload: &[u8]) -> Option<IeDisplayResult> {
    use std::time::UNIX_EPOCH;

    let ts = crate::ie::recovery_time_stamp::RecoveryTimeStamp::unmarshal(payload).ok()?;
    let duration = ts.timestamp.duration_since(UNIX_EPOCH).ok()?;
    let secs = duration.as_secs();

    let mut map = Map::new();
    map.insert("timestamp_seconds".into(), json!(secs));

    // Date calculation
    let days_since_epoch = secs / 86400;
    let remaining_secs = secs % 86400;
    let hours = remaining_secs / 3600;
    let minutes = (remaining_secs % 3600) / 60;
    let seconds = remaining_secs % 60;

    let mut year = 1970u64;
    let mut remaining_days = days_since_epoch;
    while remaining_days >= 365 {
        let days_in_year =
            if year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400)) {
                366
            } else {
                365
            };
        if remaining_days >= days_in_year {
            remaining_days -= days_in_year;
            year += 1;
        } else {
            break;
        }
    }
    let month = (remaining_days / 30) + 1;
    let day = (remaining_days % 30) + 1;

    map.insert(
        "timestamp_readable".into(),
        json!(format!(
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02} UTC",
            year,
            month.min(12),
            day.min(31),
            hours,
            minutes,
            seconds
        )),
    );
    map.insert(
        "timestamp_description".into(),
        json!(format!("{secs} seconds since Unix epoch")),
    );
    Some(IeDisplayResult::Detailed(map))
}

fn display_report_type(payload: &[u8]) -> Option<IeDisplayResult> {
    use crate::ie::report_type::ReportType;

    let reports = ReportType::unmarshal(payload).ok()?;
    let names: Vec<&str> = [
        (ReportType::DLDR, "DLDR"),
        (ReportType::USAR, "USAR"),
        (ReportType::ERIR, "ERIR"),
        (ReportType::UPIR, "UPIR"),
        (ReportType::TMIR, "TMIR"),
        (ReportType::SESR, "SESR"),
        (ReportType::UISR, "UISR"),
    ]
    .into_iter()
    .filter(|(report, _)| reports.contains(*report))
    .map(|(_, name)| name)
    .collect();
    Some(IeDisplayResult::Compact(json!(names)))
}

fn display_usage_report(payload: &[u8]) -> Option<IeDisplayResult> {
    let ur = crate::ie::usage_report::UsageReport::unmarshal(payload).ok()?;
    let mut map = Map::new();
    map.insert("urr_id".into(), json!(ur.urr_id.id));
    map.insert("ur_seqn".into(), json!(ur.ur_seqn.sequence_number()));

    let mut triggers = Vec::new();
    use crate::ie::usage_report_trigger::UsageReportTrigger;
    for (flag, name) in [
        (UsageReportTrigger::PERIO, "PERIO"),
        (UsageReportTrigger::VOLTH, "VOLTH"),
        (UsageReportTrigger::TIMTH, "TIMTH"),
        (UsageReportTrigger::QUHTI, "QUHTI"),
        (UsageReportTrigger::START, "START"),
        (UsageReportTrigger::STOPT, "STOPT"),
        (UsageReportTrigger::DROTH, "DROTH"),
        (UsageReportTrigger::LIUSA, "LIUSA"),
        (UsageReportTrigger::IMMER, "IMMER"),
        (UsageReportTrigger::VOLQU, "VOLQU"),
        (UsageReportTrigger::TIMQU, "TIMQU"),
        (UsageReportTrigger::TERMR, "TERMR"),
        (UsageReportTrigger::MONIT, "MONIT"),
        (UsageReportTrigger::ENVCL, "ENVCL"),
        (UsageReportTrigger::MACAR, "MACAR"),
        (UsageReportTrigger::EVETH, "EVETH"),
        (UsageReportTrigger::EVEQU, "EVEQU"),
        (UsageReportTrigger::TEBUR, "TEBUR"),
        (UsageReportTrigger::IPMJL, "IPMJL"),
        (UsageReportTrigger::QUVTI, "QUVTI"),
        (UsageReportTrigger::EMRRE, "EMRRE"),
        (UsageReportTrigger::UPINT, "UPINT"),
    ] {
        if ur.usage_report_trigger.contains(flag) {
            triggers.push(name);
        }
    }
    map.insert("usage_report_trigger".into(), json!(triggers));
    Some(IeDisplayResult::Detailed(map))
}

fn display_fseid(payload: &[u8]) -> Option<IeDisplayResult> {
    let fseid = crate::ie::fseid::Fseid::unmarshal(payload).ok()?;
    let mut map = Map::new();
    map.insert("seid".into(), json!(format!("0x{:016x}", fseid.seid)));
    map.insert("seid_decimal".into(), json!(fseid.seid.0));

    if let Some(ipv4) = fseid.ipv4_address {
        map.insert("ipv4_address".into(), json!(ipv4.to_string()));
    }
    if let Some(ipv6) = fseid.ipv6_address {
        map.insert("ipv6_address".into(), json!(ipv6.to_string()));
    }

    let mut flags = Vec::new();
    if fseid.v4 {
        flags.push("IPv4");
    }
    if fseid.v6 {
        flags.push("IPv6");
    }
    map.insert("address_flags".into(), json!(flags));
    Some(IeDisplayResult::Detailed(map))
}

fn display_create_pdr(payload: &[u8]) -> Option<IeDisplayResult> {
    let pdr = crate::ie::create_pdr::CreatePdr::unmarshal(payload).ok()?;
    let mut map = Map::new();
    map.insert("pdr_id".into(), json!(pdr.pdr_id.value));
    map.insert("precedence".into(), json!(pdr.precedence.value));

    // PDI
    let mut pdi = Map::new();
    pdi.insert(
        "source_interface".into(),
        json!(format!("{:?}", pdr.pdi.source_interface.value)),
    );

    if let Some(ref fteid) = pdr.pdi.f_teid {
        let mut fteid_map = Map::new();
        fteid_map.insert("teid".into(), json!(format!("0x{:08x}", fteid.teid)));
        if let Some(ipv4) = fteid.ipv4_address {
            fteid_map.insert("ipv4".into(), json!(ipv4.to_string()));
        }
        if let Some(ipv6) = fteid.ipv6_address {
            fteid_map.insert("ipv6".into(), json!(ipv6.to_string()));
        }
        pdi.insert("f_teid".into(), Value::Object(fteid_map));
    }

    if !pdr.pdi.ue_ip_addresses.is_empty() {
        let values = pdr
            .pdi
            .ue_ip_addresses
            .iter()
            .map(|ue_ip| {
                let mut value = Map::new();
                if let Some(ipv4) = ue_ip.ipv4_address {
                    value.insert("ipv4".into(), json!(ipv4.to_string()));
                }
                if let Some(ipv6) = ue_ip.ipv6_address {
                    value.insert("ipv6".into(), json!(ipv6.to_string()));
                }
                Value::Object(value)
            })
            .collect();
        pdi.insert("ue_ip_addresses".into(), Value::Array(values));
    }

    if let Some(ref ni) = pdr.pdi.network_instance {
        pdi.insert("network_instance".into(), json!(&ni.instance));
    }

    if !pdr.pdi.sdf_filters.is_empty() {
        pdi.insert(
            "sdf_filters".into(),
            json!(pdr
                .pdi
                .sdf_filters
                .iter()
                .map(|sdf| format!("{sdf:?}"))
                .collect::<Vec<_>>()),
        );
    }

    if let Some(ref app_id) = pdr.pdi.application_id {
        pdi.insert("application_id".into(), json!(&app_id.id));
    }

    if !pdr.pdi.ethernet_packet_filters.is_empty() {
        let values = pdr
            .pdi
            .ethernet_packet_filters
            .iter()
            .map(|eth_filter| {
                let mut value = Map::new();
                value.insert(
                    "filter_id".into(),
                    json!(eth_filter.ethernet_filter_id.value()),
                );
                if let Some(ref properties) = eth_filter.ethernet_filter_properties {
                    value.insert("bidirectional".into(), json!(properties.is_bidirectional()));
                }
                if !eth_filter.mac_addresses.is_empty() {
                    value.insert(
                        "mac_addresses".into(),
                        json!(eth_filter
                            .mac_addresses
                            .iter()
                            .map(ToString::to_string)
                            .collect::<Vec<_>>()),
                    );
                }
                if let Some(ref ethertype) = eth_filter.ethertype {
                    value.insert(
                        "ethertype".into(),
                        json!(format!("0x{:04x}", ethertype.value())),
                    );
                }
                if let Some(ref c_tag) = eth_filter.c_tag {
                    value.insert("c_tag".into(), c_tag_to_value(c_tag));
                }
                if let Some(ref s_tag) = eth_filter.s_tag {
                    value.insert("s_tag".into(), s_tag_to_value(s_tag));
                }
                Value::Object(value)
            })
            .collect();
        pdi.insert("ethernet_packet_filters".into(), Value::Array(values));
    }

    if !pdr.pdi.qfis.is_empty() {
        pdi.insert(
            "qfis".into(),
            json!(pdr
                .pdi
                .qfis
                .iter()
                .map(|qfi| qfi.value())
                .collect::<Vec<_>>()),
        );
    }

    map.insert("pdi".into(), Value::Object(pdi));

    if let Some(ref far_id) = pdr.far_id {
        map.insert("far_id".into(), json!(far_id.value));
    }
    Some(IeDisplayResult::Detailed(map))
}

fn c_tag_to_value(tag: &crate::ie::c_tag::CTag) -> Value {
    let mut m = Map::new();
    m.insert("pcp".into(), json!(tag.priority()));
    m.insert("dei".into(), json!(tag.dei()));
    m.insert("vid".into(), json!(tag.vid()));
    Value::Object(m)
}

fn s_tag_to_value(tag: &crate::ie::s_tag::STag) -> Value {
    let mut m = Map::new();
    m.insert("pcp".into(), json!(tag.priority()));
    m.insert("dei".into(), json!(tag.dei()));
    m.insert("vid".into(), json!(tag.vid()));
    Value::Object(m)
}

fn display_created_pdr(payload: &[u8]) -> Option<IeDisplayResult> {
    let pdr = crate::ie::created_pdr::CreatedPdr::unmarshal(payload).ok()?;
    let mut map = Map::new();
    map.insert("pdr_id".into(), json!(pdr.pdr_id.value));

    if let Some(value) = pdr.f_teid {
        let mut fteid = Map::new();
        fteid.insert("teid".into(), json!(format!("0x{:08x}", value.teid)));
        fteid.insert("teid_decimal".into(), json!(value.teid.0));
        if let Some(ipv4) = value.ipv4_address {
            fteid.insert("ipv4_address".into(), json!(ipv4.to_string()));
        }
        if let Some(ipv6) = value.ipv6_address {
            fteid.insert("ipv6_address".into(), json!(ipv6.to_string()));
        }

        let mut flags = Vec::new();
        if value.v4 {
            flags.push("IPv4");
        }
        if value.v6 {
            flags.push("IPv6");
        }
        if value.ch {
            flags.push("CHOOSE");
        }
        if value.chid {
            flags.push("CHOOSE_ID");
        }
        fteid.insert("flags".into(), json!(flags));
        map.insert("f_teid".into(), Value::Object(fteid));
    }
    if !pdr.ue_ip_addresses.is_empty() {
        let values = pdr
            .ue_ip_addresses
            .into_iter()
            .map(|value| {
                let mut address = Map::new();
                if let Some(ipv4) = value.ipv4_address {
                    address.insert("ipv4_address".into(), json!(ipv4.to_string()));
                }
                if let Some(ipv6) = value.ipv6_address {
                    address.insert("ipv6_address".into(), json!(ipv6.to_string()));
                }
                Value::Object(address)
            })
            .collect();
        map.insert("ue_ip_addresses".into(), Value::Array(values));
    }
    Some(IeDisplayResult::Detailed(map))
}

fn display_create_far(payload: &[u8]) -> Option<IeDisplayResult> {
    let far = crate::ie::create_far::CreateFar::unmarshal(payload).ok()?;
    let mut map = Map::new();
    map.insert("far_id".into(), json!(far.far_id.value));

    let mut actions = Vec::new();
    use crate::ie::apply_action::ApplyAction;
    for (flag, name) in [
        (ApplyAction::DROP, "DROP"),
        (ApplyAction::FORW, "FORW"),
        (ApplyAction::BUFF, "BUFF"),
        (ApplyAction::NOCP, "NOCP"),
        (ApplyAction::DUPL, "DUPL"),
        (ApplyAction::IPMA, "IPMA"),
        (ApplyAction::IPMD, "IPMD"),
        (ApplyAction::DFRT, "DFRT"),
        (ApplyAction::EDRT, "EDRT"),
        (ApplyAction::BDPN, "BDPN"),
        (ApplyAction::DDPN, "DDPN"),
        (ApplyAction::FSSM, "FSSM"),
        (ApplyAction::MBSU, "MBSU"),
    ] {
        if far.apply_action.contains(flag) {
            actions.push(name);
        }
    }
    map.insert("apply_action".into(), json!(actions));

    if let Some(ref fp) = far.forwarding_parameters {
        let mut fp_map = Map::new();
        fp_map.insert(
            "destination_interface".into(),
            json!(format!("{:?}", fp.destination_interface.interface)),
        );
        if let Some(ref ni) = fp.network_instance {
            fp_map.insert("network_instance".into(), json!(&ni.instance));
        }
        map.insert("forwarding_parameters".into(), Value::Object(fp_map));
    }

    if let Some(ref bar_id) = far.bar_id {
        map.insert("bar_id".into(), json!(bar_id.id));
    }
    Some(IeDisplayResult::Detailed(map))
}

fn display_offending_ie(payload: &[u8]) -> Option<IeDisplayResult> {
    let oi = crate::ie::offending_ie::OffendingIe::unmarshal(payload).ok()?;
    let ie_type = IeType::from(oi.ie_type);
    Some(IeDisplayResult::Compact(json!(format!("{ie_type:?}"))))
}

fn display_timer(payload: &[u8]) -> Option<IeDisplayResult> {
    let timer = crate::ie::timer::Timer::unmarshal(payload).ok()?;
    Some(IeDisplayResult::Compact(json!(timer.value)))
}

fn display_uri(payload: &[u8]) -> Option<IeDisplayResult> {
    let uri = crate::ie::uri::Uri::unmarshal(payload).ok()?;
    Some(IeDisplayResult::Compact(json!(uri.value)))
}

fn display_pdn_type(payload: &[u8]) -> Option<IeDisplayResult> {
    let pdn = crate::ie::pdn_type::PdnType::unmarshal(payload).ok()?;
    Some(IeDisplayResult::Compact(json!(format!(
        "{:?}",
        pdn.pdn_type
    ))))
}

fn display_cp_function_features(payload: &[u8]) -> Option<IeDisplayResult> {
    let features = crate::ie::cp_function_features::CPFunctionFeatures::unmarshal(payload).ok()?;
    use crate::ie::cp_function_features::CPFunctionFeatures;
    let flags: Vec<&str> = [
        (CPFunctionFeatures::LOAD, "LOAD"),
        (CPFunctionFeatures::OVRL, "OVRL"),
        (CPFunctionFeatures::EPFAR, "EPFAR"),
        (CPFunctionFeatures::SSET, "SSET"),
        (CPFunctionFeatures::BUNDL, "BUNDL"),
        (CPFunctionFeatures::MPAS, "MPAS"),
        (CPFunctionFeatures::ARDR, "ARDR"),
        (CPFunctionFeatures::UIAUR, "UIAUR"),
        (CPFunctionFeatures::PSUCC, "PSUCC"),
        (CPFunctionFeatures::RPGUR, "RPGUR"),
    ]
    .into_iter()
    .filter(|(feature, _)| features.contains(*feature))
    .map(|(_, name)| name)
    .collect();
    Some(IeDisplayResult::Compact(json!(flags)))
}

fn display_up_function_features(payload: &[u8]) -> Option<IeDisplayResult> {
    let features = crate::ie::up_function_features::UPFunctionFeatures::unmarshal(payload).ok()?;
    use crate::ie::up_function_features::UPFunctionFeatures;
    let flags: Vec<&str> = [
        (UPFunctionFeatures::BUCP, "BUCP"),
        (UPFunctionFeatures::DDND, "DDND"),
        (UPFunctionFeatures::DLBD, "DLBD"),
        (UPFunctionFeatures::TRST, "TRST"),
        (UPFunctionFeatures::FTUP, "FTUP"),
        (UPFunctionFeatures::PFDM, "PFDM"),
        (UPFunctionFeatures::HEEU, "HEEU"),
        (UPFunctionFeatures::TREU, "TREU"),
        (UPFunctionFeatures::EMPU, "EMPU"),
        (UPFunctionFeatures::PDIU, "PDIU"),
        (UPFunctionFeatures::UDBC, "UDBC"),
        (UPFunctionFeatures::QUOAC, "QUOAC"),
        (UPFunctionFeatures::TRACE, "TRACE"),
        (UPFunctionFeatures::FRRT, "FRRT"),
        (UPFunctionFeatures::PFDE, "PFDE"),
        (UPFunctionFeatures::EPFAR, "EPFAR"),
        (UPFunctionFeatures::DPDRA, "DPDRA"),
        (UPFunctionFeatures::ADPDP, "ADPDP"),
        (UPFunctionFeatures::UEIP, "UEIP"),
        (UPFunctionFeatures::SSET, "SSET"),
        (UPFunctionFeatures::MNOP, "MNOP"),
        (UPFunctionFeatures::MTE, "MTE"),
        (UPFunctionFeatures::BUNDL, "BUNDL"),
        (UPFunctionFeatures::GCOM, "GCOM"),
        (UPFunctionFeatures::MPAS, "MPAS"),
        (UPFunctionFeatures::RTTL, "RTTL"),
        (UPFunctionFeatures::VTIME, "VTIME"),
        (UPFunctionFeatures::NORP, "NORP"),
        (UPFunctionFeatures::IPTV, "IPTV"),
        (UPFunctionFeatures::IP6PL, "IP6PL"),
        (UPFunctionFeatures::TSN, "TSN"),
        (UPFunctionFeatures::MPTCP, "MPTCP"),
        (UPFunctionFeatures::ATSSS_LL, "ATSSS-LL"),
        (UPFunctionFeatures::QFQM, "QFQM"),
        (UPFunctionFeatures::GPQM, "GPQM"),
        (UPFunctionFeatures::MT_EDT, "MT-EDT"),
        (UPFunctionFeatures::CIOT, "CIOT"),
        (UPFunctionFeatures::ETHAR, "ETHAR"),
        (UPFunctionFeatures::DDDS, "DDDS"),
        (UPFunctionFeatures::RDS, "RDS"),
        (UPFunctionFeatures::RTTWP, "RTTWP"),
        (UPFunctionFeatures::QUASF, "QUASF"),
        (UPFunctionFeatures::NSPOC, "NSPOC"),
        (UPFunctionFeatures::L2TP, "L2TP"),
        (UPFunctionFeatures::UPBER, "UPBER"),
        (UPFunctionFeatures::RESPS, "RESPS"),
        (UPFunctionFeatures::IPREP, "IPREP"),
        (UPFunctionFeatures::DNSTS, "DNSTS"),
        (UPFunctionFeatures::DRQOS, "DRQOS"),
        (UPFunctionFeatures::MBSN4, "MBSN4"),
        (UPFunctionFeatures::PSUPRM, "PSUPRM"),
        (UPFunctionFeatures::EPPPI, "EPPPI"),
        (UPFunctionFeatures::RATP, "RATP"),
        (UPFunctionFeatures::UPIDP, "UPIDP"),
        (UPFunctionFeatures::AFSFC, "AFSFC"),
        (UPFunctionFeatures::MPQUIC, "MPQUIC"),
        (UPFunctionFeatures::REDSM, "REDSM"),
        (UPFunctionFeatures::DBDM, "DBDM"),
        (UPFunctionFeatures::TSCTS, "TSCTS"),
        (UPFunctionFeatures::DRTSC, "DRTSC"),
        (UPFunctionFeatures::N6JEDB, "N6JEDB"),
        (UPFunctionFeatures::QMCON, "QMCON"),
        (UPFunctionFeatures::DETNET, "DETNET"),
        (UPFunctionFeatures::EML4S, "EML4S"),
        (UPFunctionFeatures::PDUSM, "PDUSM"),
        (UPFunctionFeatures::CN_TL, "CN-TL"),
        (UPFunctionFeatures::QMDRM, "QMDRM"),
        (UPFunctionFeatures::EDBNC, "EDBNC"),
        (UPFunctionFeatures::MT_SDT, "MT-SDT"),
        (UPFunctionFeatures::UPSBIES, "UPSBIES"),
        (UPFunctionFeatures::UMN6IP, "UMN6IP"),
        (UPFunctionFeatures::UN6TU, "UN6TU"),
        (UPFunctionFeatures::MBSCH, "MBSCH"),
        (UPFunctionFeatures::ULM, "ULM"),
    ]
    .into_iter()
    .filter(|(flag, _)| features.contains(*flag))
    .map(|(_, name)| name)
    .collect();
    Some(IeDisplayResult::Compact(json!(flags)))
}

fn display_pfcpsm_req_flags(payload: &[u8]) -> Option<IeDisplayResult> {
    let flags_val = crate::ie::pfcpsm_req_flags::PfcpsmReqFlags::unmarshal(payload).ok()?;
    use crate::ie::pfcpsm_req_flags::PfcpsmReqFlags;
    let flags: Vec<&str> = [
        (PfcpsmReqFlags::DROBU, "DROBU"),
        (PfcpsmReqFlags::SNDEM, "SNDEM"),
        (PfcpsmReqFlags::QAURR, "QAURR"),
        (PfcpsmReqFlags::ISRSI, "ISRSI"),
    ]
    .into_iter()
    .filter(|(flag, _)| flags_val.contains(*flag))
    .map(|(_, name)| name)
    .collect();
    Some(IeDisplayResult::Compact(json!(flags)))
}

fn display_pfcpse_req_flags(payload: &[u8]) -> Option<IeDisplayResult> {
    use crate::ie::pfcpse_req_flags::PfcpseReqFlags;

    let flags_val = PfcpseReqFlags::unmarshal(payload).ok()?;
    let flags: Vec<&str> = [
        (PfcpseReqFlags::RESTI, "RESTI"),
        (PfcpseReqFlags::SUMPC, "SUMPC"),
        (PfcpseReqFlags::HRSBOM, "HRSBOM"),
    ]
    .into_iter()
    .filter(|(flag, _)| flags_val.contains(*flag))
    .map(|(_, name)| name)
    .collect();
    Some(IeDisplayResult::Compact(json!(flags)))
}

fn display_source_ip_address(payload: &[u8]) -> Option<IeDisplayResult> {
    let src = crate::ie::source_ip_address::SourceIpAddress::unmarshal(payload).ok()?;
    let mut map = Map::new();
    if let Some(ipv4) = src.ipv4 {
        map.insert("ipv4".into(), json!(ipv4.to_string()));
    }
    if let Some(ipv6) = src.ipv6 {
        map.insert("ipv6".into(), json!(ipv6.to_string()));
    }
    if let Some(mask) = src.mask_prefix_length {
        map.insert("mask_prefix_length".into(), json!(mask));
    }
    Some(IeDisplayResult::Detailed(map))
}

fn display_apn_dnn(payload: &[u8]) -> Option<IeDisplayResult> {
    let apn = crate::ie::apn_dnn::ApnDnn::unmarshal(payload).ok()?;
    Some(IeDisplayResult::Compact(json!(&apn.name)))
}

fn display_user_plane_inactivity_timer(payload: &[u8]) -> Option<IeDisplayResult> {
    let timer =
        crate::ie::user_plane_inactivity_timer::UserPlaneInactivityTimer::unmarshal(payload)
            .ok()?;
    Some(IeDisplayResult::Compact(json!(timer.as_seconds())))
}

fn display_snssai(payload: &[u8]) -> Option<IeDisplayResult> {
    let snssai = crate::ie::snssai::Snssai::unmarshal(payload).ok()?;
    let mut map = Map::new();
    map.insert("sst".into(), json!(snssai.sst));
    if let Some(sd) = snssai.sd {
        map.insert(
            "sd".into(),
            json!(format!("0x{:02x}{:02x}{:02x}", sd[0], sd[1], sd[2])),
        );
    }
    Some(IeDisplayResult::Detailed(map))
}

fn display_user_id(payload: &[u8]) -> Option<IeDisplayResult> {
    let uid = crate::ie::user_id::UserId::unmarshal(payload).ok()?;
    let mut map = Map::new();
    map.insert("id_type".into(), json!(format!("{:?}", uid.user_id_type)));
    if let Some(s) = uid.as_string() {
        map.insert("value".into(), json!(s));
    } else {
        let hex = uid
            .user_id_value
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<Vec<_>>()
            .join(" ");
        map.insert("value_hex".into(), json!(hex));
    }
    Some(IeDisplayResult::Detailed(map))
}

fn display_group_id(payload: &[u8]) -> Option<IeDisplayResult> {
    let gid = crate::ie::group_id::GroupId::unmarshal(payload).ok()?;
    let value = gid.to_uuid_string().unwrap_or_else(|| gid.to_hex());
    Some(IeDisplayResult::Compact(json!(value)))
}

fn display_alternative_smf_ip_address(payload: &[u8]) -> Option<IeDisplayResult> {
    let addr =
        crate::ie::alternative_smf_ip_address::AlternativeSmfIpAddress::unmarshal(payload).ok()?;
    let mut map = Map::new();
    if let Some(ipv4) = addr.ipv4_address {
        map.insert("ipv4_address".into(), json!(ipv4.to_string()));
    }
    if let Some(ipv6) = addr.ipv6_address {
        map.insert("ipv6_address".into(), json!(ipv6.to_string()));
    }
    map.insert(
        "preferred_pfcp_entity".into(),
        json!(addr.preferred_pfcp_entity),
    );
    Some(IeDisplayResult::Detailed(map))
}

fn display_fq_csid(payload: &[u8]) -> Option<IeDisplayResult> {
    let csid = crate::ie::fq_csid::FqCsid::unmarshal(payload).ok()?;
    let mut map = Map::new();
    let node_addr = match &csid.node_id {
        crate::ie::fq_csid::NodeId::Ipv4(ip) => ip.to_string(),
        crate::ie::fq_csid::NodeId::Ipv6(ip) => ip.to_string(),
        crate::ie::fq_csid::NodeId::Fqdn(fqdn) => fqdn.clone(),
    };
    map.insert(
        "node_id_type".into(),
        json!(format!("{:?}", csid.node_id_type)),
    );
    map.insert("node_address".into(), json!(node_addr));
    map.insert("csids".into(), json!(csid.csids));
    Some(IeDisplayResult::Detailed(map))
}

fn display_ethernet_pdu_info(payload: &[u8]) -> Option<IeDisplayResult> {
    let info =
        crate::ie::ethernet_pdu_session_information::EthernetPduSessionInformation::unmarshal(
            payload,
        )
        .ok()?;
    let mut map = Map::new();
    map.insert("untagged".into(), json!(info.is_untagged()));
    map.insert(
        "has_ethernet_header".into(),
        json!(info.has_ethernet_header()),
    );
    Some(IeDisplayResult::Detailed(map))
}

fn display_ethernet_context(payload: &[u8]) -> Option<IeDisplayResult> {
    let ctx =
        crate::ie::ethernet_context_information::EthernetContextInformation::unmarshal(payload)
            .ok()?;

    let detected: Vec<Value> = ctx
        .mac_addresses_detected
        .iter()
        .flat_map(|detected| {
            detected.addresses().iter().map(|mac| {
                json!(format!(
                    "{:02X}:{:02X}:{:02X}:{:02X}:{:02X}:{:02X}",
                    mac[0], mac[1], mac[2], mac[3], mac[4], mac[5]
                ))
            })
        })
        .collect();

    if detected.is_empty() {
        return Some(IeDisplayResult::Detailed(Map::new()));
    }

    let mut map = Map::new();
    map.insert("mac_addresses_detected".into(), Value::Array(detected));
    Some(IeDisplayResult::Detailed(map))
}

fn display_ethernet_inactivity_timer(payload: &[u8]) -> Option<IeDisplayResult> {
    let timer =
        crate::ie::ethernet_inactivity_timer::EthernetInactivityTimer::unmarshal(payload).ok()?;
    Some(IeDisplayResult::Compact(json!(timer.seconds())))
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ie::cause::{Cause, CauseValue};
    use crate::ie::node_id::NodeId;
    use crate::ie::recovery_time_stamp::RecoveryTimeStamp;
    use crate::message::heartbeat_request::HeartbeatRequestBuilder;
    use crate::message::heartbeat_response::HeartbeatResponseBuilder;
    use crate::message::session_establishment_request::SessionEstablishmentRequestBuilder;
    use crate::message::session_establishment_response::SessionEstablishmentResponseBuilder;
    use crate::message::MsgType;
    use std::net::{Ipv4Addr, Ipv6Addr};
    use std::time::SystemTime;

    /// Builds the raw bytes of a rejected zero-length IE (header readable,
    /// content invalid — `FarId` is not on the zero-length allowlist).
    fn rejected_zero_length_ie_bytes() -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&(IeType::FarId as u16).to_be_bytes());
        bytes.extend_from_slice(&0u16.to_be_bytes());
        bytes
    }

    fn create_heartbeat_request() -> Box<dyn Message> {
        let recovery_ts = RecoveryTimeStamp::new(SystemTime::UNIX_EPOCH);
        let recovery_ie = Ie::new(IeType::RecoveryTimeStamp, recovery_ts.marshal().to_vec());

        Box::new(
            HeartbeatRequestBuilder::new(12345)
                .recovery_time_stamp_ie(recovery_ie)
                .build()
                .unwrap(),
        )
    }

    fn create_heartbeat_response() -> Box<dyn Message> {
        let recovery_ts = RecoveryTimeStamp::new(SystemTime::UNIX_EPOCH);
        let recovery_ie = Ie::new(IeType::RecoveryTimeStamp, recovery_ts.marshal().to_vec());

        Box::new(
            HeartbeatResponseBuilder::new(12345)
                .recovery_time_stamp_ie(recovery_ie)
                .build()
                .unwrap(),
        )
    }

    fn create_session_establishment_request() -> Box<dyn Message> {
        let pdr_ie = Ie::new(
            IeType::CreatePdr,
            vec![
                0, 56, 0, 2, // PDR ID IE type and length
                0, 1, // PDR ID value = 1
            ],
        );
        let far_ie = Ie::new(
            IeType::CreateFar,
            vec![
                0, 108, 0, 4, // FAR ID IE type and length
                0, 0, 0, 1, // FAR ID value = 1
            ],
        );

        Box::new(
            SessionEstablishmentRequestBuilder::new(0, 54321)
                .node_id(Ipv4Addr::new(192, 168, 1, 1))
                .fseid(
                    0x1234567890ABCDEF,
                    std::net::IpAddr::V4(Ipv4Addr::new(10, 0, 0, 1)),
                )
                .create_pdrs(vec![pdr_ie])
                .create_fars(vec![far_ie])
                .build()
                .expect("Failed to build session establishment request"),
        )
    }

    fn create_session_establishment_response() -> Box<dyn Message> {
        Box::new(
            SessionEstablishmentResponseBuilder::accepted(0x1234567890ABCDEF, 54321)
                .node_id(Ipv4Addr::new(10, 0, 0, 100))
                .fseid(
                    0xFEDCBA0987654321,
                    std::net::IpAddr::V4(Ipv4Addr::new(10, 0, 0, 2)),
                )
                .build()
                .expect("Failed to build session establishment response"),
        )
    }

    // ========================================================================
    // YAML Tests
    // ========================================================================

    #[test]
    fn test_to_yaml_heartbeat_request() {
        let request = create_heartbeat_request();
        let yaml = request.to_yaml().expect("Failed to convert to YAML");

        assert!(yaml.contains("message_type:"));
        assert!(yaml.contains("HeartbeatRequest"));
        assert!(yaml.contains("sequence: 12345"));
        assert!(yaml.contains("version: 1"));
        assert!(yaml.contains("information_elements:"));
        assert!(yaml.contains("type: RecoveryTimeStamp"));
    }

    #[test]
    fn test_to_yaml_heartbeat_response() {
        let response = create_heartbeat_response();
        let yaml = response.to_yaml().expect("Failed to convert to YAML");

        assert!(yaml.contains("HeartbeatResponse"));
        assert!(yaml.contains("sequence: 12345"));
        assert!(yaml.contains("information_elements:"));
    }

    #[test]
    fn test_to_yaml_session_establishment_request() {
        let request = create_session_establishment_request();
        let yaml = request.to_yaml().expect("Failed to convert to YAML");

        assert!(yaml.contains("SessionEstablishmentRequest"));
        assert!(yaml.contains("sequence: 54321"));
        assert!(yaml.contains("seid: '0x0000000000000000'"));
        assert!(yaml.contains("type: NodeId"));
        assert!(yaml.contains("type: Fseid"));
    }

    #[test]
    fn test_to_yaml_session_establishment_response() {
        let response = create_session_establishment_response();
        let yaml = response.to_yaml().expect("Failed to convert to YAML");

        assert!(yaml.contains("SessionEstablishmentResponse"));
        assert!(yaml.contains("sequence: 54321"));
        assert!(yaml.contains("Cause: RequestAccepted"));
        assert!(yaml.contains("type: Fseid"));
    }

    #[test]
    fn test_to_yaml_with_seid() {
        let response = create_session_establishment_response();
        let yaml = response.to_yaml().expect("Failed to convert to YAML");
        assert!(yaml.contains("seid:"));
    }

    #[test]
    fn test_to_yaml_without_seid() {
        let request = create_heartbeat_request();
        let yaml = request.to_yaml().expect("Failed to convert to YAML");

        // Heartbeat has no SEID — verify no standalone seid field
        let lines: Vec<&str> = yaml.lines().collect();
        let has_standalone_seid = lines.iter().any(|line| line.trim() == "seid:");
        assert!(
            !has_standalone_seid,
            "YAML should not contain standalone seid field for messages without SEID"
        );
    }

    #[test]
    fn test_yaml_is_valid() {
        let request = create_heartbeat_request();
        let yaml = request.to_yaml().expect("Failed to convert to YAML");
        let parsed: Result<serde_yaml_ng::Value, _> = serde_yaml_ng::from_str(&yaml);
        assert!(parsed.is_ok(), "Generated YAML should be valid");
    }

    // ========================================================================
    // JSON Tests
    // ========================================================================

    #[test]
    fn test_to_json_heartbeat_request() {
        let request = create_heartbeat_request();
        let json = request.to_json().expect("Failed to convert to JSON");

        assert!(json.contains("\"message_type\""));
        assert!(json.contains("\"HeartbeatRequest\""));
        assert!(json.contains("\"sequence\":12345"));
        assert!(json.contains("\"version\":1"));
        assert!(json.contains("\"information_elements\""));
    }

    #[test]
    fn test_to_json_heartbeat_response() {
        let response = create_heartbeat_response();
        let json = response.to_json().expect("Failed to convert to JSON");

        assert!(json.contains("\"HeartbeatResponse\""));
        assert!(json.contains("\"sequence\":12345"));
    }

    #[test]
    fn test_to_json_session_establishment_request() {
        let request = create_session_establishment_request();
        let json = request.to_json().expect("Failed to convert to JSON");

        assert!(json.contains("\"SessionEstablishmentRequest\""));
        assert!(json.contains("\"sequence\":54321"));
        assert!(json.contains("\"seid\":\"0x0000000000000000\""));
    }

    #[test]
    fn test_to_json_session_establishment_response() {
        let response = create_session_establishment_response();
        let json = response.to_json().expect("Failed to convert to JSON");

        assert!(json.contains("\"SessionEstablishmentResponse\""));
        assert!(json.contains("\"seid\""));
    }

    #[test]
    fn test_json_is_valid() {
        let request = create_heartbeat_request();
        let json = request.to_json().expect("Failed to convert to JSON");
        let parsed: Result<serde_json::Value, _> = serde_json::from_str(&json);
        assert!(parsed.is_ok(), "Generated JSON should be valid");
    }

    #[test]
    fn test_to_json_pretty() {
        let request = create_heartbeat_request();
        let json_compact = request.to_json().expect("Failed to convert to JSON");
        let json_pretty = request
            .to_json_pretty()
            .expect("Failed to convert to pretty JSON");

        assert!(json_pretty.len() > json_compact.len());
        assert!(json_pretty.contains('\n'));

        let parsed_compact: serde_json::Value = serde_json::from_str(&json_compact).unwrap();
        let parsed_pretty: serde_json::Value = serde_json::from_str(&json_pretty).unwrap();
        assert_eq!(parsed_compact, parsed_pretty);
    }

    // ========================================================================
    // Structured Data Tests
    // ========================================================================

    #[test]
    fn test_message_to_value_basic_fields() {
        let request = create_heartbeat_request();
        let value = message_to_value(request.as_ref());

        assert_eq!(value["message_type"], "HeartbeatRequest");
        assert_eq!(value["sequence"], 12345);
        assert_eq!(value["version"], 1);
    }

    #[test]
    fn test_message_to_value_with_seid() {
        let response = create_session_establishment_response();
        let value = message_to_value(response.as_ref());

        assert!(value.get("seid").is_some());
        assert_eq!(value["seid"], "0x1234567890abcdef");
        assert_eq!(value["seid_decimal"], json!(0x1234567890ABCDEFu64));
    }

    #[test]
    fn test_message_to_value_without_seid() {
        let request = create_heartbeat_request();
        let value = message_to_value(request.as_ref());
        assert!(value.get("seid").is_none());
    }

    #[test]
    fn test_ies_are_array() {
        let request = create_heartbeat_request();
        let value = message_to_value(request.as_ref());

        let ies = value["information_elements"].as_array().unwrap();
        assert!(!ies.is_empty());
        // Each IE should be a JSON object
        for ie in ies {
            assert!(ie.is_object());
        }
    }

    #[test]
    fn test_ie_order_matches_wire_format() {
        let request = create_session_establishment_request();
        let value = message_to_value(request.as_ref());
        let ies = value["information_elements"].as_array().unwrap();

        // Session Establishment Request IEs should appear in message order:
        // NodeId, Fseid, CreatePdr, CreateFar
        let types: Vec<&str> = ies.iter().map(|ie| ie["type"].as_str().unwrap()).collect();

        let node_id_pos = types.iter().position(|t| *t == "NodeId").unwrap();
        let fseid_pos = types.iter().position(|t| *t == "Fseid").unwrap();
        let create_pdr_pos = types.iter().position(|t| *t == "CreatePdr").unwrap();
        let create_far_pos = types.iter().position(|t| *t == "CreateFar").unwrap();

        assert!(node_id_pos < fseid_pos);
        assert!(fseid_pos < create_pdr_pos);
        assert!(create_pdr_pos < create_far_pos);
    }

    // ========================================================================
    // IE-Specific Display Tests
    // ========================================================================

    #[test]
    fn test_display_node_id_ipv4() {
        let node_id = NodeId::new_ipv4(Ipv4Addr::new(192, 168, 1, 1));
        let ie = Ie::new(IeType::NodeId, node_id.marshal().to_vec());
        let value = ie_to_value(&ie);

        assert_eq!(value["type"], "NodeId");
        assert_eq!(value["node_type"], "IPv4");
        assert_eq!(value["address"], "192.168.1.1");
    }

    #[test]
    fn test_display_node_id_ipv6() {
        let node_id = NodeId::new_ipv6(Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 1));
        let ie = Ie::new(IeType::NodeId, node_id.marshal().to_vec());
        let value = ie_to_value(&ie);

        assert_eq!(value["type"], "NodeId");
        assert_eq!(value["node_type"], "IPv6");
        let addr = value["address"].as_str().unwrap();
        assert!(addr.contains("2001:db8") || addr.contains("2001:0db8"));
    }

    #[test]
    fn test_display_cause() {
        let cause = Cause::new(CauseValue::RequestAccepted);
        let ie = Ie::new(IeType::Cause, cause.marshal().to_vec());
        let value = ie_to_value(&ie);

        assert_eq!(value["Cause"], "RequestAccepted");
    }

    #[test]
    fn test_display_recovery_timestamp() {
        let ts = RecoveryTimeStamp::new(SystemTime::UNIX_EPOCH);
        let ie = Ie::new(IeType::RecoveryTimeStamp, ts.marshal().to_vec());
        let value = ie_to_value(&ie);

        assert_eq!(value["type"], "RecoveryTimeStamp");
        assert!(value.get("timestamp_seconds").is_some());
        assert!(value.get("timestamp_readable").is_some());
    }

    #[test]
    fn test_display_fseid() {
        let response = create_session_establishment_response();
        let value = message_to_value(response.as_ref());
        let ies = value["information_elements"].as_array().unwrap();

        let fseid_ie = ies.iter().find(|ie| ie["type"] == "Fseid").unwrap();
        assert!(fseid_ie.get("seid").is_some());
        assert!(fseid_ie.get("seid_decimal").is_some());
    }

    #[test]
    fn test_unknown_ie_hex_fallback() {
        let ie = Ie::new(IeType::ValidityTimer, vec![0xDE, 0xAD, 0xBE, 0xEF]);
        let value = ie_to_value(&ie);

        assert_eq!(value["payload_hex"], "de ad be ef");
    }

    #[test]
    fn test_unknown_ie_large_payload_shows_size() {
        let ie = Ie::new(IeType::ValidityTimer, vec![0u8; 64]);
        let value = ie_to_value(&ie);

        assert_eq!(value["payload_size"], 64);
        assert!(value.get("payload_hex").is_none());
    }

    // ========================================================================
    // Edge Cases
    // ========================================================================

    #[test]
    fn test_display_message_with_recovery_time_stamp() {
        let request = HeartbeatRequestBuilder::new(99999)
            .recovery_time_stamp(SystemTime::now())
            .build()
            .unwrap();

        let yaml = request.to_yaml().expect("Failed to convert to YAML");
        assert!(yaml.contains("sequence: 99999"));

        let json = request.to_json().expect("Failed to convert to JSON");
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        if let Some(ies) = parsed.get("information_elements") {
            assert!(ies.as_array().is_some());
        }
    }

    #[test]
    fn test_yaml_json_equivalence() {
        let request = create_heartbeat_request();

        let yaml_str = request.to_yaml().expect("Failed to convert to YAML");
        let json_str = request.to_json().expect("Failed to convert to JSON");

        let yaml_parsed: serde_yaml_ng::Value =
            serde_yaml_ng::from_str(&yaml_str).expect("Failed to parse YAML");
        let json_parsed: serde_json::Value =
            serde_json::from_str(&json_str).expect("Failed to parse JSON");

        // Convert YAML to JSON for comparison
        let yaml_as_json: serde_json::Value =
            serde_json::from_str(&serde_json::to_string(&yaml_parsed).unwrap()).unwrap();

        assert_eq!(
            json_parsed.get("message_type"),
            yaml_as_json.get("message_type")
        );
        assert_eq!(json_parsed.get("sequence"), yaml_as_json.get("sequence"));
        assert_eq!(json_parsed.get("version"), yaml_as_json.get("version"));
    }

    // ========================================================================
    // Lenient (best-effort) decode tests
    // ========================================================================

    #[test]
    fn test_ie_to_value_grouped_ie_without_rich_decoder_recurses_into_children() {
        // CreateQer is grouped but has no dedicated rich decoder — it must
        // no longer collapse to an opaque hex dump.
        let child = Ie::new(IeType::PdrId, vec![0x00, 0x01]);
        let grouped = Ie::new(IeType::CreateQer, child.marshal());

        let value = ie_to_value(&grouped);

        assert_eq!(value["type"], "CreateQer");
        assert!(value.get("payload_hex").is_none());
        let children = value["children"].as_array().unwrap();
        assert_eq!(children.len(), 1);
        assert_eq!(children[0]["type"], "PdrId");
    }

    #[test]
    fn test_ie_to_value_grouped_ie_resyncs_past_malformed_child() {
        let mut payload = rejected_zero_length_ie_bytes();
        payload.extend_from_slice(&Ie::new(IeType::PdrId, vec![0x00, 0x2a]).marshal());
        let grouped = Ie::new(IeType::CreateQer, payload);

        let value = ie_to_value(&grouped);
        let children = value["children"].as_array().unwrap();

        assert_eq!(
            children.len(),
            2,
            "malformed child must not hide its sibling"
        );
        assert!(children[0].get("_error").is_some());
        assert_eq!(children[1]["type"], "PdrId");
    }

    #[test]
    fn test_describe_lossy_recovers_past_top_level_malformed_ie() {
        // A message-level equivalent of the grouped-IE case above: a
        // rejected zero-length IE at the top level, followed by a
        // perfectly valid RecoveryTimeStamp IE.
        let mut data = Header::new(MsgType::HeartbeatRequest, false, 0u64, 42u32).marshal();
        data.extend_from_slice(&rejected_zero_length_ie_bytes());
        let recovery_ts = crate::ie::recovery_time_stamp::RecoveryTimeStamp::new(
            std::time::SystemTime::UNIX_EPOCH,
        );
        data.extend_from_slice(
            &Ie::new(IeType::RecoveryTimeStamp, recovery_ts.marshal().to_vec()).marshal(),
        );

        // Confirm the premise: strict parsing really does fail on this data.
        assert!(crate::message::parse(&data).is_err());

        let value = describe_lossy(&data);
        assert_eq!(value["message_type"], "HeartbeatRequest");
        assert_eq!(value["sequence"], 42);

        let ies = value["information_elements"].as_array().unwrap();
        assert_eq!(
            ies.len(),
            2,
            "the valid IE after the bad one must still show up"
        );
        assert!(ies[0].get("_error").is_some());
        assert_eq!(ies[1]["type"], "RecoveryTimeStamp");
    }

    #[test]
    fn test_describe_lossy_valid_message_has_no_errors() {
        let request = create_heartbeat_request();
        let data = request.marshal();

        let value = describe_lossy(&data);
        assert_eq!(value["message_type"], "HeartbeatRequest");
        assert_eq!(value["sequence"], 12345);
        assert!(value.get("_error").is_none());

        let ies = value["information_elements"].as_array().unwrap();
        assert!(ies.iter().all(|ie| ie.get("_error").is_none()));
    }

    #[test]
    fn test_describe_lossy_header_too_short_reports_error_without_panicking() {
        for data in [&[][..], &[0x21][..], &[0x21, 0x32, 0x00][..]] {
            let value = describe_lossy(data);
            assert!(
                value.get("_error").is_some(),
                "expected an error for header bytes: {data:?}"
            );
        }
    }

    // ========================================================================
    // Additional per-IE rich-display coverage
    //
    // Each test round-trips a real, correctly-encoded IE through
    // `ie_to_value()` (not the private `display_*` helper directly) so both
    // the `rich_display()` dispatch arm and the helper's field-mapping logic
    // get exercised.
    // ========================================================================

    #[test]
    fn test_display_report_type() {
        use crate::ie::report_type::ReportType;

        let report = ReportType::DLDR | ReportType::USAR;
        let ie = Ie::new(IeType::ReportType, report.marshal());
        let value = ie_to_value(&ie);

        let names = value["ReportType"].as_array().unwrap();
        let names: Vec<&str> = names.iter().map(|v| v.as_str().unwrap()).collect();
        assert!(names.contains(&"DLDR"));
        assert!(names.contains(&"USAR"));
        assert!(!names.contains(&"ERIR"));
    }

    #[test]
    fn test_display_usage_report() {
        use crate::ie::ur_seqn::UrSeqn;
        use crate::ie::urr_id::UrrId;
        use crate::ie::usage_report::UsageReportBuilder;
        use crate::ie::usage_report_trigger::UsageReportTrigger;

        let ur = UsageReportBuilder::new(UrrId::new(5))
            .sequence_number(UrSeqn::new(7))
            .trigger(UsageReportTrigger::PERIO | UsageReportTrigger::VOLTH)
            .build()
            .unwrap();
        let ie = Ie::new(IeType::UsageReportWithinSessionReportRequest, ur.marshal());
        let value = ie_to_value(&ie);

        assert_eq!(value["type"], "UsageReportWithinSessionReportRequest");
        assert_eq!(value["urr_id"], 5);
        assert_eq!(value["ur_seqn"], 7);
        let triggers = value["usage_report_trigger"].as_array().unwrap();
        let triggers: Vec<&str> = triggers.iter().map(|v| v.as_str().unwrap()).collect();
        assert!(triggers.contains(&"PERIO"));
        assert!(triggers.contains(&"VOLTH"));
    }

    #[test]
    fn test_display_create_pdr_fully_populated() {
        use crate::ie::application_id::ApplicationId;
        use crate::ie::c_tag::CTag;
        use crate::ie::create_pdr::CreatePdrBuilder;
        use crate::ie::ethernet_filter_id::EthernetFilterId;
        use crate::ie::ethernet_packet_filter::EthernetPacketFilterBuilder;
        use crate::ie::ethertype::Ethertype;
        use crate::ie::f_teid::Fteid;
        use crate::ie::far_id::FarId;
        use crate::ie::mac_address::MacAddress;
        use crate::ie::network_instance::NetworkInstance;
        use crate::ie::pdi::PdiBuilder;
        use crate::ie::pdr_id::PdrId;
        use crate::ie::precedence::Precedence;
        use crate::ie::qfi::Qfi;
        use crate::ie::s_tag::STag;
        use crate::ie::sdf_filter::SdfFilter;
        use crate::ie::source_interface::{SourceInterface, SourceInterfaceValue};
        use crate::ie::ue_ip_address::UeIpAddress;

        let fteid = Fteid::new(
            true,
            true,
            0x1234,
            Some(Ipv4Addr::new(10, 0, 0, 1)),
            Some(Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 1)),
            0,
        );
        let ue_ip = UeIpAddress::new(
            Some(Ipv4Addr::new(10, 0, 0, 2)),
            Some(Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 2)),
        );
        let eth_filter = EthernetPacketFilterBuilder::new(EthernetFilterId::new(1))
            .bidirectional()
            .mac_addresses(vec![MacAddress::source([
                0x00, 0x11, 0x22, 0x33, 0x44, 0x55,
            ])])
            .ethertype(Ethertype::new(0x0800))
            .c_tag(CTag::new(1, false, 100).unwrap())
            .s_tag(STag::new(2, true, 200).unwrap())
            .build()
            .unwrap();

        let pdi = PdiBuilder::new(SourceInterface::new(SourceInterfaceValue::Access))
            .f_teid(fteid)
            .network_instance(NetworkInstance::new("internet"))
            .ue_ip_address(ue_ip)
            .sdf_filter(SdfFilter::new("permit out ip from any to assigned"))
            .application_id(ApplicationId::new("app1"))
            .ethernet_packet_filter(eth_filter)
            .qfi(Qfi::new(5).unwrap())
            .build()
            .unwrap();

        let pdr = CreatePdrBuilder::new(PdrId::new(1))
            .precedence(Precedence::new(100))
            .pdi(pdi)
            .far_id(FarId::new(2))
            .build()
            .unwrap();

        let ie = Ie::new(IeType::CreatePdr, pdr.marshal());
        let value = ie_to_value(&ie);

        assert_eq!(value["type"], "CreatePdr");
        assert_eq!(value["pdr_id"], 1);
        assert_eq!(value["precedence"], 100);
        assert_eq!(value["far_id"], 2);

        let pdi_value = &value["pdi"];
        assert_eq!(pdi_value["source_interface"], "Access");
        assert_eq!(pdi_value["f_teid"]["teid"], "0x00001234");
        assert_eq!(pdi_value["f_teid"]["ipv4"], "10.0.0.1");
        assert!(pdi_value["f_teid"]["ipv6"].as_str().is_some());
        assert_eq!(pdi_value["network_instance"], "internet");
        assert_eq!(pdi_value["application_id"], "app1");

        let ue_ips = pdi_value["ue_ip_addresses"].as_array().unwrap();
        assert_eq!(ue_ips.len(), 1);
        assert_eq!(ue_ips[0]["ipv4"], "10.0.0.2");
        assert!(ue_ips[0]["ipv6"].as_str().is_some());

        let sdf_filters = pdi_value["sdf_filters"].as_array().unwrap();
        assert_eq!(sdf_filters.len(), 1);

        let qfis = pdi_value["qfis"].as_array().unwrap();
        assert_eq!(qfis, &vec![Value::from(5)]);

        let eth_filters = pdi_value["ethernet_packet_filters"].as_array().unwrap();
        assert_eq!(eth_filters.len(), 1);
        assert_eq!(eth_filters[0]["filter_id"], 1);
        assert_eq!(eth_filters[0]["bidirectional"], true);
        let macs = eth_filters[0]["mac_addresses"].as_array().unwrap();
        assert_eq!(macs.len(), 1);
        assert_eq!(eth_filters[0]["ethertype"], "0x0800");
        assert_eq!(eth_filters[0]["c_tag"]["vid"], 100);
        assert_eq!(eth_filters[0]["s_tag"]["vid"], 200);
    }

    #[test]
    fn test_display_created_pdr_fully_populated() {
        use crate::ie::created_pdr::CreatedPdr;
        use crate::ie::f_teid::Fteid;
        use crate::ie::pdr_id::PdrId;
        use crate::ie::ue_ip_address::UeIpAddress;

        let fteid = Fteid::new(
            true,
            true,
            0x1234,
            Some(Ipv4Addr::new(10, 0, 0, 1)),
            Some(Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 1)),
            0,
        );
        let created_pdr =
            CreatedPdr::new(PdrId::new(1))
                .f_teid(fteid)
                .ue_ip_address(UeIpAddress::new(
                    Some(Ipv4Addr::new(10, 0, 0, 2)),
                    Some(Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 2)),
                ));

        let ie = Ie::new(IeType::CreatedPdr, created_pdr.marshal());
        let value = ie_to_value(&ie);

        assert_eq!(value["type"], "CreatedPdr");
        assert_eq!(value["pdr_id"], 1);
        let fteid_value = &value["f_teid"];
        assert_eq!(fteid_value["ipv4_address"], "10.0.0.1");
        assert!(fteid_value["ipv6_address"].as_str().is_some());
        let flags = fteid_value["flags"].as_array().unwrap();
        let flags: Vec<&str> = flags.iter().map(|v| v.as_str().unwrap()).collect();
        assert!(flags.contains(&"IPv4"));
        assert!(flags.contains(&"IPv6"));

        let ue_ips = value["ue_ip_addresses"].as_array().unwrap();
        assert_eq!(ue_ips.len(), 1);
        assert_eq!(ue_ips[0]["ipv4_address"], "10.0.0.2");
        assert!(ue_ips[0]["ipv6_address"].as_str().is_some());
    }

    #[test]
    fn test_display_created_pdr_choose_flags() {
        use crate::ie::created_pdr::CreatedPdr;
        use crate::ie::f_teid::Fteid;
        use crate::ie::pdr_id::PdrId;

        // CHOOSE mode: no concrete addresses, but the CHOOSE/CHOOSE_ID flags
        // must still render.
        let fteid = Fteid::new_with_choose(false, false, true, true, 0u32, None, None, 9);
        let created_pdr = CreatedPdr::new(PdrId::new(1)).f_teid(fteid);

        let ie = Ie::new(IeType::CreatedPdr, created_pdr.marshal());
        let value = ie_to_value(&ie);

        let flags = value["f_teid"]["flags"].as_array().unwrap();
        let flags: Vec<&str> = flags.iter().map(|v| v.as_str().unwrap()).collect();
        assert!(flags.contains(&"CHOOSE"));
        assert!(flags.contains(&"CHOOSE_ID"));
        assert!(value["f_teid"].get("ipv4_address").is_none());
    }

    #[test]
    fn test_display_create_far_fully_populated() {
        use crate::ie::apply_action::ApplyAction;
        use crate::ie::bar_id::BarId;
        use crate::ie::create_far::CreateFarBuilder;
        use crate::ie::destination_interface::{DestinationInterface, Interface};
        use crate::ie::far_id::FarId;
        use crate::ie::forwarding_parameters::ForwardingParameters;
        use crate::ie::network_instance::NetworkInstance;

        let fp = ForwardingParameters::new(DestinationInterface::new(Interface::Core))
            .with_network_instance(NetworkInstance::new("internet"));

        let far = CreateFarBuilder::new(FarId::new(2))
            .apply_action(ApplyAction::FORW | ApplyAction::DUPL)
            .forwarding_parameters(fp)
            .bar_id(BarId::new(9))
            .build()
            .unwrap();

        let ie = Ie::new(IeType::CreateFar, far.marshal());
        let value = ie_to_value(&ie);

        assert_eq!(value["type"], "CreateFar");
        assert_eq!(value["far_id"], 2);
        let actions = value["apply_action"].as_array().unwrap();
        let actions: Vec<&str> = actions.iter().map(|v| v.as_str().unwrap()).collect();
        assert!(actions.contains(&"FORW"));
        assert!(actions.contains(&"DUPL"));
        assert_eq!(
            value["forwarding_parameters"]["destination_interface"],
            "Core"
        );
        assert_eq!(
            value["forwarding_parameters"]["network_instance"],
            "internet"
        );
        assert_eq!(value["bar_id"], 9);
    }

    #[test]
    fn test_display_offending_ie() {
        use crate::ie::offending_ie::OffendingIe;

        let oi = OffendingIe::new(IeType::PdrId as u16);
        let ie = Ie::new(IeType::OffendingIe, oi.marshal().to_vec());
        let value = ie_to_value(&ie);

        assert_eq!(value["OffendingIe"], "PdrId");
    }

    #[test]
    fn test_display_timer() {
        use crate::ie::timer::Timer;

        let timer = Timer::new(42);
        let ie = Ie::new(IeType::Timer, timer.marshal().to_vec());
        let value = ie_to_value(&ie);

        assert_eq!(value["Timer"], 42);
    }

    #[test]
    fn test_display_uri() {
        use crate::ie::uri::Uri;

        let uri = Uri::new("https://example.com/report");
        let ie = Ie::new(IeType::Uri, uri.marshal());
        let value = ie_to_value(&ie);

        assert_eq!(value["Uri"], "https://example.com/report");
    }

    #[test]
    fn test_display_pdn_type() {
        use crate::ie::pdn_type::{PdnType, PdnTypeValue};

        let pdn = PdnType::new(PdnTypeValue::Ipv4v6);
        let ie = Ie::new(IeType::PdnType, pdn.marshal());
        let value = ie_to_value(&ie);

        assert_eq!(value["PdnType"], "Ipv4v6");
    }

    #[test]
    fn test_display_cp_function_features() {
        use crate::ie::cp_function_features::CPFunctionFeatures;

        let features = CPFunctionFeatures::LOAD | CPFunctionFeatures::OVRL;
        let ie = Ie::new(IeType::CpFunctionFeatures, features.marshal());
        let value = ie_to_value(&ie);

        let flags = value["CpFunctionFeatures"].as_array().unwrap();
        let flags: Vec<&str> = flags.iter().map(|v| v.as_str().unwrap()).collect();
        assert!(flags.contains(&"LOAD"));
        assert!(flags.contains(&"OVRL"));
    }

    #[test]
    fn test_display_up_function_features() {
        use crate::ie::up_function_features::UPFunctionFeatures;

        let mut features = UPFunctionFeatures::new();
        features.insert(UPFunctionFeatures::FTUP);
        features.insert(UPFunctionFeatures::EPFAR);
        let ie = Ie::new(IeType::UpFunctionFeatures, features.marshal());
        let value = ie_to_value(&ie);

        let flags = value["UpFunctionFeatures"].as_array().unwrap();
        let flags: Vec<&str> = flags.iter().map(|v| v.as_str().unwrap()).collect();
        assert!(flags.contains(&"FTUP"));
        assert!(flags.contains(&"EPFAR"));
    }

    #[test]
    fn test_display_pfcpsm_req_flags() {
        use crate::ie::pfcpsm_req_flags::PfcpsmReqFlags;

        let flags = PfcpsmReqFlags::DROBU | PfcpsmReqFlags::QAURR;
        let ie = Ie::new(IeType::PfcpsmReqFlags, flags.marshal().to_vec());
        let value = ie_to_value(&ie);

        let names = value["PfcpsmReqFlags"].as_array().unwrap();
        let names: Vec<&str> = names.iter().map(|v| v.as_str().unwrap()).collect();
        assert!(names.contains(&"DROBU"));
        assert!(names.contains(&"QAURR"));
    }

    #[test]
    fn test_display_pfcpse_req_flags() {
        use crate::ie::pfcpse_req_flags::PfcpseReqFlags;

        let flags = PfcpseReqFlags::RESTI | PfcpseReqFlags::HRSBOM;
        let ie = Ie::new(IeType::PfcpseReqFlags, flags.marshal().to_vec());
        let value = ie_to_value(&ie);

        let names = value["PfcpseReqFlags"].as_array().unwrap();
        let names: Vec<&str> = names.iter().map(|v| v.as_str().unwrap()).collect();
        assert!(names.contains(&"RESTI"));
        assert!(names.contains(&"HRSBOM"));
    }

    #[test]
    fn test_display_source_ip_address() {
        use crate::ie::source_ip_address::SourceIpAddress;

        let src =
            SourceIpAddress::new_dual(Ipv4Addr::new(1, 2, 3, 4), Ipv6Addr::LOCALHOST).with_mask(24);
        let ie = Ie::new(IeType::SourceIpAddress, src.marshal());
        let value = ie_to_value(&ie);

        assert_eq!(value["type"], "SourceIpAddress");
        assert_eq!(value["ipv4"], "1.2.3.4");
        assert!(value["ipv6"].as_str().is_some());
        assert_eq!(value["mask_prefix_length"], 24);
    }

    #[test]
    fn test_display_apn_dnn() {
        use crate::ie::apn_dnn::ApnDnn;

        let apn = ApnDnn::new("internet.mnc001.mcc001.gprs".to_string());
        let ie = Ie::new(IeType::ApnDnn, apn.marshal());
        let value = ie_to_value(&ie);

        assert_eq!(value["ApnDnn"], "internet.mnc001.mcc001.gprs");
    }

    #[test]
    fn test_display_user_plane_inactivity_timer() {
        use crate::ie::user_plane_inactivity_timer::UserPlaneInactivityTimer;
        use std::time::Duration;

        let timer = UserPlaneInactivityTimer::new(Duration::from_secs(60));
        let ie = Ie::new(IeType::UserPlaneInactivityTimer, timer.marshal());
        let value = ie_to_value(&ie);

        assert_eq!(value["UserPlaneInactivityTimer"], 60);
    }

    #[test]
    fn test_display_snssai_with_sd() {
        use crate::ie::snssai::Snssai;

        let snssai = Snssai::with_sd(1, [0x01, 0x02, 0x03]);
        let ie = Ie::new(IeType::Snssai, snssai.marshal());
        let value = ie_to_value(&ie);

        assert_eq!(value["type"], "Snssai");
        assert_eq!(value["sst"], 1);
        assert_eq!(value["sd"], "0x010203");
    }

    #[test]
    fn test_display_snssai_without_sd() {
        use crate::ie::snssai::Snssai;

        let snssai = Snssai::new(1);
        let ie = Ie::new(IeType::Snssai, snssai.marshal());
        let value = ie_to_value(&ie);

        assert_eq!(value["sst"], 1);
        assert!(value.get("sd").is_none());
    }

    #[test]
    fn test_display_user_id_string_value() {
        use crate::ie::user_id::{UserId, UserIdType};

        let uid = UserId::new(UserIdType::Nai, b"user@example.com".to_vec());
        let ie = Ie::new(IeType::UserId, uid.marshal());
        let value = ie_to_value(&ie);

        assert_eq!(value["id_type"], "Nai");
        assert_eq!(value["value"], "user@example.com");
        assert!(value.get("value_hex").is_none());
    }

    #[test]
    fn test_display_user_id_hex_fallback() {
        use crate::ie::user_id::{UserId, UserIdType};

        let uid = UserId::new(UserIdType::Imsi, vec![0x12, 0x34]);
        let ie = Ie::new(IeType::UserId, uid.marshal());
        let value = ie_to_value(&ie);

        assert_eq!(value["id_type"], "Imsi");
        assert_eq!(value["value_hex"], "12 34");
        assert!(value.get("value").is_none());
    }

    #[test]
    fn test_display_group_id_uuid() {
        use crate::ie::group_id::GroupId;

        let gid = GroupId::new_uuid([0x01; 16]);
        let ie = Ie::new(IeType::GroupId, gid.marshal());
        let value = ie_to_value(&ie);

        let s = value["GroupId"].as_str().unwrap();
        assert_eq!(s.len(), 36); // canonical UUID string length
        assert!(s.contains('-'));
    }

    #[test]
    fn test_display_group_id_hex_fallback() {
        use crate::ie::group_id::GroupId;

        let gid = GroupId::new(vec![0xab, 0xcd]);
        let ie = Ie::new(IeType::GroupId, gid.marshal());
        let value = ie_to_value(&ie);

        assert_eq!(value["GroupId"], "abcd");
    }

    #[test]
    fn test_display_alternative_smf_ip_address() {
        use crate::ie::alternative_smf_ip_address::AlternativeSmfIpAddress;

        let addr =
            AlternativeSmfIpAddress::new_dual_stack(Ipv4Addr::new(1, 2, 3, 4), Ipv6Addr::LOCALHOST)
                .with_preferred_pfcp_entity(true);
        let ie = Ie::new(IeType::AlternativeSmfIpAddress, addr.marshal());
        let value = ie_to_value(&ie);

        assert_eq!(value["ipv4_address"], "1.2.3.4");
        assert!(value["ipv6_address"].as_str().is_some());
        assert_eq!(value["preferred_pfcp_entity"], true);
    }

    #[test]
    fn test_display_fq_csid_ipv4() {
        use crate::ie::fq_csid::FqCsid;

        let csid = FqCsid::new_ipv4(Ipv4Addr::new(1, 2, 3, 4), vec![1, 2]);
        let ie = Ie::new(IeType::FqCsid, csid.marshal());
        let value = ie_to_value(&ie);

        assert_eq!(value["node_id_type"], "Ipv4");
        assert_eq!(value["node_address"], "1.2.3.4");
        assert_eq!(value["csids"], json!([1, 2]));
    }

    #[test]
    fn test_display_fq_csid_ipv6() {
        use crate::ie::fq_csid::FqCsid;

        let csid = FqCsid::new_ipv6(Ipv6Addr::LOCALHOST, vec![3]);
        let ie = Ie::new(IeType::FqCsid, csid.marshal());
        let value = ie_to_value(&ie);

        assert_eq!(value["node_id_type"], "Ipv6");
        assert!(value["node_address"].as_str().is_some());
    }

    #[test]
    fn test_display_fq_csid_fqdn() {
        use crate::ie::fq_csid::FqCsid;

        let csid = FqCsid::new_fqdn("smf.example.com".to_string(), vec![4]);
        let ie = Ie::new(IeType::FqCsid, csid.marshal());
        let value = ie_to_value(&ie);

        assert_eq!(value["node_id_type"], "Fqdn");
        assert_eq!(value["node_address"], "smf.example.com");
    }

    #[test]
    fn test_display_ethernet_pdu_session_information() {
        use crate::ie::ethernet_pdu_session_information::EthernetPduSessionInformation;

        let info = EthernetPduSessionInformation::new(true);
        let ie = Ie::new(
            IeType::EthernetPduSessionInformation,
            info.marshal().to_vec(),
        );
        let value = ie_to_value(&ie);

        assert_eq!(value["untagged"], true);
    }

    #[test]
    fn test_display_ethernet_context_information_with_macs() {
        use crate::ie::ethernet_context_information::EthernetContextInformation;
        use crate::ie::mac_addresses_detected::MacAddressesDetected;

        let detected =
            MacAddressesDetected::new(vec![[0x00, 0x11, 0x22, 0x33, 0x44, 0x55]]).unwrap();
        let ctx = EthernetContextInformation::new(vec![detected]);
        let ie = Ie::new(IeType::EthernetContextInformation, ctx.marshal());
        let value = ie_to_value(&ie);

        let macs = value["mac_addresses_detected"].as_array().unwrap();
        assert_eq!(macs.len(), 1);
        assert_eq!(macs[0], "00:11:22:33:44:55");
    }

    #[test]
    fn test_display_ethernet_context_information_empty() {
        use crate::ie::ethernet_context_information::EthernetContextInformation;
        use crate::ie::mac_addresses_detected::MacAddressesDetected;

        // A present-but-empty MacAddressesDetected: the mandatory-IE check in
        // EthernetContextInformation::unmarshal is satisfied (the IE itself
        // is present), but there are no actual addresses to report.
        let detected = MacAddressesDetected::new(vec![]).unwrap();
        let ctx = EthernetContextInformation::new(vec![detected]);
        let ie = Ie::new(IeType::EthernetContextInformation, ctx.marshal());
        let value = ie_to_value(&ie);

        assert_eq!(value["type"], "EthernetContextInformation");
        assert!(value.get("mac_addresses_detected").is_none());
    }

    #[test]
    fn test_display_node_id_fqdn() {
        let node_id = NodeId::new_fqdn("smf.example.com");
        let ie = Ie::new(IeType::NodeId, node_id.marshal().to_vec());
        let value = ie_to_value(&ie);

        assert_eq!(value["node_type"], "FQDN");
        assert_eq!(value["address"], "smf.example.com");
    }

    #[test]
    fn test_display_fseid_dual_stack() {
        use crate::ie::fseid::Fseid;

        let fseid = Fseid::new(
            0x1234u64,
            Some(Ipv4Addr::new(10, 0, 0, 1)),
            Some(Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 1)),
        );
        let ie = Ie::new(IeType::Fseid, fseid.marshal());
        let value = ie_to_value(&ie);

        assert!(value["ipv4_address"].as_str().is_some());
        assert!(value["ipv6_address"].as_str().is_some());
        let flags = value["address_flags"].as_array().unwrap();
        let flags: Vec<&str> = flags.iter().map(|v| v.as_str().unwrap()).collect();
        assert!(flags.contains(&"IPv4"));
        assert!(flags.contains(&"IPv6"));
    }

    #[test]
    fn test_to_json_pretty_on_concrete_message_type() {
        // Exercises `impl<T: Message> MessageDisplay for T` (as opposed to
        // the `impl MessageDisplay for Box<dyn Message>` used elsewhere in
        // this test module) for all three format methods.
        let request = HeartbeatRequestBuilder::new(99999)
            .recovery_time_stamp(SystemTime::now())
            .build()
            .unwrap();

        let pretty = request
            .to_json_pretty()
            .expect("Failed to convert to pretty JSON");
        assert!(pretty.contains('\n'));
        let parsed: serde_json::Value = serde_json::from_str(&pretty).unwrap();
        assert_eq!(parsed["sequence"], 99999);
    }

    #[test]
    fn test_describe_lossy_reports_seid_when_present() {
        let data = Header::new(
            MsgType::SessionDeletionRequest,
            true,
            0x1122334455667788u64,
            1u32,
        )
        .marshal();

        let value = describe_lossy(&data);
        assert_eq!(value["seid"], "0x1122334455667788");
    }

    #[test]
    fn test_display_ethernet_inactivity_timer() {
        use crate::ie::ethernet_inactivity_timer::EthernetInactivityTimer;
        use std::time::Duration;

        let timer = EthernetInactivityTimer::new(Duration::from_secs(30));
        let ie = Ie::new(IeType::EthernetInactivityTimer, timer.marshal().to_vec());
        let value = ie_to_value(&ie);

        assert_eq!(value["EthernetInactivityTimer"], 30);
    }
}
