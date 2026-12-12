//! PFCP Heartbeat Client example.
//!
//! Sends a PFCP Heartbeat Request to `127.0.0.1:8805` and waits for a matching
//! Heartbeat Response.
//!
//! # Usage
//!
//! Start the heartbeat server in one terminal, then run this client in another:
//!
//! ```bash
//! cargo run --example heartbeat-server
//! cargo run --example heartbeat-client
//! ```

use rs_pfcp::message::header::Header;
use rs_pfcp::message::heartbeat_request::HeartbeatRequestBuilder;
use rs_pfcp::message::heartbeat_response::HeartbeatResponse;
use rs_pfcp::message::{Message, MsgType};
use std::io;
use std::net::{Ipv4Addr, UdpSocket};
use std::time::{Duration, Instant, SystemTime};

const SERVER_ADDR: &str = "127.0.0.1:8805";
const SEQUENCE_NUMBER: u32 = 1;
const RESPONSE_TIMEOUT: Duration = Duration::from_secs(3);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Bind to loopback since this example targets a local server
    let socket = UdpSocket::bind("127.0.0.1:0")?;
    socket.connect(SERVER_ADDR)?;

    // Create heartbeat request using ergonomic builder API.
    // Source IP Address (IE 192) is optional per 3GPP TS 29.244 Table 7.4.2.1-1 (used when NAT is deployed).
    let marshaled = HeartbeatRequestBuilder::new(SEQUENCE_NUMBER)
        .recovery_time_stamp(SystemTime::now())
        .source_ip_address(Ipv4Addr::LOCALHOST)
        .marshal();

    // Send heartbeat request
    socket.send(&marshaled)?;
    println!("sent Heartbeat Request to: {SERVER_ADDR}");

    // Wait for a matching response within the total deadline
    let deadline = Instant::now() + RESPONSE_TIMEOUT;
    let mut buf = [0u8; 1500];
    loop {
        let Some(remaining) = deadline
            .checked_duration_since(Instant::now())
            .filter(|d| !d.is_zero())
        else {
            eprintln!("timed out waiting for Heartbeat Response from {SERVER_ADDR}");
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "timed out waiting for Heartbeat Response",
            )
            .into());
        };

        socket.set_read_timeout(Some(remaining))?;

        match socket.recv(&mut buf) {
            Ok(n) => {
                let header = match Header::unmarshal(&buf[..n]) {
                    Ok(header) => header,
                    Err(e) => {
                        eprintln!("ignored undecodable message ({n} bytes): {e}");
                        continue;
                    }
                };

                if header.message_type != MsgType::HeartbeatResponse {
                    eprintln!("ignored unexpected message type: {:?}", header.message_type);
                    continue;
                }

                if *header.sequence_number != SEQUENCE_NUMBER {
                    eprintln!(
                        "ignored Heartbeat Response with mismatched sequence: {} (expected {SEQUENCE_NUMBER})",
                        *header.sequence_number
                    );
                    continue;
                }

                match HeartbeatResponse::unmarshal(&buf[..n]) {
                    Ok(hbres) => match hbres.recovery_time_stamp() {
                        Ok(recovery_ts) => {
                            println!(
                                "got Heartbeat Response with TS: {:?}, from: {SERVER_ADDR}",
                                recovery_ts.timestamp
                            );
                            break;
                        }
                        Err(e) => {
                            eprintln!(
                                "got Heartbeat Response with invalid TS: {e}, from: {SERVER_ADDR}"
                            );
                            return Err(e.into());
                        }
                    },
                    Err(e) => {
                        eprintln!("ignored invalid Heartbeat Response: {e}");
                    }
                }
            }
            Err(e) => {
                eprintln!("error receiving message: {e}");
                return Err(e.into());
            }
        }
    }

    Ok(())
}
