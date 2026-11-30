#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Move the primary Space with its linked Spaces.")]
    LinkedSpaceCannotMove,
    #[error("The selected connection changed or is not ready. Cancel and try again.")]
    LocalSocket(#[source] sheprd_client::Error),
    #[error("Workspace group changed. Dismiss and review the group again.")]
    AmbiguousWorktreeGroup,
    #[error("The selected connection changed or is not ready. Cancel and try again.")]
    MissingRemoteSession,
    #[error("The main window cannot be destroyed.")]
    MainWindow,
    #[error("Workspace group changed. Dismiss and review the group again.")]
    InvalidWorktreeKey,
    #[error("Workspace group changed. Dismiss and review the group again.")]
    InvalidSpaceGroup,
    #[error("Workspace group changed. Dismiss and review the group again.")]
    DuplicateWorkspace,
    #[error("Workspace group changed. Dismiss and review the group again.")]
    KeeperMismatch,
    #[error("Workspace group changed. Dismiss and review the group again.")]
    MissingOwner,
    #[error("Workspace is no longer available. Dismiss and reopen the menu.")]
    WorkspaceUnavailable,
    #[error("Could not create another window. Restart Sheprd.")]
    WindowIdExhausted,
    #[error("The maximum number of windows has been reached.")]
    WindowLimit,
    #[error("The Space or its window changed. Dismiss and try again.")]
    WindowUnavailable,
    #[error("This window cannot hold Spaces from the selected connection.")]
    UnsupportedRoute,
    #[error("Workspace group changed. Dismiss and review the group again.")]
    OwnershipConflict,
    #[error("Workspace group changed. Dismiss and review the group again.")]
    EmptyWorkspaceId,
}

impl crate::i18n::Localize for Error {
    fn localize(&self) -> String {
        match self {
            Self::LinkedSpaceCannotMove => crate::i18n::fl!("error-space-linked-primary"),
            Self::LocalSocket(_) | Self::MissingRemoteSession => {
                crate::i18n::fl!("error-stale-connection")
            }
            Self::AmbiguousWorktreeGroup
            | Self::InvalidWorktreeKey
            | Self::InvalidSpaceGroup
            | Self::DuplicateWorkspace
            | Self::KeeperMismatch
            | Self::MissingOwner
            | Self::OwnershipConflict
            | Self::EmptyWorkspaceId => crate::i18n::fl!("error-workspace-group-changed"),
            Self::MainWindow => crate::i18n::fl!("error-main-window-destroy"),
            Self::WorkspaceUnavailable => crate::i18n::fl!("error-stale-workspace"),
            Self::WindowIdExhausted => crate::i18n::fl!("error-window-id-exhausted"),
            Self::WindowLimit => crate::i18n::fl!("error-window-limit-reached"),
            Self::WindowUnavailable => crate::i18n::fl!("error-window-ownership"),
            Self::UnsupportedRoute => crate::i18n::fl!("error-space-window-route"),
        }
    }
}
