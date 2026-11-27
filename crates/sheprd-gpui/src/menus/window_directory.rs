use super::*;
use crate::{window_ownership::WindowRecord, window_state::WindowState};

pub(super) fn menu_items(cx: &App) -> Vec<MenuItem> {
    let Some(state) = cx.try_global::<WindowState>() else {
        return Vec::new();
    };
    let records = state.records();
    if records.is_empty() {
        return Vec::new();
    }

    let mut ordered: Vec<_> = records.iter().collect();
    ordered.sort_by_key(|record| record.id);
    ordered
        .into_iter()
        .map(|record| record_menu(record, records, state))
        .collect()
}

fn record_menu(record: &WindowRecord, records: &[WindowRecord], state: &WindowState) -> MenuItem {
    let title = record_title(record, records, state);
    let label = if record.open {
        fl!("menus-window-entry-open", title = title)
    } else {
        fl!("menus-window-entry-closed", title = title)
    };
    MenuItem::action(label, crate::actions::ActivateLogicalWindow { id: record.id })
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
