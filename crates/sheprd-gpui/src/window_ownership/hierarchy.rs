use super::{Error, SessionRoute, SpaceKey};
use sheprd_session::{Keeper, Workspace};
use std::collections::HashSet;

/// A primary Space and every linked workspace that belongs to its worktree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SpaceGroup {
    primary: SpaceKey,
    children: Vec<SpaceKey>,
    worktree_key: Option<String>,
}

impl SpaceGroup {
    pub(crate) fn primary(&self) -> &SpaceKey {
        &self.primary
    }

    pub(crate) fn children(&self) -> &[SpaceKey] {
        &self.children
    }

    pub(crate) fn worktree_key(&self) -> Option<&str> {
        self.worktree_key.as_deref()
    }

    /// Resolve only an unambiguous primary from the daemon's worktree data.
    pub(crate) fn resolve_primary(
        route: &SessionRoute,
        keeper: Keeper,
        workspaces: &[Workspace],
        workspace_id: &str,
    ) -> Result<Self, Error> {
        let mut target = None;
        let mut unique_ids = HashSet::with_capacity(workspaces.len());
        for (index, workspace) in workspaces.iter().enumerate() {
            if workspace.keeper != keeper {
                return Err(Error::KeeperMismatch);
            }
            if !unique_ids.insert(workspace.id.as_str()) {
                return Err(Error::DuplicateWorkspace);
            }
            if workspace.id == workspace_id {
                target = Some(index);
            }
        }
        let target = target.ok_or(Error::WorkspaceUnavailable)?;
        let workspace = &workspaces[target];
        let worktree = match workspace.worktree.as_ref() {
            None => {
                return Ok(Self {
                    primary: SpaceKey::new(route.clone(), keeper, workspace.id.clone())?,
                    children: Vec::new(),
                    worktree_key: None,
                });
            }
            Some(worktree) if worktree.linked => return Err(Error::LinkedSpaceCannotMove),
            Some(worktree) if worktree.key.is_empty() => return Err(Error::InvalidWorktreeKey),
            Some(worktree) => worktree,
        };

        let mut primary_count = 0;
        let mut children = Vec::new();
        for candidate in workspaces {
            let Some(candidate_worktree) = candidate.worktree.as_ref() else {
                continue;
            };
            if candidate_worktree.key != worktree.key {
                continue;
            }
            if candidate_worktree.linked {
                children.push(SpaceKey::new(route.clone(), keeper, candidate.id.clone())?);
            } else {
                primary_count += 1;
                if candidate.id != workspace.id {
                    return Err(Error::AmbiguousWorktreeGroup);
                }
            }
        }
        if primary_count != 1 {
            return Err(Error::AmbiguousWorktreeGroup);
        }
        children.sort();
        Ok(Self {
            primary: SpaceKey::new(route.clone(), keeper, workspace.id.clone())?,
            children,
            worktree_key: Some(worktree.key.clone()),
        })
    }
}
