# Contributing to rs-pfcp

Thank you for contributing to `rs-pfcp`!

## Development Setup

### Prerequisites
- Rust `1.87.0` or later (MSRV)
- Git
- Python 3 (for `scripts/check-docs.py`)

### 1. Fork and Clone

```bash
git clone https://github.com/<your-username>/rs-pfcp.git
cd rs-pfcp
git remote add upstream https://github.com/xandlom/rs-pfcp.git
```

### 2. Install Development Tools & Hooks

```bash
rustup component add rustfmt clippy

# Optional tools used in CI / profiling:
cargo install cargo-llvm-cov   # code coverage (CI threshold: 75%)
cargo install flamegraph       # CPU profiling

# Install the pre-commit hook (Git does not auto-install .git/hooks)
./scripts/install-hooks.sh
```

See [docs/development/git-hooks.md](docs/development/git-hooks.md) for details on what the hook checks.

### 3. Build, Test, and Check Docs

```bash
cargo build
cargo test --all-features
cargo test --lib --no-default-features
cargo test --doc --all-features
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --document-private-items --all-features
python3 scripts/check-docs.py --check
```

Coverage (matching CI in `.github/workflows/coverage.yml`):
```bash
cargo llvm-cov --all-features --lcov --output-path lcov.info --fail-under-lines 75
```

## Code Guidelines

- Follow [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/), `cargo fmt`, and `cargo clippy --all-targets --all-features -- -D warnings`.
- **Naming**: `snake_case.rs` files (`pdr_id.rs`, `f_teid.rs`), `PascalCase` types (`PdrId`, `Fteid`), `IeType::<Variant>` enum variants (not `IE_TYPE_*` constants).
- **Error handling**: Return `Result<T, PfcpError>` — never panic on untrusted wire input.

```rust
use rs_pfcp::error::PfcpError;
use rs_pfcp::ie::IeType;

fn decode_pdr_id(data: &[u8]) -> Result<u16, PfcpError> {
    if data.len() < 2 {
        return Err(PfcpError::invalid_length("PDR ID", IeType::PdrId, 2, data.len()));
    }
    Ok(u16::from_be_bytes([data[0], data[1]]))
}
```

- **Adding an IE or Message**: Follow the exact checklists in [.claude/skills/add-ie/SKILL.md](.claude/skills/add-ie/SKILL.md) and [.claude/skills/add-message/SKILL.md](.claude/skills/add-message/SKILL.md). Don't forget `impl From<u16> for IeType` / `impl From<u8> for MsgType` and regenerating `docs/reference/ie-support.md` via `python3 scripts/check-docs.py --generate-ie-table`.

## Testing & Benchmarking

- Unit tests live in `#[cfg(test)]` modules inside each IE/message file (round-trip + short-buffer + edge cases).
- Integration tests live in `tests/`.
- All examples in `examples/` must compile under CI.
- Benchmarks use Criterion in `benches/`:

```rust
use criterion::{criterion_group, criterion_main, Criterion};
use rs_pfcp::ie::pdr_id::PdrId;
use std::hint::black_box;

fn bench_pdr_id_marshal(c: &mut Criterion) {
    let pdr_id = PdrId::new(42);
    c.bench_function("pdr_id/marshal", |b| {
        b.iter(|| black_box(&pdr_id).marshal())
    });
}

criterion_group!(benches, bench_pdr_id_marshal);
criterion_main!(benches);
```

Run benchmarks with `cargo bench` or `cargo bench -- --sample-size 10`. See [docs/architecture/testing-and-performance.md](docs/architecture/testing-and-performance.md).

## Documentation

- Public APIs must have `///` doc comments (and `# Examples` where helpful) that pass `cargo test --doc` and `RUSTDOCFLAGS="-D warnings" cargo doc`.
- User & architecture docs live in [docs/README.md](docs/README.md).
- Always run `python3 scripts/check-docs.py --check` before opening a PR to verify links, IE table sync, and message coverage.

## Submitting Changes

1. Create a branch (`feat/...`, `fix/...`, `docs/...`).
2. Keep commits clear; conventional commits (`feat(ie): ...`, `fix(message): ...`, `docs: ...`) are appreciated.
3. Verify formatting, clippy, tests, rustdoc, and `scripts/check-docs.py --check`.
4. Open a PR filling out [.github/pull_request_template.md](.github/pull_request_template.md).

## Release Process

Maintainers use the automated release script (see [.claude/skills/release/SKILL.md](.claude/skills/release/SKILL.md)):

```bash
# Dry run first
./scripts/release.sh <version> --dry-run --auto-changelog

# Commit + tag without publishing yet
./scripts/release.sh <version> --auto-changelog --no-publish
```

Manual fallback if needed: bump `Cargo.toml`, update `CHANGELOG.md`, run `cargo test --all-features`, commit, create annotated tag `v<version>`, push commits + tags, run `cargo publish`, and publish the GitHub Release.

## Community & Security

- **Bugs / Features**: [GitHub Issues](https://github.com/xandlom/rs-pfcp/issues)
- **Discussions**: [GitHub Discussions](https://github.com/xandlom/rs-pfcp/discussions)
- **Security**: See [SECURITY.md](SECURITY.md)
- **License**: Apache-2.0 — see [LICENSE](LICENSE)
