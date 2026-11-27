use super::*;
use crate::window_ownership::Error;

#[test]
fn every_window_ownership_error_has_a_localized_message() {
    assert_localized(&[
        Error::LinkedSpaceCannotMove,
        Error::LocalSocket(sheprd_client::Error::Disconnected),
        Error::AmbiguousWorktreeGroup,
        Error::MissingRemoteSession,
        Error::MainWindow,
        Error::InvalidWorktreeKey,
        Error::InvalidSpaceGroup,
        Error::DuplicateWorkspace,
        Error::KeeperMismatch,
        Error::MissingOwner,
        Error::WorkspaceUnavailable,
        Error::WindowIdExhausted,
        Error::WindowLimit,
        Error::WindowUnavailable,
        Error::UnsupportedRoute,
        Error::OwnershipConflict,
        Error::EmptyWorkspaceId,
    ]);
}

#[test]
fn local_socket_failures_keep_their_source() {
    let error = Error::LocalSocket(sheprd_client::Error::Disconnected);
    assert!(std::error::Error::source(&error).is_some());
}
