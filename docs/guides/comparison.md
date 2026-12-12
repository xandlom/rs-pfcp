# Message Comparison Guide

How to use `rs_pfcp::comparison::MessageComparator` (`src/comparison/`) for testing, debugging, and semantic equivalence checks.

## Quick Start

When comparing `Box<dyn Message>` values returned by `rs_pfcp::message::parse()`, pass **`.as_ref()`** so `MessageComparator::new` receives `&dyn Message`:

```rust
use rs_pfcp::comparison::MessageComparator;
use rs_pfcp::message::parse;

let msg1 = parse(&bytes1)?;
let msg2 = parse(&bytes2)?;

let result = MessageComparator::new(msg1.as_ref(), msg2.as_ref())
    .compare()?;

if !result.is_match {
    println!("Header match: {}", result.header_match.is_complete_match());
    println!("IE mismatches: {}", result.ie_mismatches.len());
    println!("Match rate: {:.1}%", result.stats.match_rate() * 100.0);
}
```

With concrete `Message` values (e.g. `SessionEstablishmentRequest`), pass `&msg1, &msg2` directly.

---

## Comparison Preset Modes

| Mode | Call | What It Does |
|---|---|---|
| Strict (default) | `.strict_mode()` | Exact byte-for-byte comparison of headers and IEs |
| Test | `.test_mode()` | Ignores sequence numbers and all 8 timestamp IE types (`96, 75, 76, 69, 70, 163, 164, 33`) |
| Semantic | `.semantic_mode()` | Functional comparison for F-TEID, UE IP Address, and timestamps + ignores sequence/timestamps |
| Audit | `.audit_mode()` | Compliance comparison with configurable timestamp tolerance |

```rust
// Unit test round-trip check
let ok = MessageComparator::new(&original, &parsed)
    .test_mode()
    .matches()?;
assert!(ok);

// Semantic cross-implementation check with 5s timestamp window
let result = MessageComparator::new(msg1.as_ref(), msg2.as_ref())
    .semantic_mode()
    .timestamp_tolerance_secs(5)
    .compare()?;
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

let result = MessageComparator::new(msg1.as_ref(), msg2.as_ref())
    .ignore_sequence()
    .ignore_seid()
    .ignore_priority()
    .ignore_timestamps()
    .ignore_ie_types(vec![IeType::NodeId])
    // or .focus_on_ie_types(vec![IeType::Cause, IeType::Fseid])
    .optional_ie_mode(OptionalIeMode::IgnoreMissing) // Strict | IgnoreMissing | RequireLeft | RequireRight
    .ie_multiplicity_mode(IeMultiplicityMode::ExactMatch) // ExactMatch | SetEquality | Lenient
    .max_differences(10)
    .compare()?;
```

---

## Diff Generation & Inspecting Mismatches

Detailed YAML diff generation is opt-in (leaving it off is the fast path):

```rust
let result = MessageComparator::new(msg1.as_ref(), msg2.as_ref())
    .with_detailed_diff()
    .include_payload_in_diff(true)
    .compare()?;

if let Some(diff) = result.diff {
    println!("{}", diff);
}

// Or get just the diff directly:
let diff = MessageComparator::new(msg1.as_ref(), msg2.as_ref())
    .with_detailed_diff()
    .diff()?;
```

Match reasons in `result.ie_mismatches` use `MismatchReason::{ValueMismatch, CountMismatch, SemanticMismatch, MissingInRight, MissingInLeft, GroupedIeMismatch}`.

---

## Unit Testing Round Trips

Every message builder implements `.build()`, so you can construct the typed message directly without double-parsing:

```rust
#[test]
fn test_session_establishment_round_trip() -> Result<(), Box<dyn std::error::Error>> {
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
```
