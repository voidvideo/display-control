//! One TCP transaction, with no retained socket or automatic replay.
use super::{
    connection::{Authentication, Connection},
    transaction::transaction,
};
use crate::{jvc_codec::Request, Error, Result, Transmission};
use std::{net::SocketAddr, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    time::timeout,
};

const AUTHENTICATION_DEADLINE: Duration = Duration::from_secs(5);
// pyjvcprojector spaces reconnections by 750 ms. Verified against XHS3 in
// standby: immediate reconnect after MD is refused; this interval permits PW.
const TCP_RELEASE_INTERVAL: Duration = Duration::from_millis(750);

/// The socket is local so every exit, including cancellation, releases it.
pub(super) async fn exchange(
    connection: &Connection,
    deadline: Duration,
    request: Request,
) -> Result<Vec<u8>> {
    match connection {
        Connection::Tcp {
            address,
            authentication,
        } => tcp_exchange(*address, authentication, deadline, &request).await,
        #[cfg(feature = "serial")]
        Connection::Serial { port } => {
            use tokio_serial::SerialPortBuilderExt;
            let mut stream = tokio_serial::new(port, 19200)
                .data_bits(tokio_serial::DataBits::Eight)
                .parity(tokio_serial::Parity::None)
                .stop_bits(tokio_serial::StopBits::One)
                .flow_control(tokio_serial::FlowControl::None)
                .open_native_async()
                .map_err(|source| transport_error(source.into(), Transmission::NotAttempted))?;
            transaction(&mut stream, deadline, &request).await
        }
    }
}

// Five-second projector inactivity timeout plus one second for scheduling/network
// delay. This is separate from the command timeout: a reply is not proof that
// the projector has released its TCP session.
const TCP_CLOSE_DEADLINE: Duration = Duration::from_secs(6);

async fn tcp_exchange(
    address: SocketAddr,
    authentication: &Authentication,
    deadline: Duration,
    request: &Request,
) -> Result<Vec<u8>> {
    let mut socket = timeout(deadline, TcpStream::connect(address))
        .await
        .map_err(|_| Error::Timeout {
            transmission: Transmission::NotAttempted,
        })?
        .map_err(|e| transport_error(e, Transmission::NotAttempted))?;
    let mut transmission = Transmission::NotAttempted;
    let result = async {
        read_greeting(&mut socket, deadline).await?;
        authenticate(&mut socket, authentication).await?;
        transmission = Transmission::MayHaveOccurred;
        let response = transaction(&mut socket, deadline, request).await?;
        transmission = Transmission::Completed;
        Ok(response)
    }
    .await;

    // Half-close our sending side, then consume through peer EOF. Dropping
    // immediately after shutdown does not establish that the peer closed.
    // Error paths also drain outstanding replies before releasing the socket.
    let closed = close_session(&mut socket, transmission).await;
    drop(socket);
    tokio::time::sleep(TCP_RELEASE_INTERVAL).await;
    let trailing = closed?;
    if result.is_ok() && trailing {
        return Err(malformed(
            "unexpected bytes after complete command response",
        ));
    }
    result
}

async fn close_session(socket: &mut TcpStream, transmission: Transmission) -> Result<bool> {
    timeout(TCP_CLOSE_DEADLINE, async {
        socket
            .shutdown()
            .await
            .map_err(|e| transport_error(e, transmission))?;
        let mut buffer = [0; 256];
        let mut trailing = false;
        loop {
            let count = socket
                .read(&mut buffer)
                .await
                .map_err(|e| transport_error(e, transmission))?;
            if count == 0 {
                return Ok(trailing);
            }
            trailing = true;
        }
    })
    .await
    .map_err(|_| Error::Timeout { transmission })?
}

async fn read_greeting(socket: &mut TcpStream, deadline: Duration) -> Result<()> {
    let transmission = Transmission::NotAttempted;
    let mut greeting = [0; 5];
    timeout(deadline, socket.read_exact(&mut greeting))
        .await
        .map_err(|_| Error::Timeout { transmission })?
        .map_err(|source| transport_error(source, transmission))?;
    match &greeting {
        b"PJ_OK" => Ok(()),
        b"PJ_NG" => Err(Error::DeviceUnavailable),
        _ => Err(malformed("expected PJ_OK")),
    }
}

async fn authenticate(socket: &mut TcpStream, authentication: &Authentication) -> Result<()> {
    let transmission = Transmission::NotAttempted;
    // One deadline covers sending PJREQ and receiving PJACK together.
    timeout(AUTHENTICATION_DEADLINE, async {
        socket
            .write_all(authentication.bytes())
            .await
            .map_err(|source| transport_error(source, transmission))?;
        let mut reply = [0; 5];
        socket
            .read_exact(&mut reply)
            .await
            .map_err(|source| transport_error(source, transmission))?;
        match &reply {
            b"PJACK" => Ok(()),
            b"PJNAK" => Err(Error::Authentication),
            b"PJ_NG" => Err(Error::DeviceUnavailable),
            _ => Err(malformed("expected PJACK")),
        }
    })
    .await
    .map_err(|_| Error::Timeout { transmission })?
}

pub(super) fn transport_error(source: std::io::Error, transmission: Transmission) -> Error {
    Error::Transport {
        transmission,
        source,
    }
}

