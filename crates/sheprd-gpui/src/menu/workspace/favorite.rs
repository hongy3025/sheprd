//! Favorites: adding the workspace menu's folder to the Favorites menu, and
//! opening a new Space in a folder a favorite names.
use super::WorkspaceMenuAction;
use crate::{SheprdWindow, app::InitialAppearance, config::Config, i18n::Localize, i18n::fl};
use gpui::Context;
use sheprd_client::Method;
use std::path::PathBuf;

impl SheprdWindow {
    /// Whether the menu cannot offer `action` for the workspace it targets.
    /// A favorite's folder may be unknown, or already listed.
    pub(crate) fn workspace_action_disabled(&self, action: WorkspaceMenuAction) -> bool {
        if action != WorkspaceMenuAction::Favorite {
            return false;
        }
        let Some(folder) = self
            .menu
            .target
            .as_ref()
            .and_then(|target| target.folder.as_deref())
        else {
            return true;
        };
        self.config
            .favorite_spaces
            .iter()
            .any(|favorite| favorite == folder)
    }

    /// Adds the targeted workspace's folder to the Favorites menu. The file
    /// is written off the UI thread; the menu shows the folder at once.
    pub(super) fn favorite_workspace(&mut self, window: &mut gpui::Window, cx: &mut Context<Self>) {
        if self.workspace_action_disabled(WorkspaceMenuAction::Favorite) {
            return;
        }
        let Some(folder) = self
            .menu
            .target
            .as_ref()
            .and_then(|target| target.folder.clone())
        else {
            return;
        };
        self.config.favorite_spaces.push(folder.clone());
        self.publish_favorites(cx);
        self.dismiss_menu(window, cx);
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { Config::save_favorite_spaces(&[folder]) })
                .await;
            let _ = this.update(cx, |this, cx| match result {
                Ok(folders) => {
                    this.config.favorite_spaces = folders;
                    this.publish_favorites(cx);
                }
                Err(error) => {
                    this.local_error =
                        Some(fl!("menus-favorites-save-failed", error = error.localize()));
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Opens a new Space in `path` on the host this window shows. It always
    /// creates one, even when a Space for that folder is already open.
    pub(crate) fn open_favorite_space(&mut self, path: &str, cx: &mut Context<Self>) {
        let path = path.trim();
        if path.is_empty() {
            return;
        }
        let label = folder_label(path);
        if self.new_workspaces_use_core() {
            self.new_kept_workspace(label.as_deref(), Some(PathBuf::from(path)), cx);
            return;
        }
        if self.live.snapshot.is_none() {
            self.local_error = Some(fl!("menus-favorites-disconnected"));
            cx.notify();
            return;
        }
        let params = serde_json::json!({
            "cwd": path,
            "label": label,
            "focus": true,
            "trust_repository": false,
        });
        self.request_space_creation_focus_change(
            &fl!("menus-favorites-open-operation"),
            Method::WorkspaceCreate,
            params,
        );
        cx.notify();
    }

    /// Shows the current list in the menu bar and records it as the app's
    /// config, so the next window and the menu builder see it.
    fn publish_favorites(&mut self, cx: &mut Context<Self>) {
        if cx.has_global::<InitialAppearance>() {
            cx.global_mut::<InitialAppearance>().config.favorite_spaces =
                self.config.favorite_spaces.clone();
        }
        // Every window's in-window menu reads its own config copy. Deferred so
        // the windows are updated after this one's borrow ends.
        let folders = self.config.favorite_spaces.clone();
        let this = cx.entity_id();
        cx.defer(move |cx| {
            for window in crate::window::main_window::MainWindow::all(cx) {
                let _ = window.update(cx, |view, _, cx| {
                    if cx.entity_id() != this {
                        view.config.favorite_spaces.clone_from(&folders);
                        cx.notify();
                    }
                });
            }
        });
        crate::menus::install(cx);
        cx.notify();
    }
}

/// The name a new Space is given for `path`: its last folder. None for a
/// root or a path that names no folder, letting the daemon or the app name it.
fn folder_label(path: &str) -> Option<String> {
    let trimmed = path.trim_end_matches(|c| c == '/' || c == '\\');
    let name = trimmed.rsplit(|c| c == '/' || c == '\\').next()?;
    (!name.is_empty() && name != "." && name != ".." && !name.ends_with(':'))
        .then(|| name.to_owned())
}
