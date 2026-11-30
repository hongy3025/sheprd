//! Custom Commands: add, edit, reorder, and delete local external commands
//! shown in the Space context menu.
// i18n: migrated
use super::{SettingsWindow, ui};
use crate::{
    config::{
        Config, CustomCommand, corners,
        custom_commands::{detect_common_commands, merge_detected_commands},
    },
    i18n::fl,
    notifications::safe_text,
    search_input::SearchInput,
};
use gpui::{prelude::*, *};

#[derive(Default)]
pub(in crate::settings_window) struct CustomCommandsPage {
    editing: Option<Editing>,
}

impl CustomCommandsPage {
    #[cfg(test)]
    pub(in crate::settings_window) fn name_input(&self) -> Option<&Entity<SearchInput>> {
        self.editing.as_ref().map(|editing| &editing.name)
    }

    #[cfg(test)]
    pub(in crate::settings_window) fn path_input(&self) -> Option<&Entity<SearchInput>> {
        self.editing.as_ref().map(|editing| &editing.path)
    }

    #[cfg(test)]
    pub(in crate::settings_window) fn arguments_input(&self) -> Option<&Entity<SearchInput>> {
        self.editing.as_ref().map(|editing| &editing.arguments)
    }
}

struct Editing {
    index: Option<usize>,
    name: Entity<SearchInput>,
    path: Entity<SearchInput>,
    arguments: Entity<SearchInput>,
    terminal: bool,
    _watchers: [Subscription; 2],
}

impl SettingsWindow {
    fn edit_custom_command(
        &mut self,
        index: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let cmd = index
            .and_then(|i| self.config.custom_commands.get(i).cloned())
            .unwrap_or_default();
        let make_input = |value: &str, placeholder: fn() -> String, cx: &mut Context<Self>| {
            let font = self.config.ui.clone();
            let theme = self.theme.clone();
            cx.new(|cx| {
                let mut input = SearchInput::new(cx);
                input.set_appearance(font, theme, cx);
                input.set_placeholder_with(placeholder, cx);
                input.set_text_at(value, value.len(), cx);
                input
            })
        };
        let name = make_input(
            &cmd.name,
            || fl!("settings-custom-commands-name-placeholder"),
            cx,
        );
        let path = make_input(
            &cmd.path,
            || fl!("settings-custom-commands-path-placeholder"),
            cx,
        );
        let arguments = make_input(
            &cmd.arguments,
            || fl!("settings-custom-commands-arguments-placeholder"),
            cx,
        );
        let focus = name.read(cx).focus.clone();
        let watchers = [
            cx.observe(&name, |_, _, cx| cx.notify()),
            cx.observe(&path, |_, _, cx| cx.notify()),
        ];
        self.custom_commands.editing = Some(Editing {
            index,
            name,
            path,
            arguments,
            terminal: cmd.terminal,
            _watchers: watchers,
        });
        window.focus(&focus, cx);
        cx.notify();
    }

