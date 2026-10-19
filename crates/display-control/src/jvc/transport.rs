//! One TCP transaction, with no retained socket or automatic replay.
use crate::{
    jvc_codec::{decode_power_response, POWER_ACK},
    Error, PowerState, Result, Transmission,
};
use std::{net::SocketAddr, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    time::timeout,
};

const AUTHENTICATION_DEADLINE: Duration = Duration::from_secs(5);
const COMMAND_SEND_DEADLINE: Duration = Duration::from_secs(5);

pub(super) enum ReplyKind {
    Acknowledgment,
    PowerState,
}

/// The socket is local so every exit, including cancellation, releases it.
pub(super) async fn exchange(
    address: SocketAddr,
    deadline: Duration,
    command: &[u8],
    reply: ReplyKind,
) -> Result<Option<PowerState>> {
    let mut socket = connect(address, deadline).await?;
    authenticate(&mut socket).await?;
    let mut transmission = Transmission::NotAttempted;
    timeout(deadline, async {
        send_command(&mut socket, command, &mut transmission).await?;
        let state = read_reply(&mut socket, reply).await?;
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

async fn read_reply(socket: &mut TcpStream, reply: ReplyKind) -> Result<Option<PowerState>> {
    let mut ack = [0; 6];
    socket
        .read_exact(&mut ack)
        .await
        .map_err(|source| transport_error(source, Transmission::Completed))?;
    if ack != POWER_ACK {
        return Err(malformed("invalid power acknowledgment"));
    }
    match reply {
        ReplyKind::Acknowledgment => Ok(None),
        ReplyKind::PowerState => {
            let mut response = [0; 7];
            socket
                .read_exact(&mut response)
                .await
                .map_err(|source| transport_error(source, Transmission::Completed))?;
            Ok(Some(decode_power_response(response)?))
        }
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
