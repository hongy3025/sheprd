//! Verify an explicitly named API socket against the client's current daemon.
use super::{Error, Result};
use crate::{
    ClientEvent, ConnectOptions, ConnectTarget, connect_with_connector,
    transport::connect_with_peer_pid,
};
use serde_json::Value;
use std::{
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

const SNAPSHOT_TIMEOUT: Duration = Duration::from_secs(10);
const POLL: Duration = Duration::from_millis(50);

/// Query an explicitly named API socket only after proving it shares both
/// the client's server process and the current daemon boot. Blocking.
pub fn verified_worktree_list(
    client_socket: &Path,
    api_socket: &Path,
    boot: &str,
    params: &Value,
    cancelled: &AtomicBool,
) -> Result<Value> {
    verified_with_timeout(
        client_socket,
        api_socket,
        boot,
        params,
        cancelled,
        SNAPSHOT_TIMEOUT,
    )
}

fn verified_with_timeout(
    client_socket: &Path,
    api_socket: &Path,
    boot: &str,
    params: &Value,
    cancelled: &AtomicBool,
    timeout: Duration,
) -> Result<Value> {
    if cancelled.load(Ordering::Acquire) {
        return Err(Error::Cancelled);
    }
    let (client_stream, client_pid) = connect_with_peer_pid(client_socket)?;
    let (mut api_stream, api_pid) = connect_with_peer_pid(api_socket)?;
    if client_pid != api_pid {
        return Err(Error::DifferentPeer);
    }
    let client = connect_with_connector(
        ConnectTarget::Socket(client_socket.to_owned()),
        ConnectOptions::default(),
        false,
        move |_, _| Ok(client_stream),
    )?;
    let deadline = Instant::now() + timeout;
    loop {
        if cancelled.load(Ordering::Acquire) {
            return Err(Error::Cancelled);
        }
        let remaining = deadline
            .checked_duration_since(Instant::now())
            .filter(|remaining| !remaining.is_zero())
            .ok_or(Error::ProbeTimeout)?;
        match client.events.recv_timeout(remaining.min(POLL)) {
            Ok(ClientEvent::Snapshot(snapshot)) if snapshot.boot_id == boot => break,
            Ok(ClientEvent::Snapshot(_)) => return Err(Error::DifferentBoot),
            Ok(ClientEvent::Disconnected { .. })
            | Err(crossbeam_channel::RecvTimeoutError::Disconnected) => {
                return Err(Error::ProbeClosed);
            }
            Ok(_) | Err(crossbeam_channel::RecvTimeoutError::Timeout) => {}
        }
    }
    if cancelled.load(Ordering::Acquire) {
        return Err(Error::Cancelled);
    }
    let result = super::worktree_list(&mut api_stream, params);
    drop(client);
    result
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests;
