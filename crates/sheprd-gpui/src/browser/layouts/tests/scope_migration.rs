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

fn layout() -> SavedLayout {
    serde_json::from_str(r#"{"groups":[{"pick":null,"share":1}],"active":0}"#).unwrap()
}

#[test]
fn unique_legacy_workspace_layout_moves_to_the_route_qualified_scope() {
    let route = route();
    let legacy = Scope::local(std::path::Path::new("/tmp/sheprd-migration.sock"));
    let target = Scope::for_space(route.clone(), route.keeper());
    let key = (legacy, "workspace-1".to_owned());
    let target_key = (target, "workspace-1".to_owned());
    let expected = layout();
    let mut layouts = Layouts::default();
    layouts.layouts.insert(key, expected.clone());

    assert!(layouts.migrate_legacy_scopes(&[space(route)]));

    assert_eq!(layouts.layouts.get(&target_key), Some(&expected));
}

#[test]
fn legacy_layout_stays_put_when_the_destination_already_has_a_layout() {
    let route = route();
    let legacy = Scope::local(std::path::Path::new("/tmp/sheprd-migration.sock"));
    let target = Scope::for_space(route.clone(), route.keeper());
    let old_key = (legacy.clone(), "workspace-1".to_owned());
    let target_key = (target.clone(), "workspace-1".to_owned());
    let old_layout = layout();
    let target_layout: SavedLayout = serde_json::from_str(
        r#"{"groups":[{"pick":{"kind":"page","id":8},"share":1}],"active":0}"#,
    )
    .unwrap();
    let mut layouts = Layouts::default();
    layouts.layouts.insert(old_key.clone(), old_layout.clone());
    layouts
        .layouts
        .insert(target_key.clone(), target_layout.clone());

    assert!(!layouts.migrate_legacy_scopes(&[space(route)]));

    assert_eq!(layouts.layouts.get(&old_key), Some(&old_layout));
    assert_eq!(layouts.layouts.get(&target_key), Some(&target_layout));
}
