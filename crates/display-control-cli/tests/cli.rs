use std::process::Command;

#[test]
fn catalog_is_implemented() -> Result<(), Box<dyn std::error::Error>> {
    let output = Command::new(env!("CARGO_BIN_EXE_display-control"))
        .arg("backends")
        .output()?;
    assert!(output.status.success());
    let value: serde_json::Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(value[0]["id"], "jvc");
    assert_eq!(value[0]["status"], "implemented");
    Ok(())
}

#[test]
fn unknown_command_fails() -> Result<(), Box<dyn std::error::Error>> {
    let output = Command::new(env!("CARGO_BIN_EXE_display-control"))
        .arg("power-on")
        .output()?;
    assert!(!output.status.success());
    Ok(())
}

#[test]
fn query_uses_tcp_and_outputs_json() -> Result<(), Box<dyn std::error::Error>> {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
    let address = listener.local_addr()?;
    let peer = std::thread::spawn(move || -> std::io::Result<()> {
        for (request, response) in [
            (
                &b"?\x89\x01MD\n"[..],
                &b"\x06\x89\x01MD\n@\x89\x01MDILAFPJ -- XHP3\n"[..],
            ),
            (
                &b"?\x89\x01PW\n"[..],
                &b"\x06\x89\x01PW\n@\x89\x01PW0\n"[..],
            ),
        ] {
            let (mut socket, _) = listener.accept()?;
            socket.set_read_timeout(Some(std::time::Duration::from_secs(3)))?;
            socket.write_all(b"PJ_OK")?;
            let mut auth = [0; 5];
            socket.read_exact(&mut auth)?;
            assert_eq!(&auth, b"PJREQ");
            socket.write_all(b"PJACK")?;
            let mut cmd = vec![0; request.len()];
            socket.read_exact(&mut cmd)?;
            assert_eq!(cmd, request);
            socket.write_all(response)?;
            let mut byte = [0];
            assert_eq!(socket.read(&mut byte)?, 0);
        }
        let (mut socket, _) = listener.accept()?;
        socket.set_read_timeout(Some(std::time::Duration::from_secs(3)))?;
        socket.write_all(b"PJ_OK")?;
        let mut auth = [0; 5];
        socket.read_exact(&mut auth)?;
        assert_eq!(&auth, b"PJREQ");
        socket.write_all(b"PJACK")?;
        let mut query = [0; 6];
        socket.read_exact(&mut query)?;
        assert_eq!(&query, b"?\x89\x01PW\n");
        socket.write_all(b"\x06\x89\x01PW\n@\x89\x01PW0\n")?;
        let mut byte = [0];
        assert_eq!(socket.read(&mut byte)?, 0);
        Ok(())
    });
    let output = Command::new(env!("CARGO_BIN_EXE_display-control"))
        .args(["jvc", "--address", &address.to_string(), "power-state"])
        .output()?;
    assert!(output.status.success(), "{:?}", output.stderr);
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&output.stdout)?,
        "standby"
    );
    peer.join().map_err(|_| "peer panicked")??;
    Ok(())
}

#[test]
fn verified_setting_reports_confirmation_for_unknown_identity(
) -> Result<(), Box<dyn std::error::Error>> {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
    let address = listener.local_addr()?;
    let peer = std::thread::spawn(move || -> std::io::Result<()> {
        for (command, reply) in [
            (
                &b"?\x89\x01MD\n"[..],
                &b"\x06\x89\x01MD\n@\x89\x01MDILAFPJ -- XHS3\n"[..],
            ),
            (
                &b"?\x89\x01PW\n"[..],
                &b"\x06\x89\x01PW\n@\x89\x01PW0\n"[..],
            ),
            (&b"!\x89\x01PMCN0002\n"[..], &b"\x06\x89\x01PM\n"[..]),
            (
                &b"?\x89\x01PMCN\n"[..],
                &b"\x06\x89\x01PM\n@\x89\x01PM0002\n"[..],
            ),
        ] {
            let (mut socket, _) = listener.accept()?;
            socket.set_read_timeout(Some(std::time::Duration::from_secs(3)))?;
            socket.write_all(b"PJ_OK")?;
            let mut auth = [0; 5];
            socket.read_exact(&mut auth)?;
            assert_eq!(&auth, b"PJREQ");
            socket.write_all(b"PJACK")?;
            let mut received = vec![0; command.len()];
            socket.read_exact(&mut received)?;
            assert_eq!(received, command);
            socket.write_all(reply)?;
            let mut end = [0];
            assert_eq!(socket.read(&mut end)?, 0);
        }
        Ok(())
    });
    let output = Command::new(env!("CARGO_BIN_EXE_display-control"))
        .args([
            "jvc",
            "--address",
            &address.to_string(),
            "set-number",
            "contrast",
            "2",
            "--verify",
        ])
        .output()?;
    assert!(output.status.success(), "{:?}", output.stderr);
    let value: serde_json::Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(value["evidence"], "confirmed");
    peer.join().map_err(|_| "peer panicked")??;
    Ok(())
}
