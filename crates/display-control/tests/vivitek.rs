#![cfg(feature = "tcp")]

use display_control::{
    vivitek::{DisplayMode, LightMode, VivitekProjector},
    CommandEvidence, DisplayBackend, Error, PowerState, Result,
};
use std::time::Duration;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
};

type TestResult = std::result::Result<(), Box<dyn std::error::Error>>;

async fn receive_frame(socket: &mut TcpStream) -> std::io::Result<Vec<u8>> {
    let mut frame = Vec::new();
    loop {
        let byte = socket.read_u8().await?;
        frame.push(byte);
        if byte == b'\r' {
            return Ok(frame);
        }
    }
}

async fn serve_exchange(
    listener: &TcpListener,
    expected: &[u8],
    response: &[u8],
) -> std::io::Result<()> {
    let (mut socket, _) = listener.accept().await?;
    assert_eq!(receive_frame(&mut socket).await?, expected);
    for byte in response {
        socket.write_all(&[*byte]).await?;
        tokio::task::yield_now().await;
    }
    let mut end = [0];
    assert_eq!(socket.read(&mut end).await?, 0);
    Ok(())
}

#[tokio::test]
async fn model_controls_use_documented_native_frames() -> TestResult {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let address = listener.local_addr()?;
    let peer = tokio::spawn(async move {
        for (command, response) in [
            (&b"V00G0008\r"[..], &b"P0.95\r"[..]),
            (&b"V00G0007\r"[..], &b"P2\r"[..]),
            (&b"V00S03195\r"[..], &b"P\r"[..]),
            (&b"V00S01086\r"[..], &b"P\r"[..]),
            (&b"V00G0101\r"[..], &b"P42\r"[..]),
        ] {
            serve_exchange(&listener, command, response).await?;
        }
        Ok::<_, std::io::Error>(())
    });

    let mut projector = VivitekProjector::open(address).await?;
    assert_eq!(projector.information()?.model(), "DH4665Z-BK");
    assert_eq!(projector.information()?.firmware(), "0.95");
    assert_eq!(projector.query_power_state().await?, PowerState::On);
    assert_eq!(
        projector
            .set_light_mode(LightMode::Custom)
            .await?
            .evidence(),
        CommandEvidence::Acknowledged
    );
    assert_eq!(
        projector
            .set_display_mode(DisplayMode::Srgb)
            .await?
            .evidence(),
        CommandEvidence::Acknowledged
    );
    assert_eq!(projector.query_brightness().await?, 42);
    projector.close().await?;
    assert!(matches!(
        projector.query_power_state().await,
        Err(Error::InvalidSession)
    ));
    peer.await??;
    Ok(())
}

#[tokio::test]
async fn invalid_values_do_not_transmit_and_bad_responses_invalidate() -> TestResult {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let address = listener.local_addr()?;
    let peer = tokio::spawn(async move {
        serve_exchange(&listener, b"V00G0008\r", b"P1.0\r").await?;
        serve_exchange(&listener, b"V00G0102\r", b"unexpected\r").await?;
        assert!(
            tokio::time::timeout(Duration::from_millis(100), listener.accept())
                .await
                .is_err()
        );
        Ok::<_, std::io::Error>(())
    });

    let mut projector = VivitekProjector::open(address).await?;
    assert!(matches!(
        projector.set_brightness(101).await,
        Err(Error::InvalidArgument(_))
    ));
    assert!(matches!(
        projector.query_contrast().await,
        Err(Error::MalformedResponse { .. })
    ));
    assert!(matches!(
        projector.query_contrast().await,
        Err(Error::InvalidSession)
    ));
    peer.await??;
    Ok(())
}

#[test]
fn reset_status_is_not_misreported_as_a_different_power_state() -> Result<()> {
    assert!(matches!(
        display_control::vivitek_codec::SystemStatus::Reset.power_state(),
        Err(Error::UnknownProtocolValue { value: 0 })
    ));
    Ok(())
}
