use super::*;
use crate::{window_ownership::WindowRecord, window_state::WindowState};

pub(super) fn menu_item(cx: &App) -> Option<MenuItem> {
    let state = cx.try_global::<WindowState>()?;
    let records = state.records();
    if records.is_empty() {
        return None;
    }

    let mut ordered: Vec<_> = records.iter().collect();
    ordered.sort_by_key(|record| record.id);
    let entries = ordered
        .into_iter()
        .map(|record| record_menu(record, records, state));
    Some(MenuItem::submenu(
        Menu::new(fl!("menus-window-directory")).items(entries),
    ))
}

fn record_menu(record: &WindowRecord, records: &[WindowRecord], state: &WindowState) -> MenuItem {
    let title = record_title(record, records, state);
    let label = if record.open {
        fl!("menus-window-entry-open", title = title)
    } else {
        fl!("menus-window-entry-closed", title = title)
    };
    let mut items = vec![
        MenuItem::action(
            if record.open {
                fl!("menus-window-activate")
            } else {
                fl!("menus-window-open")
            },
            crate::actions::ActivateLogicalWindow { id: record.id },
        ),
        MenuItem::separator(),
        MenuItem::action(
            fl!("menus-window-rename"),
            crate::actions::RenameLogicalWindow { id: record.id },
        ),
    ];
    if record.custom_title.is_some() {
        items.push(MenuItem::action(
            fl!("menus-window-reset-title"),
            crate::actions::ResetLogicalWindowTitle { id: record.id },
        ));
    }
    if !record.main {
        items.push(MenuItem::separator());
        items.push(MenuItem::action(
            fl!("menus-window-destroy"),
            crate::actions::DestroyLogicalWindow { id: record.id },
        ));
    }
    MenuItem::submenu(Menu::new(label).items(items))
}

pub(crate) fn record_title(
    record: &WindowRecord,
    records: &[WindowRecord],
    state: &WindowState,
) -> String {
    let mut title = record
        .custom_title
        .clone()
        .or_else(|| {
            if record.open {
                state.live_title(record.id).map(str::to_owned)
            } else {
                None
            }
        })
        .filter(|title| !title.is_empty())
        .unwrap_or_else(|| fl!("menus-window-default-title", id = record.id.to_string()));
    if record.custom_title.as_ref().is_some_and(|custom| {
        records
            .iter()
            .filter(|other| other.custom_title.as_ref() == Some(custom))
            .count()
            > 1
    }) {
        title = fl!(
            "menus-window-title-with-id",
            title = title,
            id = record.id.to_string()
        );
    }
    title
}
