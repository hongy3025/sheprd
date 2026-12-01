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

#[gpui::test]
fn creating_a_window_prompts_for_title_and_applies_custom_title(cx: &mut gpui::TestAppContext) {
    cx.update(install_window_state);
    let main = cx.add_window(owned_fixture);
    let main_runtime_id = main.window_id();

    main.update(cx, |view, window, cx| {
        view.command(Command::NewWindow, window, cx);
        assert_eq!(view.menu.page, Some(Page::WindowCreate));
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(cx.update(|cx| MainWindow::all(cx).len()), 1);

    main.update(cx, |view, window, cx| {
        let Some(crate::window::rename::WindowDialog::Create { input, .. }) =
            view.menu.window_dialog.clone()
        else {
            panic!("expected WindowDialog::Create");
        };
        input.update(cx, |input, cx| {
            input.set_text_at("  Backend  ", "  Backend  ".len(), cx);
        });
        view.submit_window_create(window, cx);
        assert_eq!(view.menu.page, None);
    })
    .unwrap();
    cx.run_until_parked();

    cx.update(|cx| {
        let windows = MainWindow::all(cx);
        assert_eq!(windows.len(), 2);
        let created = windows
            .into_iter()
            .find(|handle| handle.window_id() != main_runtime_id)
            .unwrap();
        let (logical_id, custom_title, title) = created
            .read_with(cx, |view, _| {
                (
                    view.logical_window_id.unwrap(),
                    view.custom_title.clone(),
                    view.title.clone(),
                )
            })
            .unwrap();
        assert_eq!(custom_title.as_deref(), Some("Backend"));
        assert_eq!(title, "Backend");
        let record = cx.global::<WindowState>().record(logical_id).unwrap();
        assert_eq!(record.custom_title.as_deref(), Some("Backend"));
    });
}

#[gpui::test]
fn creating_a_window_rejects_invalid_title_and_allows_blank_default(
    cx: &mut gpui::TestAppContext,
) {
    cx.update(install_window_state);
    let main = cx.add_window(owned_fixture);
    let main_runtime_id = main.window_id();

    main.update(cx, |view, window, cx| {
        view.command(Command::NewWindow, window, cx);
        let Some(crate::window::rename::WindowDialog::Create { input, .. }) =
            view.menu.window_dialog.clone()
        else {
            panic!("expected WindowDialog::Create");
        };
        let too_long = "a".repeat(crate::window_ownership::MAX_CUSTOM_TITLE_BYTES + 1);
        input.update(cx, |input, cx| {
            input.set_text_at(&too_long, too_long.len(), cx);
        });
        view.submit_window_create(window, cx);
        assert_eq!(view.menu.page, Some(Page::WindowCreate));
        assert!(matches!(
            view.menu.window_dialog,
            Some(crate::window::rename::WindowDialog::Create { invalid: true, .. })
        ));
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(cx.update(|cx| MainWindow::all(cx).len()), 1);

    main.update(cx, |view, window, cx| {
        let Some(crate::window::rename::WindowDialog::Create { input, .. }) =
            view.menu.window_dialog.clone()
        else {
            panic!("expected WindowDialog::Create");
        };
        input.update(cx, |input, cx| {
            input.set_text_at("   ", 3, cx);
        });
        view.submit_window_create(window, cx);
        assert_eq!(view.menu.page, None);
    })
    .unwrap();
    cx.run_until_parked();

    cx.update(|cx| {
        let windows = MainWindow::all(cx);
        assert_eq!(windows.len(), 2);
        let created = windows
            .into_iter()
            .find(|handle| handle.window_id() != main_runtime_id)
            .unwrap();
        let (logical_id, custom_title) = created
            .read_with(cx, |view, _| {
                (view.logical_window_id.unwrap(), view.custom_title.clone())
            })
            .unwrap();
        assert_eq!(custom_title, None);
        assert_eq!(
            cx.global::<WindowState>()
                .record(logical_id)
                .unwrap()
                .custom_title,
            None
        );
    });
}
