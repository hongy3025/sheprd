//! Custom titles and the confirmation shown before a logical window is
//! destroyed. A Closed record stays Closed while it is renamed or reset.

use crate::{
    i18n::fl,
    menu::Page,
    search_input::SearchInput,
    window::{SheprdWindow, main_window::MainWindow},
    window_ownership::{
        Error as OwnershipError, LogicalWindowId, MAX_CUSTOM_TITLE_BYTES, clean_title,
    },
    window_state::WindowState,
};
use gpui::{prelude::*, *};

#[derive(Clone)]
pub(crate) enum WindowDialog {
    Create {
        input: Entity<SearchInput>,
        invalid: bool,
    },
    Rename {
        id: LogicalWindowId,
        input: Entity<SearchInput>,
        invalid: bool,
    },
    Destroy {
        id: LogicalWindowId,
        spaces: usize,
        failed: bool,
    },
}

fn dialog_host(cx: &App) -> Option<MainWindow> {
    let active = cx.active_window().map(|window| window.window_id());
    let mut windows = MainWindow::all(cx);
    if let Some(index) = windows
        .iter()
        .position(|window| Some(window.window_id()) == active)
    {
        return Some(windows.swap_remove(index));
    }
    windows.into_iter().next()
}

pub(crate) fn begin_create_window(cx: &mut App) -> bool {
    let Some(host) = dialog_host(cx) else {
        return false;
    };
    match host.update(cx, |view, window, cx| {
        view.open_create_window_dialog(window, cx)
    }) {
        Ok(opened) => opened,
        Err(error) => {
            tracing::warn!(%error, "Cannot open create window dialog");
            false
        }
    }
}

pub(crate) fn begin_rename_record(id: LogicalWindowId, cx: &mut App) {
    let Some(custom_title) = cx
        .try_global::<WindowState>()
        .and_then(|state| state.record(id))
        .map(|record| record.custom_title.clone())
    else {
        return;
    };
    let Some(host) = dialog_host(cx) else {
        return;
    };
    if let Err(error) = host.update(cx, move |view, window, cx| {
        if !view.open_menu(window, cx) {
            return;
        }
        let input = cx.new(SearchInput::new);
        let font = view.config.ui.clone();
        let theme = view.theme.clone();
        input.update(cx, |input, cx| {
            input.set_appearance(font, theme, cx);
            input.set_placeholder_with(|| fl!("window-rename-placeholder"), cx);
            if let Some(title) = custom_title {
                input.set_text_at(&title, title.len(), cx);
            }
        });
        let focus = input.read(cx).focus.clone();
        window.focus(&focus, cx);
        view.menu.window_dialog = Some(WindowDialog::Rename {
            id,
            input,
            invalid: false,
        });
        view.menu.page = Some(Page::WindowRename);
        cx.notify();
    }) {
        tracing::warn!(%error, "Cannot open logical window rename dialog");
    }
}

pub(crate) fn begin_destroy_record(id: LogicalWindowId, cx: &mut App) {
    let _ = begin_destroy_record_in(id, None, cx);
}

pub(crate) fn begin_destroy_record_in(
    id: LogicalWindowId,
    preferred_runtime_id: Option<WindowId>,
    cx: &mut App,
) -> bool {
    let Some((main, spaces)) = cx.try_global::<WindowState>().and_then(|state| {
        state
            .record(id)
            .map(|record| (record.main, state.owned_space_count(id)))
    }) else {
        return false;
    };
    if main {
        return false;
    }
    let host = match preferred_runtime_id {
        Some(runtime_id) => MainWindow::all(cx)
            .into_iter()
            .find(|window| window.window_id() == runtime_id),
        None => dialog_host(cx),
    };
    let Some(host) = host else {
        return false;
    };
    match host.update(cx, move |view, window, cx| {
        if !view.open_menu(window, cx) {
            return false;
        }
        view.menu.window_dialog = Some(WindowDialog::Destroy {
            id,
            spaces,
            failed: false,
        });
        view.menu.page = Some(Page::WindowDestroy);
        cx.notify();
        true
    }) {
        Ok(opened) => opened,
        Err(error) => {
            tracing::warn!(%error, "Cannot open logical window destroy dialog");
            false
        }
    }
}

