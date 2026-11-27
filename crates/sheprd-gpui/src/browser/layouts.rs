//! Saved editor group layouts: how each workspace's view was split, which
//! tab each group showed, and the group in use, kept across restarts. The
//! app keeps one per workspace of each daemon; a window restores it the
//! first time it shows that workspace, and saves it whenever it changes.
use super::{Scope, groups::SavedLayout};
use crate::state_file;
use crate::window_ownership::SpaceKey;
use gpui::{App, Global};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, path::PathBuf};

const MAX_LAYOUTS: usize = 256;
const MAX_FILE_BYTES: u64 = 1024 * 1024;

/// The workspace a layout belongs to.
pub(crate) type Key = (Scope, String);

#[derive(Serialize, Deserialize)]
struct Entry {
    scope: Scope,
    workspace: String,
    layout: SavedLayout,
}

#[derive(Serialize, Deserialize)]
struct Saved {
    layouts: Vec<Entry>,
}

#[derive(Default)]
pub(crate) struct Layouts {
    layouts: HashMap<Key, SavedLayout>,
    writer: Option<state_file::Writer<Saved>>,
    quitting: bool,
}

impl Global for Layouts {}

fn valid_workspace(workspace: &str) -> bool {
    !workspace.is_empty() && workspace.len() <= 256
}

fn parse(bytes: &[u8]) -> crate::Result<HashMap<Key, SavedLayout>> {
    let saved: Saved = serde_json::from_slice(bytes)?;
    if saved.layouts.len() > MAX_LAYOUTS
        || !saved
            .layouts
            .iter()
            .all(|entry| valid_workspace(&entry.workspace) && entry.layout.valid())
    {
        return Err(crate::Error::InvalidGroupLayouts);
    }
    Ok(saved
        .layouts
        .into_iter()
        .map(|entry| ((entry.scope, entry.workspace), entry.layout))
        .collect())
}

impl Layouts {
    fn path() -> Option<PathBuf> {
        crate::preferences::state_dir().map(|dir| dir.join("editor-groups.json"))
    }

    /// Called before starting GPUI, like the browser tabs. A missing or
    /// damaged file starts every workspace unsplit.
    pub(crate) fn load() -> Self {
        let path = Self::path();
        let layouts = path
            .as_deref()
            .map(|path| {
                state_file::read(path, MAX_FILE_BYTES)
                    .and_then(|bytes| bytes.as_deref().map_or(Ok(HashMap::new()), parse))
            })
            .transpose()
            .unwrap_or_else(|error| {
                tracing::warn!(%error, "Cannot restore editor groups");
                None
            })
            .unwrap_or_default();
        let writer = path.and_then(
            |path| match state_file::Writer::start("editor-groups", path) {
                Ok(writer) => Some(writer),
                Err(error) => {
                    tracing::warn!(%error, "Cannot start editor group worker");
                    None
                }
            },
        );
        Self {
            layouts,
            writer,
            quitting: false,
        }
    }

    pub(crate) fn install(self, cx: &mut App) {
        cx.set_global(self);
        cx.on_app_quit(|cx| {
            let layouts = cx.global_mut::<Self>();
            layouts.quitting = true;
            let writer = layouts.writer.take();
            cx.background_executor().spawn(async move {
                if let Some(writer) = writer {
                    writer.finish();
                }
            })
        })
        .detach();
    }

    /// Every saved layout, for a new window to restore from.
    pub(crate) fn snapshot(cx: &App) -> HashMap<Key, SavedLayout> {
        cx.try_global::<Self>()
            .map(|layouts| layouts.layouts.clone())
            .unwrap_or_default()
    }

    /// The saved layout for one workspace, copied into a window only when
    /// that window takes ownership of it.
    pub(crate) fn saved(cx: &App, key: &Key) -> Option<SavedLayout> {
        cx.try_global::<Self>()
            .and_then(|layouts| layouts.layouts.get(key).cloned())
    }

    /// Resolves old host-only keys against the complete restored Space set.
    /// Existing destination layouts and ambiguous mappings remain untouched.
    pub(crate) fn migrate_legacy_scopes(&mut self, spaces: &[SpaceKey]) -> bool {
        let candidates: Vec<(Scope, String, Scope)> = self
            .layouts
            .keys()
            .filter_map(|(scope, workspace)| {
                Scope::migrate_legacy(scope, workspace, spaces)
                    .map(|target| (scope.clone(), workspace.clone(), target))
            })
            .collect();
        let safe: Vec<_> = candidates
            .iter()
            .filter(|(legacy, workspace, target)| {
                !self
                    .layouts
                    .contains_key(&(target.clone(), workspace.clone()))
                    && !candidates
                        .iter()
                        .any(|(other_legacy, other_workspace, other_target)| {
                            (legacy != other_legacy || workspace != other_workspace)
                                && target == other_target
                                && workspace == other_workspace
                        })
            })
            .cloned()
            .collect();
        let mut changed = false;
        for (legacy, workspace, target) in safe {
            if let Some(layout) = self.layouts.remove(&(legacy, workspace.clone())) {
                self.layouts.insert((target, workspace), layout);
                changed = true;
            }
        }
        if changed {
            self.save();
        }
        changed
    }

    /// Records `layout` for `key`; `None` forgets it. Writes only a change,
    /// and reads before claiming the global so an unchanged layout wakes
    /// nothing.
    pub(crate) fn record(cx: &mut App, key: &Key, layout: Option<SavedLayout>) {
        let unchanged = cx.try_global::<Self>().map_or(layout.is_none(), |layouts| {
            layouts.layouts.get(key) == layout.as_ref()
        });
        if unchanged {
            return;
        }
        if !cx.has_global::<Self>() {
            cx.set_global(Self::default());
        }
        let layouts = cx.global_mut::<Self>();
        match layout {
            Some(layout)
                if layouts.layouts.len() < MAX_LAYOUTS || layouts.layouts.contains_key(key) =>
            {
                layouts.layouts.insert(key.clone(), layout);
            }
            Some(_) => return,
            None => {
                layouts.layouts.remove(key);
            }
        }
        layouts.save();
    }

    /// Forgets the layouts of workspaces the daemon closed.
    pub(crate) fn forget_workspaces(cx: &mut App, scope: &Scope, closed: &[String]) {
        let Some(layouts) = cx.try_global::<Self>() else {
            return;
        };
        if !layouts
            .layouts
            .keys()
            .any(|(saved, workspace)| saved == scope && closed.contains(workspace))
        {
            return;
        }
        let layouts = cx.global_mut::<Self>();
        layouts
            .layouts
            .retain(|(saved, workspace), _| saved != scope || !closed.contains(workspace));
        layouts.save();
    }

    fn save(&self) {
        if self.quitting {
            return;
        }
        if let Some(writer) = &self.writer {
            writer.save(Saved {
                layouts: self
                    .layouts
                    .iter()
                    .map(|((scope, workspace), layout)| Entry {
                        scope: scope.clone(),
                        workspace: workspace.clone(),
                        layout: layout.clone(),
                    })
                    .collect(),
            });
        }
    }
}

#[cfg(test)]
mod tests;
