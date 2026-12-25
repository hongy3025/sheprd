//! A bounded, read-only API lookup independent of a client's surface.
use sheprd_client::{ConnectTarget, Stream, herdr::api};
use std::{
    io,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc,
    },
    time::Duration,
};

const MAX_BACKGROUND: usize = 4;
static ACTIVE: AtomicUsize = AtomicUsize::new(0);

#[derive(Debug, thiserror::Error)]
pub(in crate::endpoint) enum Error {
    #[error(transparent)]
    Client(#[from] sheprd_client::Error),
    #[error(transparent)]
    Api(#[from] api::Error),
    #[error("worktree API I/O failed: {0}")]
    Io(#[from] io::Error),
    #[error("the client socket has no known API socket")]
    UnknownSocket,
    #[error("the worktree API worker stopped before answering")]
    WorkerStopped,
}

pub(in crate::endpoint) type Result<T, E = Error> = std::result::Result<T, E>;

struct Permit;

impl Permit {
    fn acquire() -> io::Result<Self> {
        ACTIVE
            .try_update(Ordering::AcqRel, Ordering::Acquire, |active| {
                (active < MAX_BACKGROUND).then_some(active + 1)
            })
            .map(|_| Self)
            .map_err(|_| io::Error::from(io::ErrorKind::WouldBlock))
    }
}

impl Drop for Permit {
    fn drop(&mut self) {
        ACTIVE.fetch_sub(1, Ordering::AcqRel);
    }
}

pub(in crate::endpoint) struct Background {
    result: mpsc::Receiver<Result<serde_json::Value>>,
    stop: Arc<AtomicBool>,
}

impl Background {
    pub(in crate::endpoint) fn start(
        target: ConnectTarget,
        params: serde_json::Value,
        boot: String,
        api_socket: Option<std::path::PathBuf>,
    ) -> io::Result<Self> {
        let permit = Permit::acquire()?;
        let (sender, result) = mpsc::sync_channel(1);
        let stop = Arc::new(AtomicBool::new(false));
        let cancelled = stop.clone();
        std::thread::Builder::new()
            .name("herdr-worktree-paths".into())
            .spawn(move || {
                let _permit = permit;
                let _ = sender.send(retry_busy(
                    &cancelled,
                    || query(&target, &params, &boot, api_socket.as_deref(), &cancelled),
                    std::thread::sleep,
                ));
            })?;
        Ok(Self { result, stop })
    }

    pub(super) fn try_result(&self) -> Option<Result<serde_json::Value>> {
        match self.result.try_recv() {
            Ok(result) => Some(result),
            Err(mpsc::TryRecvError::Empty) => None,
            Err(mpsc::TryRecvError::Disconnected) => Some(Err(Error::WorkerStopped)),
        }
    }
}

impl Drop for Background {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
    }
}

/// Herdr explicitly asks callers to retry this read-only request when its
/// worktree discovery slots are full. Other errors wait for surface activation.
fn retry_busy(
    stop: &AtomicBool,
    mut request: impl FnMut() -> Result<serde_json::Value>,
    mut pause: impl FnMut(Duration),
) -> Result<serde_json::Value> {
    let mut retries = 0;
    loop {
        match request() {
            Err(error)
                if matches!(&error, Error::Api(api::Error::Remote(body))
                    if body.get("code").and_then(serde_json::Value::as_str) == Some("worktree_busy"))
                    && retries < 2
                    && !stop.load(Ordering::Acquire) =>
            {
                pause(Duration::from_millis(200 << retries));
                if stop.load(Ordering::Acquire) {
                    return Err(error);
                }
                retries += 1;
            }
            result => return result,
        }
    }
}

fn conventional_api_socket(
    target: &ConnectTarget,
    client: &std::path::Path,
    has_client_override: bool,
) -> Option<std::path::PathBuf> {
    match target {
        ConnectTarget::Socket(_) => None,
        ConnectTarget::Local if has_client_override => None,
        _ => api::socket_path(client),
    }
}

fn query(
    target: &ConnectTarget,
    params: &serde_json::Value,
    boot: &str,
    api_socket: Option<&std::path::Path>,
    stop: &AtomicBool,
) -> Result<serde_json::Value> {
    match target {
        ConnectTarget::Wsl { distro, session } => {
            let mut bridge = sheprd_client::wsl_api_bridge(distro, session)?;
            match api::worktree_list(bridge.stream_mut(), params) {
                Err(api::Error::Truncated) => {
                    drop(bridge);
                    let mut bridge =
                        sheprd_client::ssh::wsl_legacy_worktree(distro, session, params, stop)?;
                    Ok(api::legacy_worktree_list(bridge.stream_mut())?)
                }
                Err(api::Error::Io(error))
                    if matches!(
                        error.kind(),
                        io::ErrorKind::BrokenPipe | io::ErrorKind::UnexpectedEof
                    ) =>
                {
                    drop(bridge);
                    let mut bridge =
                        sheprd_client::ssh::wsl_legacy_worktree(distro, session, params, stop)?;
                    Ok(api::legacy_worktree_list(bridge.stream_mut())?)
                }
                result => Ok(result?),
            }
        }
        ConnectTarget::Ssh { target, session } => {
            match sheprd_client::ssh_api_bridge(target, session, stop) {
                Ok(mut bridge) => Ok(api::worktree_list(bridge.stream_mut(), params)?),
                Err(sheprd_client::Error::Ssh(sheprd_client::ssh::Error::Refused(
                    sheprd_client::ssh::SshFailure::HerdrMissing,
                ))) => {
                    let mut bridge =
                        sheprd_client::ssh::ssh_legacy_worktree(target, session, params, stop)?;
                    Ok(api::legacy_worktree_list(bridge.stream_mut())?)
                }
                Err(error) => Err(error.into()),
            }
        }
        #[cfg(feature = "cloud")]
        ConnectTarget::Cloud {
            provider,
            account,
            id,
            session,
            ..
        } => {
            let result =
                crate::cloud::with_command(*provider, account, id, stop, |command| -> Result<_> {
                    let mut bridge = sheprd_client::command_api_bridge(command, session, stop)?;
                    Ok(api::worktree_list(bridge.stream_mut(), params)?)
                })?;
            match result {
                Err(Error::Client(sheprd_client::Error::Ssh(
                    sheprd_client::ssh::Error::Refused(
                        sheprd_client::ssh::SshFailure::HerdrMissing,
                    ),
                ))) => crate::cloud::with_command(
                    *provider,
                    account,
                    id,
                    stop,
                    |command| -> Result<_> {
                        let mut bridge = sheprd_client::ssh::command_legacy_worktree(
                            command, session, params, stop,
                        )?;
                        Ok(api::legacy_worktree_list(bridge.stream_mut())?)
                    },
                )?,
                result => result,
            }
        }
        ConnectTarget::Local | ConnectTarget::Session { .. } | ConnectTarget::Socket(_) => {
            let client = target.socket_path()?;
            let environment_api = matches!(target, ConnectTarget::Local)
                .then(|| sheprd_client::local_var("HERDR_SOCKET_PATH"))
                .flatten()
                .map(std::path::PathBuf::from);
            if let Some(socket) = api_socket.or(environment_api.as_deref()) {
                return Ok(api::verified_worktree_list(
                    &client, socket, boot, params, stop,
                )?);
            }
            let socket = conventional_api_socket(
                target,
                &client,
                matches!(target, ConnectTarget::Local)
                    && sheprd_client::local_var("HERDR_CLIENT_SOCKET_PATH").is_some(),
            )
            .ok_or(Error::UnknownSocket)?;
            let mut stream = Stream::connect(socket)?;
            Ok(api::worktree_list(&mut stream, params)?)
        }
    }
}

#[cfg(test)]
mod tests;
