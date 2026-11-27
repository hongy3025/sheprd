//! User-configured external commands launched from the Space context menu.

use super::{Config, DEFAULT_CONFIG, daemon_config_path, daemon_settings, files::write_config};
use crate::Result;
use serde::{Deserialize, Serialize};
use toml_edit::{ArrayOfTables, Item, Table, Value};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CustomCommand {
    pub name: String,
    pub path: String,
    pub arguments: String,
}

impl CustomCommand {
    pub(crate) fn is_valid(&self) -> bool {
        !self.name.trim().is_empty() && !self.path.trim().is_empty()
    }
}

/// Replaces `[[custom_commands]]` in `text`, preserving unrelated keys and comments.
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
            array.push(table);
        }
        document.insert("custom_commands", Item::ArrayOfTables(array));
    }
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
                },
                CustomCommand {
                    name: "VS Code".into(),
                    path: "code".into(),
                    arguments: String::new(),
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
            },
            CustomCommand {
                name: "Code".into(),
                path: "code".into(),
                arguments: "$PATH".into(),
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
}
