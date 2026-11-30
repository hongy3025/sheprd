#![allow(clippy::unwrap_used)]
use super::*;
use crate::{window_ownership::LogicalWindowId, window_state::WindowState};
use gpui::App;

fn closed_window(title: &str, cx: &mut App) -> LogicalWindowId {
    WindowState::begin_explicit(cx).unwrap();
    let id = WindowState::pending_record(cx).unwrap().id;
    assert!(
        cx.global_mut::<WindowState>()
            .set_custom_title(id, Some(title.to_owned()))
    );
    cx.global_mut::<WindowState>().cancel_pending_open(id);
    id
}

#[gpui::test]
fn window_menu_lists_every_logical_record_in_id_order_with_open_state(
    cx: &mut gpui::TestAppContext,
) {
    cx.update(|cx| {
        WindowState::default().install(cx);
        let main = cx
            .global::<WindowState>()
            .records()
            .iter()
            .find(|record| record.main)
            .unwrap()
            .id;
        assert!(
            cx.global_mut::<WindowState>()
                .set_custom_title(main, Some("Main window".to_owned()))
        );
        let second = closed_window("Build", cx);
        let third = closed_window("Build", cx);
        let records = cx.global::<WindowState>().records().to_vec();

        let window = bar(cx)
            .into_iter()
            .find(|menu| menu.name.as_ref() == "Window")
            .unwrap();
        assert!(
            !window.items.iter().any(|item| matches!(
                item,
                MenuItem::Submenu(menu) if menu.name.as_ref() == "Windows"
            )),
            "Window menu should list logical windows directly, not in a Windows submenu"
        );
        let entries: Vec<_> = window
            .items
            .iter()
            .filter_map(|item| match item {
                MenuItem::Action { name, action, .. }
                    if action.partial_eq(&crate::actions::ActivateLogicalWindow { id: main })
                        || action
                            .partial_eq(&crate::actions::ActivateLogicalWindow { id: second })
                        || action
                            .partial_eq(&crate::actions::ActivateLogicalWindow { id: third }) =>
                {
                    Some((name.to_string(), action))
                }
                _ => None,
            })
            .collect();

        assert_eq!(entries.len(), records.len());
        let labels: Vec<_> = entries.iter().map(|(label, _)| label.clone()).collect();
        let duplicate = |id: LogicalWindowId| {
            fl!(
                "menus-window-title-with-id",
                title = "Build",
                id = id.to_string()
            )
        };
        assert_eq!(
            labels,
            [
                fl!("menus-window-entry-open", title = "Main window"),
                fl!("menus-window-entry-closed", title = duplicate(second)),
                fl!("menus-window-entry-closed", title = duplicate(third)),
            ]
        );
        assert!(
            entries[1]
                .1
                .partial_eq(&crate::actions::ActivateLogicalWindow { id: second })
        );

        assert!(window.items.iter().any(|item| match item {
            MenuItem::Action { action, .. } =>
                action.partial_eq(&crate::actions::RenameCurrentWindow),
            _ => false,
        }));
        assert!(window.items.iter().any(|item| match item {
            MenuItem::Action { action, .. } =>
                action.partial_eq(&crate::actions::DeleteCurrentWindow),
            _ => false,
        }));

        let file = bar(cx)
            .into_iter()
            .find(|menu| menu.name.as_ref() == "File")
            .unwrap();
        assert!(!file.items.iter().any(|item| match item {
            MenuItem::Action { action, .. } =>
                action.partial_eq(&crate::actions::RenameCurrentWindow),
            _ => false,
        }));
    });
}

#[gpui::test]
fn activating_closed_window_from_borrowed_window_does_not_panic(cx: &mut gpui::TestAppContext) {
    let (view, cx) = cx.add_window_view(crate::sidebar::layout_tests::fixture_window);
    let closed_id = cx.update(|_, cx| {
        WindowState::default().install(cx);
        crate::app::register_window_actions(cx);
        closed_window("Closed", cx)
    });
    view.update_in(cx, |_, window, cx| {
        window.dispatch_action(
            Box::new(crate::actions::ActivateLogicalWindow { id: closed_id }),
            cx,
        );
        window.dispatch_action(Box::new(crate::actions::RenameCurrentWindow), cx);
    });
    cx.run_until_parked();
}
