//! User-configured external commands launched from the Space context menu.

use super::{Config, DEFAULT_CONFIG, daemon_config_path, daemon_settings, files::write_config};
use crate::Result;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use toml_edit::{ArrayOfTables, Item, Table, Value};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CustomCommand {
    pub name: String,
    pub path: String,
    pub arguments: String,
    /// Whether this command is a terminal/CLI program (non-GUI). When true,
    /// Sheprd runs it in a new Space terminal tab by default and also offers
    /// launching it in an external terminal window.
    pub terminal: bool,
}

impl CustomCommand {
    pub(crate) fn is_valid(&self) -> bool {
        !self.name.trim().is_empty() && !self.path.trim().is_empty()
    }

    /// Returns whether this command is a CLI/TUI program rather than a GUI app.
    pub(crate) fn is_terminal(&self) -> bool {
        if self.terminal {
            return true;
        }
        let stem = Path::new(self.path.trim())
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("");
        KNOWN_CLI_STEMS
            .iter()
            .any(|known| stem.eq_ignore_ascii_case(known))
    }
}

const KNOWN_CLI_STEMS: &[&str] = &[
    "lazygit",
    "gitui",
    "tig",
    "nvim",
    "vim",
    "vi",
    "nano",
    "yazi",
    "ranger",
    "lf",
    "btop",
    "htop",
    "top",
    "k9s",
    "lazydocker",
    "pwsh",
    "powershell",
    "cmd",
    "bash",
    "zsh",
    "sh",
    "fish",
    "nu",
];

/// Replaces `[[custom_commands]]` in `text`, preserving unrelated keys and comments,
/// and marks `custom_commands_seeded = true` so user deletions are never overwritten.
pub(crate) fn edit_custom_commands_toml(text: &str, commands: &[CustomCommand]) -> Result<String> {
    let mut document = text.parse::<toml_edit::DocumentMut>()?;
    if commands.is_empty() {
        document.remove("custom_commands");
    } else {
        let mut array = ArrayOfTables::new();
        for cmd in commands {
            let mut table = Table::new();
            table.insert("name", Item::Value(Value::from(cmd.name.as_str())));
            table.insert("path", Item::Value(Value::from(cmd.path.as_str())));
            if !cmd.arguments.is_empty() {
                table.insert(
                    "arguments",
                    Item::Value(Value::from(cmd.arguments.as_str())),
                );
            }
            if cmd.terminal {
                table.insert("terminal", Item::Value(Value::from(true)));
            }
            array.push(table);
        }
        document.insert("custom_commands", Item::ArrayOfTables(array));
    }
    document.insert("custom_commands_seeded", Item::Value(Value::from(true)));
    Ok(document.to_string())
}

impl Config {
    /// Persists `commands` to the local overrides file, keeping everything else intact.
    pub(crate) fn set_custom_commands(commands: &[CustomCommand]) -> Result<()> {
        let daemon = daemon_config_path(sheprd_client::local_var);
        let (_lock, local) = Self::prepare_files(&Self::path()?)?;
        let text = std::fs::read_to_string(&local)
            .map_err(|error| crate::Error::from(error).at_path(&local))?;
        let edited = edit_custom_commands_toml(&text, commands)?;
        let base = daemon_settings(&daemon);
        Self::parse_over(&edited, &base)?;
        Self::parse_layers([DEFAULT_CONFIG, &edited], &base)?;
        write_config(&local, &edited)?;
        Ok(())
    }

    /// Detects common installed apps on first launch and seeds `custom_commands` once.
    /// Returns `Some(commands)` when new commands were written.
    pub(crate) fn seed_custom_commands_if_needed() -> Result<Option<Vec<CustomCommand>>> {
        let daemon = daemon_config_path(sheprd_client::local_var);
        let (_lock, local) = Self::prepare_files(&Self::path()?)?;
        let text = std::fs::read_to_string(&local)
            .map_err(|error| crate::Error::from(error).at_path(&local))?;
        let base = daemon_settings(&daemon);
        let current = Self::parse_over(&text, &base)?;
        if current.custom_commands_seeded {
            return Ok(None);
        }
        let detected = detect_common_commands();
        let (merged, changed) = merge_detected_commands(&current.custom_commands, detected);
        let edited = edit_custom_commands_toml(&text, &merged)?;
        Self::parse_over(&edited, &base)?;
        Self::parse_layers([DEFAULT_CONFIG, &edited], &base)?;
        write_config(&local, &edited)?;
        Ok(changed.then_some(merged))
    }
}

