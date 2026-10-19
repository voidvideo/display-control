//! One TCP transaction, with no retained socket or automatic replay.
use super::connection::{Authentication, Connection};
use crate::{jvc_codec::Request, Error, Result, Transmission};
use std::{net::SocketAddr, time::Duration};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    net::TcpStream,
    time::timeout,
};

const AUTHENTICATION_DEADLINE: Duration = Duration::from_secs(5);
const COMMAND_SEND_DEADLINE: Duration = Duration::from_secs(5);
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
        } => {
            let mut socket = connect(*address, deadline).await?;
            authenticate(&mut socket, authentication).await?;
            let result = transaction(&mut socket, deadline, request).await?;
            socket
                .shutdown()
                .await
                .map_err(|source| transport_error(source, Transmission::Completed))?;
            drop(socket);
            // Release the socket before waiting. Completion includes the device's
            // release interval, so the next acquisition/command can connect.
            // No connection or command is retried during this interval.
            tokio::time::sleep(TCP_RELEASE_INTERVAL).await;
            Ok(result)
        }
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
            transaction(&mut stream, deadline, request).await
        }
    }
}

async fn transaction<S: AsyncRead + AsyncWrite + Unpin>(
    socket: &mut S,
    deadline: Duration,
    request: Request,
) -> Result<Vec<u8>> {
    let mut transmission = Transmission::NotAttempted;
    timeout(deadline, async {
        send_command(socket, &request.frame(), &mut transmission).await?;
        let state = match &request {
            Request::Binary {
                code,
                payload,
                length,
            } => {
                read_ack(socket, *code).await?;
                match payload {
                    Some(data) => {
                        send_command(socket, data, &mut transmission).await?;
                        read_ack(socket, *code).await?;
                        Vec::new()
                    }
                    None => {
                        let mut data = vec![0; *length];
                        socket
                            .read_exact(&mut data)
                            .await
                            .map_err(|e| transport_error(e, Transmission::Completed))?;
                        data
                    }
                }
            }
            Request::Power
            | Request::SetPower(_)
            | Request::Identity
            | Request::Firmware
            | Request::Command { .. } => read_reply(socket, &request).await?,
        };
        Ok(state)
    })
    .await
    .map_err(|_| Error::Timeout { transmission })?
}

async fn connect(address: SocketAddr, deadline: Duration) -> Result<TcpStream> {
    let transmission = Transmission::NotAttempted;
    let mut socket = timeout(deadline, TcpStream::connect(address))
        .await
        .map_err(|_| Error::Timeout { transmission })?
        .map_err(|source| transport_error(source, transmission))?;
    let mut greeting = [0; 5];
    timeout(deadline, socket.read_exact(&mut greeting))
        .await
        .map_err(|_| Error::Timeout { transmission })?
        .map_err(|source| transport_error(source, transmission))?;
    match &greeting {
        b"PJ_OK" => Ok(socket),
        b"PJ_NG" => Err(Error::Authentication),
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
            b"PJNAK" | b"PJ_NG" => Err(Error::Authentication),
            _ => Err(malformed("expected PJACK")),
        }
    })
    .await
    .map_err(|_| Error::Timeout { transmission })?
}

async fn send_command<S: AsyncWrite + Unpin>(
    socket: &mut S,
    command: &[u8],
    transmission: &mut Transmission,
) -> Result<()> {
    *transmission = Transmission::MayHaveOccurred;
    timeout(COMMAND_SEND_DEADLINE, socket.write_all(command))
        .await
        .map_err(|_| Error::Timeout {
            transmission: *transmission,
        })?
        .map_err(|source| transport_error(source, *transmission))?;
    *transmission = Transmission::Completed;
    Ok(())
}

async fn read_reply<S: AsyncRead + Unpin>(socket: &mut S, request: &Request) -> Result<Vec<u8>> {
    let code = request.code();
    read_ack(socket, code).await?;
    let Some(limit) = request.response_limit() else {
        return Ok(Vec::new());
    };
    let mut header = [0; 5];
    socket
        .read_exact(&mut header)
        .await
        .map_err(|source| transport_error(source, Transmission::Completed))?;
    if header != [b'@', 0x89, 1, code[0], code[1]] {
        return Err(malformed("invalid response header"));
    }
    let mut payload = Vec::new();
    loop {
        let byte = socket
            .read_u8()
            .await
            .map_err(|source| transport_error(source, Transmission::Completed))?;
        if byte == b'\n' {
            return Ok(payload);
        }
        if payload.len() == limit {
            return Err(malformed("response exceeds command payload limit"));
        }
        payload.push(byte);
    }
}

fn transport_error(source: std::io::Error, transmission: Transmission) -> Error {
    Error::Transport {
        transmission,
        source,
    }
}

fn malformed(reason: &str) -> Error {
    Error::MalformedResponse {
        reason: reason.into(),
    }
}

async fn read_ack<S: AsyncRead + Unpin>(socket: &mut S, code: [u8; 2]) -> Result<()> {
    let mut ack = [0; 6];
    socket
        .read_exact(&mut ack)
        .await
        .map_err(|source| transport_error(source, Transmission::Completed))?;
    if ack != [6, 0x89, 1, code[0], code[1], 10] {
        return Err(malformed("invalid command acknowledgment"));
    }
    Ok(())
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
            transaction(&mut slave, Duration::from_secs(1), Request::Power).await?,
            b"1"
        );
        drop(slave);
        peer.await
            .map_err(|e| Error::InvalidArgument(e.to_string()))?
            .map_err(|e| transport_error(e, Transmission::Completed))?;
        Ok(())
    }
}