pub(super) fn malformed(reason: &str) -> Error {
    Error::MalformedResponse {
        reason: reason.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn success_and_bad_ack_wait_for_peer_close(
    ) -> std::result::Result<(), Box<dyn std::error::Error>> {
        for bad_ack in [false, true] {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
            let address = listener.local_addr()?;
            let client = tokio::spawn(async move {
                tcp_exchange(
                    address,
                    &Authentication::none(),
                    Duration::from_secs(2),
                    &Request::Power,
                )
                .await
            });
            let (mut peer, _) = listener.accept().await?;
            peer.write_all(b"PJ_OK").await?;
            let mut auth = [0; 5];
            peer.read_exact(&mut auth).await?;
            assert_eq!(&auth, b"PJREQ");
            peer.write_all(b"PJACK").await?;
            let mut command = [0; 6];
            peer.read_exact(&mut command).await?;
            assert_eq!(&command, b"?\x89\x01PW\n");
            if bad_ack {
                peer.write_all(b"\x06\x89\x01XX\n@\x89\x01PW1\n").await?;
            } else {
                peer.write_all(b"\x06\x89\x01PW\n@\x89\x01PW1\n").await?;
            }
            let mut byte = [0];
            assert_eq!(peer.read(&mut byte).await?, 0);
            // Keep the peer's sending half open beyond the old 750ms sleep.
            tokio::time::sleep(Duration::from_millis(850)).await;
            assert!(!client.is_finished(), "returned before peer EOF");
            peer.shutdown().await?;
            let result = client.await?;
            if bad_ack {
                assert!(matches!(result, Err(Error::MalformedResponse { .. })));
            } else {
                assert_eq!(result?, b"1");
            }
        }
        Ok(())
    }

    #[tokio::test(start_paused = true)]
    async fn missing_peer_close_is_a_timeout() -> std::result::Result<(), Box<dyn std::error::Error>>
    {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let address = listener.local_addr()?;
        let mut client = TcpStream::connect(address).await?;
        let (mut peer, _) = listener.accept().await?;
        let closing =
            tokio::spawn(async move { close_session(&mut client, Transmission::Completed).await });
        let mut byte = [0];
        assert_eq!(peer.read(&mut byte).await?, 0);
        tokio::time::advance(TCP_CLOSE_DEADLINE + Duration::from_millis(1)).await;
        assert!(matches!(
            closing.await?,
            Err(Error::Timeout {
                transmission: Transmission::Completed
            })
        ));
        Ok(())
    }

    #[tokio::test]
    async fn cancellation_releases_local_socket(
    ) -> std::result::Result<(), Box<dyn std::error::Error>> {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let address = listener.local_addr()?;
        let client = tokio::spawn(async move {
            tcp_exchange(
                address,
                &Authentication::none(),
                Duration::from_secs(2),
                &Request::Power,
            )
            .await
        });
        let (mut peer, _) = listener.accept().await?;
        // Cancel while awaiting the greeting: no detached task keeps the socket.
        client.abort();
        assert!(client.await.is_err());
        let mut byte = [0];
        assert_eq!(
            timeout(Duration::from_secs(1), peer.read(&mut byte)).await??,
            0
        );
        Ok(())
    }

    #[tokio::test]
    async fn password_handshake_is_explicit_and_rejection_is_final() -> Result<()> {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .map_err(|e| transport_error(e, Transmission::NotAttempted))?;
        let address = listener
            .local_addr()
            .map_err(|e| transport_error(e, Transmission::NotAttempted))?;
        let peer = tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await?;
            stream.write_all(b"PJ_OK").await?;
            let mut bytes = [0; 70];
            stream.read_exact(&mut bytes).await?;
            assert_eq!(&bytes[..6], b"PJREQ_");
            assert_eq!(
                &bytes[6..],
                b"bd72d633d528e5d07c63b31fbb5a78a739b0283e45bb7dfa029c0cb953e5749e"
            );
            stream.write_all(b"PJNAK").await?;
            assert_eq!(stream.read(&mut bytes).await?, 0);
            Ok::<_, std::io::Error>(())
        });
        let connection = Connection::Tcp {
            address,
            authentication: Authentication::sha256("0123456789")?,
        };
        assert!(matches!(
            exchange(&connection, Duration::from_secs(1), Request::Power).await,
            Err(Error::Authentication)
        ));
        peer.await
            .map_err(|e| Error::InvalidArgument(e.to_string()))?
            .map_err(|e| transport_error(e, Transmission::NotAttempted))?;
        Ok(())
    }
    #[cfg(all(unix, feature = "serial"))]
    #[tokio::test]
    async fn serial_uses_command_frames_without_lan_handshake() -> Result<()> {
        let (mut master, mut slave) = tokio_serial::SerialStream::pair()
            .map_err(|e| transport_error(e.into(), Transmission::NotAttempted))?;
        let peer = tokio::spawn(async move {
            let mut command = [0; 6];
            master.read_exact(&mut command).await?;
            assert_eq!(&command, b"?\x89\x01PW\n");
            master.write_all(b"\x06\x89\x01PW\n@\x89\x01PW1\n").await?;
            let mut end = [0];
            let _ = master.read(&mut end).await;
            Ok::<_, std::io::Error>(())
        });
        assert_eq!(
            transaction(&mut slave, Duration::from_secs(1), &Request::Power).await?,
            b"1"
        );
        drop(slave);
        peer.await
            .map_err(|e| Error::InvalidArgument(e.to_string()))?
            .map_err(|e| transport_error(e, Transmission::Completed))?;
        Ok(())
    }
}
