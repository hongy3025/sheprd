use super::*;
use crate::protocol::{
    ClientMessage, MAX_FRAME_SIZE, ServerMessage, endpoint::*, read_message, write_message,
};
use serde_json::json;
use std::{
    io::{BufRead, BufReader, Read, Write},
    path::PathBuf,
    sync::mpsc,
    thread,
};

#[cfg(unix)]
type Listener = std::os::unix::net::UnixListener;
#[cfg(unix)]
type Socket = std::os::unix::net::UnixStream;
#[cfg(windows)]
type Listener = interprocess::local_socket::Listener;
#[cfg(windows)]
type Socket = interprocess::local_socket::Stream;

const WELCOME: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../sheprd-protocol/tests/fixtures/endpoint-welcome-v1.json"
));
const SNAPSHOT: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../sheprd-protocol/tests/fixtures/endpoint-snapshot-v1.json"
));

#[cfg(unix)]
fn listen(path: &Path) -> Listener {
    Listener::bind(path).unwrap()
}

#[cfg(windows)]
fn listen(path: &Path) -> Listener {
    use interprocess::local_socket::{GenericNamespaced, ListenerOptions, ToNsName};
    let name = path
        .to_string_lossy()
        .into_owned()
        .to_ns_name::<GenericNamespaced>()
        .unwrap();
    ListenerOptions::new().name(name).create_sync().unwrap()
}

#[cfg(unix)]
fn accept(listener: &Listener) -> Socket {
    listener.accept().unwrap().0
}

#[cfg(windows)]
fn accept(listener: &Listener) -> Socket {
    use interprocess::local_socket::traits::Listener as _;
    listener.accept().unwrap()
}

fn paths() -> (tempfile::TempDir, PathBuf, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let client = dir.path().join("unrelated-client-name");
    let api = dir.path().join("actual-api-name");
    (dir, client, api)
}

fn start_client(listener: Listener) -> (mpsc::Sender<()>, thread::JoinHandle<()>) {
    let (release, wait) = mpsc::channel();
    let thread = thread::spawn(move || {
        let mut stream = accept(&listener);
        let hello: ClientMessage = read_message(&mut stream, MAX_FRAME_SIZE).unwrap();
        let ClientMessage::EndpointControl { data, .. } = hello else {
            panic!("expected client hello");
        };
        let hello: EndpointClientHello = serde_json::from_str(&data).unwrap();
        assert!(!hello.surface_active);
        let mut welcome: Value = serde_json::from_str(WELCOME).unwrap();
        welcome["methods"] = json!(["client_shell.surface.set"]);
        welcome["capabilities"] = json!([
            "surface_interest",
            "presentation_effects_fence",
            "health_check"
        ]);
        for (kind, data) in [
            (ENDPOINT_WELCOME_KIND, welcome.to_string()),
            (ENDPOINT_SNAPSHOT_KIND, SNAPSHOT.to_owned()),
        ] {
            write_message(
                &mut stream,
                &ServerMessage::EndpointControl {
                    kind: kind.into(),
                    data,
                },
                MAX_FRAME_SIZE,
            )
            .unwrap();
        }
        let _ = wait.recv_timeout(Duration::from_secs(30));
    });
    (release, thread)
}

fn start_api(listener: Listener, expect_request: bool) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        let mut stream = accept(&listener);
        let mut line = String::new();
        BufReader::new(&mut stream).read_line(&mut line).unwrap();
        if expect_request {
            let request: Value = serde_json::from_str(&line).unwrap();
            assert_eq!(request["method"], "worktree.list");
            assert_eq!(request["params"]["workspace_id"], "w4");
            let response = json!({
                "id": request["id"],
                "result": {"worktrees": [{"path": "/repo/actual", "open_workspace_id": "w4"}]}
            });
            writeln!(stream, "{response}").unwrap();
            stream.flush().unwrap();
        } else {
            assert!(line.is_empty(), "an unverified API received a request");
        }
    })
}

#[test]
fn explicitly_paired_nonstandard_sockets_query_the_matching_inactive_daemon() {
    let (_dir, client, api) = paths();
    let (release, client_thread) = start_client(listen(&client));
    let api_thread = start_api(listen(&api), true);
    let response = verified_worktree_list(
        &client,
        &api,
        "boot-v1",
        &json!({"workspace_id": "w4"}),
        &AtomicBool::new(false),
    )
    .unwrap();
    assert_eq!(response["result"]["worktrees"][0]["path"], "/repo/actual");
    release.send(()).unwrap();
    client_thread.join().unwrap();
    api_thread.join().unwrap();
}

