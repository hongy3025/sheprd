use crate::{
    SheprdWindow,
    i18n::Localize,
    menu::Page,
    window::ownership::{available_routes_for_window, resolve_space_group},
    window_ownership::{SessionRoute, SpaceGroup, WindowRecord},
    window_state::WindowState,
};
use gpui::{prelude::*, *};
use sheprd_session::Keeper;

pub(crate) fn group_for(
    window: &SheprdWindow,
    keeper: Keeper,
    workspace_id: &str,
) -> Option<SpaceGroup> {
    let endpoint = window.endpoints.get(window.selected_endpoint)?;
    let route = SessionRoute::for_endpoint(endpoint, keeper).ok()?;
    let key = crate::window_ownership::SpaceKey::new(route, keeper, workspace_id).ok()?;
    resolve_space_group(window, &key).ok()
}

impl SheprdWindow {
    pub(super) fn open_move_to_window(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        self.menu.page = Some(Page::MoveWindow);
        self.menu.selected = None;
        cx.notify();
    }

    pub(in crate::menu) fn move_window_destinations(&self, cx: &App) -> Vec<WindowRecord> {
        let Some(target) = self.menu.target.as_ref() else {
            return Vec::new();
        };
        let Some(group) = target.move_group.as_ref() else {
            return Vec::new();
        };
        let Some(source) = self.logical_window_id else {
            return Vec::new();
        };
        let Some(state) = cx.try_global::<WindowState>() else {
            return Vec::new();
        };
        if !state.owns_group(group, source) {
            return Vec::new();
        }
        let route = &group.primary().route;
        let connectable = self.endpoints.iter().any(|endpoint| {
            endpoint.enabled
                && SessionRoute::for_endpoint(endpoint, group.primary().keeper)
                    .is_ok_and(|candidate| &candidate == route)
        });
        let records = state.records().to_vec();
        records
            .iter()
            .filter(|record| record.id != source)
            .filter(|record| {
                if !connectable {
                    return false;
                }
                if record.main && !record.open {
                    return true;
                }
                available_routes_for_window(record.id, group.primary().keeper, source, cx)
                    .contains(route)
            })
            .cloned()
            .collect()
    }

    pub(in crate::menu) fn render_move_to_window(&self, cx: &mut Context<Self>) -> Div {
        let theme = &self.theme;
        let destinations = self.move_window_destinations(cx);
        let state = cx.try_global::<WindowState>();
        let mut body = div().flex().flex_col();
        if destinations.is_empty() {
            body = body.child(
                div()
                    .px(px(8.))
                    .py(px(6.))
                    .text_color(rgb(theme.muted))
                    .child(crate::i18n::fl!("worktree-popover-window-no-destinations")),
            );
        }
        for (index, record) in destinations.into_iter().enumerate() {
            let id = record.id;
            let name = state
                .map(|state| {
                    crate::menus::window_directory::record_title(&record, state.records(), state)
                })
                .unwrap_or_else(|| format!("{} {id}", crate::i18n::fl!("worktree-popover-window")));
            let status = if record.open {
                crate::i18n::fl!("worktree-popover-window-open")
            } else {
                crate::i18n::fl!("worktree-popover-window-closed")
            };
            let selected = self.menu.selected == Some(index);
            let accessible = format!("{name}, {status}, {id}");
            let selector = format!("move-window-destination-{id}");
            body = body.child(
                div()
                    .id(selector.clone())
                    .debug_selector(move || selector.clone())
                    .role(Role::MenuItem)
                    .aria_label(accessible)
                    .min_h(px(self.config.ui.line_height() + 12.))
                    .px(px(8.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.))
                    .cursor_pointer()
                    .when(selected, |row| row.bg(rgb(theme.active)))
                    .hover(|row| row.bg(rgb(theme.active)))
                    .child(div().min_w_0().truncate().child(name))
                    .child(div().flex_none().text_color(rgb(theme.muted)).child(status))
                    .on_hover(cx.listener(move |this, hovered, _, cx| {
                        if *hovered {
                            this.menu.selected = Some(index);
                            cx.notify();
                        }
                    }))
                    .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                        if event.click_count() == 1 {
                            this.move_space_to_window(id, window, cx);
                        }
                    })),
            );
        }
        body
    }

    pub(in crate::menu) fn move_window_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.stop_propagation();
        window.prevent_default();
        let destinations = self.move_window_destinations(cx);
        match event.keystroke.key.as_str() {
            "escape" => self.dismiss_menu(window, cx),
            "backspace" => {
                self.menu.page = Some(Page::Workspace);
                self.menu.selected = None;
                cx.notify();
            }
            "up" | "down" if !destinations.is_empty() => {
                let count = destinations.len();
                self.menu.selected =
                    Some(match (self.menu.selected, event.keystroke.key.as_str()) {
                        (None, "up") => count - 1,
                        (None, _) => 0,
                        (Some(index), "up") => (index + count - 1) % count,
                        (Some(index), _) => (index + 1) % count,
                    });
                cx.notify();
            }
            "enter" => {
                let index = self.menu.selected.unwrap_or(0);
                if let Some(destination) = destinations.get(index) {
                    self.move_space_to_window(destination.id, window, cx);
                }
            }
            _ => {}
        }
    }

    pub(in crate::menu) fn move_space_to_window(
        &mut self,
        destination: crate::window_ownership::LogicalWindowId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(target) = self.menu.target.as_ref() else {
            return;
        };
        let Some(group) = target.move_group.clone() else {
            return;
        };
        let latest = group_for(self, target.keeper, &target.id);
        if latest.as_ref() != Some(&group)
            || !self
                .move_window_destinations(cx)
                .iter()
                .any(|record| record.id == destination)
        {
            self.show_flash(
                crate::window::Flash::warning(
                    crate::window_ownership::Error::WorkspaceUnavailable.localize(),
                ),
                cx,
            );
            return;
        }
        if let Err(error) = self.move_space_group(&group, destination, cx) {
            self.show_flash(crate::window::Flash::warning(error.localize()), cx);
            return;
        }
        self.dismiss_menu(window, cx);
    }
}
