# Errors & Protocol Security

How `rs-pfcp` models protocol errors, maps them to 3GPP cause codes, and defends against malformed wire input.

## Error Architecture (`src/error.rs`)

All unmarshaling, parsing, and fallible builders return `Result<T, PfcpError>`. `PfcpError` implements `std::error::Error`, `Clone`, and `PartialEq`, and defines **9 variants**:

| Variant | When Used | `to_cause_code()` (`CauseValue`) |
|---|---|---|
| `MissingMandatoryIe` | Required IE absent from message or grouped IE | `MandatoryIeMissing` (66) |
| `IeParseError` | IE payload malformed or cannot be parsed | `MandatoryIeIncorrect` (69) |
| `InvalidLength` | Buffer too short or unexpected fixed size | `InvalidLength` (68) |
| `InvalidValue` | Out-of-range field value or disallowed zero-length IE | `MandatoryIeIncorrect` (69) |
| `ValidationError` | Builder `.build()` failed validation | `RuleCreationModificationFailure` (73) |
| `EncodingError` | Invalid UTF-8 in string IE | `MandatoryIeIncorrect` (69) |
| `ZeroLengthNotAllowed` | Explicit zero-length security violation variant | `InvalidLength` (68) |
| `MessageParseError` | Message-level framing/header parse failure | `RequestRejected` (64) |
| `IoError` | Wrapped `std::io::ErrorKind` + message | `SystemFailure` (77) |

Use `err.to_cause_code()` when constructing PFCP error responses (`SessionEstablishmentResponseBuilder::new(seid, seq, err.to_cause_code())`).

---

## Zero-Length IE Validation (`src/ie/mod.rs`)

Per 3GPP TS 29.244, empty IE payloads are generally invalid and can trigger parser edge cases or DoS loops. `Ie::unmarshal()` enforces an explicit allowlist (`allows_zero_length`):

- **Allowed zero-length IEs (3 only)**:
  1. `NetworkInstance` (Type 22) — clears network routing context
  2. `ForwardingPolicy` (Type 41) — clears forwarding policy
  3. `ApnDnn` (Type 159) — default APN/DNN
- **All other IEs**: `Ie::unmarshal()` rejects `length == 0` **before** IE-specific decoding and returns **`Err(PfcpError::InvalidValue { .. })`**.

```rust
use rs_pfcp::error::PfcpError;
use rs_pfcp::ie::Ie;

// NetworkInstance (type 22 = 0x0016) allows zero-length
assert!(Ie::unmarshal(&[0x00, 0x16, 0x00, 0x00]).is_ok());

// PdrId (type 56 = 0x0038) rejects zero-length with PfcpError::InvalidValue
let err = Ie::unmarshal(&[0x00, 0x38, 0x00, 0x00]).unwrap_err();
assert!(matches!(err, PfcpError::InvalidValue { .. }));
```

---

## Untrusted Input & Fuzzing Posture

- **Bounds checking**: Header and TLV decoders validate remaining slice length against declared wire lengths before slicing; truncated packets return `PfcpError::InvalidLength` or `PfcpError::MessageParseError` rather than panicking.
- **No artificial IE count caps**: The parser processes the IEs present within a received datagram (UDP-bounded); applications enforcing stricter policy limits (e.g., max PDRs per session) do so at the application layer.
- **Continuous fuzzing**: LibFuzzer targets in [`fuzz/`](../../fuzz/README.md) exercise `rs_pfcp::message::parse()` and `Ie::unmarshal()` on arbitrary byte inputs to catch panics or OOM paths.
