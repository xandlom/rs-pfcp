# API Cheatsheet

Compact, source-verified reference for `rs-pfcp` `0.5.0` (MSRV `1.87.0`).

## Crate Exports & Features

- **Features** (`Cargo.toml`): `default = ["display"]`, `display = ["dep:serde_json", "dep:serde_yaml_ng"]`.
- **Root re-exports** (`src/lib.rs`): `pub use types::{Seid, SequenceNumber, Teid};`
- **Modules**: `rs_pfcp::{comparison, error, ie, message, types}`

---

## `Message` Trait & `parse()` (`src/message/mod.rs`)

```rust,ignore
pub trait Message: Send + Sync {
    // Required
    fn marshal(&self) -> Vec<u8>;
    fn unmarshal(data: &[u8]) -> Result<Self, PfcpError> where Self: Sized;
    fn msg_type(&self) -> MsgType;
    fn seid(&self) -> Option<Seid>;
    fn sequence(&self) -> SequenceNumber;
    fn set_sequence(&mut self, seq: SequenceNumber);
    fn ies(&self, ie_type: IeType) -> IeIter<'_>;
    fn all_ies(&self) -> Vec<&Ie>;

    // Defaulted (often overridden for zero-alloc hot paths)
    fn marshal_into(&self, buf: &mut Vec<u8>);
    fn marshaled_size(&self) -> usize;
    fn msg_type_code(&self) -> u8;
    fn msg_name(&self) -> String;
    fn version(&self) -> u8;
}

pub fn parse(data: &[u8]) -> Result<Box<dyn Message>, PfcpError>;
```

- `Box<dyn Message>` is `Send + Sync` and implements `MessageDisplay` (under `display`).
- `Message::unmarshal` decodes a **concrete** type; `parse()` inspects the header and returns `Box<dyn Message>`.

---

## `Ie`, `ParseIe`, and `IntoIe` (`src/ie/mod.rs`)

```rust,ignore
// Construction
Ie::new(ie_type: IeType, payload: Vec<u8>) -> Self
Ie::new_unknown(raw_type: u16, payload: Vec<u8>) -> Result<Self, PfcpError>
Ie::new_vendor_specific(raw_type: u16, enterprise_id: u16, payload: Vec<u8>) -> Result<Self, PfcpError>
Ie::new_grouped(ie_type: IeType, ies: Vec<Ie>) -> Self
Ie::from_marshal<T: IntoIePayload>(ie_type: IeType, payload: T) -> Self

// Wire codec & metadata
Ie::marshal(&self) -> Vec<u8>
Ie::marshal_into(&self, buf: &mut Vec<u8>)
Ie::marshal_ies(ies: &[Ie]) -> Vec<u8>
Ie::unmarshal(b: &[u8]) -> Result<Self, PfcpError>
Ie::len(&self) -> u16
Ie::is_empty(&self) -> bool
Ie::is_vendor_specific(&self) -> bool
Ie::enterprise_id(&self) -> Option<u16>
Ie::raw_type(&self) -> u16

// Typed decoding
Ie::parse<T: ParseIe>(&self) -> Result<T, PfcpError>
Ie::as_ies(&mut self) -> Result<&[Ie], PfcpError>   // lazy child parsing for grouped IEs
Ie::as_u8(&self) -> Result<u8, PfcpError>
Ie::as_u16(&self) -> Result<u16, PfcpError>
Ie::as_u32(&self) -> Result<u32, PfcpError>
Ie::as_u64(&self) -> Result<u64, PfcpError>
Ie::as_string(&self) -> Result<String, PfcpError>
```

### `IntoIe` Implementations (`use rs_pfcp::ie::IntoIe;`)

| Input Type | Resulting `IeType` |
|---|---|
| `SystemTime` | `RecoveryTimeStamp` |
| `Ipv4Addr`, `Ipv6Addr`, `IpAddr` | `NodeId` |
| `&str`, `String` | `NetworkInstance` |
| `(u64, Ipv4Addr \| Ipv6Addr \| IpAddr)` | `Fseid` |
| `(u32, Ipv4Addr \| Ipv6Addr \| IpAddr)` | `Fteid` |
| `(Ipv4Addr, Ipv6Addr)` | `UeIpAddress` (dual-stack) |

### `IeIter` + `ParseIe` Idiom

