# PFCP Cookbook

Verified `v0.5.0` copy-paste recipes for common PFCP tasks.

## 1. Heartbeat & Association

### Send and Respond to Heartbeats

```rust
use rs_pfcp::message::heartbeat_request::{HeartbeatRequest, HeartbeatRequestBuilder};
use rs_pfcp::message::heartbeat_response::HeartbeatResponseBuilder;
use rs_pfcp::message::Message;
use std::time::SystemTime;

let req_bytes = HeartbeatRequestBuilder::new(1)
    .recovery_time_stamp(SystemTime::now())
    .marshal();

let req = HeartbeatRequest::unmarshal(&req_bytes)?;
let resp_bytes = HeartbeatResponseBuilder::new(req.sequence())
    .recovery_time_stamp(SystemTime::now())
    .marshal();
# assert!(!resp_bytes.is_empty());
# Ok::<(), Box<dyn std::error::Error>>(())
```

### Association Setup & Release

```rust
use rs_pfcp::ie::node_id::NodeId;
use rs_pfcp::message::association_release_request::AssociationReleaseRequestBuilder;
use rs_pfcp::message::association_setup_request::AssociationSetupRequestBuilder;
use rs_pfcp::message::Message;
use std::net::Ipv4Addr;
use std::time::SystemTime;

let setup_bytes = AssociationSetupRequestBuilder::new(1)
    .node_id(Ipv4Addr::new(10, 0, 0, 1))
    .recovery_time_stamp(SystemTime::now())
    .marshal();

// AssociationReleaseRequestBuilder lacks .marshal(); call .build().marshal()
let rel_bytes = AssociationReleaseRequestBuilder::new(2)
    .node_id(NodeId::new_ipv4(Ipv4Addr::new(10, 0, 0, 1)).to_ie())
    .build()
    .marshal();
```

---

## 2. Session Lifecycle

### Establish a Session (SMF → UPF)

```rust
use rs_pfcp::ie::apply_action::ApplyAction;
use rs_pfcp::ie::create_far::CreateFar;
use rs_pfcp::ie::create_pdr::CreatePdrBuilder;
use rs_pfcp::ie::create_urr::CreateUrrBuilder;
use rs_pfcp::ie::far_id::FarId;
use rs_pfcp::ie::measurement_method::MeasurementMethod;
use rs_pfcp::ie::node_id::NodeId;
use rs_pfcp::ie::outer_header_removal::OuterHeaderRemoval;
use rs_pfcp::ie::pdi::PdiBuilder;
use rs_pfcp::ie::pdr_id::PdrId;
use rs_pfcp::ie::precedence::Precedence;
use rs_pfcp::ie::reporting_triggers::ReportingTriggers;
use rs_pfcp::ie::urr_id::UrrId;
use rs_pfcp::message::session_establishment_request::SessionEstablishmentRequestBuilder;
use std::net::Ipv4Addr;

fn build_session_establishment(seq: u32, seid: u64) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let cp_ip = Ipv4Addr::new(10, 0, 0, 1);

    let ul_pdr = CreatePdrBuilder::new(PdrId::new(1))
        .precedence(Precedence::new(100))
        .pdi(PdiBuilder::uplink_access().build()?)
        .outer_header_removal(OuterHeaderRemoval::new(0))
        .far_id(FarId::new(1))
        .urr_id(UrrId::new(1))
        .build()?;

    let dl_pdr = CreatePdrBuilder::new(PdrId::new(2))
        .precedence(Precedence::new(100))
        .pdi(PdiBuilder::downlink_core().build()?)
        .far_id(FarId::new(2))
        .urr_id(UrrId::new(1))
        .build()?;

    let ul_far = CreateFar::new(FarId::new(1), ApplyAction::FORW);
    let dl_far = CreateFar::new(FarId::new(2), ApplyAction::FORW);

    let urr = CreateUrrBuilder::new(UrrId::new(1))
        .measurement_method(MeasurementMethod::new(false, true, false)) // VOLUM
        .reporting_triggers(ReportingTriggers::new().with_volume_threshold(true))
        .volume_threshold_bytes(1_000_000_000)
        .build()?;

    SessionEstablishmentRequestBuilder::new(seid, seq)
        .node_id_ie(NodeId::new_ipv4(cp_ip).to_ie())
        .fseid(seid, cp_ip)
        .add_pdr(ul_pdr)
        .add_pdr(dl_pdr)
        .add_far(ul_far)
        .add_far(dl_far)
        .add_urr(urr)
        .marshal()
        .map_err(Into::into)
}
```

