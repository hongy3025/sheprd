//! Launch user-configured local external commands from the Space context menu.
// i18n: migrated
use crate::{
    NavigationTarget, SheprdWindow, config::custom_commands::expand_arguments, i18n::fl,
    window::Flash,
};
use gpui::*;
use std::{path::PathBuf, process::Stdio};

/// How a Space right-click custom command is launched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::menu) enum CustomCommandLaunch {
    /// Default action: GUI commands launch directly; terminal/CLI commands open
    /// in a new terminal tab inside the Space.
    Default,
    /// Terminal/CLI commands only: launch in a new external terminal window.
    ExternalTerminal,
}

impl SheprdWindow {
    pub(super) fn run_custom_command(
        &mut self,
        index: usize,
        launch: CustomCommandLaunch,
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
        let workspace_id = target.id.clone();
        let branch = target.branch.clone();
        let target_label = target.label.clone();
        let Some(folder) = self.workspace_folder(&workspace_id) else {
            return;
        };
        let args = expand_arguments(&cmd.arguments, &folder, branch.as_deref(), &target_label);
        let is_terminal = cmd.is_terminal();
        self.dismiss_menu(window, cx);

        if is_terminal && launch == CustomCommandLaunch::Default {
            let endpoint_id = self.endpoints[self.selected_endpoint].id.clone();
            let _ = self.navigate_endpoint(
                &endpoint_id,
                NavigationTarget::Workspace(&workspace_id),
                cx,
            );
            let scope = crate::browser::scope(&self.endpoints[self.selected_endpoint]);
            let mut argv = Vec::with_capacity(1 + args.len());
            argv.push(cmd.path);
            argv.extend(args);
            let spawn = sheprd_backend::Spawn {
                argv,
                cwd: Some(PathBuf::from(&folder)),
                ..sheprd_backend::Spawn::default()
            };
            let purpose = crate::core_terminals::Purpose::Tab {
                scope,
                workspace: workspace_id,
            };
            if !self.start_core_program(purpose, spawn, cx) {
                self.show_flash(
                    Flash::warning(fl!(
                        "worktree-popover-custom-command-failed",
                        name = cmd.name,
                        error = "herdr-core start queue full or unavailable"
                    )),
                    cx,
                );
            }
            return;
        }

        let name = cmd.name;
        let path = cmd.path;
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    if is_terminal && launch == CustomCommandLaunch::ExternalTerminal {
                        spawn_in_external_terminal(&path, &args, &folder)
                    } else {
                        sheprd_client::new_command(&path)
                            .args(&args)
                            .current_dir(&folder)
                            .stdin(Stdio::null())
                            .stdout(Stdio::null())
                            .stderr(Stdio::null())
                            .spawn()
                            .map(drop)
                    }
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

fn spawn_in_external_terminal(
    program: &str,
    args: &[String],
    folder: &str,
) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        if let Some(wt) = find_windows_terminal() {
            return sheprd_client::new_command(wt)
                .arg("-d")
                .arg(folder)
                .arg(program)
                .args(args)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .map(drop);
        }
        return sheprd_client::new_command("cmd.exe")
            .args(["/c", "start", "", "/D", folder, program])
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map(drop);
    }
    #[cfg(target_os = "macos")]
    {
        let mut parts = Vec::with_capacity(1 + args.len());
        parts.push(shell_quote_posix(program));
        for arg in args {
            parts.push(shell_quote_posix(arg));
        }
        let cmd_line = format!("cd {} && {}", shell_quote_posix(folder), parts.join(" "));
        let script = format!(
            "tell application \"Terminal\"\nactivate\ndo script \"{}\"\nend tell",
            cmd_line.replace('\\', "\\\\").replace('"', "\\\"")
        );
        return sheprd_client::new_command("osascript")
            .args(["-e", &script])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map(drop);
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let candidates: &[(&str, &[&str])] = &[
            ("x-terminal-emulator", &["-e"]),
            ("kitty", &[]),
            ("alacritty", &["-e"]),
            ("gnome-terminal", &["--"]),
            ("xterm", &["-e"]),
        ];
        let mut last_error = None;
        for (term, prefix) in candidates {
            let res = sheprd_client::new_command(term)
                .args(*prefix)
                .arg(program)
                .args(args)
                .current_dir(folder)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn();
            match res {
                Ok(_) => return Ok(()),
                Err(err) => last_error = Some(err),
            }
        }
        return Err(last_error.unwrap_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "no external terminal emulator found",
            )
        }));
    }
}

#[cfg(windows)]
fn find_windows_terminal() -> Option<PathBuf> {
    if let Some(paths) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&paths) {
            let candidate = dir.join("wt.exe");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
        let candidate = local.join(r"Microsoft\WindowsApps\wt.exe");
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

#[cfg(target_os = "macos")]
fn shell_quote_posix(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}
