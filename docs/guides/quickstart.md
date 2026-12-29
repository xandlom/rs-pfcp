# Quickstart Guide

Get up and running with `rs-pfcp` `0.5.0` (MSRV `1.87.0`).

## Installation

```toml
[dependencies]
rs-pfcp = "0.5.0"
# Default feature `display` enables `MessageDisplay` (YAML/JSON).
# To disable serde_json/serde_yaml_ng: `rs-pfcp = { version = "0.5.0", default-features = false }`
```

---

## Send a Heartbeat

```rust,no_run
use rs_pfcp::message::heartbeat_request::HeartbeatRequestBuilder;
use std::net::UdpSocket;
use std::time::SystemTime;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let socket = UdpSocket::bind("0.0.0.0:0")?;

    let bytes = HeartbeatRequestBuilder::new(1)
        .recovery_time_stamp(SystemTime::now())
        .marshal()?;

    socket.send_to(&bytes, "127.0.0.1:8805")?;
    Ok(())
}
```

---

## Build & Marshal Session Messages

```rust
use rs_pfcp::ie::{
    apply_action::ApplyAction, create_far::CreateFar, create_pdr::CreatePdrBuilder,
    far_id::FarId, outer_header_removal::OuterHeaderRemoval, pdi::PdiBuilder,
    pdr_id::PdrId, precedence::Precedence,
};
use rs_pfcp::message::session_establishment_request::SessionEstablishmentRequestBuilder;
use rs_pfcp::message::session_establishment_response::SessionEstablishmentResponseBuilder;
use std::net::Ipv4Addr;

fn build_session_pair(
    seid: u64,
    seq: u32,
) -> Result<(Vec<u8>, Vec<u8>), Box<dyn std::error::Error>> {
    let cp_ip = Ipv4Addr::new(10, 0, 0, 1);
    let upf_ip = Ipv4Addr::new(10, 0, 0, 2);

    let pdr = CreatePdrBuilder::new(PdrId::new(1))
        .precedence(Precedence::new(100))
        .pdi(PdiBuilder::uplink_access().build()?)
        .outer_header_removal(OuterHeaderRemoval::new(0))
        .far_id(FarId::new(1))
        .build()?;
    let far = CreateFar::new(FarId::new(1), ApplyAction::FORW);

    let req_bytes = SessionEstablishmentRequestBuilder::new(seid, seq)
        .node_id(cp_ip)
        .fseid(seid, cp_ip)
        .add_pdr(pdr)
        .add_far(far)
        .marshal()?;

    let resp_bytes = SessionEstablishmentResponseBuilder::accepted(seid, seq)
        .node_id(upf_ip)
        .fseid(0xABCDu64, upf_ip)
        .marshal()?;

    Ok((req_bytes, resp_bytes))
}
# let (req_b, resp_b) = build_session_pair(0x1234, 1)?;
# assert!(!req_b.is_empty() && !resp_b.is_empty());
# Ok::<(), Box<dyn std::error::Error>>(())
```

---

## Parse Any Incoming Message & Decode IEs

`rs_pfcp::message::parse()` inspects the header and returns `Box<dyn Message>`. Iterate IEs with `msg.ies(IeType::...)` and decode typed values with `.parse::<T>()`:

```rust
use rs_pfcp::ie::{pdr_id::PdrId, IeType};
use rs_pfcp::message::session_establishment_request::SessionEstablishmentRequest;
use rs_pfcp::message::{parse, Message, MsgType};

fn handle_packet(buf: &[u8]) -> Result<(), Box<dyn std::error::Error>> {
    let msg = parse(buf)?;

    match msg.msg_type() {
        MsgType::HeartbeatRequest => {
            println!("Heartbeat seq={}", msg.sequence().value());
        }
        MsgType::SessionEstablishmentRequest => {
            let req = SessionEstablishmentRequest::unmarshal(buf)?;
            println!("PDR count: {}", req.ies(IeType::CreatePdr).count());
            if let Some(pdr_id_ie) = req.ies(IeType::PdrId).next() {
                let pdr_id: PdrId = pdr_id_ie.parse()?;
                println!("First PDR ID: {}", pdr_id.value);
            }
        }
        _ => println!("Message: {} (seq={})", msg.msg_name(), msg.sequence().value()),
    }
    Ok(())
}
```

## Minimal UDP Server Loop

```rust,no_run
use rs_pfcp::message::parse;
use std::net::UdpSocket;

fn run_server() -> Result<(), Box<dyn std::error::Error>> {
    let socket = UdpSocket::bind("0.0.0.0:8805")?;
    let mut buf = [0u8; 8192];

    loop {
        let (len, peer) = socket.recv_from(&mut buf)?;
        match parse(&buf[..len]) {
            Ok(msg) => println!("{} from {} (seq={})", msg.msg_name(), peer, msg.sequence().value()),
            Err(e) => eprintln!("Parse error from {}: {}", peer, e),
        }
    }
}
```

## Next Steps

- [Cookbook](cookbook.md) — Copy-paste recipes (PDR/FAR/QER/URR/BAR, F-TEID CHOOSE, Ethernet, S-NSSAI, vendor IEs, errors, display)
- [API Cheatsheet](../reference/api-cheatsheet.md) — Exact trait signatures and 25-message builder matrix
- [Examples Guide](examples.md) — Running the 15 bundled client/server and PCAP examples
