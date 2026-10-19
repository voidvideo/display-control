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

// Each connected state owns its socket. Dropping this future at any await
// closes that socket; no detached cleanup task or replay outlives the caller.
enum TcpState {
    Connect,
    Greeting(TcpStream),
    Authenticate(TcpStream),
    Command(TcpStream),
    Disconnect {
        socket: TcpStream,
        response: Vec<u8>,
    },
    Release(Vec<u8>),
    Complete(Vec<u8>),
}

async fn tcp_exchange(
    address: SocketAddr,
    authentication: &Authentication,
    deadline: Duration,
    request: &Request,
) -> Result<Vec<u8>> {
    let mut state = TcpState::Connect;
    loop {
        state = match state {
            TcpState::Connect => {
                let socket = timeout(deadline, TcpStream::connect(address))
                    .await
                    .map_err(|_| Error::Timeout {
                        transmission: Transmission::NotAttempted,
                    })?
                    .map_err(|e| transport_error(e, Transmission::NotAttempted))?;
                TcpState::Greeting(socket)
            }
            TcpState::Greeting(mut socket) => {
                read_greeting(&mut socket, deadline).await?;
                TcpState::Authenticate(socket)
            }
            TcpState::Authenticate(mut socket) => {
                authenticate(&mut socket, authentication).await?;
                TcpState::Command(socket)
            }
            TcpState::Command(mut socket) => {
                let response = transaction(&mut socket, deadline, request).await?;
                TcpState::Disconnect { socket, response }
            }
            TcpState::Disconnect {
                mut socket,
                response,
            } => {
                socket
                    .shutdown()
                    .await
                    .map_err(|e| transport_error(e, Transmission::Completed))?;
                drop(socket);
                TcpState::Release(response)
            }
            TcpState::Release(response) => {
                tokio::time::sleep(TCP_RELEASE_INTERVAL).await;
                TcpState::Complete(response)
            }
            TcpState::Complete(response) => return Ok(response),
        };
    }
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