```rust
# use rs_pfcp::error::PfcpError;
# use rs_pfcp::ie::{pdr_id::PdrId, IeType};
# use rs_pfcp::message::session_modification_request::SessionModificationRequestBuilder;
# use rs_pfcp::message::Message;
# let msg = SessionModificationRequestBuilder::new(1u64, 1u32).ies(vec![PdrId::new(1).to_ie()]).build();
let pdr_id: PdrId = msg.ies(IeType::PdrId).next()
    .ok_or(PfcpError::missing_ie(IeType::PdrId))?
    .parse()?;
# assert_eq!(pdr_id.value, 1);
# Ok::<(), PfcpError>(())
```

---

## `PfcpError` & `to_cause_code()` (`src/error.rs`)

| Variant | Helper Constructor | `to_cause_code()` (`CauseValue`) |
|---|---|---|
| `MissingMandatoryIe { ie_type, message_type, parent_ie }` | `missing_ie` / `missing_ie_in_message` / `missing_ie_in_grouped` | `MandatoryIeMissing` (66) |
| `IeParseError { ie_type, reason, offset }` | `parse_error` / `parse_error_at` | `MandatoryIeIncorrect` (69) |
| `InvalidLength { ie_name, ie_type, expected, actual }` | `invalid_length` | `InvalidLength` (68) |
| `InvalidValue { field, value, reason }` | `invalid_value` | `MandatoryIeIncorrect` (69) |
| `ValidationError { builder, field, reason }` | `validation_error` | `RuleCreationModificationFailure` (73) |
| `EncodingError { ie_name, ie_type, source }` | `encoding_error` | `MandatoryIeIncorrect` (69) |
| `ZeroLengthNotAllowed { ie_name, ie_type }` | `zero_length_not_allowed` | `InvalidLength` (68) |
| `MessageParseError { message_type, reason }` | `message_parse_error` | `RequestRejected` (64) |
| `IoError { kind, message }` | — | `SystemFailure` (77) |

---

## 25-Message Builder Truth Table

All 25 message types have `<Msg>Builder::new(...)`, `.build()`, and `.marshal()`.

