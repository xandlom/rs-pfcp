# AGENTS.md

Guidance for AI coding agents working in `rs-pfcp` (3GPP TS 29.244 Release 18 PFCP library in Rust).
`CLAUDE.md` imports this file via `@AGENTS.md` (cross-platform, works on Windows without symlinks).

## Snapshot

- **Crate**: `rs-pfcp` `0.5.0` (Apache-2.0), edition 2021, MSRV `1.87.0`
- **Features**: `default = ["display"]`, `display = ["dep:serde_json", "dep:serde_yaml_ng"]` (`Cargo.toml`)
- **Runtime dependency**: `bitflags = "2"` (no `log`, no `serde` direct dep)
- **Protocol scope**: 25 `MsgType`s (+ `Unknown`), 353 3GPP `IeType`s (+ `Unknown = 0`), 15 examples, 4 Criterion benches, `fuzz/`, `interop/`

## Source-of-Truth Hierarchy

When anything disagrees, trust higher levels first:
1. **Rust source & CI** (`src/`, `Cargo.toml`, `.github/workflows/*.yml`, `scripts/`)
2. **`AGENTS.md` and `.claude/skills/`** (this router + procedural workflows)
3. **`docs/reference/`** (`api-cheatsheet.md`, machine-generated `ie-support.md`, `messages.md`, `compliance.md`, `api-stability.md`)
4. **`docs/architecture/` and `docs/guides/`**

## Commands

```bash
# Build & check
cargo build
cargo check --all-targets --all-features
cargo check --all-targets --no-default-features

# Tests
cargo test --all-features
cargo test --lib --no-default-features
cargo test --test messages
cargo test --doc --all-features
cargo test ie::f_teid                  # single IE module
cargo test message::heartbeat          # single message module

# Quality & docs (enforced by CI)
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --document-private-items --all-features
python3 scripts/check-docs.py --check
python3 scripts/check-docs.py --generate-ie-table

# Coverage (requires cargo-llvm-cov; CI gate is 75%)
cargo llvm-cov --all-features --lcov --output-path lcov.info --fail-under-lines 75

# Benchmarks (4 suites in benches/)
cargo bench
cargo bench -- --sample-size 10

# Releases & hooks
./scripts/install-hooks.sh             # install pre-commit hook (not auto-installed)
./scripts/release.sh <ver> --dry-run --auto-changelog
```

## Codebase Symbol Map

- **Crate root**: `src/lib.rs` (re-exports `Seid`, `SequenceNumber`, `Teid` from `src/types.rs`)
- **IE registry & TLV codec**: `src/ie/mod.rs`
  - `IeType` enum + `impl From<u16> for IeType`
  - `pub mod <name>;` + `pub use` re-exports
  - `impl_parse_ie!(...)` macro invocations (`ParseIe` trait)
  - `IntoIe` trait + tuple/scalar impls
  - `Ie::unmarshal()` + `allows_zero_length()`
- **Message registry & dispatch**: `src/message/mod.rs`
  - `MsgType` enum + `impl From<u8> for MsgType`
  - `pub trait Message: Send + Sync` (13 methods)
  - `pub fn parse(data: &[u8]) -> Result<Box<dyn Message>, PfcpError>`
  - `src/message/header.rs`, `src/message/ie_iter.rs` (`IeIter`), `src/message/display.rs` (`MessageDisplay`, `#[cfg(feature = "display")]`)
- **Errors & Cause mapping**: `src/error.rs`
  - `PfcpError` enum (9 variants) + helper constructors
  - `PfcpError::to_cause_code(&self) -> CauseValue`
- **Comparison**: `src/comparison/` (`MessageComparator`, `semantic.rs`, `options.rs`, `result.rs`)

## Verified Invariants & Agent Pitfalls

