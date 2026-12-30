# Message Comparison Guide

How to use `rs_pfcp::comparison::MessageComparator` (`src/comparison/`) for testing, debugging, and semantic equivalence checks.

## Quick Start

When comparing `Box<dyn Message>` values returned by `rs_pfcp::message::parse()`, pass **`.as_ref()`** so `MessageComparator::new` receives `&dyn Message`:

```rust
use rs_pfcp::comparison::MessageComparator;
use rs_pfcp::message::parse;
# use rs_pfcp::message::heartbeat_request::HeartbeatRequestBuilder;
# let bytes1 = HeartbeatRequestBuilder::new(1).recovery_time_stamp(std::time::SystemTime::now()).marshal()?;
# let bytes2 = bytes1.clone();

let msg1 = parse(&bytes1)?;
let msg2 = parse(&bytes2)?;

let result = MessageComparator::new(msg1.as_ref(), msg2.as_ref())
    .compare()?;

if !result.is_match {
    println!("Header match: {}", result.header_match.is_complete_match());
    println!("IE mismatches: {}", result.ie_mismatches.len());
    println!("Match rate: {:.1}%", result.stats.match_rate() * 100.0);
}
# assert!(result.is_match);
# Ok::<(), Box<dyn std::error::Error>>(())
```

With concrete `Message` values (e.g. `SessionEstablishmentRequest`), pass `&msg1, &msg2` directly.

---

## Comparison Preset Modes

| Mode | Call | What It Does |
|---|---|---|
| Strict | `.strict_mode()` | Exact byte-for-byte comparison: enforces sequence numbers, strict IE order, and `OptionalIeMode::Strict` (note: default `MessageComparator::new()` allows unordered IEs) |
| Test | `.test_mode()` | Ignores sequence numbers, message priority, IE order, and all 8 timestamp IE types (`96, 75, 76, 69, 70, 163, 164, 33`) |
| Semantic preset | `.semantic_preset()` | Full functional preset: ignores all header fields, timestamps, IE order, and missing optional IEs, and enables semantic IE matching |
| Audit | `.audit_mode()` | Compliance comparison: ignores `RecoveryTimeStamp`, allows 5s timestamp tolerance, and allows unordered IEs |

> To enable semantic IE matching alone without the full preset's header/timestamp/missing-IE relaxations, call `.semantic_mode()` and pair it with `.ignore_sequence()` or `.timestamp_tolerance_secs(n)` as needed.

```rust
# use rs_pfcp::comparison::MessageComparator;
# use rs_pfcp::message::heartbeat_request::HeartbeatRequestBuilder;
# use rs_pfcp::message::parse;
# let original = HeartbeatRequestBuilder::new(1).recovery_time_stamp(std::time::SystemTime::now()).build()?;
# let parsed = HeartbeatRequestBuilder::new(2).recovery_time_stamp(std::time::SystemTime::now()).build()?;
# let msg1 = parse(&rs_pfcp::message::Message::marshal(&original))?;
# let msg2 = parse(&rs_pfcp::message::Message::marshal(&parsed))?;
// Unit test round-trip check
let ok = MessageComparator::new(&original, &parsed)
    .test_mode()
    .matches()?;
assert!(ok);

// Semantic cross-implementation check with 5s timestamp window
let result = MessageComparator::new(msg1.as_ref(), msg2.as_ref())
    .semantic_mode()
    .ignore_sequence()
    .timestamp_tolerance_secs(5)
    .compare()?;
# assert!(result.is_match);
# Ok::<(), Box<dyn std::error::Error>>(())
```

---

## Semantic IE Comparison

- **F-TEID (`IeType::Fteid`)**: Compares TEID, IPv4/IPv6 addresses, `ch` (CHOOSE), `chid`, and `choose_id`, ignoring redundant `v4`/`v6` flag bits.
- **UE IP Address (`IeType::UeIpAddress`)**: Compares actual IPv4/IPv6 addresses, ignoring `v4`/`v6` flag bits.
- **Timestamps**: Compares the 8 timestamp IE types within `.timestamp_tolerance_secs(n)`.

Enable individually with `.semantic_comparison_for(IeType::Fteid)`.

---

## Filtering, Multiplicity & Optional IEs