/// Persists a validated custom title and updates only an already-open native
/// instance. The caller schedules this after its current view update.
pub(crate) fn apply_window_title(
    id: LogicalWindowId,
    title: Option<String>,
    cx: &mut App,
) -> Result<()> {
    let Some(state) = cx.try_global::<WindowState>() else {
        return Err(OwnershipError::WindowUnavailable.into());
    };
    let Some(runtime_id) = state.runtime_id_for(id) else {
        if state.record(id).is_none() {
            return Err(OwnershipError::WindowUnavailable.into());
        }
        if !cx
            .global_mut::<WindowState>()
            .set_custom_title(id, title.clone())
        {
            return Err(OwnershipError::WindowUnavailable.into());
        }
        crate::menus::install(cx);
        cx.refresh_windows();
        return Ok(());
    };
    if !cx
        .global_mut::<WindowState>()
        .set_custom_title(id, title.clone())
    {
        return Err(OwnershipError::WindowUnavailable.into());
    }
    sync_native_title(id, Some(runtime_id), title, cx);
    Ok(())
}

fn sync_native_title(
    id: LogicalWindowId,
    runtime_id: Option<WindowId>,
    custom_title: Option<String>,
    cx: &mut App,
) {
    if let Some(runtime_id) = runtime_id
        && let Some(handle) = MainWindow::all(cx)
            .into_iter()
            .find(|handle| handle.window_id() == runtime_id)
    {
        match handle.update(cx, |view, window, _| {
            if view.logical_window_id != Some(id) {
                return None;
            }
            view.custom_title = custom_title;
            view.sync_window_title(window);
            Some(view.title.clone())
        }) {
            Ok(Some(title)) => {
                if cx.has_global::<WindowState>() {
                    cx.global_mut::<WindowState>()
                        .set_live_title(runtime_id, title);
                }
            }
            Ok(None) => {}
            Err(error) => tracing::warn!(%error, "Cannot update logical window title"),
        }
    }
    crate::menus::install(cx);
    cx.refresh_windows();
}

pub(crate) fn reset_window_title(id: LogicalWindowId, cx: &mut App) -> Result<()> {
    if !cx
        .try_global::<WindowState>()
        .is_some_and(|state| state.record(id).is_some())
    {
        return Err(OwnershipError::WindowUnavailable.into());
    }
    cx.defer(move |cx| {
        if let Err(error) = apply_window_title(id, None, cx) {
            tracing::warn!(%error, "Cannot reset logical window title");
        }
    });
    Ok(())
}

fn title_input_body(
    selector: &'static str,
    description: String,
    input: Entity<SearchInput>,
    invalid: bool,
    theme: &crate::config::Theme,
) -> Div {
    div()
        .debug_selector(move || selector.into())
        .p(px(16.))
        .flex()
        .flex_col()
        .gap(px(12.))
        .child(description)
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(fl!("window-rename-name"))
                .child(input),
        )
        .when(invalid, |body| {
            body.child(
                div()
                    .text_color(crate::menu::danger(theme))
                    .child(fl!("window-rename-invalid", max = MAX_CUSTOM_TITLE_BYTES)),
            )
        })
}

impl SheprdWindow {
    pub(crate) fn open_create_window_dialog(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.open_menu(window, cx) {
            return false;
        }
        let input = cx.new(SearchInput::new);
        let font = self.config.ui.clone();
        let theme = self.theme.clone();
        input.update(cx, |input, cx| {
            input.set_appearance(font, theme, cx);
            input.set_placeholder_with(|| fl!("window-rename-placeholder"), cx);
        });
        let focus = input.read(cx).focus.clone();
        window.focus(&focus, cx);
        self.menu.window_dialog = Some(WindowDialog::Create {
            input,
            invalid: false,
        });
        self.menu.page = Some(Page::WindowCreate);
        cx.notify();
        true
    }

