//! `app`, `window`, and `ui`.
use super::{Args, CliError, FontSize, Size, Switch, switch, unknown};
use crate::window_ownership::clean_title;
use sheprd_control_protocol::protocol::app::{MAX_AGENT_SIDEBAR_PANE_ID_BYTES, TraceFilter};

const MAX_WINDOW_SCOPE_BYTES: usize = 512;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppCommand {
    Focus,
    Hide,
    Quit,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WindowCommand {
    List,
    Alerts,
    New {
        session: Option<String>,
    },
    Focus {
        id: u64,
    },
    Open {
        logical_id: u64,
    },
    MoveSpace {
        primary: String,
        destination: u64,
        host: Option<String>,
    },
    Close,
    Destroy {
        logical_id: u64,
    },
    Rename {
        title: String,
    },
    ResetTitle,
    FocusSpace {
        space: String,
        host: Option<String>,
    },
    Fullscreen(Switch),
    /// Report the size, or set it.
    Size(Option<Size>),
    Detach,
    Reconnect,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UiCommand {
    AgentSidebar,
    AgentRecap {
        pane: String,
    },
    AgentSidebarConfig {
        pane_strip: Option<bool>,
        status_text: Option<bool>,
    },
    Traces,
    TracesFilter(TraceFilter),
    Sidebar(Switch),
    StatusBar(Switch),
    MenuBar(Switch),
    FontSize(FontSize),
    /// The activity bar section to show.
    Panel(crate::sidebar::ActivityPanel),
    /// Lists the agents panel's coordinator groups.
    AgentGroups,
    /// The coordinator group to show; none is every group.
    AgentGroup(Option<String>),
}

pub(super) fn app(args: &mut Args) -> Result<AppCommand, CliError> {
    let verb = args.verb().ok_or(CliError::MissingArgument {
        command: "app",
        what: "focus|hide|quit",
    })?;
    Ok(match verb.to_str() {
        Some("focus") => AppCommand::Focus,
        Some("hide") => AppCommand::Hide,
        Some("quit") => AppCommand::Quit,
        _ => return Err(unknown("app", verb)),
    })
}

pub(super) fn window(args: &mut Args) -> Result<WindowCommand, CliError> {
    let Some(verb) = args.verb() else {
        return Ok(WindowCommand::List);
    };
    Ok(match verb.to_str() {
        Some("list") => WindowCommand::List,
        Some("alerts") => WindowCommand::Alerts,
        Some("new") => WindowCommand::New {
            session: args.text_option("--session")?,
        },
        Some("focus") => WindowCommand::Focus {
            id: args
                .required_text("ID")?
                .parse()
                .map_err(|_| CliError::InvalidValue("ID"))?,
        },
        Some("open") => WindowCommand::Open {
            logical_id: logical_window_id(args)?,
        },
        Some("move-space") => WindowCommand::MoveSpace {
            primary: space_id(args, "PRIMARY")?,
            destination: logical_window_id_value(
                &args
                    .text_option("--to")?
                    .ok_or(CliError::MissingValue("--to"))?,
            )?,
            host: host_option(args)?,
        },
        Some("close") => WindowCommand::Close,
        Some("destroy") => WindowCommand::Destroy {
            logical_id: logical_window_id(args)?,
        },
        Some("rename") => {
            let reset = args.flag("--reset");
            match (reset, args.words()?) {
                (true, None) => WindowCommand::ResetTitle,
                (true, Some(_)) => return Err(CliError::InvalidValue("TITLE or --reset")),
                (false, Some(title)) => WindowCommand::Rename {
                    title: clean_title(&title).ok_or(CliError::InvalidValue("TITLE"))?,
                },
                (false, None) => {
                    return Err(CliError::MissingArgument {
                        command: "window",
                        what: "TITLE or --reset",
                    });
                }
            }
        }
        Some("focus-space") => WindowCommand::FocusSpace {
            space: space_id(args, "SPACE")?,
            host: host_option(args)?,
        },
        Some("fullscreen") => WindowCommand::Fullscreen(switch(args.positional())?),
        Some("size") => WindowCommand::Size(args.positional().map(size).transpose()?),
        Some("detach") => WindowCommand::Detach,
        Some("reconnect") => WindowCommand::Reconnect,
        _ => return Err(unknown("window", verb)),
    })
}

fn logical_window_id(args: &mut Args) -> Result<u64, CliError> {
    logical_window_id_value(&args.required_text("LOGICAL_ID")?)
}

fn logical_window_id_value(value: &str) -> Result<u64, CliError> {
    value
        .parse::<u64>()
        .ok()
        .filter(|id| *id != 0)
        .ok_or(CliError::InvalidValue("LOGICAL_ID"))
}

fn space_id(args: &mut Args, name: &'static str) -> Result<String, CliError> {
    let id = args.required_text(name)?;
    if id.is_empty() || id.len() > MAX_WINDOW_SCOPE_BYTES || id.chars().any(char::is_control) {
        return Err(CliError::InvalidValue(name));
    }
    Ok(id)
}

fn host_option(args: &mut Args) -> Result<Option<String>, CliError> {
    args.text_option("--host")?
        .map(|host| {
            if host.len() <= MAX_WINDOW_SCOPE_BYTES && !host.chars().any(char::is_control) {
                Ok(host)
            } else {
                Err(CliError::InvalidValue("HOST"))
            }
        })
        .transpose()
}

/// `WIDTHxHEIGHT` in points, each within what a screen can hold.
fn size(text: std::ffi::OsString) -> Result<Size, CliError> {
    text.to_str()
        .and_then(|text| text.split_once(['x', 'X']))
        .and_then(|(width, height)| Some((width.parse().ok()?, height.parse().ok()?)))
        .filter(|(width, height)| (200..=16_384).contains(width) && (150..=16_384).contains(height))
        .map(|(width, height)| Size { width, height })
        .ok_or(CliError::InvalidValue("WIDTHxHEIGHT"))
}

/// The panel names `ui panel` takes, as its errors and help name them.
const PANELS: &str =
    "workspaces|overview|pull-requests|issues|tasks|security|automations|ports|usage|traces";

pub(super) fn ui(args: &mut Args) -> Result<UiCommand, CliError> {
    let verb = args.verb().ok_or(CliError::MissingArgument {
        command: "ui",
        what: "sidebar|statusbar|menubar|font-size|panel|agent-group|traces|agent-sidebar|agent-recap|agent-sidebar-config",
    })?;
    Ok(match verb.to_str() {
        Some("agent-sidebar") => UiCommand::AgentSidebar,
        Some("agent-recap") => {
            let pane = args
                .text_option("--pane")?
                .ok_or(CliError::MissingValue("--pane"))?;
            if pane.is_empty() || pane.len() > MAX_AGENT_SIDEBAR_PANE_ID_BYTES {
                return Err(CliError::InvalidValue("PANE"));
            }
            UiCommand::AgentRecap { pane }
        }
        Some("agent-sidebar-config") => UiCommand::AgentSidebarConfig {
            pane_strip: optional_on_off(args.text_option("--pane-strip")?)?,
            status_text: optional_on_off(args.text_option("--status-text")?)?,
        },
        Some("traces") => {
            let host = args.text_option("--host")?;
            let tag = args.text_option("--tag")?;
            let all = args.flag("--all");
            if (host.is_some() && (tag.is_some() || all)) || (tag.is_some() && all) {
                return Err(CliError::InvalidValue("one of --host, --tag, or --all"));
            }
            match (host, tag, all) {
                (Some(id), _, _) if !id.is_empty() && id.len() <= 512 => {
                    UiCommand::TracesFilter(TraceFilter::Host { id })
                }
                (None, Some(tag), _)
                    if sheprd_client::device_tags::normalized(&tag).as_deref()
                        == Some(tag.as_str()) =>
                {
                    UiCommand::TracesFilter(TraceFilter::Tag { tag })
                }
                (None, None, true) => UiCommand::TracesFilter(TraceFilter::All),
                (None, None, false) => UiCommand::Traces,
                _ => return Err(CliError::InvalidValue("trace host ID or device tag")),
            }
        }
        Some("sidebar") => UiCommand::Sidebar(switch(args.positional())?),
        Some("statusbar" | "status-bar") => UiCommand::StatusBar(switch(args.positional())?),
        Some("menubar" | "menu-bar") => UiCommand::MenuBar(switch(args.positional())?),
        Some("panel") => {
            let name = args.required_text(PANELS)?;
            UiCommand::Panel(
                crate::sidebar::ActivityPanel::parse(&name)
                    .ok_or(CliError::InvalidValue(PANELS))?,
            )
        }
        Some("agent-group") => match args.optional_text()? {
            None => UiCommand::AgentGroups,
            Some(name) if name == "all" => UiCommand::AgentGroup(None),
            Some(name) => UiCommand::AgentGroup(Some(name)),
        },
        Some("font-size") => {
            let value = args.required_text("+|-|reset|POINTS")?;
            UiCommand::FontSize(match value.as_str() {
                "+" | "larger" => FontSize::Larger,
                "-" | "smaller" => FontSize::Smaller,
                "reset" => FontSize::Reset,
                points => FontSize::Points {
                    points: points
                        .parse()
                        .ok()
                        .filter(|points| (8..=48).contains(points))
                        .ok_or(CliError::InvalidValue("POINTS (8-48)"))?,
                },
            })
        }
        _ => return Err(unknown("ui", verb)),
    })
}

fn optional_on_off(value: Option<String>) -> Result<Option<bool>, CliError> {
    value
        .map(|value| match value.as_str() {
            "on" => Ok(true),
            "off" => Ok(false),
            _ => Err(CliError::InvalidValue("on|off")),
        })
        .transpose()
}
