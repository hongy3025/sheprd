#![allow(clippy::unwrap_used)]
use super::*;
use crate::{
    window::{
        main_window::MainWindow,
        ownership::{activate_window_record, close_window_record},
    },
    window_ownership::LogicalWindowId,
    window_state::WindowState,
};
use gpui::{App, Bounds, Context, Window, px, size};

fn owned_fixture(window: &mut Window, cx: &mut Context<SheprdWindow>) -> SheprdWindow {
    let view = fixture_window(window, cx);
    WindowState::observe(window, cx);
    view
}

fn install_window_state(cx: &mut App) {
    WindowState::default().install(cx);
    let bounds = Bounds::centered(None, size(px(1200.), px(780.)), cx);
    WindowState::placement(bounds, cx).unwrap();
}

fn close_auxiliary(cx: &mut gpui::TestAppContext) -> LogicalWindowId {
    cx.update(|cx| WindowState::begin_explicit(cx).unwrap());
    let window = cx.add_window(owned_fixture);
    let runtime_id = window.window_id();
    let logical_id = cx.update(|cx| {
        cx.global::<WindowState>()
            .logical_id_for(runtime_id)
            .unwrap()
    });
    cx.update(|cx| close_window_record(logical_id, runtime_id, cx).unwrap());
    cx.run_until_parked();
    logical_id
}

#[gpui::test]
fn selecting_a_closed_window_reopens_only_that_logical_record(cx: &mut gpui::TestAppContext) {
    cx.update(install_window_state);
    let _main = cx.add_window(owned_fixture);
    let selected = close_auxiliary(cx);
    let other = close_auxiliary(cx);

    let runtime_id = cx.update(|cx| activate_window_record(selected, cx).unwrap());
    cx.run_until_parked();

    cx.update(|cx| {
        let state = cx.global::<WindowState>();
        assert!(state.record(selected).unwrap().open);
        assert!(!state.record(other).unwrap().open);
        assert_eq!(state.runtime_id_for(selected), Some(runtime_id));
        assert_eq!(state.runtime_id_for(other), None);
        assert_eq!(MainWindow::all(cx).len(), 2);
    });
}
