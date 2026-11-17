use crate::{Error, Result, Transmission};
use std::{net::SocketAddr, time::Duration};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    net::TcpStream,
    time::timeout,
};

const MAX_RESPONSE_BYTES: usize = 128;
const IAC: u8 = 255;
const WILL: u8 = 251;
const WONT: u8 = 252;
const DO: u8 = 253;
const DONT: u8 = 254;
const SB: u8 = 250;
const SE: u8 = 240;

pub(super) async fn exchange(
    address: SocketAddr,
    deadline: Duration,
    frame: &[u8],
) -> Result<Vec<u8>> {
    let mut socket = timeout(deadline, TcpStream::connect(address))
        .await
        .map_err(|_| Error::Timeout {
            transmission: Transmission::NotAttempted,
        })?
        .map_err(|source| transport_error(source, Transmission::NotAttempted))?;
    socket
        .set_nodelay(true)
        .map_err(|source| transport_error(source, Transmission::NotAttempted))?;

    let response = timeout(deadline, transaction(&mut socket, frame))
        .await
        .map_err(|_| Error::Timeout {
            transmission: Transmission::Completed,
        })??;
    socket
        .shutdown()
        .await
        .map_err(|source| transport_error(source, Transmission::Completed))?;
    Ok(response)
}

async fn transaction<S: AsyncRead + AsyncWrite + Unpin>(
    socket: &mut S,
    frame: &[u8],
) -> Result<Vec<u8>> {
    socket
        .write_all(frame)
        .await
        .map_err(|source| transport_error(source, Transmission::MayHaveOccurred))?;
    socket
        .flush()
        .await
        .map_err(|source| transport_error(source, Transmission::Completed))?;

    let echo = frame.strip_suffix(b"\r").unwrap_or(frame);
    loop {
        let line = read_telnet_line(socket).await?;
        if line.is_empty() || line == echo {
            continue;
        }
        return Ok(line);
    }
}

async fn read_telnet_line<S: AsyncRead + AsyncWrite + Unpin>(socket: &mut S) -> Result<Vec<u8>> {
    let mut line = Vec::new();
    loop {
        let byte = socket
            .read_u8()
            .await
            .map_err(|source| transport_error(source, Transmission::Completed))?;
        match byte {
            b'\r' | b'\n' if !line.is_empty() => return Ok(line),
            b'\r' | b'\n' => {}
            IAC => handle_telnet_command(socket).await?,
            value => {
                if line.len() == MAX_RESPONSE_BYTES {
                    return Err(Error::MalformedResponse {
                        reason: "Vivitek response exceeds 128 bytes".into(),
                    });
                }
                line.push(value);
            }
        }
    }
}

async fn handle_telnet_command<S: AsyncRead + AsyncWrite + Unpin>(socket: &mut S) -> Result<()> {
    let command = socket
        .read_u8()
        .await
        .map_err(|source| transport_error(source, Transmission::Completed))?;
    match command {
        WILL | WONT => {
            let option = read_option(socket).await?;
            socket
                .write_all(&[IAC, DONT, option])
                .await
                .map_err(|source| transport_error(source, Transmission::Completed))?;
        }
        DO | DONT => {
            let option = read_option(socket).await?;
            socket
                .write_all(&[IAC, WONT, option])
                .await
                .map_err(|source| transport_error(source, Transmission::Completed))?;
        }
        SB => skip_subnegotiation(socket).await?,
        IAC => {
            return Err(Error::MalformedResponse {
                reason: "Vivitek response contains a literal Telnet IAC byte".into(),
            });
        }
        _ => {}
    }
    Ok(())
}

async fn read_option<S: AsyncRead + Unpin>(socket: &mut S) -> Result<u8> {
    socket
        .read_u8()
        .await
        .map_err(|source| transport_error(source, Transmission::Completed))
}

async fn skip_subnegotiation<S: AsyncRead + Unpin>(socket: &mut S) -> Result<()> {
    let mut previous = 0;
    loop {
        let byte = socket
            .read_u8()
            .await
            .map_err(|source| transport_error(source, Transmission::Completed))?;
        if previous == IAC && byte == SE {
            return Ok(());
        }
        previous = byte;
    }
}

fn transport_error(source: std::io::Error, transmission: Transmission) -> Error {
    Error::Transport {
        transmission,
        source,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn telnet_negotiation_and_command_echo_are_not_response_data() -> Result<()> {
        let (mut client, mut peer) = tokio::io::duplex(256);
        let device = tokio::spawn(async move {
            let mut frame = [0; 9];
            peer.read_exact(&mut frame).await?;
            assert_eq!(&frame, b"V00G0008\r");
            peer.write_all(&[IAC, WILL, 1]).await?;
            let mut refusal = [0; 3];
            peer.read_exact(&mut refusal).await?;
            assert_eq!(refusal, [IAC, DONT, 1]);
            peer.write_all(b"V00G0008\r\nP1.2.3\r\n").await?;
            Ok::<_, std::io::Error>(())
        });
        assert_eq!(transaction(&mut client, b"V00G0008\r").await?, b"P1.2.3");
        device
            .await
            .map_err(|error| Error::InvalidArgument(error.to_string()))?
            .map_err(|source| transport_error(source, Transmission::Completed))?;
        Ok(())
    }
}