### Accept, Modify, and Delete a Session

```rust
use rs_pfcp::ie::create_qer::CreateQerBuilder;
use rs_pfcp::ie::qer_id::QerId;
use rs_pfcp::message::session_deletion_request::SessionDeletionRequestBuilder;
use rs_pfcp::message::session_establishment_response::SessionEstablishmentResponseBuilder;
use rs_pfcp::message::session_modification_request::SessionModificationRequestBuilder;
use std::net::Ipv4Addr;
# let (seid, upf_seid, seq) = (0x1234u64, 0x5678u64, 1u32);

// Accept (UPF)
let upf_ip = Ipv4Addr::new(10, 0, 0, 2);
let est_resp = SessionEstablishmentResponseBuilder::accepted(seid, seq)
    .node_id(upf_ip)
    .fseid(upf_seid, upf_ip)
    .marshal()?;

// Modify QoS (SMF) — rate_limit takes kbit/s
let qer = CreateQerBuilder::new(QerId::new(1))
    .rate_limit(10_000, 50_000) // 10 Mbps UL, 50 Mbps DL
    .build()?;
let mod_req = SessionModificationRequestBuilder::new(seid, seq + 1)
    .add_qer(qer)
    .marshal();

// Delete (SMF)
let del_req = SessionDeletionRequestBuilder::new(seid, seq + 2).marshal();
# let _ = (est_resp, mod_req, del_req);
# Ok::<(), Box<dyn std::error::Error>>(())
```

---

## 3. PDRs, F-TEID CHOOSE, and FARs

### F-TEID: Explicit Allocation vs `CHOOSE`

Per 3GPP TS 29.244 §8.2.3, omit `.teid(...)` when requesting UPF allocation with `.choose_ipv4()` / `.choose_ipv6()`:

```rust
use rs_pfcp::ie::f_teid::FteidBuilder;
use std::net::Ipv4Addr;

// Explicit TEID + IPv4
let explicit = FteidBuilder::new()
    .teid(0x12345678u32)
    .ipv4(Ipv4Addr::new(192, 168, 1, 1))
    .build()?;

// Ask UPF to allocate IPv4 TEID with CHOOSE_ID = 42
let choose = FteidBuilder::new()
    .choose_ipv4()
    .choose_id(42)
    .build()?;
# let _ = (explicit, choose);
# Ok::<(), Box<dyn std::error::Error>>(())
```

### PDI with SDF Filter & UE IP

```rust
use rs_pfcp::ie::create_pdr::CreatePdrBuilder;
use rs_pfcp::ie::far_id::FarId;
use rs_pfcp::ie::network_instance::NetworkInstance;
use rs_pfcp::ie::pdi::PdiBuilder;
use rs_pfcp::ie::pdr_id::PdrId;
use rs_pfcp::ie::precedence::Precedence;
use rs_pfcp::ie::sdf_filter::SdfFilter;
use rs_pfcp::ie::source_interface::{SourceInterface, SourceInterfaceValue};
use rs_pfcp::ie::ue_ip_address::UeIpAddress;

let pdi = PdiBuilder::new(SourceInterface::new(SourceInterfaceValue::Access))
    .network_instance(NetworkInstance::new("internet"))
    .ue_ip_address(UeIpAddress::new(Some("10.1.1.1".parse()?), None))
    .sdf_filter(SdfFilter::new("permit out ip from any to any 80"))
    .build()?;

let pdr = CreatePdrBuilder::new(PdrId::new(3))
    .precedence(Precedence::new(200))
    .pdi(pdi)
    .far_id(FarId::new(1))
    .build()?;
# let _ = pdr;
# Ok::<(), Box<dyn std::error::Error>>(())
```

