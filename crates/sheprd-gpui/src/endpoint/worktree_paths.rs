use sheprd_client::protocol::ClientShellSnapshot;
use std::{
    collections::{HashMap, HashSet, VecDeque},
    sync::Arc,
};

#[derive(Clone, Debug)]
pub(super) struct Lookup {
    pub(super) repo_key: String,
    pub(super) workspace_ids: Vec<String>,
    pub(super) params: serde_json::Value,
}

impl Lookup {
    pub(super) fn new(
        repo_key: String,
        mut workspace_ids: Vec<String>,
        params: serde_json::Value,
    ) -> Self {
        workspace_ids.retain(|id| !id.is_empty());
        workspace_ids.sort_unstable();
        workspace_ids.dedup();
        Self {
            repo_key,
            workspace_ids,
            params,
        }
    }
}

struct Pending {
    request: String,
    boot: String,
    lookup: Lookup,
    valid: bool,
}

struct Directory {
    repo_key: String,
    path: String,
}

enum Projection {
    Hidden,
    Visible {
        snapshot: Arc<ClientShellSnapshot>,
        collapsed: HashSet<String>,
        ownership_revision: u64,
    },
}

/// Canonical worktree paths from this endpoint's current daemon boot.
///
/// `current` contains only expanded groups with a child visible in this
/// window. A request is attempted once for that membership, even when the
/// daemon refuses it; collapsing and reopening a group or changing its
/// membership allows a fresh lookup.
#[derive(Default)]
pub(super) struct WorktreePaths {
    boot: Option<String>,
    directories: HashMap<String, Directory>,
    current: HashMap<String, Lookup>,
    attempted: HashMap<String, Vec<String>>,
    queued: VecDeque<Lookup>,
    in_flight: Option<Pending>,
    projection: Option<Projection>,
}

impl WorktreePaths {
    pub(super) fn directory(&self, workspace_id: &str) -> Option<&str> {
        self.directories
            .get(workspace_id)
            .map(|directory| directory.path.as_str())
    }

    pub(super) fn projection_matches(
        &self,
        snapshot: &Arc<ClientShellSnapshot>,
        collapsed: &HashSet<String>,
        ownership_revision: u64,
        visible: bool,
    ) -> bool {
        match (&self.projection, visible) {
            (Some(Projection::Hidden), false) => true,
            (
                Some(Projection::Visible {
                    snapshot: previous,
                    collapsed: previous_collapsed,
                    ownership_revision: previous_revision,
                }),
                true,
            ) => {
                Arc::ptr_eq(previous, snapshot)
                    && previous_collapsed == collapsed
                    && *previous_revision == ownership_revision
            }
            _ => false,
        }
    }

    pub(super) fn remember_projection(
        &mut self,
        snapshot: Arc<ClientShellSnapshot>,
        collapsed: HashSet<String>,
        ownership_revision: u64,
        visible: bool,
    ) {
        self.projection = Some(if visible {
            Projection::Visible {
                snapshot,
                collapsed,
                ownership_revision,
            }
        } else {
            Projection::Hidden
        });
    }

    pub(super) fn needs_lookup(
        &self,
        boot: &str,
        repo_key: &str,
        workspace_ids: &[String],
    ) -> bool {
        if workspace_ids.is_empty() {
            return false;
        }
        if self.boot.as_deref() != Some(boot) {
            return true;
        }
        if workspace_ids.iter().all(|workspace_id| {
            self.directories
                .get(workspace_id)
                .is_some_and(|directory| directory.repo_key == repo_key)
        }) {
            return false;
        }
        if self
            .attempted
            .get(repo_key)
            .is_some_and(|ids| ids == workspace_ids)
        {
            return false;
        }
        if self.in_flight.as_ref().is_some_and(|pending| {
            pending.valid
                && pending.boot == boot
                && pending.lookup.repo_key == repo_key
                && pending.lookup.workspace_ids == workspace_ids
        }) {
            return false;
        }
        !self
            .queued
            .iter()
            .any(|lookup| lookup.repo_key == repo_key && lookup.workspace_ids == workspace_ids)
    }