    fn save_custom_command(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editing) = &self.custom_commands.editing else {
            return;
        };
        let cmd = CustomCommand {
            name: editing.name.read(cx).text().trim().to_owned(),
            path: editing.path.read(cx).text().trim().to_owned(),
            arguments: editing.arguments.read(cx).text().trim().to_owned(),
            terminal: editing.terminal,
        };
        if !cmd.is_valid() {
            return;
        }
        let mut commands = self.config.custom_commands.clone();
        match editing.index {
            Some(i) if i < commands.len() => commands[i] = cmd,
            _ => commands.push(cmd),
        }
        self.custom_commands.editing = None;
        self.persist_custom_commands(commands, cx);
        window.focus(&self.focus, cx);
    }

    fn cancel_custom_command(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.custom_commands.editing = None;
        window.focus(&self.focus, cx);
        cx.notify();
    }

    fn persist_custom_commands(&mut self, commands: Vec<CustomCommand>, cx: &mut Context<Self>) {
        self.config.custom_commands = commands.clone();
        self.config.custom_commands_seeded = true;
        #[cfg(not(test))]
        self.save_native(move || Config::set_custom_commands(&commands), cx);
        #[cfg(test)]
        let _ = Config::set_custom_commands as fn(&[CustomCommand]) -> crate::Result<()>;
        cx.notify();
    }

    fn detect_and_add_custom_commands(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let detected = cx
                .background_executor()
                .spawn(async { detect_common_commands() })
                .await;
            let _ = this.update(cx, |this, cx| {
                let (merged, changed) =
                    merge_detected_commands(&this.config.custom_commands, detected);
                if changed {
                    this.persist_custom_commands(merged, cx);
                }
            });
        })
        .detach();
    }

    pub(in crate::settings_window) fn render_custom_commands(&self, cx: &mut Context<Self>) -> Div {
        let theme = &self.theme;
        let list = &self.config.custom_commands;
        let count = list.len();
        let editing = self.custom_commands.editing.as_ref();
        let add = ui::row(
            theme,
            "custom-commands-add",
            fl!("settings-custom-commands-add"),
        )
        .description(fl!("settings-custom-commands-add-description"))
        .control(
            div()
                .flex()
                .gap(px(6.))
                .child(
                    ui::button(
                        theme,
                        "custom-commands-detect-button",
                        fl!("settings-custom-commands-detect-button"),
                        editing.is_none(),
                    )
                    .when(editing.is_none(), |button| {
                        button.on_click(cx.listener(|this, _, _, cx| {
                            this.detect_and_add_custom_commands(cx);
                        }))
                    }),
                )
                .child(
                    ui::button(
                        theme,
                        "custom-commands-add-button",
                        fl!("settings-custom-commands-add-button"),
                        editing.is_none(),
                    )
                    .when(editing.is_none(), |button| {
                        button.on_click(cx.listener(|this, _, window, cx| {
                            this.edit_custom_command(None, window, cx);
                        }))
                    }),
                ),
        );
        let new_form = editing
            .filter(|editing| editing.index.is_none())
            .map(|editing| self.custom_command_form(editing, cx));
        let is_new = new_form.is_some();
        let rows: Vec<AnyElement> = list
            .iter()
            .enumerate()
            .map(
                |(index, cmd)| match editing.filter(|editing| editing.index == Some(index)) {
                    Some(editing) => self.custom_command_form(editing, cx).into_any_element(),
                    None => self
                        .custom_command_row(index, count, cmd, editing.is_none(), cx)
                        .into_any_element(),
                },
            )
            .collect();
        div()
            .flex()
            .flex_col()
            .min_w_0()
            .child(add)
            .children(new_form)
            .child(ui::section(
                theme,
                &fl!("settings-custom-commands-list"),
                None,
            ))
            .when(count == 0 && !is_new, |page| {
                page.child(
                    div()
                        .debug_selector(|| "custom-commands-empty".into())
                        .py(px(10.))
                        .child(self.control_note(fl!("settings-custom-commands-empty"))),
                )
            })
            .children(rows)
    }

    fn custom_command_row(
        &self,
        index: usize,
        count: usize,
        cmd: &CustomCommand,
        enabled: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let theme = &self.theme;
        let button = |name: &str, label: String, on: bool| {
            ui::button(theme, format!("custom-command-{name}-{index}"), label, on)
        };
        let up_on = enabled && index > 0;
        let up = button("up", fl!("settings-custom-commands-up"), up_on).when(up_on, |button| {
            button.on_click(cx.listener(move |this, _, _, cx| {
                let mut commands = this.config.custom_commands.clone();
                if index > 0 && index < commands.len() {
                    commands.swap(index - 1, index);
                    this.persist_custom_commands(commands, cx);
                }
            }))
        });
        let down_on = enabled && index + 1 < count;
        let down =
            button("down", fl!("settings-custom-commands-down"), down_on).when(down_on, |button| {
                button.on_click(cx.listener(move |this, _, _, cx| {
                    let mut commands = this.config.custom_commands.clone();
                    if index + 1 < commands.len() {
                        commands.swap(index, index + 1);
                        this.persist_custom_commands(commands, cx);
                    }
                }))
            });
        let edit = button("edit", fl!("settings-custom-commands-edit"), enabled).when(
            enabled,
            |button| {
                button.on_click(cx.listener(move |this, _, window, cx| {
                    this.edit_custom_command(Some(index), window, cx);
                }))
            },
        );
        let delete = button("delete", fl!("settings-custom-commands-delete"), enabled).when(
            enabled,
            |button| {
                button.on_click(cx.listener(move |this, _, _, cx| {
                    let mut commands = this.config.custom_commands.clone();
                    if index < commands.len() {
                        commands.remove(index);
                        this.persist_custom_commands(commands, cx);
                    }
                }))
            },
        );
        let detail = if cmd.arguments.trim().is_empty() {
            cmd.path.clone()
        } else {
            format!("{} {}", cmd.path, cmd.arguments)
        };
        div()
            .debug_selector(move || format!("custom-command-{index}"))
            .flex()
            .items_center()
            .gap(px(12.))
            .py(px(8.))
            .border_b_1()
            .border_color(rgb(theme.active))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        div()
                            .truncate()
                            .text_size(px(12.))
                            .font_weight(FontWeight::MEDIUM)
                            .child(safe_text(&cmd.name, 80)),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(11.))
                            .line_height(px(15.))
                            .text_color(rgb(theme.subtext()))
                            .child(safe_text(&detail, 240)),
                    ),
            )
            .child(
                div()
                    .flex_none()
                    .flex()
                    .gap(px(6.))
                    .child(up)
                    .child(down)
                    .child(edit)
                    .child(delete),
            )
    }

    fn custom_command_form(&self, editing: &Editing, cx: &mut Context<Self>) -> Div {
        let theme = &self.theme;
        let ready = !editing.name.read(cx).text().trim().is_empty()
            && !editing.path.read(cx).text().trim().is_empty();
        let field = |selector: &'static str| {
            div()
                .debug_selector(move || selector.into())
                .px(px(8.))
                .py(px(6.))
                .rounded(px(corners::CONTROL))
                .border_1()
                .border_color(rgb(theme.active))
                .bg(rgb(theme.background))
        };
        let label = |text: String| {
            div()
                .text_size(px(11.))
                .text_color(rgb(theme.subtext()))
                .child(text)
        };
        div()
            .debug_selector(|| "custom-command-form".into())
            .flex()
            .flex_col()
            .gap(px(6.))
            .my(px(8.))
            .p(px(12.))
            .rounded(px(corners::CONTROL))
            .border_1()
            .border_color(rgb(theme.active))
            .bg(rgb(theme.surface))
            .child(label(fl!("settings-custom-commands-name")))
            .child(field("custom-command-name").child(editing.name.clone()))
            .child(label(fl!("settings-custom-commands-path")))
            .child(field("custom-command-path").child(editing.path.clone()))
            .child(label(fl!("settings-custom-commands-arguments")))
            .child(field("custom-command-arguments").child(editing.arguments.clone()))
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(rgb(theme.subtext()))
                    .child(fl!("settings-custom-commands-placeholders")),
            )
            .child(
                div()
                    .id("custom-command-terminal")
                    .debug_selector(|| "custom-command-terminal".into())
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .py(px(4.))
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        if let Some(editing) = &mut this.custom_commands.editing {
                            editing.terminal = !editing.terminal;
                            cx.notify();
                        }
                    }))
                    .child(
                        div()
                            .size(px(14.))
                            .rounded(px(3.))
                            .border_1()
                            .border_color(rgb(if editing.terminal {
                                theme.primary()
                            } else {
                                theme.active
                            }))
                            .when(editing.terminal, |box_div| {
                                box_div.bg(rgb(theme.primary())).flex().items_center().justify_center().child(
                                    svg()
                                        .path("icons/check.svg")
                                        .size(px(10.))
                                        .text_color(rgb(theme.text_on(theme.primary()))),
                                )
                            }),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(rgb(theme.foreground))
                            .child(fl!("settings-custom-commands-terminal")),
                    ),
            )
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap(px(8.))
                    .child(
                        ui::button(
                            theme,
                            "custom-command-cancel",
                            fl!("settings-custom-commands-cancel"),
                            true,
                        )
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.cancel_custom_command(window, cx);
                        })),
                    )
                    .child(
                        ui::button(
                            theme,
                            "custom-command-save",
                            fl!("settings-custom-commands-save"),
                            ready,
                        )
                        .when(ready, |button| {
                            button.on_click(cx.listener(|this, _, window, cx| {
                                this.save_custom_command(window, cx);
                            }))
                        }),
                    ),
            )
    }
}
