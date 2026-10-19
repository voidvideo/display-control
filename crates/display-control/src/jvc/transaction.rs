//! Command sequencing shared by TCP and serial, without connection policy.
use super::transport::{malformed, transport_error};
use crate::{jvc_codec::Request, Error, Result, Transmission};
use std::time::Duration;
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    time::timeout,
};

const COMMAND_SEND_DEADLINE: Duration = Duration::from_secs(5);

enum CommandState<'a> {
    Send,
    Acknowledge,
    Response,
    SendBinary(&'a [u8]),
    AcknowledgeBinary,
    ReceiveBinary(usize),
    Complete(Vec<u8>),
}

pub(super) async fn transaction<S: AsyncRead + AsyncWrite + Unpin>(
    socket: &mut S,
    deadline: Duration,
    request: &Request,
) -> Result<Vec<u8>> {
    let mut transmission = Transmission::NotAttempted;
    timeout(deadline, async {
        let mut state = CommandState::Send;
        loop {
            state = match state {
                CommandState::Send => {
                    send_command(socket, &request.frame(), &mut transmission).await?;
                    CommandState::Acknowledge
                }
                CommandState::Acknowledge => {
                    read_ack(socket, request.code()).await?;
                    match request {
                        Request::Binary {
                            payload: Some(data),
                            ..
                        } => CommandState::SendBinary(data),
                        Request::Binary {
                            payload: None,
                            length,
                            ..
                        } => CommandState::ReceiveBinary(*length),
                        Request::Power
                        | Request::SetPower(_)
                        | Request::Identity
                        | Request::Firmware
                        | Request::Command { .. } => CommandState::Response,
                    }
                }
                CommandState::Response => {
                    CommandState::Complete(read_reply(socket, request).await?)
                }
                CommandState::SendBinary(data) => {
                    send_command(socket, data, &mut transmission).await?;
                    CommandState::AcknowledgeBinary
                }
                CommandState::AcknowledgeBinary => {
                    read_ack(socket, request.code()).await?;
                    CommandState::Complete(Vec::new())
                }
                CommandState::ReceiveBinary(length) => {
                    let mut data = vec![0; length];
                    socket
                        .read_exact(&mut data)
                        .await
                        .map_err(|e| transport_error(e, Transmission::Completed))?;
                    CommandState::Complete(data)
                }
                CommandState::Complete(response) => return Ok(response),
            };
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

    // These peers use literal wire bytes, independent of the request encoder.
    #[tokio::test]
    async fn rejected_header_ack_never_sends_binary_payload(
    ) -> std::result::Result<(), Box<dyn std::error::Error>> {
        let (mut client, mut peer) = tokio::io::duplex(1024);
        let device = tokio::spawn(async move {
            let mut frame = [0; 6];
            peer.read_exact(&mut frame).await?;
            assert_eq!(&frame, b"!\x89\x01GR\n");
            peer.write_all(b"\x06\x89\x01GG\n").await?;
            let mut remaining = Vec::new();
            peer.read_to_end(&mut remaining).await?;
            assert!(remaining.is_empty(), "payload/replay after wrong ACK");
            Ok::<_, std::io::Error>(())
        });
        let result = transaction(
            &mut client,
            Duration::from_secs(1),
            &Request::Binary {
                code: *b"GR",
                payload: Some(vec![0x55; 512]),
                length: 512,
            },
        )
        .await;
        assert!(matches!(result, Err(Error::MalformedResponse { .. })));
        drop(client);
        device.await??;
        Ok(())
    }

    #[tokio::test(start_paused = true)]
    async fn binary_write_remains_pending_until_second_ack_and_never_replays(
    ) -> std::result::Result<(), Box<dyn std::error::Error>> {
        let (mut client, mut peer) = tokio::io::duplex(1024);
        let device = tokio::spawn(async move {
            let mut frame = [0; 6];
            peer.read_exact(&mut frame).await?;
            assert_eq!(&frame, b"!\x89\x01GR\n");
            // No binary data may precede the first acknowledgment.
            let mut byte = [0];
            assert!(timeout(Duration::from_millis(10), peer.read(&mut byte))
                .await
                .is_err());
            peer.write_all(b"\x06\x89\x01GR\n").await?;
            let mut payload = [0; 512];
            peer.read_exact(&mut payload).await?;
            assert_eq!(payload, [0x55; 512]);
            // Withhold final ACK. The caller must fail, not declare success or resend.
            let mut remaining = Vec::new();
            peer.read_to_end(&mut remaining).await?;
            assert!(remaining.is_empty());
            Ok::<_, std::io::Error>(())
        });
        let result = transaction(
            &mut client,
            Duration::from_secs(1),
            &Request::Binary {
                code: *b"GR",
                payload: Some(vec![0x55; 512]),
                length: 512,
            },
        )
        .await;
        assert!(matches!(
            result,
            Err(Error::Timeout {
                transmission: Transmission::Completed
            })
        ));
        drop(client);
        device.await??;
        Ok(())
    }
}
