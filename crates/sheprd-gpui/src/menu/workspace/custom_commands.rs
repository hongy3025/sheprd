//! Launch user-configured local external commands from the Space context menu.
// i18n: migrated
use crate::{SheprdWindow, config::custom_commands::expand_arguments, i18n::fl, window::Flash};
use gpui::*;
use std::process::Stdio;

impl SheprdWindow {
    pub(super) fn run_custom_command(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.selected_is_remote() {
            return;
        }
        let Some(cmd) = self
            .config
            .custom_commands
            .get(index)
            .filter(|cmd| cmd.is_valid())
            .cloned()
        else {
            return;
        };
        let Some(target) = &self.menu.target else {
            return;
        };
        let Some(folder) = self.workspace_folder(&target.id) else {
            return;
        };
        let args = expand_arguments(
            &cmd.arguments,
            &folder,
            target.branch.as_deref(),
            &target.label,
        );
        self.dismiss_menu(window, cx);
        let name = cmd.name;
        let path = cmd.path;
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    sheprd_client::new_command(&path)
                        .args(&args)
                        .current_dir(&folder)
                        .stdin(Stdio::null())
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .spawn()
                        .map(drop)
                })
                .await;
            if let Err(error) = result {
                let _ = this.update(cx, |this, cx| {
                    this.show_flash(
                        Flash::warning(fl!(
                            "worktree-popover-custom-command-failed",
                            name = name,
                            error = error.to_string()
                        )),
                        cx,
                    );
                });
            }
        })
        .detach();
    }
}
