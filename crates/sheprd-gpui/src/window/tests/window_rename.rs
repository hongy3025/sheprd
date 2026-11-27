#![allow(clippy::unwrap_used)]
use super::*;
use crate::{
    menu::Page, window::main_window::MainWindow, window_ownership::clean_title,
    window_state::WindowState,
};

#[test]
fn custom_window_titles_are_trimmed_and_bounded_in_utf8_bytes() {
    assert_eq!(clean_title("  Review queue  "), Some("Review queue".into()));
    assert_eq!(clean_title(" \t "), None);
    assert_eq!(clean_title("two\nlines"), None);
    assert_eq!(clean_title(&"é".repeat(128)), Some("é".repeat(128)));
    assert_eq!(clean_title(&"é".repeat(129)), None);
}

#[gpui::test]
fn renaming_a_closed_record_does_not_reopen_it(cx: &mut gpui::TestAppContext) {
    cx.update(install_window_state);
    let _main = cx.add_window(owned_fixture);
    let closed = close_auxiliary(cx);

    cx.update(|cx| crate::window::rename::begin_rename_record(closed, cx));
    cx.run_until_parked();
    cx.update(|cx| {
        let state = cx.global::<WindowState>();
        assert!(!state.record(closed).unwrap().open);
        let host = MainWindow::all(cx).into_iter().next().unwrap();
        host.read_with(cx, |view, _| {
            assert_eq!(view.menu.page, Some(Page::WindowRename));
        })
        .unwrap();
    });

    cx.update(|cx| {
        let title = clean_title("  Background task  ").unwrap();
        crate::window::rename::apply_window_title(closed, Some(title), cx).unwrap();
    });
    cx.run_until_parked();

    cx.update(|cx| {
        let state = cx.global::<WindowState>();
        let record = state.record(closed).unwrap();
        assert!(!record.open);
        assert_eq!(record.custom_title.as_deref(), Some("Background task"));
        assert_eq!(state.runtime_id_for(closed), None);
        assert_eq!(MainWindow::all(cx).len(), 1);
    });
}

#[gpui::test]
fn renaming_and_resetting_an_open_window_updates_its_title(cx: &mut gpui::TestAppContext) {
    cx.update(install_window_state);
    let window = cx.add_window(owned_fixture);
    let runtime_id = window.window_id();
    let logical_id = cx.update(|cx| {
        cx.global::<WindowState>()
            .logical_id_for(runtime_id)
            .unwrap()
    });

    cx.update(|cx| {
        let title = clean_title("  Review  ").unwrap();
        crate::window::rename::apply_window_title(logical_id, Some(title), cx).unwrap();
    });
    cx.run_until_parked();
    cx.update(|cx| {
        let handle = MainWindow::all(cx)
            .into_iter()
            .find(|handle| handle.window_id() == runtime_id)
            .unwrap();
        handle
            .read_with(cx, |view, _| {
                assert_eq!(view.custom_title.as_deref(), Some("Review"));
                assert_eq!(view.title, "Review");
            })
            .unwrap();
    });

    cx.update(|cx| crate::window::rename::apply_window_title(logical_id, None, cx).unwrap());
    cx.run_until_parked();
    cx.update(|cx| {
        let state = cx.global::<WindowState>();
        assert_eq!(state.record(logical_id).unwrap().custom_title, None);
        let handle = MainWindow::all(cx)
            .into_iter()
            .find(|handle| handle.window_id() == runtime_id)
            .unwrap();
        handle
            .read_with(cx, |view, _| {
                assert_ne!(view.title, "Review");
                assert_eq!(view.custom_title, None);
            })
            .unwrap();
    });
}

#[gpui::test]
fn destroying_a_window_waits_for_confirmation(cx: &mut gpui::TestAppContext) {
    cx.update(install_window_state);
    let main = cx.add_window(owned_fixture);
    let main_id = main.window_id();
    let auxiliary = close_auxiliary(cx);

    cx.update(|cx| crate::window::rename::begin_destroy_record(auxiliary, cx));
    cx.run_until_parked();

    cx.update(|cx| {
        let state = cx.global::<WindowState>();
        assert!(state.record(auxiliary).is_some());
        let host = MainWindow::all(cx)
            .into_iter()
            .find(|window| window.window_id() == main_id)
            .unwrap();
        host.read_with(cx, |view, _| {
            assert_eq!(view.menu.page, Some(Page::WindowDestroy));
        })
        .unwrap();
    });

    cx.update(|cx| {
        let host = MainWindow::all(cx)
            .into_iter()
            .find(|window| window.window_id() == main_id)
            .unwrap();
        host.update(cx, |view, window, cx| {
            view.confirm_window_destroy(window, cx);
        })
        .unwrap();
    });
    cx.run_until_parked();

    cx.update(|cx| {
        let state = cx.global::<WindowState>();
        assert!(state.record(auxiliary).is_none());
        assert_eq!(MainWindow::all(cx).len(), 1);
    });
}

#[gpui::test]
fn confirming_destroy_removes_only_the_open_auxiliary_instance(cx: &mut gpui::TestAppContext) {
    cx.update(install_window_state);
    let main = cx.add_window(owned_fixture);
    let main_runtime_id = main.window_id();
    cx.update(|cx| WindowState::begin_explicit(cx).unwrap());
    let auxiliary = cx.add_window(owned_fixture);
    let runtime_id = auxiliary.window_id();
    let logical_id = cx.update(|cx| {
        cx.global::<WindowState>()
            .logical_id_for(runtime_id)
            .unwrap()
    });

    cx.update(|cx| crate::window::rename::begin_destroy_record(logical_id, cx));
    cx.run_until_parked();
    let host = cx.update(|cx| {
        MainWindow::all(cx)
            .into_iter()
            .find(|handle| {
                handle
                    .read_with(cx, |view, _| view.menu.page == Some(Page::WindowDestroy))
                    .unwrap()
            })
            .unwrap()
    });
    cx.update(|cx| {
        host.update(cx, |view, window, cx| {
            view.confirm_window_destroy(window, cx);
        })
        .unwrap();
    });
    cx.run_until_parked();

    cx.update(|cx| {
        let state = cx.global::<WindowState>();
        assert!(state.record(logical_id).is_none());
        assert_eq!(state.runtime_id_for(logical_id), None);
        let remaining = MainWindow::all(cx);
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].window_id(), main_runtime_id);
    });
}