/// Appends any `detected` command not already present in `existing` (matching by name or path).
pub(crate) fn merge_detected_commands(
    existing: &[CustomCommand],
    detected: Vec<CustomCommand>,
) -> (Vec<CustomCommand>, bool) {
    let mut merged = existing.to_vec();
    let mut changed = false;
    for cmd in detected {
        let duplicate = merged.iter().any(|own| {
            own.name.eq_ignore_ascii_case(&cmd.name)
                || paths_equal(&own.path, &cmd.path)
        });
        if !duplicate {
            merged.push(cmd);
            changed = true;
        }
    }
    (merged, changed)
}

fn paths_equal(a: &str, b: &str) -> bool {
    if cfg!(windows) {
        a.eq_ignore_ascii_case(b)
    } else {
        a == b
    }
}

/// Detects common installed programs (VS Code, Zed, Windows Terminal, and the OS file manager)
/// and returns ready-to-use `CustomCommand` entries with their resolved executable paths.
pub(crate) fn detect_common_commands() -> Vec<CustomCommand> {
    let path_dirs: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|paths| std::env::split_paths(&paths).collect())
        .unwrap_or_default();
    let fallback_dirs = platform_fallback_paths();
    detect_common_commands_in(&path_dirs, &fallback_dirs)
}

fn platform_fallback_paths() -> Vec<PathBuf> {
    #[cfg(windows)]
    {
        let mut candidates = Vec::new();
        if let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
            candidates.push(local.join(r"Programs\Microsoft VS Code\bin\code.cmd"));
            candidates.push(local.join(r"Programs\Microsoft VS Code\Code.exe"));
            candidates.push(local.join(r"Programs\Zed\Zed.exe"));
            candidates.push(local.join(r"Zed\Zed.exe"));
            candidates.push(local.join(r"Microsoft\WindowsApps\wt.exe"));
        }
        for env_var in ["ProgramFiles", "ProgramFiles(x86)"] {
            if let Some(pf) = std::env::var_os(env_var).map(PathBuf::from) {
                candidates.push(pf.join(r"Microsoft VS Code\bin\code.cmd"));
                candidates.push(pf.join(r"Microsoft VS Code\Code.exe"));
                candidates.push(pf.join(r"Zed\Zed.exe"));
            }
        }
        if let Some(root) = std::env::var_os("SystemRoot").map(PathBuf::from) {
            candidates.push(root.join("explorer.exe"));
        } else {
            candidates.push(PathBuf::from(r"C:\Windows\explorer.exe"));
        }
        if let Some(profile) = std::env::var_os("USERPROFILE").map(PathBuf::from) {
            candidates.push(profile.join(r"scoop\shims\lazygit.exe"));
        }
        if let Some(program_data) = std::env::var_os("ProgramData").map(PathBuf::from) {
            candidates.push(program_data.join(r"chocolatey\bin\lazygit.exe"));
        }
        candidates
    }
    #[cfg(target_os = "macos")]
    {
        vec![
            PathBuf::from("/Applications/Visual Studio Code.app/Contents/Resources/app/bin/code"),
            PathBuf::from("/Applications/Zed.app/Contents/MacOS/cli"),
            PathBuf::from("/usr/bin/open"),
            PathBuf::from("/opt/homebrew/bin/lazygit"),
            PathBuf::from("/usr/local/bin/lazygit"),
        ]
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        vec![
            PathBuf::from("/usr/bin/code"),
            PathBuf::from("/usr/local/bin/zed"),
            PathBuf::from("/usr/bin/xdg-open"),
            PathBuf::from("/usr/bin/lazygit"),
            PathBuf::from("/usr/local/bin/lazygit"),
        ]
    }
}