### FAR Patterns: Forward, GTP-U Encapsulation, Buffer + BAR, Drop

```rust
use rs_pfcp::ie::apply_action::ApplyAction;
use rs_pfcp::ie::bar_id::BarId;
use rs_pfcp::ie::create_bar::CreateBar;
use rs_pfcp::ie::create_far::{CreateFar, CreateFarBuilder};
use rs_pfcp::ie::destination_interface::{DestinationInterface, Interface};
use rs_pfcp::ie::far_id::FarId;
use rs_pfcp::ie::forwarding_parameters::ForwardingParameters;
use rs_pfcp::ie::outer_header_creation::OuterHeaderCreation;
use rs_pfcp::ie::suggested_buffering_packets_count::SuggestedBufferingPacketsCount;
use std::net::Ipv4Addr;

// Downlink GTP-U encapsulation toward gNB
let dl_params = ForwardingParameters::new(DestinationInterface::new(Interface::Access))
    .with_outer_header_creation(OuterHeaderCreation::gtpu_ipv4(0xCAFEBABEu32, Ipv4Addr::new(10, 1, 0, 5)));
let dl_far = CreateFarBuilder::new(FarId::new(2))
    .apply_action(ApplyAction::FORW)
    .forwarding_parameters(dl_params)
    .build()?;

// Buffer + companion BAR
let buf_far = CreateFarBuilder::buffer_traffic(FarId::new(3), BarId::new(1));
let bar = CreateBar::new(BarId::new(1), Some(SuggestedBufferingPacketsCount::new(100)));

// Drop
let drop_far = CreateFar::new(FarId::new(4), ApplyAction::DROP);
# let _ = (dl_far, buf_far, bar, drop_far);
# Ok::<(), Box<dyn std::error::Error>>(())
```

---

## 4. QERs & URRs (QoS, Quotas, Usage Reporting)

### QER Gate Control & GBR/MBR (`kbit/s`)

```rust
use rs_pfcp::ie::create_qer::{CreateQer, CreateQerBuilder};
use rs_pfcp::ie::gate_status::{GateStatus, GateStatusValue};
use rs_pfcp::ie::qer_id::QerId;

let open = CreateQer::open_gate(QerId::new(1));
let gbr_qer = CreateQerBuilder::new(QerId::new(2))
    .gate_status(GateStatus::new(GateStatusValue::Open, GateStatusValue::Open))
    .guaranteed_rate(5_000, 10_000) // 5 Mbps UL, 10 Mbps DL
    .rate_limit(20_000, 100_000)    // 20 Mbps UL, 100 Mbps DL
    .build()?;
# let _ = (open, gbr_qer);
# Ok::<(), Box<dyn std::error::Error>>(())
```

### URR Quota Exhaustion & `SessionReportResponse`

```rust
use rs_pfcp::ie::create_urr::CreateUrrBuilder;
use rs_pfcp::ie::measurement_method::MeasurementMethod;
use rs_pfcp::ie::reporting_triggers::ReportingTriggers;
use rs_pfcp::ie::urr_id::UrrId;
use rs_pfcp::ie::usage_report_srr::UsageReportSrr;
use rs_pfcp::ie::usage_report_trigger::UsageReportTrigger;
use rs_pfcp::ie::IeType;
use rs_pfcp::message::session_report_request::SessionReportRequest;
use rs_pfcp::message::session_report_response::SessionReportResponseBuilder;
use rs_pfcp::message::Message;

let urr = CreateUrrBuilder::new(UrrId::new(1))
    .measurement_method(MeasurementMethod::new(false, true, false))
    .reporting_triggers(ReportingTriggers::new().with_volume_quota(true))
    .volume_quota_bytes(500_000_000)
    .build()?;

fn ack_usage_report(req: &SessionReportRequest) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    for report_ie in req.ies(IeType::UsageReportWithinSessionReportRequest) {
        let report = report_ie.parse::<UsageReportSrr>()?.report;
        if report.usage_report_trigger.contains(UsageReportTrigger::VOLQU) {
            println!("URR {:?}: volume quota exhausted", report.urr_id);
        }
    }
    let seid = req.seid().ok_or("missing SEID")?;
    Ok(SessionReportResponseBuilder::accepted(seid, req.sequence()).marshal()?)
}
# let _ = (urr, ack_usage_report);
# Ok::<(), Box<dyn std::error::Error>>(())
```

