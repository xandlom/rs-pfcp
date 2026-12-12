# rs-pfcp Documentation

Documentation hub for `rs-pfcp` `0.5.0` (3GPP TS 29.244 Release 18), structured for both human developers and AI coding agents.

## Entry Points

- **[README.md](../README.md)** — Project overview and quick start
- **[AGENTS.md](../AGENTS.md)** (`CLAUDE.md`) — Canonical AI coding agent router, invariants, commands, and symbol map
- **[llms.txt](../llms.txt)** — External AI agent index (`llmstxt.org`)
- **[Contributing Guide](../CONTRIBUTING.md)** — Development setup, style, testing, and release process

## Reference (`docs/reference/`)

Source-verified lookup tables and API contracts:

- **[API Cheatsheet](reference/api-cheatsheet.md)** — `Message`, `Ie`, `IntoIe`, `ParseIe`, `PfcpError`, 25-message builder matrix, and pitfalls
- **[IE Support](reference/ie-support.md)** — Auto-generated table of all 353 3GPP `IeType` variants and `src/ie/` modules
- **[Messages Reference](reference/messages.md)** — All 25 PFCP message types and key IEs
- **[3GPP Compliance](reference/compliance.md)** — Release 18 coverage, validation rules, caveats, and verification
- **[API Stability](reference/api-stability.md)** — Pre-1.0 SemVer guarantees, `display` feature flag, and MSRV (`1.87.0`)

## Guides (`docs/guides/`)

Task-oriented tutorials and recipes:

- **[Quickstart](guides/quickstart.md)** — Install, minimal UDP client/server, and basic builders
- **[Cookbook](guides/cookbook.md)** — Copy-paste recipes for sessions, PDR/FAR/QER/URR/BAR, F-TEID `CHOOSE`, vendor IEs, and display
- **[Comparison Guide](guides/comparison.md)** — Strict, test, semantic, and audit comparison (`MessageComparator`)
- **[Examples Guide](guides/examples.md)** — Running all 15 client/server, PCAP, and standalone examples
- **[Troubleshooting](guides/troubleshooting.md)** — Common parse, builder, feature, and unit errors

## Architecture (`docs/architecture/`)

Design and implementation details:

- **[Overview](architecture/overview.md)** — Module layering, PFCP header & TLV wire format, message/IE lifecycle
- **[Builders & Ergonomics](architecture/builders-and-ergonomics.md)** — `.build()` vs `.marshal()`, grouped IE builders, `IntoIe`/`ParseIe`
- **[Errors & Security](architecture/errors-and-security.md)** — `PfcpError`, `to_cause_code()`, zero-length IE allowlist, fuzzing posture
- **[Testing & Performance](architecture/testing-and-performance.md)** — Test layers, `cargo-llvm-cov`, Criterion benches, `marshal_into` buffer reuse

## Development Tooling & Verification

- **[Git Hooks](development/git-hooks.md)** — Installing and using `scripts/pre-commit`
- **[Fuzzing](../fuzz/README.md)** — `cargo-fuzz` targets and regression workflow
- **[Interoperability](../interop/README.md)** — Cross-library verification against `go-pfcp` and `tshark`
- **[Security Policy](../SECURITY.md)** — Vulnerability reporting and threat model

## Documentation Conventions

- Keep markdown verified by running `python3 scripts/check-docs.py --check`.
- Regenerate `docs/reference/ie-support.md` from `src/ie/mod.rs` with `python3 scripts/check-docs.py --generate-ie-table`.
- Reference [`src/`](../src/) as ground truth; avoid duplicating large code blocks or speculative APIs.
