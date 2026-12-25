//! Workspace group membership for closing a checkout.

use sheprd_client::protocol::{ClientShellSnapshot, ClientShellWorkspace};

/// The workspaces closing `workspace` closes: its whole group when it is its
/// repository's only parent and linked worktrees hang off it, else itself.
/// Like the TUI, a parent beside another parent closes alone.
pub(super) fn close_members(
    snapshot: &ClientShellSnapshot,
    workspace: &ClientShellWorkspace,
) -> Vec<String> {
    let alone = || vec![workspace.workspace_id.clone()];
    let Some(tree) = workspace
        .worktree
        .as_ref()
        .filter(|tree| !tree.is_linked_worktree)
    else {
        return alone();
    };
    let mut members = Vec::new();
    for w in &snapshot.workspaces {
        match &w.worktree {
            Some(other) if other.key == tree.key => {
                if w.workspace_id != workspace.workspace_id && !other.is_linked_worktree {
                    return alone();
                }
                members.push(w.workspace_id.clone());
            }
            _ => {}
        }
    }
    members.sort();
    members
}

/// Whether `workspace` is a parent with linked worktrees of its repository open.
pub(super) fn heads_group(
    snapshot: &ClientShellSnapshot,
    workspace: &ClientShellWorkspace,
) -> bool {
    workspace
        .worktree
        .as_ref()
        .filter(|tree| !tree.is_linked_worktree)
        .is_some_and(|tree| {
            snapshot.workspaces.iter().any(|w| {
                w.worktree
                    .as_ref()
                    .is_some_and(|other| other.key == tree.key && other.is_linked_worktree)
            })
        })
}