pub(crate) fn detect_common_commands_in(
    path_dirs: &[PathBuf],
    fallback_files: &[PathBuf],
) -> Vec<CustomCommand> {
    struct Spec<'a> {
        name: &'a str,
        bins: &'a [&'a str],
        fallback_suffixes: &'a [&'a str],
        arguments: &'a str,
        terminal: bool,
    }

    let specs: &[Spec<'_>] = &[
        Spec {
            name: "VS Code",
            bins: if cfg!(windows) {
                &["code.cmd", "code.exe", "code"]
            } else {
                &["code"]
            },
            fallback_suffixes: if cfg!(windows) {
                &["code.cmd", "Code.exe"]
            } else {
                &["code"]
            },
            arguments: "\"$PATH\"",
            terminal: false,
        },
        Spec {
            name: "Zed",
            bins: if cfg!(windows) {
                &["zed.exe", "zed.cmd", "zed"]
            } else {
                &["zed"]
            },
            fallback_suffixes: if cfg!(windows) {
                &["Zed.exe", "zed.exe"]
            } else {
                &["zed", "cli"]
            },
            arguments: "\"$PATH\"",
            terminal: false,
        },
        #[cfg(windows)]
        Spec {
            name: "Windows Terminal",
            bins: &["wt.exe", "wt"],
            fallback_suffixes: &["wt.exe"],
            arguments: "-d \"$PATH\"",
            terminal: false,
        },
        #[cfg(windows)]
        Spec {
            name: "File Explorer",
            bins: &["explorer.exe"],
            fallback_suffixes: &["explorer.exe"],
            arguments: "\"$PATH\"",
            terminal: false,
        },
        #[cfg(target_os = "macos")]
        Spec {
            name: "Finder",
            bins: &["open"],
            fallback_suffixes: &["open"],
            arguments: "\"$PATH\"",
            terminal: false,
        },
        #[cfg(all(unix, not(target_os = "macos")))]
        Spec {
            name: "Files",
            bins: &["xdg-open"],
            fallback_suffixes: &["xdg-open"],
            arguments: "\"$PATH\"",
            terminal: false,
        },
        Spec {
            name: "Lazygit",
            bins: if cfg!(windows) {
                &["lazygit.exe", "lazygit.cmd", "lazygit"]
            } else {
                &["lazygit"]
            },
            fallback_suffixes: if cfg!(windows) {
                &["lazygit.exe"]
            } else {
                &["lazygit"]
            },
            arguments: "",
            terminal: true,
        },
    ];

    let mut found = Vec::new();
    for spec in specs {
        if let Some(path) = find_executable(path_dirs, fallback_files, spec.bins, spec.fallback_suffixes) {
            found.push(CustomCommand {
                name: spec.name.into(),
                path: path.to_string_lossy().into_owned(),
                arguments: spec.arguments.into(),
                terminal: spec.terminal,
            });
        }
    }
    found
}

