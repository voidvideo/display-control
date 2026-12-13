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

#[tokio::test]
async fn acquisition_releases_tcp_before_waiting_to_reconnect() -> TestResult {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let address = listener.local_addr()?;
    let peer = tokio::spawn(async move {
        let (mut first, _) = listener.accept().await?;
        handshake(&mut first).await?;
        let mut command = [0; 6];
        first.read_exact(&mut command).await?;
        assert_eq!(&command, b"?\x89\x01MD\n");
        first
            .write_all(b"\x06\x89\x01MD\n@\x89\x01MDILAFPJ -- XHS3\n")
            .await?;
        eof(&mut first).await?;
        let closed = tokio::time::Instant::now();
        drop(first);
        // A premature connection is a regression even if a permissive peer
        // would accept it. Allow 50 ms for scheduling the observed EOF.
        let (mut second, _) = listener.accept().await?;
        assert!(closed.elapsed() >= Duration::from_millis(700));
        handshake(&mut second).await?;
        second.read_exact(&mut command).await?;
        assert_eq!(&command, b"?\x89\x01PW\n");
        second.write_all(b"\x06\x89\x01PW\n@\x89\x01PW0\n").await?;
        eof(&mut second).await?;
        Ok::<_, io::Error>(())
    });
    let device = JvcProjector::open(address).await?;
    assert_eq!(device.information()?.identity(), "ILAFPJ -- XHS3");
    assert_eq!(
        device.information()?.catalog(),
        display_control::jvc::Catalog::Unknown
    );
    peer.await??;
    Ok(())
}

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
async fn acquisition(listener: &TcpListener) -> io::Result<()> {
    for (command, reply) in [
        (
            &b"?\x89\x01MD\n"[..],
            &b"\x06\x89\x01MD\n@\x89\x01MDILAFPJ -- XHP3\n"[..],
        ),
        (
            &b"?\x89\x01PW\n"[..],
            &b"\x06\x89\x01PW\n@\x89\x01PW1\n"[..],
        ),
        (
            &b"?\x89\x01IFSV\n"[..],
            &b"\x06\x89\x01IF\n@\x89\x01IF030005\n"[..],
        ),
    ] {
        let (mut socket, _) = listener.accept().await?;
        handshake(&mut socket).await?;
        let mut received = vec![0; command.len()];
        socket.read_exact(&mut received).await?;
        assert_eq!(received, command);
        fragmented(&mut socket, reply).await?;
        eof(&mut socket).await?;
    }
    Ok(())
}
#[tokio::test]
async fn commands_use_separate_connections_and_complete_replies() -> TestResult {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let address = listener.local_addr()?;
    let peer = tokio::spawn(async move {
        acquisition(&listener).await?;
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
    let mut device = JvcProjector::open(address).await?;
    assert_eq!(device.information()?.identity(), "ILAFPJ -- XHP3");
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
        let address = listener.local_addr()?;
        let peer = tokio::spawn(async move {
            acquisition(&listener).await?;
            let (mut socket, _) = listener.accept().await?;
            handshake(&mut socket).await?;
            let mut cmd = [0; 6];
            socket.read_exact(&mut cmd).await?;
            socket.write_all(reply).await?;
            socket.shutdown().await?;
            // Rejecting a header can leave unread data; TCP may close with RST.
            let mut byte = [0];
            let closed = socket.read(&mut byte).await;
            assert!(
                matches!(&closed, Ok(0))
                    || matches!(&closed, Err(e) if e.kind() == io::ErrorKind::ConnectionReset)
            );
            Ok::<_, io::Error>(())
        });
        let mut device = JvcProjector::open(address).await?;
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
        let address = listener.local_addr()?;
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
        let result = JvcProjector::open(address).await;
        match token {
            b"PJ_NG" => assert!(matches!(result, Err(Error::DeviceUnavailable))),
            b"PJNAK" => assert!(matches!(result, Err(Error::Authentication))),
            _ => unreachable!(),
        }
        peer.await??;
    }
    Ok(())
}
#[tokio::test]
async fn response_timeout_and_cancellation_close_without_replay() -> TestResult {
    for cancel in [false, true] {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let address = listener.local_addr()?;
        let peer = tokio::spawn(async move {
            acquisition(&listener).await?;
            let (mut socket, _) = listener.accept().await?;
            handshake(&mut socket).await?;
            let mut cmd = [0; 7];
            socket.read_exact(&mut cmd).await?;
            assert_eq!(&cmd, b"!\x89\x01PW1\n");
            eof(&mut socket).await
        });
        let mut device =
            JvcProjector::open_with_timeout(address, Duration::from_millis(100)).await?;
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
    let address = listener.local_addr()?;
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
    let operation = tokio::spawn(async move { JvcProjector::open(address).await });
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

#[tokio::test]
async fn setting_commands_validate_before_io_and_use_catalog_framing() -> TestResult {
    use display_control::jvc::SettingValue;
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let address = listener.local_addr()?;
    let server = tokio::spawn(async move {
        acquisition(&listener).await?;
        for (command, reply) in [
            (&b"!\x89\x01PMPM01\n"[..], &b"\x06\x89\x01PM\n"[..]),
            (
                &b"?\x89\x01PMPM\n"[..],
                &b"\x06\x89\x01PM\n@\x89\x01PM01\n"[..],
            ),
            (&b"!\x89\x01PMCNFFFE\n"[..], &b"\x06\x89\x01PM\n"[..]),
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
    let mut device = JvcProjector::open(address).await?;
    assert!(device
        .set_setting("picture_mode", SettingValue::Choice("invented".into()))
        .await
        .is_err());
    assert!(device
        .set_setting("signal_present", SettingValue::Choice("present".into()))
        .await
        .is_err());
    assert!(device.query_setting("lens_memory_load").await.is_err());
    assert!(device
        .set_setting_verified("lens_memory_load", SettingValue::Choice("1".into()))
        .await
        .is_err());
    let receipt = device
        .set_setting("picture_mode", SettingValue::Choice("cinema".into()))
        .await?;
    assert_eq!(receipt.evidence(), CommandEvidence::Acknowledged);
    assert_eq!(
        device.query_setting("picture_mode").await?,
        SettingValue::Choice("cinema".into())
    );
    assert_eq!(
        device
            .set_setting("contrast", SettingValue::Number(-2))
            .await?
            .evidence(),
        CommandEvidence::Acknowledged
    );
    server.await??;
    Ok(())
}

#[tokio::test]
async fn binary_gamma_preserves_newlines_and_requires_second_ack() -> TestResult {
    use display_control::jvc::{AlignmentChannel, GammaChannel};
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let address = listener.local_addr()?;
    let table = std::array::from_fn::<_, 256, _>(|i| i as u16);
    let expected: Vec<u8> = table.iter().flat_map(|v| v.to_le_bytes()).collect();
    let server = tokio::spawn(async move {
        acquisition(&listener).await?;
        let (mut socket, _) = listener.accept().await?;
        handshake(&mut socket).await?;
        let mut command = [0; 6];
        socket.read_exact(&mut command).await?;
        assert_eq!(&command, b"?\x89\x01GG\n");
        socket.write_all(b"\x06\x89\x01GG\n").await?;
        fragmented(&mut socket, &expected).await?;
        eof(&mut socket).await?;
        socket.shutdown().await?;
        drop(socket);
        let (mut socket, _) = listener.accept().await?;
        handshake(&mut socket).await?;
        socket.read_exact(&mut command).await?;
        assert_eq!(&command, b"!\x89\x01GR\n");
        socket.write_all(b"\x06\x89\x01GR\n").await?;
        let mut data = [0; 512];
        socket.read_exact(&mut data).await?;
        assert_eq!(data.as_slice(), expected);
        socket.write_all(b"\x06\x89\x01GR\n").await?;
        eof(&mut socket).await?;
        Ok::<_, io::Error>(())
    });
    let mut device = JvcProjector::open(address).await?;
    assert!(device
        .set_alignment(AlignmentChannel::Red, &[127; 256])
        .await
        .is_err());
    assert_eq!(device.query_gamma(GammaChannel::Green).await?, table);
    assert_eq!(
        device
            .set_gamma(GammaChannel::Red, &table)
            .await?
            .evidence(),
        CommandEvidence::Acknowledged
    );
    server.await??;
    Ok(())
}

#[tokio::test]
async fn busy_is_distinct_from_authentication_and_never_sends_a_command() -> TestResult {
    for greeting in [true, false] {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let address = listener.local_addr()?;
        let peer = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await?;
            if !greeting {
                socket.write_all(b"PJ_OK").await?;
                let mut auth = [0; 5];
                socket.read_exact(&mut auth).await?;
                assert_eq!(&auth, b"PJREQ");
            }
            socket.write_all(b"PJ_NG").await?;
            eof(&mut socket).await?;
            assert!(
                tokio::time::timeout(Duration::from_millis(50), listener.accept())
                    .await
                    .is_err()
            );
            Ok::<_, io::Error>(())
        });
        assert!(matches!(
            JvcProjector::open(address).await,
            Err(Error::DeviceUnavailable)
        ));
        peer.await??;
    }
    Ok(())
}

#[tokio::test]
async fn unknown_identity_can_verify_shared_settings_without_claiming_a_catalog() -> TestResult {
    use display_control::jvc::{Authentication, Catalog, SettingValue};
    // Literal authentication fixtures from the 2021 ten-byte password contract.
    for (password, auth) in [
        ("12345678", b"PJREQ_12345678\0\0"),
        ("123456789", b"PJREQ_123456789\0"),
        ("1234567890", b"PJREQ_1234567890"),
    ] {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let address = listener.local_addr()?;
        let peer = tokio::spawn(async move {
            for (command, response) in [
                (
                    &b"?\x89\x01MD\n"[..],
                    &b"\x06\x89\x01MD\n@\x89\x01MDILAFPJ -- XHS3\n"[..],
                ),
                (
                    &b"?\x89\x01PW\n"[..],
                    &b"\x06\x89\x01PW\n@\x89\x01PW0\n"[..],
                ),
                (&b"!\x89\x01PMPM0C\n"[..], &b"\x06\x89\x01PM\n"[..]),
                (
                    &b"?\x89\x01PMPM\n"[..],
                    &b"\x06\x89\x01PM\n@\x89\x01PM0C\n"[..],
                ),
                (&b"!\x89\x01PMCN0002\n"[..], &b"\x06\x89\x01PM\n"[..]),
                (
                    &b"?\x89\x01PMCN\n"[..],
                    &b"\x06\x89\x01PM\n@\x89\x01PM0001\n"[..],
                ),
            ] {
                let (mut socket, _) = listener.accept().await?;
                socket.write_all(b"PJ_OK").await?;
                let mut received = [0; 16];
                socket.read_exact(&mut received).await?;
                assert_eq!(&received, auth);
                socket.write_all(b"PJACK").await?;
                let mut received = vec![0; command.len()];
                socket.read_exact(&mut received).await?;
                assert_eq!(received, command);
                fragmented(&mut socket, response).await?;
                eof(&mut socket).await?;
            }
            assert!(
                tokio::time::timeout(Duration::from_secs(1), listener.accept())
                    .await
                    .is_err()
            );
            Ok::<_, io::Error>(())
        });
        let mut device = JvcProjector::open_authenticated(
            address,
            Authentication::padded(password)?,
            Duration::from_secs(1),
        )
        .await?;
        assert_eq!(device.information()?.catalog(), Catalog::Unknown);
        // Ambiguous generation encoding is still an explicit local error.
        assert!(device
            .set_setting("gamma", SettingValue::Choice("custom_1".into()))
            .await
            .is_err());
        let receipt = device
            .set_setting_verified("picture_mode", SettingValue::Choice("user_1".into()))
            .await?;
        assert_eq!(receipt.evidence(), CommandEvidence::Confirmed);
        assert!(
            matches!(device.set_setting_verified("contrast", SettingValue::Number(2)).await,
            Err(Error::VerificationFailed { observed, .. }) if observed == "Number(1)")
        );
        assert!(device.information().is_ok());
        peer.await??;
    }
    Ok(())
}
