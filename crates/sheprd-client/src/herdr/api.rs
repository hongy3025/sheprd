//! Read-only requests over an already connected Herdr API stream.

mod error;
mod verified;
pub use error::{Error, Result};
pub use verified::verified_worktree_list;

use crate::Stream;
use serde_json::{Value, json};
use std::{
    io::{self, BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

const REQUEST_ID: &str = "sheprd:worktree.list";
const LEGACY_REQUEST_ID: &str = "cli:worktree:list";
const MAX_RESPONSE: usize = 4 * 1024 * 1024;
const TIMEOUT: Duration = Duration::from_secs(15);

/// Derive the standard API socket beside a standard client socket.
pub fn socket_path(client: &Path) -> Option<PathBuf> {
    let name = client.file_name()?.to_str()?;
    let stem = name.strip_suffix("-client.sock")?;
    (!stem.is_empty()).then(|| client.with_file_name(format!("{stem}.sock")))
}

/// Send one `worktree.list` request and retain its complete response envelope.
///
/// The caller supplies a connected stream and is responsible for running this
/// blocking operation away from the UI. The deadline bounds the entire exchange,
/// including a peer that sends its response one byte at a time.
pub fn worktree_list(stream: &mut Stream, params: &Value) -> Result<Value> {
    let mut stream = DeadlineStream {
        stream,
        deadline: Instant::now() + TIMEOUT,
    };
    exchange(&mut stream, params)
}

/// Read the response to `herdr worktree list --json` on an existing stream.
pub fn legacy_worktree_list(stream: &mut Stream) -> Result<Value> {
    let mut stream = DeadlineStream {
        stream,
        deadline: Instant::now() + TIMEOUT,
    };
    read_response(&mut stream, LEGACY_REQUEST_ID)
}

struct DeadlineStream<'a> {
    stream: &'a mut Stream,
    deadline: Instant,
}

impl DeadlineStream<'_> {
    fn remaining(&self) -> io::Result<Duration> {
        self.deadline
            .checked_duration_since(Instant::now())
            .filter(|remaining| !remaining.is_zero())
            .ok_or_else(|| io::Error::from(io::ErrorKind::TimedOut))
    }
}

impl Read for DeadlineStream<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let remaining = self.remaining()?;
        self.stream.set_read_timeout(Some(remaining))?;
        self.stream.read(buf)
    }
}

impl Write for DeadlineStream<'_> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let remaining = self.remaining()?;
        self.stream.set_write_timeout(Some(remaining))?;
        self.stream.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        let remaining = self.remaining()?;
        self.stream.set_write_timeout(Some(remaining))?;
        self.stream.flush()
    }
}

fn exchange(stream: &mut (impl Read + Write), params: &Value) -> Result<Value> {
    let request = json!({"id": REQUEST_ID, "method": "worktree.list", "params": params});
    let mut bytes = serde_json::to_vec(&request).map_err(Error::Encode)?;
    bytes.push(b'\n');
    stream.write_all(&bytes)?;
    stream.flush()?;

    read_response(stream, REQUEST_ID)
}

fn read_response(stream: &mut impl Read, expected_id: &str) -> Result<Value> {
    let mut response = Vec::new();
    BufReader::new(stream.take(MAX_RESPONSE as u64)).read_until(b'\n', &mut response)?;
    if response.last() != Some(&b'\n') {
        return Err(if response.len() == MAX_RESPONSE {
            Error::ResponseTooLarge
        } else {
            Error::Truncated
        });
    }
    let answer: Value = serde_json::from_slice(&response).map_err(Error::InvalidJson)?;
    if answer.get("id").and_then(Value::as_str) != Some(expected_id) {
        return Err(Error::MismatchedId);
    }
    match (answer.get("result"), answer.get("error")) {
        (Some(_), None) => Ok(answer),
        (None, Some(error)) if error.is_object() => Err(Error::Remote(error.clone())),
        _ => Err(Error::InvalidResponse),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests;
