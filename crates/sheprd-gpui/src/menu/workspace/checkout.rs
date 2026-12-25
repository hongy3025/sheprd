//! Identifying a workspace's usable repository and main checkout.

use super::{NewWorktreeUnavailable, WorkspaceTarget};
use sheprd_client::protocol::{ClientShellSnapshot, ClientShellWorkspace, ClientShellWorktree};

/// Whether `workspace` is a main checkout whose directory is no longer inside
/// the repository Herdr keeps for it. A linked checkout's own path is not in
/// the snapshot, so it is never judged.
pub(super) fn left_checkout(workspace: &ClientShellWorkspace) -> bool {
    workspace.worktree.as_ref().is_some_and(|tree| {
        !tree.is_linked_worktree
            && crate::worktree::left_checkout(&tree.key, &workspace.new_workspace_cwd)
    })
}

/// The repository `workspace` is in, as far as it can be trusted: none for a
/// main checkout whose shell has left the repository Herdr keeps for it.
pub(in super::super) fn known_worktree(
    workspace: &ClientShellWorkspace,
) -> Option<ClientShellWorktree> {
    workspace
        .worktree
        .clone()
        .filter(|_| !left_checkout(workspace))
}

/// The workspace focused when the new worktree shortcut is pressed, once it
/// is known to have a source for one.
pub(super) fn new_worktree_source(
    snapshot: &ClientShellSnapshot,
) -> Result<String, NewWorktreeUnavailable> {
    let focused = snapshot
        .workspaces
        .iter()
        .find(|w| Some(&w.workspace_id) == snapshot.focused_workspace_id.as_ref())
        .ok_or(NewWorktreeUnavailable::NoWorkspace)?;
    WorkspaceTarget::for_new_worktree(snapshot, focused)?;
    Ok(focused.workspace_id.clone())
}

/// The open main checkout of `tree`'s repository, through which the daemon
/// lists, opens, and creates that repository's worktrees. One whose shell has
/// left the repository no longer stands for it.
pub(in super::super) fn main_checkout<'a>(
    snapshot: &'a ClientShellSnapshot,
    tree: &ClientShellWorktree,
) -> Option<&'a ClientShellWorkspace> {
    snapshot
        .workspaces
        .iter()
        .find(|w| is_main_of(w, tree) && !left_checkout(w))
}

/// Whether the daemon keeps `workspace` as `tree`'s main checkout, wherever
/// its shell is now.
pub(in super::super) fn is_main_of(
    workspace: &ClientShellWorkspace,
    tree: &ClientShellWorktree,
) -> bool {
    workspace
        .worktree
        .as_ref()
        .is_some_and(|other| other.key == tree.key && !other.is_linked_worktree)
}