    /// Keep only paths and requests for the groups this window currently
    /// displays. An old in-flight request remains fenced until its answer
    /// arrives, but cannot prevent the latest membership from being queued.
    pub(super) fn reconcile(&mut self, boot: &str, lookups: Vec<Lookup>) {
        if self.boot.as_deref() != Some(boot) {
            self.boot = Some(boot.to_owned());
            self.directories.clear();
            self.current.clear();
            self.attempted.clear();
            self.queued.clear();
            self.in_flight = None;
        }

        let mut current = HashMap::with_capacity(lookups.len());
        for lookup in lookups {
            if !lookup.workspace_ids.is_empty() {
                current.entry(lookup.repo_key.clone()).or_insert(lookup);
            }
        }
        let current_ids: HashMap<_, _> = current
            .iter()
            .flat_map(|(repo_key, lookup)| {
                lookup
                    .workspace_ids
                    .iter()
                    .map(move |workspace_id| (workspace_id.as_str(), repo_key.as_str()))
            })
            .collect();
        self.directories.retain(|workspace_id, directory| {
            current_ids.get(workspace_id.as_str()) == Some(&directory.repo_key.as_str())
        });
        if let Some(pending) = &mut self.in_flight {
            pending.valid &= current
                .get(&pending.lookup.repo_key)
                .is_some_and(|lookup| lookup.workspace_ids == pending.lookup.workspace_ids);
        }
        self.attempted.retain(|repo_key, workspace_ids| {
            current
                .get(repo_key)
                .is_some_and(|lookup| &lookup.workspace_ids == workspace_ids)
        });
        self.queued.retain(|lookup| {
            current
                .get(&lookup.repo_key)
                .is_some_and(|now| now.workspace_ids == lookup.workspace_ids)
        });
        self.current = current;

        let mut current: Vec<_> = self.current.values().cloned().collect();
        current.sort_unstable_by(|left, right| left.repo_key.cmp(&right.repo_key));
        for lookup in current {
            let unresolved = lookup
                .workspace_ids
                .iter()
                .any(|workspace_id| !self.directories.contains_key(workspace_id));
            let already_attempted = self
                .attempted
                .get(&lookup.repo_key)
                .is_some_and(|ids| *ids == lookup.workspace_ids);
            let in_flight = self.in_flight.as_ref().is_some_and(|pending| {
                pending.valid
                    && pending.boot == boot
                    && pending.lookup.repo_key == lookup.repo_key
                    && pending.lookup.workspace_ids == lookup.workspace_ids
            });
            let queued = self.queued.iter().any(|queued| {
                queued.repo_key == lookup.repo_key && queued.workspace_ids == lookup.workspace_ids
            });
            if unresolved && !already_attempted && !in_flight && !queued {
                self.queued.push_back(lookup);
            }
        }
    }

    pub(super) fn clear_visible(&mut self) {
        self.directories.clear();
        self.current.clear();
        self.attempted.clear();
        self.queued.clear();
        if let Some(pending) = &mut self.in_flight {
            pending.valid = false;
        }
        self.projection = None;
    }

    pub(super) fn next_lookup(&self) -> Option<&Lookup> {
        self.in_flight
            .is_none()
            .then(|| self.queued.front())
            .flatten()
    }

    /// Records the request after the connection accepted it, preserving one
    /// in-flight listing per endpoint.
    pub(super) fn begin_next(&mut self, request: String) -> bool {
        if self.in_flight.is_some() {
            return false;
        }
        let Some(lookup) = self.queued.pop_front() else {
            return false;
        };
        let Some(boot) = self.boot.clone() else {
            self.queued.push_front(lookup);
            return false;
        };
        self.attempted
            .insert(lookup.repo_key.clone(), lookup.workspace_ids.clone());
        self.in_flight = Some(Pending {
            request,
            boot,
            lookup,
            valid: true,
        });
        true
    }

    /// The transport was not busy, but did not accept this lookup. Retire the
    /// membership so an unsupported or rejected request is not retried each
    /// frame.
    pub(super) fn abandon_next(&mut self) {
        if let Some(lookup) = self.queued.pop_front() {
            self.attempted
                .insert(lookup.repo_key.clone(), lookup.workspace_ids.clone());
        }
    }

    pub(super) fn in_flight_request(&self) -> Option<&str> {
        self.in_flight
            .as_ref()
            .map(|pending| pending.request.as_str())
    }

    pub(super) fn fail_lookup(&mut self, request: &str) {
        if self.in_flight_request() == Some(request) {
            self.in_flight = None;
        }
    }

    /// Accept only the response for the current boot and exact current group
    /// membership. Entries for IDs outside that membership are never cached.
    pub(super) fn complete_lookup(&mut self, request: &str, paths: Vec<(String, String)>) -> bool {
        if self.in_flight_request() != Some(request) {
            return false;
        }
        let Some(pending) = self.in_flight.take() else {
            return false;
        };
        let current = self.current.get(&pending.lookup.repo_key);
        if !pending.valid
            || self.boot.as_deref() != Some(pending.boot.as_str())
            || current.is_none_or(|lookup| lookup.workspace_ids != pending.lookup.workspace_ids)
        {
            return false;
        }

        for (workspace_id, path) in paths {
            if !path.is_empty()
                && pending
                    .lookup
                    .workspace_ids
                    .iter()
                    .any(|current| current == &workspace_id)
            {
                self.directories.insert(
                    workspace_id,
                    Directory {
                        repo_key: pending.lookup.repo_key.clone(),
                        path,
                    },
                );
            }
        }
        let directories = &self.directories;
        self.queued.retain(|lookup| {
            !lookup.workspace_ids.iter().all(|workspace_id| {
                directories
                    .get(workspace_id)
                    .is_some_and(|directory| directory.repo_key == lookup.repo_key)
            })
        });
        true
    }
}

#[cfg(any(test, feature = "integration-test"))]
mod fixtures;
#[cfg(test)]
mod tests;
