use super::*;
use serde_json::json;
use std::io::{self, Cursor, Read, Write};

struct Connection {
    response: Cursor<Vec<u8>>,
    request: Vec<u8>,
    fail_read: bool,
    fail_write: bool,
}

impl Connection {
    fn new(response: impl Into<Vec<u8>>) -> Self {
        Self {
            response: Cursor::new(response.into()),
            request: Vec::new(),
            fail_read: false,
            fail_write: false,
        }
    }
}

impl Read for Connection {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.fail_read {
            return Err(io::ErrorKind::BrokenPipe.into());
        }
        self.response.read(buf)
    }
}

impl Write for Connection {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if self.fail_write {
            return Err(io::ErrorKind::BrokenPipe.into());
        }
        self.request.extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn preserves_success_envelope_and_sends_one_correlated_request() {
    let mut io = Connection::new(
        br#"{"id":"sheprd:worktree.list","result":{"worktrees":[]}}
"#
        .to_vec(),
    );
    let params = json!({"path": "/repo"});
    let answer = exchange(&mut io, &params).unwrap();
    assert_eq!(
        answer,
        json!({"id":"sheprd:worktree.list","result":{"worktrees":[]}})
    );
    assert_eq!(io.request.last(), Some(&b'\n'));
    let request: Value = serde_json::from_slice(&io.request).unwrap();
    assert_eq!(
        request,
        json!({"id":"sheprd:worktree.list","method":"worktree.list","params":{"path":"/repo"}})
    );
}

#[test]
fn legacy_cli_responses_keep_correlation_and_remote_errors() {
    let mut success =
        Cursor::new(b"{\"id\":\"cli:worktree:list\",\"result\":{\"worktrees\":[]}}\n".as_slice());
    assert_eq!(
        read_response(&mut success, LEGACY_REQUEST_ID).unwrap()["result"]["worktrees"],
        json!([])
    );
    let mut busy = Cursor::new(
        b"{\"id\":\"cli:worktree:list\",\"error\":{\"code\":\"worktree_busy\"}}\n".as_slice(),
    );
    assert!(matches!(
        read_response(&mut busy, LEGACY_REQUEST_ID),
        Err(Error::Remote(error)) if error["code"] == "worktree_busy"
    ));
    let mut unrelated =
        Cursor::new(b"{\"id\":\"other\",\"result\":{\"worktrees\":[]}}\n".as_slice());
    assert!(matches!(
        read_response(&mut unrelated, LEGACY_REQUEST_ID),
        Err(Error::MismatchedId)
    ));
}

#[test]
fn rejects_truncated_or_malformed_responses() {
    for response in [
        br#"{"id":"sheprd:worktree.list","result":{}}"#.as_slice(),
        br#"{"id":"sheprd:worktree.list","result":"#.as_slice(),
    ] {
        assert!(matches!(
            exchange(&mut Connection::new(response), &json!({})),
            Err(Error::Truncated)
        ));
    }
    assert!(matches!(
        exchange(&mut Connection::new(b"{bad}\n".to_vec()), &json!({})),
        Err(Error::InvalidJson(_))
    ));
}

#[test]
fn enforces_response_size_including_newline() {
    let prefix = br#"{"id":"sheprd:worktree.list","result":""#;
    let suffix = b"\"}\n";
    let mut response = prefix.to_vec();
    response.extend(std::iter::repeat_n(
        b'x',
        MAX_RESPONSE - prefix.len() - suffix.len(),
    ));
    response.extend_from_slice(suffix);
    assert!(exchange(&mut Connection::new(response.clone()), &json!({})).is_ok());
    response.insert(prefix.len(), b'x');
    assert!(matches!(
        exchange(&mut Connection::new(response), &json!({})),
        Err(Error::ResponseTooLarge)
    ));
}

#[test]
fn rejects_error_wrong_id_and_invalid_envelopes() {
    let remote = br#"{"id":"sheprd:worktree.list","error":{"code":"busy","message":"busy"}}
"#;
    assert!(
        matches!(exchange(&mut Connection::new(remote.to_vec()), &json!({})), Err(Error::Remote(error)) if error == json!({"code":"busy","message":"busy"}))
    );
    let wrong = br#"{"id":"other","result":{}}
"#;
    assert!(matches!(
        exchange(&mut Connection::new(wrong.to_vec()), &json!({})),
        Err(Error::MismatchedId)
    ));
    for response in [
        br#"{"id":"sheprd:worktree.list"}
"#
        .as_slice(),
        br#"{"id":"sheprd:worktree.list","result":{},"error":{"code":"busy"}}
"#
        .as_slice(),
        br#"{"id":"sheprd:worktree.list","error":null}
"#
        .as_slice(),
    ] {
        assert!(matches!(
            exchange(&mut Connection::new(response), &json!({})),
            Err(Error::InvalidResponse)
        ));
    }
}

#[test]
fn propagates_read_and_write_failures() {
    let mut io = Connection::new(Vec::new());
    io.fail_write = true;
    assert!(matches!(exchange(&mut io, &json!({})), Err(Error::Io(_))));
    let mut io = Connection::new(Vec::new());
    io.fail_read = true;
    assert!(matches!(exchange(&mut io, &json!({})), Err(Error::Io(_))));
}

#[test]
fn derives_only_standard_sibling_socket_names() {
    assert_eq!(
        socket_path(Path::new("/tmp/herdr-client.sock")),
        Some(PathBuf::from("/tmp/herdr.sock"))
    );
    assert_eq!(
        socket_path(Path::new("abc-client.sock")),
        Some(PathBuf::from("abc.sock"))
    );
    for path in [
        "custom.sock",
        "-client.sock",
        "herdr-client.sock.extra",
        "client.sock",
    ] {
        assert_eq!(socket_path(Path::new(path)), None);
    }
}
