# Builders & Ergonomics

Design conventions for builders, IE conversions, and typed decoding across `rs-pfcp`.

## Builder Philosophy

Builders provide fluent construction and validation without forcing callers to manually assemble raw `Ie` vectors:

1. **Required fields in `new(...)`**: Mandatory identifiers (`seid`, `sequence`, `pdr_id`, `far_id`, `qer_id`, `urr_id`) are positional arguments to `Builder::new(...)` so callers cannot omit them at compile time.
2. **Typed & convenience setters**: Message builders accept both domain types (e.g., `.node_id(Ipv4Addr::new(10, 0, 0, 1))`, `.fseid(seid, ip)`, `.add_pdr(pdr)`) and pre-built `Ie` values (`.node_id_ie(ie)`).
3. **Direct `.marshal()` shortcut**: All 25 message builders expose `.marshal(self)` alongside `.build(self)` to avoid an extra variable when sending straight onto a socket.

---

## `.build()` vs `.marshal()` Across Messages

- All **25** message builders implement both `.build(self)` and `.marshal(self)`:
  - **6** validate mandatory IEs and return `Result<Msg, PfcpError>` / `Result<Vec<u8>, PfcpError>`:
    `NodeReportRequestBuilder`, `SessionEstablishmentRequestBuilder`, `SessionEstablishmentResponseBuilder`, `SessionReportResponseBuilder`, `SessionSetModificationRequestBuilder`, `SessionSetModificationResponseBuilder`.
  - **19** return `Msg` / `Vec<u8>` directly:
    - **5** are infallible (all builder setters are optional): `PfdManagementRequestBuilder`, `VersionNotSupportedResponseBuilder`, `SessionModificationRequestBuilder`, `SessionDeletionRequestBuilder`, `SessionReportRequestBuilder`.
    - **14** panic via `.expect(...)` in `.build()` and `.marshal()` if a mandatory IE is omitted. For non-panicking construction when building from dynamic/runtime config, **12** of these 14 expose `.try_build()` (returning `Result<Msg, PfcpError>` on `SessionSetDeletionRequestBuilder`/`SessionSetDeletionResponseBuilder` and `Result<Msg, &'static str>` on the other 10) — call `.try_build()?.marshal()`. `HeartbeatRequestBuilder` and `HeartbeatResponseBuilder` do not have `.try_build()`.

See the complete truth table in [api-cheatsheet.md](../reference/api-cheatsheet.md#25-message-builder-truth-table).

---

## Grouped IE Builders

Complex grouped IEs (`CreatePdrBuilder`, `CreateFarBuilder`, `CreateQerBuilder`, `CreateUrrBuilder`, `FteidBuilder`, `PdiBuilder`) all provide `.build(self) -> Result<T, PfcpError>` plus convenience constructors for common 5G rules:

- **`FteidBuilder` (`src/ie/f_teid.rs`)**:
  - Explicit allocation: `.teid(teid).ipv4(addr)` / `.ipv6(addr)` / `.dual_stack(v4, v6)`.
  - UPF allocation (`CHOOSE`): `.choose_ipv4()` / `.choose_ipv6()` / `.choose_dual_stack()`, optionally `.choose_id(id)`. **Do not set `.teid(...)` with CHOOSE** per 3GPP TS 29.244 §8.2.3.
- **`CreateFarBuilder` (`src/ie/create_far.rs`)**:
  - Convenience presets: `drop_traffic`, `buffer_traffic`, `uplink_to_core`, `downlink_to_access`, `to_data_network`, `forward_and_duplicate`.
  - Simple forwarding rules can also be built directly with `CreateFar::new(FarId::new(1), ApplyAction::FORW)`.
- **`CreateQerBuilder` (`src/ie/create_qer.rs`)**:
  - Presets: `open_gate`, `closed_gate`, `downlink_only`, `uplink_only`, `with_rate_limit(qer_id, uplink_kbps, downlink_kbps)`.
  - **Unit invariant**: `rate_limit(ul, dl)` and `guaranteed_rate(ul, dl)` accept **kbit/s** (`10_000` = 10 Mbps, `1_000_000` = 1 Gbps), matching 3GPP TS 29.244 §8.2.53 / §8.2.54.
- **`CreatePdrBuilder` / `CreateUrrBuilder`**:
  - Accumulate single or multiple child IEs (`urr_id`, `qer_id`, `volume_threshold_bytes`, `volume_quota_bytes`, `measurement_period_seconds`, etc.) and validate mandatory children in `.build()`.

---

## `IntoIe`, `ParseIe`, and `IeIter`

- **`IntoIe` (`src/ie/mod.rs`)**: Converts common Rust types and tuples into `Ie` without manual `.marshal()` boilerplate (`SystemTime`, `IpAddr`/`Ipv4Addr`/`Ipv6Addr`, `&str`/`String`, `(u64, ip)` → F-SEID, `(u32, ip)` → F-TEID, `(Ipv4Addr, Ipv6Addr)` → dual-stack UE IP).
- **`ParseIe` & `Ie::parse::<T>()`**: Replaces manual slice slicing with typed decoding (`ie.parse::<PdrId>()?`). Implemented via `impl_parse_ie!` for standard scalar/struct IEs and manually where needed.
- **`IeIter` (`msg.ies(IeType)`)**: Zero-allocation iterator yielding `&Ie` matching a given `IeType` across both typed message fields and fallback `ies: Vec<Ie>`.
