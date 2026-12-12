# Troubleshooting Guide

Common errors and pitfalls in `rs-pfcp` `0.5.0`, with verified fixes.

## Parsing & Wire Errors

### `PfcpError::InvalidLength` on UDP Reads
Pass `&buf[..len]`, never the full `&buf` array:
```rust
let (len, _) = socket.recv_from(&mut buf)?;
let msg = rs_pfcp::message::parse(&buf[..len])?;
```

### `PfcpError::InvalidValue` on Zero-Length IEs
`Ie::unmarshal()` rejects zero-length payloads for all IEs except `NetworkInstance` (22), `ForwardingPolicy` (41), and `ApnDnn` (159), returning **`PfcpError::InvalidValue`** (not `ZeroLengthNotAllowed`). Check the wire length of the offending IE in the error message.

### `PfcpError::MissingMandatoryIe` or `ValidationError`
- `MissingMandatoryIe`: incoming packet omitted a required 3GPP IE, or a fallible builder failed validation.
- Use `err.to_cause_code()` to map any `PfcpError` directly to the right 3GPP `CauseValue` for response messages.

### `MsgType::Unknown` After `parse()`
`parse()` wraps unrecognized message types with `MsgType::Unknown` instead of failing. Check `msg.msg_type_code()` for the raw wire byte, and respond with `VersionNotSupportedResponse` if appropriate.

### Filtering Non-PFCP Traffic on a Shared Socket
Check the PFCP version bits (`(buf[0] >> 5) & 0x07 == 1`) before calling `parse(buf)`.

---

## Compilation & Type Errors

### Cannot Find IE Struct (`CreatePdr`, `Fteid`, etc.)
IEs live in individual modules (`rs_pfcp::ie::<snake_case>::<TypeName>`), with select re-exports in `rs_pfcp::ie`. Check [ie-support.md](../reference/ie-support.md) for the exact module path.

### `MessageComparator::new(&msg1, &msg2)` Fails on `Box<dyn Message>`
`rs_pfcp::message::parse()` returns `Box<dyn Message>`. Pass `.as_ref()`:
```rust
MessageComparator::new(msg1.as_ref(), msg2.as_ref()).test_mode().compare()?;
```

### `MessageDisplay` Missing or Does Not Compile on `&dyn Message`
- Ensure default feature `display` is enabled in `Cargo.toml` (`default-features = false` disables `rs_pfcp::message::display`).
- `MessageDisplay` is implemented for sized `M: Message` types and `Box<dyn Message>`, **not** bare `&dyn Message`. Use `<M: Message>(msg: &M)` in helper functions.
- PFCP messages do not implement `std::fmt::Display` or `serde::Serialize`; use `.to_yaml()` or `.to_json_pretty()`.

### Builder `.marshal()` Missing
Only `18/25` message builders expose `.marshal()`. For the remaining 7 (`AssociationReleaseRequestBuilder`, `AssociationUpdateRequestBuilder`, `NodeReportRequestBuilder`, `PfdManagementRequestBuilder`, `SessionSetDeletionRequestBuilder`, `SessionSetModificationRequestBuilder`, `VersionNotSupportedResponseBuilder`), call `.build()` (handling `Result` for `NodeReportRequestBuilder` and `SessionSetModificationRequestBuilder`) then `.marshal()`. See [api-cheatsheet.md](../reference/api-cheatsheet.md#25-message-builder-truth-table).

---

## Semantic & Platform Traps

- **`rate_limit(ul, dl)` / `guaranteed_rate(ul, dl)` units**: Arguments are **kbit/s**, not bit/s (`10_000` = 10 Mbps).
- **F-TEID `CHOOSE`**: Omit `.teid(...)` when using `.choose_ipv4()` or `.choose_ipv6()` on `FteidBuilder`.
- **macOS / FreeBSD interface name**: Pass `--interface lo0` instead of `--interface lo` to `session-server`/`session-client`.
- **`RUST_LOG` has no effect**: `rs-pfcp` has no `log` crate dependency. Use `session-server --verbose` or `MessageDisplay` (`to_yaml()` / `to_json_pretty()`) for packet inspection.