---

## 5. `IntoIe`, `ParseIe`, Vendor-Specific IEs, Errors & Display

### `IntoIe` Tuple Conversions & Typed Decoding

```rust
use rs_pfcp::error::PfcpError;
use rs_pfcp::ie::pdr_id::PdrId;
use rs_pfcp::ie::{Ie, IeType, IntoIe};
use rs_pfcp::message::Message;
use std::net::{IpAddr, Ipv4Addr};

let fseid_ie: Ie = (0x1234u64, IpAddr::V4(Ipv4Addr::new(10, 0, 0, 1))).into_ie();
let fteid_ie: Ie = (0x5678u32, IpAddr::V4(Ipv4Addr::new(10, 0, 0, 2))).into_ie();
let net_ie: Ie = "internet".into_ie();

fn read_pdr_id(msg: &dyn Message) -> Result<PdrId, PfcpError> {
    msg.ies(IeType::PdrId)
        .next()
        .ok_or_else(|| PfcpError::missing_ie(IeType::PdrId))?
        .parse::<PdrId>()
}
```

### Vendor-Specific IEs (`enterprise_id: u16`)

```rust
use rs_pfcp::ie::Ie;

// Enterprise ID is 2 bytes (u16), bit 15 (0x8000) is set automatically on the wire.
let vendor_ie = Ie::new_vendor_specific(0x8001, 10415, vec![0x01, 0x02, 0x03])?;
assert!(vendor_ie.is_vendor_specific());
assert_eq!(vendor_ie.enterprise_id(), Some(10415));
# Ok::<(), Box<dyn std::error::Error>>(())
```

### Error Handling & 3GPP Cause Mapping

```rust
use rs_pfcp::error::PfcpError;
use rs_pfcp::message::parse;
use rs_pfcp::message::session_establishment_response::SessionEstablishmentResponseBuilder;

fn handle_or_reject(seid: u64, seq: u32, raw: &[u8]) -> Result<Vec<u8>, PfcpError> {
    match parse(raw) {
        Ok(msg) => Ok(msg.marshal()),
        Err(err) => {
            let cause = err.to_cause_code(); // Maps PfcpError -> 3GPP CauseValue
            SessionEstablishmentResponseBuilder::new(seid, seq, cause)
                .node_id(std::net::Ipv4Addr::new(10, 0, 0, 2))
                .marshal()
        }
    }
}
```

### YAML / JSON Inspection (`display` Feature)

```rust
use rs_pfcp::message::display::MessageDisplay;
use rs_pfcp::message::parse;
# use rs_pfcp::message::heartbeat_request::HeartbeatRequestBuilder;
# let bytes = HeartbeatRequestBuilder::new(1).recovery_time_stamp(std::time::SystemTime::now()).marshal();

let msg = parse(&bytes)?;
println!("{}", msg.to_yaml()?);
println!("{}", msg.to_json_pretty()?);
# Ok::<(), Box<dyn std::error::Error>>(())
```

### Network Slicing (S-NSSAI) & Ethernet PDU Sessions

For complete runnable examples covering S-NSSAI, Ethernet PDU sessions (10 Ethernet IEs), and fixed access, see `examples/comprehensive_pfcp_features.rs`, `examples/ethernet-session-demo.rs`, and [examples.md](examples.md).
