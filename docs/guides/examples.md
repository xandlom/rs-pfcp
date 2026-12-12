# Examples Guide

All **15** runnable examples in [`examples/`](../../examples/) (checked by CI).

> **macOS / FreeBSD note**: Loopback interface is `lo0` (pass `--interface lo0` instead of `--interface lo`).

## Client / Server & PCAP Tools

| Example | Path | Notes / Flags |
|---|---|---|
| `heartbeat-server` | `examples/heartbeat-server/main.rs` | No CLI flags; binds `127.0.0.1:8805` |
| `heartbeat-client` | `examples/heartbeat-client/main.rs` | Sends heartbeat to `127.0.0.1:8805` |
| `session-server` | `examples/session-server/main.rs` | UPF simulator; `--interface lo`, `--port 8805`, `--verbose` (requires `display` feature) |
| `session-client` | `examples/session-client/main.rs` | SMF simulator; `--sessions N`, `--interface lo`, `--address 127.0.0.1`, `--port 8805` |
| `pcap-reader` | `examples/pcap-reader/main.rs` | `--pcap <file>`, `--pfcp-only`, `--format yaml\|json` (requires `display` feature) |
| `interop-echo-msg` | `examples/interop-echo-msg/main.rs` | Generic PFCP echo daemon (`INTEROP_ECHO_ADDR`, default `127.0.0.1:8805`; see [interop/README.md](../../interop/README.md)) |

### Session Lifecycle & Quota Exhaustion Walkthrough

1. Start the UPF simulator (add `--verbose` for YAML/JSON dumps):
   ```bash
   cargo run --example session-server -- --interface lo --port 8805
   ```
2. Optional packet capture in a second terminal:
   ```bash
   sudo tcpdump -i lo -w session_demo.pcap udp port 8805
   ```
3. Run the SMF simulator:
   ```bash
   cargo run --example session-client -- --sessions 1
   ```
   The flow runs: Association Setup → Session Establishment (PDR/FAR/QER/URR) → server simulates quota exhaustion (`VOLTH`) → `SessionReportRequest` → `SessionReportResponse` (`RequestAccepted`) → Session Modification/Deletion → Association Release.
4. Inspect the capture:
   ```bash
   cargo run --example pcap-reader -- --pcap session_demo.pcap --format yaml --pfcp-only
   ```

> **Note on `pcap-reader` JSON output**: `--format json` prints one `--- PFCP Message (JSON) ---`-prefixed object per packet rather than a single JSON array. Use `--format yaml` for direct reading, or extract objects before passing to `jq -s`.

---

## Standalone Feature Demos

None of these require network setup; CI executes them directly:

| Command | Focus |
|---|---|
| `cargo run --example message-comparison [roundtrip\|semantic\|timestamp\|validation\|diff]` | `MessageComparator` modes and YAML diffs |
| `cargo run --example ethernet-session-demo` | Ethernet PDU session (10 Ethernet IEs) |
| `cargo run --example fixed-access-demo` | Fixed (non-3GPP) access PDU session |
| `cargo run --example pdn-type-simple` | Basic `PdnType` creation and inspection |
| `cargo run --example pdn-type-demo` | `PdnType` inside session establishment |
| `cargo run --example usage_report_demo` | Building and reading `UsageReport` IEs |
| `cargo run --example usage_report_quota_demo` | Quota-triggered usage reporting end to end |
| `cargo run --example error-handling-demo` | `PfcpError` matching and `to_cause_code()` |
| `cargo run --example comprehensive_pfcp_features` | Broad tour of messages, builders, and Rel-18 IEs |
