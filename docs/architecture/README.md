# Architecture Documentation

Factual design documentation for `rs-pfcp` `0.5.0`:

- **[Overview](overview.md)** — Module layering, binary PFCP header & TLV wire format, and message/IE lifecycle.
- **[Builders & Ergonomics](builders-and-ergonomics.md)** — Builder `.build()` vs `.marshal()` conventions, grouped IE builders, `IntoIe`, `ParseIe`, and `IeIter`.
- **[Errors & Security](errors-and-security.md)** — 9-variant `PfcpError`, `to_cause_code()` mapping, zero-length IE allowlist, and fuzzing posture.
- **[Testing & Performance](testing-and-performance.md)** — Unit/integration/doctest layers, `cargo-llvm-cov` CI gate, Criterion suites in `benches/`, and `marshal_into` buffer reuse.
