# Architecture Overview

`rs-pfcp` is a zero-runtime-bloat Rust library implementing the PFCP binary protocol (3GPP TS 29.244 Release 18) with big-endian serialization, typed Information Elements (IEs), and ergonomic builders.

## Module Layering

```
src/
├── lib.rs            Crate root; re-exports Seid, SequenceNumber, Teid
├── types.rs          Type-safe newtypes (Seid, SequenceNumber, Teid)
├── error.rs          PfcpError (9 variants) + CauseValue mapping
├── ie/               353 3GPP IE types + Ie TLV wrapper, ParseIe, IntoIe
├── message/          25 PFCP messages, Header, Message trait, parse(), IeIter, display
└── comparison/       MessageComparator (strict, test, semantic, audit, YAML diffs)
```

Dependency direction flows downward: `comparison` → `message` → `ie` → `error` & `types`.
Optional feature `display` (`default = ["display"]`) adds `serde_json` and `serde_yaml_ng` solely for `src/message/display.rs`.

---

## Binary Wire Format (3GPP TS 29.244 §5)

All multi-byte fields use **big-endian (network) byte order**. PFCP has no built-in transport checksum (relies on UDP/IP checksums).

### PFCP Message Header (`src/message/header.rs`)

- **Node messages (`S = 0`, 8 bytes)**:
  - Byte 0: `[Version:3 (=1)] [Spare:3] [MP:1] [S:1 (=0)]`
  - Byte 1: `Message Type (u8)`
  - Bytes 2..4: `Message Length (u16)` — bytes after the first 4 header bytes (`4 + ie_payload_len`)
  - Bytes 4..7: `Sequence Number (24-bit big-endian)`
  - Byte 7: `[Message Priority:4 (if MP=1)] [Spare:4]`
- **Session messages (`S = 1`, 16 bytes)**:
  - Bytes 0..4: Same flags, message type, and length (`12 + ie_payload_len`)
  - Bytes 4..12: `SEID (u64)`
  - Bytes 12..15: `Sequence Number (24-bit)`
  - Byte 15: `[Message Priority:4] [Spare:4]`

### Information Element TLV Format (`src/ie/mod.rs`)

```
 0                   1                   2                   3
 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|E|                      IE Type (15 bits)                      |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|                         Length (u16)                          |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|   Enterprise ID (u16, optional — only if E bit 0x8000 is 1)   |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|                       Value (Length bytes)                    |
...
```

- `Ie::marshal()` / `Ie::unmarshal()` encode and decode the full TLV envelope (4-byte header + optional 2-byte `u16` Enterprise ID + value bytes).
- Individual IE structs (`PdrId`, `Fteid`, `Cause`, etc.) implement `marshal(&self) -> Vec<u8>` and `unmarshal(data: &[u8]) -> Result<Self, PfcpError>` on **value bytes only** (no TLV header); `.to_ie()` wraps them into an `Ie`.

#### Wire Example: IPv4 F-SEID (IE Type 57)

For `Fseid::new(0x0102030405060708, Some(10.0.0.1), None)`:
```
00 39                         # Type = 57 (F-SEID, E = 0)
00 0D                         # Length = 13 bytes (1B flags + 8B SEID + 4B IPv4)
02                            # Flags = 0x02 (V4 = 1, V6 = 0)
01 02 03 04 05 06 07 08       # SEID (8 bytes, big-endian)
0A 00 00 01                   # IPv4 = 10.0.0.1 (4 bytes)
```
Total TLV size on the wire: `4 + 13 = 17` bytes.

---

## Message & IE Lifecycle

1. **Dynamic parsing (`rs_pfcp::message::parse`)**:
   - Decodes `Header` (`Header::unmarshal`), inspects `MsgType` via `From<u8>`, and dispatches to the concrete `Message::unmarshal(data)` returning `Result<Box<dyn Message>, PfcpError>`.
   - Unrecognized message types (`MsgType::Unknown`) fall back to generic header + IE parsing rather than failing.
2. **Concrete parsing (`ConcreteMsg::unmarshal`)**:
   - Parses known IEs into typed `Ie` fields and stores any extra/unrecognized IEs in `ies: Vec<Ie>`.
   - Validates mandatory IEs and returns `PfcpError::MissingMandatoryIe` if absent.
3. **Grouped IE lazy decoding**:
   - `Ie::as_ies(&mut self)` parses nested child TLVs on demand rather than eagerly decoding every layer during message unmarshaling.
   - `msg.ies(IeType::...)` returns an `IeIter<'_>` over matching IEs; `.parse::<T>()` decodes each IE into a typed struct via `ParseIe`.
4. **Serialization**:
   - `marshal(&self) -> Vec<u8>` allocates once using `marshaled_size()`; `marshal_into(&self, buf: &mut Vec<u8>)` appends directly into a caller-owned buffer for hot-path reuse.

## Further Reading

- [Builders & Ergonomics](builders-and-ergonomics.md)
- [Errors & Security](errors-and-security.md)
- [Testing & Performance](testing-and-performance.md)
- [API Cheatsheet](../reference/api-cheatsheet.md)
