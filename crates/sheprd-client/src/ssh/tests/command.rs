use super::*;

#[test]
fn an_application_command_carries_the_same_bridge_handshake() {
    let root = std::env::temp_dir().join(format!("herdr-client-command-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let binary = root.join("herdr");
    crate::test_executable::write(
        &binary,
        r#"#!/bin/sh
if [ "$1" = status ]; then
    printf '%s\n' '{"endpoint_protocol_generation":1,"endpoint_capabilities":["surface_interest","presentation_effects_fence","health_check"]}'
    exit 0
fi
[ "$1" = --session ] && [ "$2" = work ] && [ "$3" = remote-client-bridge ] && [ -z "$4" ] || exit 1
IFS= read -r hello || exit 1
printf '%s\n' "$hello"
"#,
        0o700,
    )
    .unwrap();
    // Stand in for `coder ssh -- <workspace>`: run the appended remote command.
    let mut command = Command::new("/bin/sh");
    command
        .args(["-c", r#"eval "$1""#, "sh"])
        .env("PATH", &root)
        .env("HOME", &root);
    let Bridge { mut stream, child } =
        connect_command(command, "work", &AtomicBool::new(false)).unwrap();
    stream.write_all(b"hello\n").unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    let mut response = [0; 6];
    stream.read_exact(&mut response).unwrap();
    assert_eq!(&response, b"hello\n");
    drop(child);
    std::fs::remove_dir_all(root).unwrap();
    assert!(matches!(
        connect_command(Command::new("true"), "../bad", &AtomicBool::new(false)),
        Err(crate::Error::InvalidSession)
    ));
}

#[test]
fn api_bridge_discovers_capability_and_preserves_first_message() {
    let root = std::env::temp_dir().join(format!(
        "herdr-api-command-{}-quoted ' path",
        std::process::id()
    ));
    std::fs::create_dir(&root).unwrap();
    crate::test_executable::write(
        &root.join("herdr"),
        r#"#!/bin/sh
[ "$1" = --session ] && [ "$2" = work ] && [ "$3" = remote-api-bridge ] || exit 1
if [ "$4" = --check ]; then printf '%s\n' herdr-api-bridge-v1; exit 0; fi
[ -z "$4" ] || exit 1
IFS= read -r request || exit 1
printf '%s\n' "$request"
"#,
        0o700,
    )
    .unwrap();
    let mut command = Command::new("/bin/sh");
    command
        .args(["-c", r#"eval "$1""#, "sh"])
        .env("PATH", &root)
        .env("HOME", &root);
    let mut bridge = command_api_bridge(command, "work", &AtomicBool::new(false)).unwrap();
    bridge
        .stream_mut()
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    bridge.stream_mut().write_all(b"{\"id\":1}\n").unwrap();
    let mut response = [0; 9];
    bridge.stream_mut().read_exact(&mut response).unwrap();
    assert_eq!(&response, b"{\"id\":1}\n");
    drop(bridge);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn api_bridge_rejects_invalid_sessions_and_cancellation() {
    assert!(matches!(
        command_api_bridge(Command::new("true"), "../bad", &AtomicBool::new(false)),
        Err(crate::Error::InvalidSession)
    ));
    assert!(matches!(
        command_api_bridge(Command::new("/bin/sh"), "work", &AtomicBool::new(true)),
        Err(crate::Error::Ssh(Error::Cancelled))
    ));
}

#[test]
fn api_bridge_skips_a_candidate_without_the_capability() {
    let root = std::env::temp_dir().join(format!("herdr-api-discovery-{}", std::process::id()));
    let path = root.join("path");
    let bin = root.join(".local/bin");
    std::fs::create_dir_all(&path).unwrap();
    std::fs::create_dir_all(&bin).unwrap();
    crate::test_executable::write(
        &path.join("herdr"),
        "#!/bin/sh\nprintf '%s\\n' wrong-version\n",
        0o700,
    )
    .unwrap();
    crate::test_executable::write(
        &bin.join("herdr"),
        "#!/bin/sh\nif [ \"$4\" = --check ]; then echo herdr-api-bridge-v1; else read line; printf '%s\\n' \"$line\"; fi\n",
        0o700,
    ).unwrap();
    let mut command = Command::new("/bin/sh");
    command
        .args(["-c", r#"eval "$1""#, "sh"])
        .env("PATH", path)
        .env("HOME", &root);
    let mut bridge = command_api_bridge(command, "work", &AtomicBool::new(false)).unwrap();
    bridge
        .stream_mut()
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    bridge.stream_mut().write_all(b"request\n").unwrap();
    let mut response = [0; 8];
    bridge.stream_mut().read_exact(&mut response).unwrap();
    assert_eq!(&response, b"request\n");
    drop(bridge);
    std::fs::remove_dir_all(root).unwrap();
}