fn find_executable(
    path_dirs: &[PathBuf],
    fallback_files: &[PathBuf],
    bins: &[&str],
    fallback_suffixes: &[&str],
) -> Option<PathBuf> {
    for dir in path_dirs {
        for bin in bins {
            let candidate = dir.join(bin);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    for file in fallback_files {
        let name = file.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if fallback_suffixes.iter().any(|suffix| {
            if cfg!(windows) {
                name.eq_ignore_ascii_case(suffix)
            } else {
                name == *suffix
            }
        }) && file.is_file()
        {
            return Some(file.clone());
        }
    }
    None
}

/// Splits `template` into arguments (respecting single/double quotes) and
/// substitutes `$PATH`, `$BRANCH`, and `$NAME` within each token.
pub(crate) fn expand_arguments(
    template: &str,
    path: &str,
    branch: Option<&str>,
    name: &str,
) -> Vec<String> {
    split_args(template)
        .into_iter()
        .map(|token| {
            token
                .replace("$PATH", path)
                .replace("$BRANCH", branch.unwrap_or(""))
                .replace("$NAME", name)
        })
        .collect()
}

fn split_args(input: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut in_token = false;
    let mut quote: Option<char> = None;
    let mut chars = input.chars().peekable();

    while let Some(ch) = chars.next() {
        match quote {
            Some(q) => {
                if ch == q {
                    quote = None;
                } else if q == '"' && ch == '\\' && matches!(chars.peek(), Some('"' | '\\')) {
                    if let Some(escaped) = chars.next() {
                        current.push(escaped);
                    }
                } else {
                    current.push(ch);
                }
            }
            None => {
                if ch.is_whitespace() {
                    if in_token {
                        args.push(std::mem::take(&mut current));
                        in_token = false;
                    }
                } else if ch == '"' || ch == '\'' {
                    quote = Some(ch);
                    in_token = true;
                } else {
                    current.push(ch);
                    in_token = true;
                }
            }
        }
    }
    if in_token {
        args.push(current);
    }
    args
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Config, Daemon};

    #[test]
    fn parse_custom_commands_from_toml() {
        let toml = r#"
[[custom_commands]]
name = "Windows Terminal"
path = "wt.exe"
arguments = "-d \"$PATH\""

[[custom_commands]]
name = "VS Code"
path = "code"
"#;
        let config = Config::parse_over(toml, &Daemon::default()).unwrap();
        assert_eq!(
            config.custom_commands,
            vec![
                CustomCommand {
                    name: "Windows Terminal".into(),
                    path: "wt.exe".into(),
                    arguments: "-d \"$PATH\"".into(),
                    terminal: false,
                },
                CustomCommand {
                    name: "VS Code".into(),
                    path: "code".into(),
                    arguments: String::new(),
                    terminal: false,
                },
            ]
        );
    }

    #[test]
    fn round_trip_custom_commands_toml_preserves_other_keys() {
        let initial = "# user comment\n[ui]\nsize = 13\n";
        let commands = vec![
            CustomCommand {
                name: "Terminal".into(),
                path: "wt.exe".into(),
                arguments: "-d .".into(),
                terminal: false,
            },
            CustomCommand {
                name: "Code".into(),
                path: "code".into(),
                arguments: "$PATH".into(),
                terminal: false,
            },
            CustomCommand {
                name: "Lazygit".into(),
                path: "lazygit".into(),
                arguments: String::new(),
                terminal: true,
            },
        ];
        let edited = edit_custom_commands_toml(initial, &commands).unwrap();
        assert!(edited.contains("# user comment"));
        let parsed = Config::parse_over(&edited, &Daemon::default()).unwrap();
        assert_eq!(parsed.custom_commands, commands);
        assert_eq!(parsed.ui.size, 13.0);

        let cleared = edit_custom_commands_toml(&edited, &[]).unwrap();
        let reparsed = Config::parse_over(&cleared, &Daemon::default()).unwrap();
        assert!(reparsed.custom_commands.is_empty());
        assert_eq!(reparsed.ui.size, 13.0);
    }

    #[test]
    fn expand_arguments_substitutes_placeholders_and_respects_quotes() {
        let args = expand_arguments(
            "-d \"$PATH\" --branch $BRANCH --name '$NAME' --unclosed \"tail",
            r"D:\my repos\sheprd",
            Some("feat/test"),
            "sheprd",
        );
        assert_eq!(
            args,
            vec![
                "-d",
                r"D:\my repos\sheprd",
                "--branch",
                "feat/test",
                "--name",
                "sheprd",
                "--unclosed",
                "tail",
            ]
        );
    }

    #[test]
    fn detect_common_commands_finds_executables_on_path() {
        let dir = tempfile::tempdir().unwrap();
        let names: &[&str] = if cfg!(windows) {
            &["code.cmd", "zed.exe", "wt.exe", "explorer.exe", "lazygit.exe"]
        } else if cfg!(target_os = "macos") {
            &["code", "zed", "open", "lazygit"]
        } else {
            &["code", "zed", "xdg-open", "lazygit"]
        };
        for name in names {
            std::fs::write(dir.path().join(name), "").unwrap();
        }
        let detected = detect_common_commands_in(&[dir.path().to_path_buf()], &[]);
        let detected_names: Vec<_> = detected.iter().map(|c| c.name.as_str()).collect();
        if cfg!(windows) {
            assert_eq!(
                detected_names,
                vec!["VS Code", "Zed", "Windows Terminal", "File Explorer", "Lazygit"]
            );
            assert_eq!(detected[2].arguments, "-d \"$PATH\"");
            assert!(detected[4].terminal);
            assert_eq!(detected[4].arguments, "");
        } else if cfg!(target_os = "macos") {
            assert_eq!(detected_names, vec!["VS Code", "Zed", "Finder", "Lazygit"]);
            assert!(detected[3].terminal);
            assert_eq!(detected[3].arguments, "");
        } else {
            assert_eq!(detected_names, vec!["VS Code", "Zed", "Files", "Lazygit"]);
            assert!(detected[3].terminal);
            assert_eq!(detected[3].arguments, "");
        }
        assert_eq!(detected[0].arguments, "\"$PATH\"");
        assert_eq!(detected[1].arguments, "\"$PATH\"");
        assert!(!detected[0].is_terminal());
        assert!(Path::new(&detected[0].path).is_absolute());
    }

    #[test]
    fn merge_detected_commands_skips_duplicates_and_preserves_order() {
        let existing = vec![CustomCommand {
            name: "My VS Code".into(),
            path: "code.cmd".into(),
            arguments: "--reuse-window \"$PATH\"".into(),
            terminal: false,
        }];
        let detected = vec![
            CustomCommand {
                name: "VS Code".into(),
                path: "code.cmd".into(),
                arguments: "\"$PATH\"".into(),
                terminal: false,
            },
            CustomCommand {
                name: "Zed".into(),
                path: "zed.exe".into(),
                arguments: "\"$PATH\"".into(),
                terminal: false,
            },
        ];
        let (merged, changed) = merge_detected_commands(&existing, detected);
        assert!(changed);
        assert_eq!(merged.len(), 2);
        assert_eq!(merged[0].name, "My VS Code");
        assert_eq!(merged[1].name, "Zed");
    }

    #[test]
    fn cleared_commands_mark_seeded_so_startup_does_not_readd() {
        let edited = edit_custom_commands_toml("", &[]).unwrap();
        let config = Config::parse_over(&edited, &Daemon::default()).unwrap();
        assert!(config.custom_commands.is_empty());
        assert!(config.custom_commands_seeded);
    }
}
