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
        let directory = window
            .items
            .iter()
            .find_map(|item| match item {
                MenuItem::Submenu(menu) if menu.name.as_ref() == "Windows" => Some(menu),
                _ => None,
            })
            .expect("Window menu should list logical windows");
        let entries: Vec<_> = directory
            .items
            .iter()
            .filter_map(|item| match item {
                MenuItem::Submenu(menu) => Some(menu),
                _ => None,
            })
            .collect();

        assert_eq!(entries.len(), records.len());
        let labels: Vec<_> = entries.iter().map(|entry| entry.name.to_string()).collect();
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
        let open_second = entries[1]
            .items
            .iter()
            .find_map(|item| match item {
                MenuItem::Action { action, .. } => Some(action),
                _ => None,
            })
            .unwrap();
        assert!(open_second.partial_eq(&crate::actions::ActivateLogicalWindow { id: second }));
        assert!(entries[0].items.iter().any(|item| match item {
            MenuItem::Action { action, .. } =>
                action.partial_eq(&crate::actions::ResetLogicalWindowTitle { id: main }),
            _ => false,
        }));
        assert!(entries[1].items.iter().any(|item| match item {
            MenuItem::Action { action, .. } =>
                action.partial_eq(&crate::actions::RenameLogicalWindow { id: second }),
            _ => false,
        }));
        assert!(entries[1].items.iter().any(|item| match item {
            MenuItem::Action { action, .. } =>
                action.partial_eq(&crate::actions::DestroyLogicalWindow { id: second }),
            _ => false,
        }));
        assert!(!entries[0].items.iter().any(|item| match item {
            MenuItem::Action { action, .. } =>
                action.partial_eq(&crate::actions::DestroyLogicalWindow { id: main }),
            _ => false,
        }));
    });
}