| Builder | `new(...)` Args | `.build()` Returns | `.marshal()` Returns | Missing Mandatory IE |
|---|---|---|---|---|
| `HeartbeatRequestBuilder` | `(seq)` | `Result<HeartbeatRequest, PfcpError>` | `Result<Vec<u8>, PfcpError>` | `Err(PfcpError)` |
| `HeartbeatResponseBuilder` | `(seq)` | `Result<HeartbeatResponse, PfcpError>` | `Result<Vec<u8>, PfcpError>` | `Err(PfcpError)` |
| `PfdManagementRequestBuilder` | `(seq)` | `PfdManagementRequest` | `Vec<u8>` | N/A (all optional) |
| `PfdManagementResponseBuilder` | `(seq)` | `Result<PfdManagementResponse, PfcpError>` | `Result<Vec<u8>, PfcpError>` | `Err(PfcpError)` |
| `AssociationSetupRequestBuilder` | `(seq)` | `Result<AssociationSetupRequest, PfcpError>` | `Result<Vec<u8>, PfcpError>` | `Err(PfcpError)` |
| `AssociationSetupResponseBuilder` | `(seq)` | `Result<AssociationSetupResponse, PfcpError>` | `Result<Vec<u8>, PfcpError>` | `Err(PfcpError)` |
| `AssociationUpdateRequestBuilder` | `(seq)` | `Result<AssociationUpdateRequest, PfcpError>` | `Result<Vec<u8>, PfcpError>` | `Err(PfcpError)` |
| `AssociationUpdateResponseBuilder` | `(seq)` | `Result<AssociationUpdateResponse, PfcpError>` | `Result<Vec<u8>, PfcpError>` | `Err(PfcpError)` |
| `AssociationReleaseRequestBuilder` | `(seq)` | `Result<AssociationReleaseRequest, PfcpError>` | `Result<Vec<u8>, PfcpError>` | `Err(PfcpError)` |
| `AssociationReleaseResponseBuilder` | `(seq)` | `Result<AssociationReleaseResponse, PfcpError>` | `Result<Vec<u8>, PfcpError>` | `Err(PfcpError)` |
| `VersionNotSupportedResponseBuilder` | `(seq)` | `VersionNotSupportedResponse` | `Vec<u8>` | N/A (all optional) |
| `NodeReportRequestBuilder` | `(seq)` | `Result<NodeReportRequest, PfcpError>` | `Result<Vec<u8>, PfcpError>` | `Err(PfcpError)` |
| `NodeReportResponseBuilder` | `(seq)` | `Result<NodeReportResponse, PfcpError>` | `Result<Vec<u8>, PfcpError>` | `Err(PfcpError)` |
| `SessionSetDeletionRequestBuilder` | `(seq)` | `Result<SessionSetDeletionRequest, PfcpError>` | `Result<Vec<u8>, PfcpError>` | `Err(PfcpError)` |
| `SessionSetDeletionResponseBuilder` | `(seq)` | `Result<SessionSetDeletionResponse, PfcpError>` | `Result<Vec<u8>, PfcpError>` | `Err(PfcpError)` |
| `SessionSetModificationRequestBuilder` | `(seq)` | `Result<SessionSetModificationRequest, PfcpError>` | `Result<Vec<u8>, PfcpError>` | `Err(PfcpError)` |
| `SessionSetModificationResponseBuilder` | `(seq)` | `Result<SessionSetModificationResponse, PfcpError>` | `Result<Vec<u8>, PfcpError>` | `Err(PfcpError)` |
| `SessionEstablishmentRequestBuilder` | `(seid, seq)` | `Result<SessionEstablishmentRequest, PfcpError>` | `Result<Vec<u8>, PfcpError>` | `Err(PfcpError)` |
| `SessionEstablishmentResponseBuilder` | `(seid, seq, cause)` | `Result<SessionEstablishmentResponse, PfcpError>` | `Result<Vec<u8>, PfcpError>` | `Err(PfcpError)` |
| `SessionModificationRequestBuilder` | `(seid, seq)` | `SessionModificationRequest` | `Vec<u8>` | N/A (all optional) |
| `SessionModificationResponseBuilder` | `(seid, seq)` | `Result<SessionModificationResponse, PfcpError>` | `Result<Vec<u8>, PfcpError>` | `Err(PfcpError)` |
| `SessionDeletionRequestBuilder` | `(seid, seq)` | `SessionDeletionRequest` | `Vec<u8>` | N/A (all optional) |
| `SessionDeletionResponseBuilder` | `(seid, seq)` | `Result<SessionDeletionResponse, PfcpError>` | `Result<Vec<u8>, PfcpError>` | `Err(PfcpError)` |
| `SessionReportRequestBuilder` | `(seid, seq)` | `SessionReportRequest` | `Vec<u8>` | N/A (all optional) |
| `SessionReportResponseBuilder` | `(seid, seq, cause)` | `Result<SessionReportResponse, PfcpError>` | `Result<Vec<u8>, PfcpError>` | `Err(PfcpError)` |

*(All `seq` args accept `impl Into<SequenceNumber>` and `seid` args accept `impl Into<Seid>`.)*

---

## `MessageDisplay` (`#[cfg(feature = "display")]`)

```rust
use rs_pfcp::message::display::MessageDisplay;
# use rs_pfcp::message::heartbeat_request::HeartbeatRequestBuilder;
# let msg = HeartbeatRequestBuilder::new(1).recovery_time_stamp(std::time::SystemTime::now()).build()?;
let yaml: String = msg.to_yaml()?;
let json: String = msg.to_json_pretty()?;
# assert!(!yaml.is_empty() && !json.is_empty());
# Ok::<(), Box<dyn std::error::Error>>(())
```

Implemented for concrete `Message` types and `Box<dyn Message>` (not `&dyn Message`).

---

## Top Agent Pitfalls

1. `Ie::unmarshal()` rejects disallowed zero-length IEs with `PfcpError::InvalidValue` (only `NetworkInstance` 22, `ApnDnn` 159, `ForwardingPolicy` 41 are allowed).
2. `MessageComparator::new(msg1.as_ref(), msg2.as_ref())` requires `.as_ref()` on `Box<dyn Message>`.
3. `CreateQerBuilder::rate_limit(ul, dl)` / MBR / GBR take **kbit/s**, not bit/s.
4. `FteidBuilder` with `.choose_ipv4()` / `.choose_ipv6()` must omit `.teid(...)`.
5. `enterprise_id` in `Ie::new_vendor_specific()` is `u16` (2 bytes), not `u32`.
6. Messages do not implement `std::fmt::Display` or `serde::Serialize`; use `MessageDisplay`.
7. `rs-pfcp` has no `log` dependency (`RUST_LOG` has no effect).
