# 3GPP TS 29.244 Release 18 Compliance

`rs-pfcp` tracks **3GPP TS 29.244 v18.10.0 (Release 18)**.

## Coverage Summary

| Area | Status | Source |
|---|---|---|
| Message types | **25 / 25** (+ `Unknown`) | [`src/message/mod.rs`](../../src/message/mod.rs) |
| Information Elements | **353** 3GPP `IeType` variants (+ `Unknown = 0`) | [`src/ie/mod.rs`](../../src/ie/mod.rs), [`ie-support.md`](ie-support.md) |
| Wire encoding | Big-endian, PFCP v1 header, TLV with optional `u16` enterprise ID | [`docs/architecture/overview.md`](../architecture/overview.md) |
| Error mapping | 9-variant `PfcpError` → 3GPP `CauseValue` via `to_cause_code()` | [`src/error.rs`](../../src/error.rs) |

## Protocol Validation Rules

- **Zero-length IE protection** ([`src/ie/mod.rs`](../../src/ie/mod.rs)): Per 3GPP TS 29.244, only `NetworkInstance` (22), `ApnDnn` (159), and `ForwardingPolicy` (41) permit zero-length payloads. All other zero-length IEs are rejected in `Ie::unmarshal()` with `PfcpError::InvalidValue`.
- **Vendor-specific IEs**: Type bit 15 (`0x8000`) sets the 2-byte `u16` Enterprise ID (`Ie::new_vendor_specific()`).
- **F-TEID flags**: Supports `V4`, `V6`, `CH` (CHOOSE), and `CHID` (CHOOSE_ID) per §8.2.3.

## Known Engineering Caveats

- `AssociationSetupResponse.recovery_time_stamp` is currently typed as `Option<Ie>` in [`src/message/association_setup_response.rs`](../../src/message/association_setup_response.rs) (marked with a `TODO`), whereas 3GPP TS 29.244 Table 7.4.4.2-1 specifies it as Mandatory.
- `IeType::UserPlaneIpResourceInformation` (116) is defined in `IeType` as a legacy Rel-15 variant without a standalone IE module.
- Round-trip marshal/unmarshal unit tests verify internal consistency; wire-format verification against external implementations uses the interoperability suite and fixtures rather than round-trip tests alone.

## Verification

- **Unit & Integration Suites**: `cargo test --all-features` and `cargo test --lib --no-default-features`
- **Interoperability**: [interop/README.md](../../interop/README.md) (Go `go-pfcp` / `tshark` cross-verification)
- **Fuzzing**: [fuzz/README.md](../../fuzz/README.md) (libFuzzer targets for `parse()` and `Ie::unmarshal()`)
