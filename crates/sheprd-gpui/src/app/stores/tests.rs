#![allow(clippy::unwrap_used)]
use super::*;
use crate::{
    browser::{Layouts, Scope, Store},
    window_ownership::{SessionRoute, SpaceKey},
};
use std::path::Path;

#[gpui::test]
fn legacy_browser_state_migrates_for_all_restored_routes_before_window_snapshots(
    cx: &mut gpui::TestAppContext,
) {
    let routes = [
        (
            SessionRoute::HerdrLocal {
                client_socket: "/tmp/sheprd-first.sock".to_owned(),
            },
            "/tmp/sheprd-first.sock",
        ),
        (
            SessionRoute::CoreLocal {
                client_socket: "/tmp/sheprd-second.sock".to_owned(),
            },
            "/tmp/sheprd-second.sock",
        ),
    ];
    let spaces = routes
        .iter()
        .map(|(route, _)| SpaceKey::new(route.clone(), route.keeper(), "workspace-1").unwrap())
        .collect::<Vec<_>>();
    let mut browser_tabs = Store::default();
    let mut old_tab_ids = Vec::new();
    for (_, socket) in &routes {
        old_tab_ids.push(
            browser_tabs
                .open(Scope::local(Path::new(socket)), "workspace-1", None, None)
                .unwrap(),
        );
    }

    cx.update(|cx| {
        for (_, socket) in &routes {
            let key = (Scope::local(Path::new(socket)), "workspace-1".to_owned());
            let layout =
                serde_json::from_str(r#"{"groups":[{"pick":null,"share":1}],"active":0}"#).unwrap();
            Layouts::record(cx, &key, Some(layout));
        }

        migrate_legacy_browser_scopes(&spaces, &mut browser_tabs, cx.global_mut::<Layouts>());

        let layouts = Layouts::snapshot(cx);
        assert_eq!(layouts.len(), routes.len());
        for ((route, _), (tab_id, space)) in routes.iter().zip(old_tab_ids.iter().zip(&spaces)) {
            assert_eq!(
                browser_tabs.get(*tab_id).unwrap().scope,
                Scope::for_space(route.clone(), route.keeper())
            );
            assert!(layouts.contains_key(&(
                Scope::for_space(route.clone(), route.keeper()),
                space.workspace_id.clone()
            )));
        }
    });
}
