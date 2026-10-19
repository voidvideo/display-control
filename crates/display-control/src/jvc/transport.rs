//! One TCP transaction, with no retained socket or automatic replay.
use crate::{jvc_codec::Request, Error, Result, Transmission};
use std::{net::SocketAddr, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    time::timeout,
};

const AUTHENTICATION_DEADLINE: Duration = Duration::from_secs(5);
const COMMAND_SEND_DEADLINE: Duration = Duration::from_secs(5);

/// The socket is local so every exit, including cancellation, releases it.
pub(super) async fn exchange(
    address: SocketAddr,
    deadline: Duration,
    request: Request,
) -> Result<Vec<u8>> {
    let mut socket = connect(address, deadline).await?;
    authenticate(&mut socket).await?;
    let mut transmission = Transmission::NotAttempted;
    timeout(deadline, async {
        send_command(&mut socket, request.frame(), &mut transmission).await?;
        let state = read_reply(&mut socket, &request).await?;
        socket
            .shutdown()
            .await
            .map_err(|source| transport_error(source, transmission))?;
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

async fn authenticate(socket: &mut TcpStream) -> Result<()> {
    let transmission = Transmission::NotAttempted;
    // One deadline covers sending PJREQ and receiving PJACK together.
    timeout(AUTHENTICATION_DEADLINE, async {
        socket
            .write_all(b"PJREQ")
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

async fn send_command(
    socket: &mut TcpStream,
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

async fn read_reply(socket: &mut TcpStream, request: &Request) -> Result<Vec<u8>> {
    let code = request.code();
    let mut ack = [0; 6];
    socket
        .read_exact(&mut ack)
        .await
        .map_err(|source| transport_error(source, Transmission::Completed))?;
    if ack != [6, 0x89, 1, code[0], code[1], 10] {
        return Err(malformed("invalid command acknowledgment"));
    }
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
