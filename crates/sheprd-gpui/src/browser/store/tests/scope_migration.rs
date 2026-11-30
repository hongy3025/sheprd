#![allow(clippy::unwrap_used)]
use super::*;
use crate::window_ownership::{SessionRoute, SpaceKey};

fn route() -> SessionRoute {
    SessionRoute::HerdrLocal {
        client_socket: "/tmp/sheprd-migration.sock".to_owned(),
    }
}

fn space(route: SessionRoute) -> SpaceKey {
    SpaceKey::new(route.clone(), route.keeper(), "workspace-1").unwrap()
}

#[test]
fn unique_legacy_workspace_tabs_move_to_the_route_qualified_scope() {
    let route = route();
    let legacy = Scope::local(std::path::Path::new("/tmp/sheprd-migration.sock"));
    let target = Scope::for_space(route.clone(), route.keeper());
    let mut store = Store::default();
    let tab = store
        .open(legacy.clone(), "workspace-1", None, None)
        .unwrap();

    assert!(store.migrate_legacy_scopes(&[space(route)]));

    assert_eq!(store.get(tab).unwrap().scope, target);
}

#[test]
fn legacy_tabs_stay_put_when_the_destination_already_has_workspace_tabs() {
    let route = route();
    let legacy = Scope::local(std::path::Path::new("/tmp/sheprd-migration.sock"));
    let target = Scope::for_space(route.clone(), route.keeper());
    let mut store = Store::default();
    let old_tab = store
        .open(legacy.clone(), "workspace-1", None, None)
        .unwrap();
    let destination_tab = store
        .open(target.clone(), "workspace-1", None, None)
        .unwrap();

    assert!(!store.migrate_legacy_scopes(&[space(route)]));

    assert_eq!(store.get(old_tab).unwrap().scope, legacy);
    assert_eq!(store.get(destination_tab).unwrap().scope, target);
}