    pub(crate) fn window_dialog_page(&self, cx: &mut Context<Self>) -> Option<Div> {
        let dialog = self.menu.window_dialog.clone()?;
        if !matches!(
            self.menu.page,
            Some(Page::WindowCreate | Page::WindowRename | Page::WindowDestroy)
        ) {
            return None;
        }
        let theme = &self.theme;
        let title = match &dialog {
            WindowDialog::Create { .. } => fl!("window-create-title"),
            WindowDialog::Rename { .. } => fl!("window-rename-title"),
            WindowDialog::Destroy { .. } => fl!("window-destroy-title"),
        };
        let body = match dialog.clone() {
            WindowDialog::Create { input, invalid } => title_input_body(
                "window-create-body",
                fl!("window-create-description"),
                input,
                invalid,
                theme,
            ),
            WindowDialog::Rename { input, invalid, .. } => title_input_body(
                "window-rename-body",
                fl!("window-rename-description"),
                input,
                invalid,
                theme,
            ),
            WindowDialog::Destroy { id, spaces, failed } => div()
                .debug_selector(|| "window-destroy-body".into())
                .p(px(16.))
                .flex()
                .flex_col()
                .gap(px(12.))
                .child(fl!(
                    "window-destroy-description",
                    id = id.to_string(),
                    spaces = spaces.to_string()
                ))
                .when(failed, |body| {
                    body.child(
                        div()
                            .text_color(crate::menu::danger(theme))
                            .child(fl!("window-destroy-failed")),
                    )
                }),
        };
        let confirm_label = match dialog {
            WindowDialog::Create { .. } => fl!("window-create-confirm"),
            WindowDialog::Rename { .. } => fl!("window-rename-save"),
            WindowDialog::Destroy { .. } => fl!("window-destroy-confirm"),
        };
        let footer = div()
            .debug_selector(|| "window-dialog-footer".into())
            .flex_none()
            .p(px(16.))
            .border_t_1()
            .border_color(rgb(theme.active))
            .flex()
            .justify_end()
            .gap(px(8.))
            .child(
                div()
                    .id("window-dialog-cancel")
                    .debug_selector(|| "window-dialog-cancel".into())
                    .p(px(8.))
                    .rounded(px(crate::config::corners::CONTROL))
                    .cursor_pointer()
                    .hover(|style| style.bg(rgb(theme.active)))
                    .child(fl!("window-dialog-cancel"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        cx.stop_propagation();
                        this.dismiss_menu(window, cx);
                    })),
            )
            .child(
                div()
                    .id("window-dialog-confirm")
                    .debug_selector(|| "window-dialog-confirm".into())
                    .p(px(8.))
                    .rounded(px(crate::config::corners::CONTROL))
                    .cursor_pointer()
                    .bg(rgb(theme.active))
                    .child(confirm_label)
                    .on_click(cx.listener(|this, _, window, cx| {
                        cx.stop_propagation();
                        this.submit_window_dialog(window, cx);
                    })),
            );
        Some(
            div()
                .debug_selector(|| "window-dialog".into())
                .flex()
                .flex_col()
                .min_h_0()
                .child(
                    div()
                        .debug_selector(|| "window-dialog-header".into())
                        .flex_none()
                        .p(px(16.))
                        .border_b_1()
                        .border_color(rgb(theme.active))
                        .text_size(px(self.config.ui.size * 1.35))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title),
                )
                .child(body)
                .child(footer),
        )
    }

    pub(crate) fn window_dialog_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let composing = match self.menu.window_dialog.as_ref() {
            Some(WindowDialog::Create { input, .. } | WindowDialog::Rename { input, .. }) => {
                input.read(cx).is_composing()
            }
            _ => false,
        };
        if composing {
            return;
        }
        match event.keystroke.key.as_str() {
            "escape" => {
                cx.stop_propagation();
                window.prevent_default();
                self.dismiss_menu(window, cx);
            }
            "enter" => {
                cx.stop_propagation();
                window.prevent_default();
                self.submit_window_dialog(window, cx);
            }
            _ => {}
        }
    }

    fn submit_window_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.menu.window_dialog.as_ref() {
            Some(WindowDialog::Create { .. }) => self.submit_window_create(window, cx),
            Some(WindowDialog::Rename { .. }) => self.submit_window_rename(window, cx),
            Some(WindowDialog::Destroy { .. }) => self.confirm_window_destroy(window, cx),
            None => {}
        }
    }

    pub(crate) fn submit_window_create(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(WindowDialog::Create { input, .. }) = self.menu.window_dialog.as_ref() else {
            return;
        };
        if input.read(cx).is_composing() {
            return;
        }
        let raw = input.read(cx).text();
        let title = if raw.trim().is_empty() {
            None
        } else if let Some(cleaned) = clean_title(raw) {
            Some(cleaned)
        } else {
            if let Some(WindowDialog::Create { invalid, .. }) = &mut self.menu.window_dialog {
                *invalid = true;
            }
            cx.notify();
            return;
        };
        let target = self.endpoints[0].connection.target.clone();
        self.dismiss_menu(window, cx);
        crate::app::open_additional_window_with_title(target, title, cx);
    }

    fn submit_window_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(WindowDialog::Rename { id, input, .. }) = self.menu.window_dialog.as_ref() else {
            return;
        };
        if input.read(cx).is_composing() {
            return;
        }
        let id = *id;
        let Some(title) = clean_title(input.read(cx).text()) else {
            if let Some(WindowDialog::Rename { invalid, .. }) = &mut self.menu.window_dialog {
                *invalid = true;
            }
            cx.notify();
            return;
        };
        self.dismiss_menu(window, cx);
        cx.defer(move |cx| {
            if let Err(error) = apply_window_title(id, Some(title), cx) {
                tracing::warn!(%error, "Cannot rename logical window");
            }
        });
    }

    pub(super) fn confirm_window_destroy(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(WindowDialog::Destroy { id, .. }) = self.menu.window_dialog.as_ref() else {
            return;
        };
        let id = *id;
        let Some(state) = cx.try_global::<WindowState>() else {
            return;
        };
        if state.record(id).is_none_or(|record| record.main) {
            if let Some(WindowDialog::Destroy { failed, .. }) = &mut self.menu.window_dialog {
                *failed = true;
            }
            cx.notify();
            return;
        }
        let runtime_id = state.runtime_id_for(id);
        if let Err(error) = cx.global_mut::<WindowState>().destroy_auxiliary(id) {
            tracing::warn!(%error, "Cannot destroy logical window");
            if let Some(WindowDialog::Destroy { failed, .. }) = &mut self.menu.window_dialog {
                *failed = true;
            }
            cx.notify();
            return;
        }
        let current_id = window.window_handle().window_id();
        self.dismiss_menu(window, cx);
        if runtime_id == Some(current_id) {
            window.remove_window();
            crate::menus::install(cx);
            cx.refresh_windows();
        } else {
            cx.defer(move |cx| {
                if let Some(runtime_id) = runtime_id {
                    remove_native_window(runtime_id, cx);
                }
                crate::menus::install(cx);
                cx.refresh_windows();
            });
        }
    }
}

fn remove_native_window(runtime_id: WindowId, cx: &mut App) {
    let Some(handle) = MainWindow::all(cx)
        .into_iter()
        .find(|handle| handle.window_id() == runtime_id)
    else {
        return;
    };
    if let Err(error) = handle.update(cx, |_, window, _| window.remove_window()) {
        tracing::warn!(%error, "Cannot close destroyed logical window");
    }
}