```rust
use rs_pfcp::comparison::{IeMultiplicityMode, MessageComparator, OptionalIeMode};
use rs_pfcp::ie::IeType;
# use rs_pfcp::message::heartbeat_request::HeartbeatRequestBuilder;
# use rs_pfcp::message::parse;
# let b = HeartbeatRequestBuilder::new(1).recovery_time_stamp(std::time::SystemTime::now()).marshal()?;
# let msg1 = parse(&b)?;
# let msg2 = parse(&b)?;

let result = MessageComparator::new(msg1.as_ref(), msg2.as_ref())
    .ignore_sequence()
    .ignore_seid()
    .ignore_priority()
    .ignore_timestamps()
    .ignore_ie_types(&[IeType::NodeId])
    // or .focus_on_ie_types(&[IeType::Cause, IeType::Fseid])
    .optional_ie_mode(OptionalIeMode::IgnoreMissing) // Strict | IgnoreMissing | RequireLeft | RequireRight
    .ie_multiplicity_mode(IeMultiplicityMode::ExactMatch) // ExactMatch | SetEquality | Lenient
    .max_differences(10)
    .compare()?;
# assert!(result.is_match);
# Ok::<(), Box<dyn std::error::Error>>(())
```

---

## Diff Generation & Inspecting Mismatches

Detailed YAML diff generation is opt-in (leaving it off is the fast path):

```rust
# use rs_pfcp::comparison::MessageComparator;
# use rs_pfcp::message::heartbeat_request::HeartbeatRequestBuilder;
# use rs_pfcp::message::parse;
# let b1 = HeartbeatRequestBuilder::new(1).recovery_time_stamp(std::time::SystemTime::now()).marshal()?;
# let b2 = HeartbeatRequestBuilder::new(2).recovery_time_stamp(std::time::SystemTime::now()).marshal()?;
# let msg1 = parse(&b1)?;
# let msg2 = parse(&b2)?;
let result = MessageComparator::new(msg1.as_ref(), msg2.as_ref())
    .with_detailed_diff()
    .include_payload_in_diff()
    .compare()?;

if let Some(diff) = result.diff {
    println!("{}", diff);
}

// Or get just the diff directly:
let diff = MessageComparator::new(msg1.as_ref(), msg2.as_ref())
    .with_detailed_diff()
    .diff()?;
# let _ = diff;
# Ok::<(), Box<dyn std::error::Error>>(())
```

Match reasons in `result.ie_mismatches` use `MismatchReason::{ValueMismatch, CountMismatch, SemanticMismatch, MissingInRight, MissingInLeft, GroupedIeMismatch}`.

---

## Unit Testing Round Trips

Every message builder implements `.build()`, so you can construct the typed message directly without double-parsing:

```rust
# use rs_pfcp::comparison::MessageComparator;
# use rs_pfcp::ie::{apply_action::ApplyAction, create_far::CreateFar, create_pdr::CreatePdrBuilder, far_id::FarId, pdi::PdiBuilder, pdr_id::PdrId, precedence::Precedence};
# use rs_pfcp::message::session_establishment_request::{SessionEstablishmentRequest, SessionEstablishmentRequestBuilder};
# use rs_pfcp::message::Message;
# use std::net::Ipv4Addr;
fn session_establishment_round_trip() -> Result<(), Box<dyn std::error::Error>> {
#   let (seid, seq, node_ip) = (1u64, 1u32, Ipv4Addr::new(10, 0, 0, 1));
#   let pdr = CreatePdrBuilder::new(PdrId::new(1)).precedence(Precedence::new(100)).pdi(PdiBuilder::uplink_access().build()?).far_id(FarId::new(1)).build()?;
#   let far = CreateFar::new(FarId::new(1), ApplyAction::FORW);
    let original = SessionEstablishmentRequestBuilder::new(seid, seq)
        .node_id(node_ip)
        .fseid(seid, node_ip)
        .add_pdr(pdr)
        .add_far(far)
        .build()?;

    let bytes = original.marshal();
    let parsed = SessionEstablishmentRequest::unmarshal(&bytes)?;

    let result = MessageComparator::new(&original, &parsed)
        .test_mode()
        .compare()?;
    assert!(result.is_match);
    Ok(())
}
# session_establishment_round_trip()?;
# Ok::<(), Box<dyn std::error::Error>>(())
```
