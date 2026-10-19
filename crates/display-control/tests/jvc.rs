#![cfg(feature = "tcp")]
use display_control::{
    jvc::JvcProjector, CommandEvidence, DisplayBackend, Error, PowerState, PowerTarget,
    Transmission,
};
use std::{io, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
};
type TestResult = Result<(), Box<dyn std::error::Error>>;
async fn fragmented(socket: &mut TcpStream, bytes: &[u8]) -> io::Result<()> {
    for byte in bytes {
        socket.write_all(&[*byte]).await?;
        tokio::task::yield_now().await;
    }
    Ok(())
}
async fn handshake(socket: &mut TcpStream) -> io::Result<()> {
    fragmented(socket, b"PJ_OK").await?;
    let mut request = [0; 5];
    socket.read_exact(&mut request).await?;
    assert_eq!(&request, b"PJREQ");
    fragmented(socket, b"PJACK").await
}
async fn eof(socket: &mut TcpStream) -> io::Result<()> {
    let mut byte = [0];
    assert_eq!(
        tokio::time::timeout(Duration::from_secs(2), socket.read(&mut byte)).await??,
        0
    );
    Ok(())
}
#[tokio::test]
async fn commands_use_separate_connections_and_complete_replies() -> TestResult {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let mut device = JvcProjector::new(listener.local_addr()?);
    let peer = tokio::spawn(async move {
        for (command, reply) in [
            (
                &b"?\x89\x01PW\n"[..],
                &b"\x06\x89\x01PW\n@\x89\x01PW1\n"[..],
            ),
            (&b"!\x89\x01PW0\n"[..], &b"\x06\x89\x01PW\n"[..]),
            (&b"!\x89\x01PW1\n"[..], &b"\x06\x89\x01PW\n"[..]),
        ] {
            let (mut socket, _) = listener.accept().await?;
            handshake(&mut socket).await?;
            let mut received = vec![0; command.len()];
            socket.read_exact(&mut received).await?;
            assert_eq!(received, command);
            fragmented(&mut socket, reply).await?;
            eof(&mut socket).await?;
        }
        Ok::<_, io::Error>(())
    });
    assert_eq!(device.query_power_state().await?, PowerState::On);
    assert_eq!(
        device.set_power(PowerTarget::Standby).await?.evidence(),
        CommandEvidence::Acknowledged
    );
    assert_eq!(
        device.set_power(PowerTarget::On).await?.evidence(),
        CommandEvidence::Acknowledged
    );
    peer.await??;
    device.close().await?;
    assert!(matches!(
        device.query_power_state().await,
        Err(Error::InvalidSession)
    ));
    Ok(())
}
#[tokio::test]
async fn invalid_frames_unknown_values_and_truncation_are_errors() -> TestResult {
    for (reply, expected) in [
        (&b"\x06\x89\x01IP\n"[..], "malformed"),
        (&b"\x06\x89\x01PW\n@\x89\x01PW3\n"[..], "unknown"),
        (&b"\x06\x89\x01PW\n@\x89\x01IP1\n"[..], "malformed"),
        (&b"\x06\x89"[..], "transport"),
    ] {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let mut device = JvcProjector::new(listener.local_addr()?);
        let peer = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await?;
            handshake(&mut socket).await?;
            let mut cmd = [0; 6];
            socket.read_exact(&mut cmd).await?;
            socket.write_all(reply).await?;
            socket.shutdown().await?;
            eof(&mut socket).await
        });
        let error = device.query_power_state().await;
        assert!(matches!(
            (expected, error),
            ("malformed", Err(Error::MalformedResponse { .. }))
                | ("unknown", Err(Error::UnknownProtocolValue { value: 51 }))
                | (
                    "transport",
                    Err(Error::Transport {
                        transmission: Transmission::Completed,
                        ..
                    })
                )
        ));
        assert!(matches!(
            device.query_power_state().await,
            Err(Error::InvalidSession)
        ));
        peer.await??;
    }
    Ok(())
}
#[tokio::test]
async fn authentication_rejection_closes_without_command() -> TestResult {
    for token in [b"PJ_NG", b"PJNAK"] {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let mut device = JvcProjector::new(listener.local_addr()?);
        let peer = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await?;
            if token == b"PJNAK" {
                socket.write_all(b"PJ_OK").await?;
                let mut req = [0; 5];
                socket.read_exact(&mut req).await?;
                assert_eq!(&req, b"PJREQ");
            }
            socket.write_all(token).await?;
            eof(&mut socket).await
        });
        assert!(matches!(
            device.query_power_state().await,
            Err(Error::Authentication)
        ));
        peer.await??;
    }
    Ok(())
}
#[tokio::test]
async fn response_timeout_and_cancellation_close_without_replay() -> TestResult {
    for cancel in [false, true] {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let mut device =
            JvcProjector::new(listener.local_addr()?).with_timeout(Duration::from_millis(100))?;
        let peer = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await?;
            handshake(&mut socket).await?;
            let mut cmd = [0; 7];
            socket.read_exact(&mut cmd).await?;
            assert_eq!(&cmd, b"!\x89\x01PW1\n");
            eof(&mut socket).await
        });
        if cancel {
            assert!(tokio::time::timeout(
                Duration::from_millis(50),
                device.set_power(PowerTarget::On)
            )
            .await
            .is_err());
        } else {
            assert!(matches!(
                device.set_power(PowerTarget::On).await,
                Err(Error::Timeout {
                    transmission: Transmission::Completed
                })
            ));
        }
        assert!(matches!(
            device.query_power_state().await,
            Err(Error::InvalidSession)
        ));
        peer.await??;
    }
    Ok(())
}
#[tokio::test(start_paused = true)]
async fn authentication_has_a_deadline() -> TestResult {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let mut device = JvcProjector::new(listener.local_addr()?);
    let (ready_tx, ready_rx) = tokio::sync::oneshot::channel();
    let peer = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await?;
        socket.write_all(b"PJ_OK").await?;
        let mut req = [0; 5];
        socket.read_exact(&mut req).await?;
        let _ = ready_tx.send(());
        let mut byte = [0];
        assert_eq!(socket.read(&mut byte).await?, 0);
        Ok::<_, io::Error>(())
    });
    let operation = tokio::spawn(async move { device.query_power_state().await });
    ready_rx.await?;
    tokio::time::advance(Duration::from_secs(5)).await;
    assert!(matches!(
        operation.await?,
        Err(Error::Timeout {
            transmission: Transmission::NotAttempted
        })
    ));
    peer.await??;
    Ok(())
}
