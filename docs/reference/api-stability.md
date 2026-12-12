# API Stability Guarantees

## Semantic Versioning

`rs-pfcp` follows [Semantic Versioning 2.0.0](https://semver.org/):
- **MAJOR** (`0.x.x → 1.x.x`): Breaking changes to public API
- **MINOR** (`x.0.x → x.1.x`): New features, backward compatible
- **PATCH** (`x.x.0 → x.x.1`): Bug fixes, backward compatible

### Pre-1.0 Status (Current: `0.5.x`)

`rs-pfcp` is currently pre-1.0:
- Breaking changes MAY occur in minor releases (`0.x.x → 0.y.x`) and are documented in [`CHANGELOG.md`](../../CHANGELOG.md).
- We prefer compile-time errors over silent wire or behavioral regressions, and aim to deprecate before removing APIs when practical.

## Stability Tiers

### 1. Stable Core Surface
- `Message` trait ([`src/message/mod.rs`](../../src/message/mod.rs)) and `rs_pfcp::message::parse(data: &[u8]) -> Result<Box<dyn Message>, PfcpError>`
- `MsgType`, `IeType`, and `CauseValue` enum variants (new variants may be added — always include a `_` wildcard arm when matching)
- Builder `.build()` / `.marshal()` patterns and `::new()` IE constructors

### 2. Evolving Surface
- Concrete message struct fields (prefer `ies(IeType)` and builders over direct field access, as fields may become private)
- `rs_pfcp::comparison` (`MessageComparator`) and convenience helpers

### 3. Internal / Non-Public
- Modules not intended for direct external coupling (e.g., `rs_pfcp::message::header::Header`)
- Helpers inside `examples/`, `tests/`, and `benches/`

## Feature Flags (`Cargo.toml`)

- `default = ["display"]`
- `display = ["dep:serde_json", "dep:serde_yaml_ng"]` — enables `rs_pfcp::message::display::MessageDisplay` (`.to_yaml()`, `.to_json()`, `.to_json_pretty()`)

The `default` feature set is kept minimal; disable it with `default-features = false` if you only need binary marshaling/unmarshaling (`bitflags` only).

## Minimum Supported Rust Version (MSRV)

- **Current MSRV**: `1.87.0` (verified in CI on `[stable, beta, 1.87.0]`).
- MSRV bumps are **not** treated as breaking changes, are documented in [`CHANGELOG.md`](../../CHANGELOG.md), and are made only when needed for security/ecosystem/feature reasons.

## Writing Future-Proof Code

```rust
use rs_pfcp::ie::IeType;
use rs_pfcp::message::session_establishment_request::SessionEstablishmentRequestBuilder;
use rs_pfcp::message::{Message, MsgType};
use std::net::Ipv4Addr;

fn build_and_inspect(
    seid: u64,
    seq: u32,
    ip: Ipv4Addr,
) -> Result<(), rs_pfcp::error::PfcpError> {
    // Use builders + .build()? when inspecting the typed struct
    let request = SessionEstablishmentRequestBuilder::new(seid, seq)
        .node_id(ip)
        .fseid(seid, ip)
        .build()?;

    let msg_type = request.msg_type();
    let _sequence = request.sequence();
    let _node_id_ie = request.ies(IeType::NodeId).next();

    // Always include a wildcard arm on enums
    match msg_type {
        MsgType::SessionEstablishmentRequest => {}
        _ => {}
    }
    Ok(())
}
```

## Release History Highlights

- **v0.2.0**: Encapsulated selected message structs and unified IE iteration.
- **v0.3.0**: Standardized on `Result<T, PfcpError>` everywhere, introduced `Seid`/`SequenceNumber`/`Teid` newtypes, and replaced deprecated `find_ie`-style accessors with `ies()`.
- **v0.5.0**: Reached full 3GPP TS 29.244 Release 18 coverage and separated `display` as a Cargo feature.

See [`CHANGELOG.md`](../../CHANGELOG.md) for complete release notes.
