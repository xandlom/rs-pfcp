# Testing, Coverage & Performance

Verification and benchmarking setup as actually implemented in `rs-pfcp`.

## Testing Layers

1. **Unit tests (`src/` `#[cfg(test)]`)**:
   - Every IE and message module tests marshal/unmarshal round-trips, short buffers, and boundary/flag combinations.
   - Run targeted tests: `cargo test ie::f_teid` or `cargo test message::heartbeat`.
2. **Integration tests (`tests/`)**:
   - End-to-end message round-trips, `IeIter` behavior, fixtures, and interop verification (`cargo test --test messages`).
3. **Doctests (`cargo test --doc --all-features`)**:
   - Verifies runnable `# Examples` in `src/` rustdocs (~301 doctests).
4. **Feature-matrix builds (`.github/workflows/ci.yml`)**:
   - Tested on `[stable, beta, 1.87.0]` (MSRV), Ubuntu/macOS/Windows, both `--all-features` and `--lib --no-default-features`, plus building and running `examples/`.
   - Strict rustdoc gate: `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --document-private-items --all-features`.
5. **Cross-language interop (`interop/`) & Fuzzing (`fuzz/`)**:
   - See [interop/README.md](../../interop/README.md) and [fuzz/README.md](../../fuzz/README.md).

## Code Coverage

CI enforces a **75% line-coverage floor** via `cargo-llvm-cov` in `.github/workflows/coverage.yml`:

```bash
cargo llvm-cov --all-features --lcov --output-path lcov.info --fail-under-lines 75
```

For local HTML exploration: `cargo llvm-cov --all-features --html --open`.

---

## Benchmarking (`benches/`)

Four Criterion benchmark harnesses are defined in `Cargo.toml` and `benches/`:

| Bench Name | File | Focus |
|---|---|---|
| `message_operations` | `benches/message_operations.rs` | Message marshal/unmarshal throughput |
| `ie_operations` | `benches/ie_operations.rs` | IE marshal/unmarshal and `IeIter` |
| `ie_performance` | `benches/ie_performance.rs` | IE microbenchmarks |
| `comparison_operations` | `benches/comparison_operations.rs` | `MessageComparator` modes and diffing |

```bash
cargo bench                          # Run all Criterion suites
cargo bench -- --sample-size 10      # Quick local run
cargo bench pdr_id                   # Filter benchmarks
```

In `.github/workflows/benchmarks.yml`, two jobs (`benchmark` and `benchmark-check`) run on `main` pushes and manual workflow dispatches. Write new benchmarks using `std::hint::black_box` (not deprecated `criterion::black_box`).

---

## Implemented Performance Patterns

- **Pre-sized / reusable buffers**: `Message::marshaled_size()` computes exact wire length ahead of time, and `Message::marshal_into(&self, buf: &mut Vec<u8>)` + `Ie::marshal_into(&self, buf: &mut Vec<u8>)` allow hot-path buffer reuse with zero per-packet allocations (`buf.clear()` between sends).
- **Slice-based unmarshaling**: `unmarshal(data: &[u8])` reads directly from `&[u8]` without intermediate copies.
- **Lazy grouped IE parsing**: Grouped IEs defer child TLV parsing until `Ie::as_ies()` or `Ie::parse::<T>()` is invoked.
- **Zero-alloc IE iteration**: `msg.ies(IeType)` yields references via `IeIter<'_>` without allocating a `Vec`.