#[test]
fn stale_boot_does_not_send_an_api_request() {
    let (_dir, client, api) = paths();
    let (release, client_thread) = start_client(listen(&client));
    let api_thread = start_api(listen(&api), false);
    let result = verified_worktree_list(
        &client,
        &api,
        "earlier-boot",
        &json!({"workspace_id": "w4"}),
        &AtomicBool::new(false),
    );
    assert!(matches!(result, Err(Error::DifferentBoot)));
    release.send(()).unwrap();
    client_thread.join().unwrap();
    api_thread.join().unwrap();
}

#[test]
fn disconnected_client_does_not_send_an_api_request() {
    let (_dir, client, api) = paths();
    let client_listener = listen(&client);
    let client_thread = thread::spawn(move || {
        let mut stream = accept(&client_listener);
        let _: ClientMessage = read_message(&mut stream, MAX_FRAME_SIZE).unwrap();
    });
    let api_thread = start_api(listen(&api), false);
    let result = verified_worktree_list(
        &client,
        &api,
        "boot-v1",
        &json!({"workspace_id": "w4"}),
        &AtomicBool::new(false),
    );
    assert!(matches!(result, Err(Error::ProbeClosed)));
    client_thread.join().unwrap();
    api_thread.join().unwrap();
}

#[test]
fn unanswered_probe_times_out_without_sending_an_api_request() {
    let (_dir, client, api) = paths();
    let listener = listen(&client);
    let (release, wait) = mpsc::channel();
    let client_thread = thread::spawn(move || {
        let _stream = accept(&listener);
        let _ = wait.recv_timeout(Duration::from_secs(5));
    });
    let api_thread = start_api(listen(&api), false);
    let result = verified_with_timeout(
        &client,
        &api,
        "boot-v1",
        &json!({"workspace_id": "w4"}),
        &AtomicBool::new(false),
        Duration::from_millis(100),
    );
    assert!(matches!(result, Err(Error::ProbeTimeout)));
    release.send(()).unwrap();
    client_thread.join().unwrap();
    api_thread.join().unwrap();
}

#[test]
fn cancellation_prevents_connecting_either_socket() {
    let result = verified_worktree_list(
        Path::new("absent-client"),
        Path::new("absent-api"),
        "boot-v1",
        &json!({"workspace_id": "w4"}),
        &AtomicBool::new(true),
    );
    assert!(matches!(result, Err(Error::Cancelled)));
}

#[test]
fn a_missing_explicit_api_socket_is_not_replaced_by_a_derived_address() {
    let (_dir, client, api) = paths();
    let _listener = listen(&client);
    let result = verified_worktree_list(
        &client,
        &api,
        "boot-v1",
        &json!({"workspace_id": "w4"}),
        &AtomicBool::new(false),
    );
    assert!(matches!(result, Err(Error::Io(_))));
}

const FOREIGN_API: &str = "SHEPRD_TEST_FOREIGN_API";
const READY: &str = "sheprd-foreign-api-ready";
const CLOSED: &str = "sheprd-foreign-api-closed-without-request";

#[test]
fn foreign_api_fixture() {
    let Some(path) = std::env::var_os(FOREIGN_API) else {
        return;
    };
    let listener = listen(Path::new(&path));
    println!("{READY}");
    std::io::stdout().flush().unwrap();
    let mut stream = accept(&listener);
    let mut byte = [0u8; 1];
    assert_eq!(stream.read(&mut byte).unwrap(), 0);
    println!("{CLOSED}");
}

#[test]
fn another_process_is_refused_before_any_api_request() {
    use std::process::Stdio;
    let (_dir, client, api) = paths();
    let _listener = listen(&client);
    let mut command = crate::new_command(std::env::current_exe().unwrap());
    command
        .args([
            "--exact",
            "herdr::api::verified::tests::foreign_api_fixture",
            "--nocapture",
            "--test-threads=1",
        ])
        .env(FOREIGN_API, &api)
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = crate::ssh::ChildGuard(command.spawn().unwrap());
    let output = child.0.stdout.take().unwrap();
    let (messages, receive) = mpsc::channel();
    let reader = thread::spawn(move || {
        for line in BufReader::new(output)
            .lines()
            .map_while(std::result::Result::ok)
        {
            if line.contains(READY) {
                let _ = messages.send(READY);
            }
            if line.contains(CLOSED) {
                let _ = messages.send(CLOSED);
            }
        }
    });
    assert_eq!(
        receive.recv_timeout(Duration::from_secs(10)).unwrap(),
        READY
    );
    let result = verified_worktree_list(
        &client,
        &api,
        "boot-v1",
        &json!({"workspace_id": "w4"}),
        &AtomicBool::new(false),
    );
    assert!(matches!(result, Err(Error::DifferentPeer)));
    assert_eq!(
        receive.recv_timeout(Duration::from_secs(10)).unwrap(),
        CLOSED
    );
    assert!(child.0.wait().unwrap().success());
    reader.join().unwrap();
}