1. **Trait vs dispatch parser**: `Message::unmarshal(data: &[u8]) -> Result<Self, PfcpError> where Self: Sized` decodes a concrete type; `rs_pfcp::message::parse(data: &[u8]) -> Result<Box<dyn Message>, PfcpError>` inspects the header and dispatches dynamically.
2. **No panics on wire input**: All unmarshal/parse paths must return `Result<_, PfcpError>`. Do not introduce `.unwrap()`, `.expect()`, or indexing panics on untrusted slices.
3. **Zero-length IEs**: Only `NetworkInstance` (22), `ApnDnn` (159), and `ForwardingPolicy` (41) permit zero-length payloads. `Ie::unmarshal()` rejects all other zero-length IEs with **`PfcpError::InvalidValue`** (not `ZeroLengthNotAllowed`).
4. **Vendor-specific IEs**: Enterprise ID is **`u16` (2 bytes, `ENTERPRISE_ID_LEN = 2`)** via `Ie::new_vendor_specific(raw_type, enterprise_id, payload)` (no separate wrapper struct exists).
5. **TLV wire rules**: Big-endian everywhere. IE header is `type: u16` + `length: u16` (+ optional `enterprise_id: u16` if `type & 0x8000 != 0`). IE `marshal()`/`unmarshal()` operate on **value bytes only** (no TLV header); `Ie::new()` / `.to_ie()` wraps into `Ie`.
6. **Message builders (`25/25` `.build()` and `.marshal()`)**:
   - All 25 message builders implement both `.build(self)` and `.marshal(self)`.
   - `6/25` return `Result<Msg, PfcpError>` / `Result<Vec<u8>, PfcpError>` (`NodeReportRequestBuilder`, `SessionEstablishmentRequestBuilder`, `SessionEstablishmentResponseBuilder`, `SessionReportResponseBuilder`, `SessionSetModificationRequestBuilder`, `SessionSetModificationResponseBuilder`).
   - `19/25` return `Msg` / `Vec<u8>` directly: `5` are infallible (all remaining IEs optional) and `14` panic via `.expect()` in `.build()`/`.marshal()` if a mandatory IE is omitted (`12` of those `14` provide a non-panicking `.try_build()`, then call `.marshal()` on the built message; `HeartbeatRequestBuilder` and `HeartbeatResponseBuilder` do not have `.try_build()`).
7. **`MessageComparator` with `parse()`**: `parse()` returns `Box<dyn Message>`; pass `msg1.as_ref(), msg2.as_ref()` to `MessageComparator::new(...)`.
8. **`MessageDisplay`**: `.to_yaml()`, `.to_json()`, `.to_json_pretty()` require default feature `display` (`#[cfg(feature = "display")]`) and are implemented for sized `Message` types and `Box<dyn Message>`, not `&dyn Message`. Messages do not implement `std::fmt::Display` or `serde::Serialize`.
9. **3GPP unit traps**:
   - `CreateQerBuilder::rate_limit(ul, dl)` / MBR / GBR take **kbit/s** (not bit/s).
   - `FteidBuilder` with `.choose_ipv4()` / `.choose_ipv6()` must omit `.teid(...)` per 3GPP TS 29.244 §8.2.3.
10. **Examples & platform**: On macOS/FreeBSD, pass `--interface lo0` instead of `--interface lo` to `session-server`/`session-client`. `rs-pfcp` has no `log` crate dependency (`RUST_LOG` has no effect).
11. **Adding an IE or Message**: Must update `From<u16>` / `From<u8>` in `mod.rs` (otherwise decoding silently yields `Unknown`), add round-trip + short-buffer tests, and run `python3 scripts/check-docs.py --generate-ie-table` / update `docs/reference/messages.md`.
12. **Pre-commit hook**: Defined in `scripts/pre-commit`, installed manually via `./scripts/install-hooks.sh`. Runs `cargo fmt`, `cargo clippy --all-targets --all-features -- -D warnings`, secret/TODO scan, `cargo check --all-targets`, quick `--lib --bins` tests (30s timeout), and large-file check.

## Task Routing

- **Add a new IE** → [.claude/skills/add-ie/SKILL.md](.claude/skills/add-ie/SKILL.md)
- **Add a new PFCP message** → [.claude/skills/add-message/SKILL.md](.claude/skills/add-message/SKILL.md)
- **Cut a release** → [.claude/skills/release/SKILL.md](.claude/skills/release/SKILL.md)
- **Exact trait/builder/error signatures** → [docs/reference/api-cheatsheet.md](docs/reference/api-cheatsheet.md)
- **IE type numbers & modules** → [docs/reference/ie-support.md](docs/reference/ie-support.md)
- **Message catalog (all 25)** → [docs/reference/messages.md](docs/reference/messages.md)
- **Copy-paste v0.5.0 usage recipes** → [docs/guides/cookbook.md](docs/guides/cookbook.md)
- **Architecture, builders, errors, tests/perf** → [docs/architecture/README.md](docs/architecture/README.md)
- **Full docs index** → [docs/README.md](docs/README.md)
