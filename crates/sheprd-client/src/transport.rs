//! The client's local stream type, matching the endpoint each platform's Herdr
//! daemon actually binds: a filesystem `AF_UNIX` socket on Unix, and a named
//! pipe on Windows, where upstream maps the same socket path string into the
//! NPFS namespace. Discovery, framing, and the session loop stay identical; only
//! the stream underneath differs. On Windows a stream can also be a bridge
//! child's standard streams. Both are pipes driven with overlapped I/O, which
//! gives them the receive and send timeouts a socket has.

#[cfg(unix)]
pub use std::os::unix::net::UnixStream as Stream;

#[cfg(any(target_os = "linux", target_os = "macos"))]
pub(crate) fn connect_with_peer_pid(path: &std::path::Path) -> std::io::Result<(Stream, u32)> {
    use nix::sys::socket::{getsockopt, sockopt};

    let stream = Stream::connect(path)?;
    #[cfg(target_os = "linux")]
    let pid = getsockopt(&stream, sockopt::PeerCredentials)
        .map_err(std::io::Error::from)?
        .pid();
    #[cfg(target_os = "macos")]
    let pid = getsockopt(&stream, sockopt::LocalPeerPid).map_err(std::io::Error::from)?;
    let pid = u32::try_from(pid)
        .ok()
        .filter(|pid| *pid != 0)
        .ok_or_else(|| std::io::Error::from(std::io::ErrorKind::InvalidData))?;
    Ok((stream, pid))
}

#[cfg(all(unix, not(any(target_os = "linux", target_os = "macos"))))]
pub(crate) fn connect_with_peer_pid(_path: &std::path::Path) -> std::io::Result<(Stream, u32)> {
    Err(std::io::ErrorKind::Unsupported.into())
}

#[cfg(all(test, unix))]
pub(crate) use std::os::unix::net::UnixListener as Listener;

#[cfg(windows)]
pub use windows::{Stream, available as pipe_available};

#[cfg(windows)]
pub(crate) use windows::connect_with_peer_pid;

#[cfg(windows)]
mod overlapped;
#[cfg(windows)]
mod windows;

#[cfg(all(test, windows))]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests;
