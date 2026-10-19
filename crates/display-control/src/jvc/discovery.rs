//! Bounded SDDP search. Advertisements are candidates, never authenticated handles.
use crate::{Error, Result, Transmission};
use serde::Serialize;
use std::{
    collections::BTreeMap,
    net::{Ipv4Addr, SocketAddr},
    time::{Duration, SystemTime},
};
use tokio::{
    net::UdpSocket,
    time::{timeout_at, Instant},
};

#[derive(Debug, Serialize)]
pub struct DiscoveryCandidate {
    pub source: SocketAddr,
    pub local_address: Ipv4Addr,
    pub observed_at: SystemTime,
    pub method: &'static str,
    /// Advertised metadata; the SDDP source port is NOT a control port.
    pub headers: BTreeMap<String, String>,
}
#[derive(Debug, Serialize)]
pub struct RejectedAdvertisement {
    pub source: SocketAddr,
    pub reason: String,
}
#[derive(Debug, Serialize)]
pub struct DiscoveryReport {
    pub candidates: Vec<DiscoveryCandidate>,
    pub rejected: Vec<RejectedAdvertisement>,
}
/// Send one search on the selected IPv4 interface and collect replies for `window`.
/// Does not connect, identify via MD, or issue any control command.
pub async fn discover(local_address: Ipv4Addr, window: Duration) -> Result<DiscoveryReport> {
    search(
        local_address,
        window,
        SocketAddr::from(([239, 255, 255, 250], 1902)),
    )
    .await
}
async fn search(
    local_address: Ipv4Addr,
    window: Duration,
    destination: SocketAddr,
) -> Result<DiscoveryReport> {
    if local_address.is_unspecified() || local_address.is_multicast() || window.is_zero() {
        return Err(Error::InvalidArgument(
            "select a unicast interface address and a positive discovery window".into(),
        ));
    }
    let socket = UdpSocket::bind((local_address, 0))
        .await
        .map_err(io_error)?;
    let endpoint = socket.local_addr().map_err(io_error)?;
    let query = format!("SEARCH * SDDP/1.0\r\nHost: \"{endpoint}\"\r\n\r\n");
    let end = Instant::now()
        .checked_add(window)
        .ok_or_else(|| Error::InvalidArgument("discovery window exceeds clock range".into()))?;
    timeout_at(end, socket.send_to(query.as_bytes(), destination))
        .await
        .map_err(|_| Error::Timeout {
            transmission: Transmission::NotAttempted,
        })?
        .map_err(io_error)?;
    let mut report = DiscoveryReport {
        candidates: Vec::new(),
        rejected: Vec::new(),
    };
    let mut buffer = vec![0; 65535];
    loop {
        let received = match timeout_at(end, socket.recv_from(&mut buffer)).await {
            Ok(result) => result.map_err(io_error)?,
            Err(_) => break,
        };
        let (length, source) = received;
        match parse(&buffer[..length]) {
            Ok(headers) => {
                if headers.get("type").map(String::as_str) != Some("JVCKENWOOD:Projector") {
                    continue;
                }
                if report
                    .candidates
                    .iter()
                    .any(|candidate| candidate.source == source && candidate.headers == headers)
                {
                    continue;
                }
                report.candidates.push(DiscoveryCandidate {
                    source,
                    local_address,
                    observed_at: SystemTime::now(),
                    method: "sddp",
                    headers,
                });
            }
            Err(reason) => report
                .rejected
                .push(RejectedAdvertisement { source, reason }),
        }
    }
    Ok(report)
}
fn io_error(source: std::io::Error) -> Error {
    Error::Transport {
        transmission: Transmission::NotAttempted,
        source,
    }
}
fn parse(packet: &[u8]) -> std::result::Result<BTreeMap<String, String>, String> {
    let text = std::str::from_utf8(packet).map_err(|e| e.to_string())?;
    let mut lines = text.split("\r\n");
    if lines.next() != Some("SDDP/1.0 200 OK") {
        return Err("expected SDDP/1.0 200 OK".into());
    }
    let mut headers = BTreeMap::new();
    for line in lines {
        if line.is_empty() {
            continue;
        }
        let (name, raw) = line.split_once(':').ok_or("invalid SDDP header")?;
        let name = name.trim().to_ascii_lowercase();
        let raw = raw.trim();
        let value = if raw.starts_with('"') {
            raw.strip_prefix('"')
                .and_then(|s| s.strip_suffix('"'))
                .ok_or("unterminated SDDP string")?
                .to_owned()
        } else {
            raw.to_owned()
        };
        if name.is_empty() || headers.insert(name, value).is_some() {
            return Err("empty or duplicate SDDP header".into());
        }
    }
    Ok(headers)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn discovery_collects_candidates_without_connecting_and_reports_bad_packets() -> Result<()>
    {
        let peer = UdpSocket::bind("127.0.0.1:0").await.map_err(io_error)?;
        let address = peer.local_addr().map_err(io_error)?;
        let task = tokio::spawn(async move {
            let mut bytes = [0; 256];
            let (length, client) = peer.recv_from(&mut bytes).await?;
            assert!(bytes[..length].starts_with(b"SEARCH * SDDP/1.0\r\nHost: \"127.0.0.1:"));
            let response = b"SDDP/1.0 200 OK\r\nType: \"JVCKENWOOD:Projector\"\r\nModel: \"DLA-RS3100_NZ8\"\r\n";
            peer.send_to(response, client).await?;
            peer.send_to(response, client).await?;
            peer.send_to(b"broken", client).await?;
            Ok::<_, std::io::Error>(())
        });
        let report = search(Ipv4Addr::LOCALHOST, Duration::from_millis(100), address).await?;
        task.await
            .map_err(|e| Error::InvalidArgument(e.to_string()))?
            .map_err(io_error)?;
        assert_eq!(report.candidates.len(), 1);
        assert_eq!(report.rejected.len(), 1);
        assert_eq!(report.candidates[0].source, address);
        assert!(!report.candidates[0].headers.contains_key("control_port"));
        Ok(())
    }
}
