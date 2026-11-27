use super::*;
use crate::window_ownership::{Error as OwnershipError, SessionRoute, SpaceGroup, SpaceKey};
use sheprd_backend::AgentStatus;
use sheprd_session::Worktree;

fn workspace(id: &str) -> Workspace {
    Workspace {
        ahead_behind: None,
        branch: None,
        cwd: String::new(),
        custom_label: false,
        id: id.to_owned(),
        keeper: Keeper::Herdr1,
        label: id.to_owned(),
        status: AgentStatus::Idle,
        tabs: Vec::new(),
        tokens: Vec::new(),
        worktree: None,
    }
}

fn worktree_workspace(id: &str, linked: bool) -> Workspace {
    let mut workspace = workspace(id);
    workspace.worktree = Some(Worktree {
        key: "repo".to_owned(),
        linked,
        ..Worktree::default()
    });
    workspace
}

#[test]
fn move_rejects_a_route_that_is_no_longer_available() {
    let route = SessionRoute::HerdrLocal {
        client_socket: "/tmp/sheprd-test.sock".to_owned(),
    };
    let mut state = WindowState::default();
    let primary = workspace("primary");
    state
        .snapshot
        .directory
        .reconcile_snapshot(route.clone(), Keeper::Herdr1, &[primary.clone()])
        .unwrap();
    let destination = state
        .snapshot
        .directory
        .create_auxiliary(route.clone())
        .unwrap();
    let group = SpaceGroup::resolve_primary(&route, Keeper::Herdr1, &[primary], "primary").unwrap();

    assert!(state.record(destination).unwrap().routes.contains(&route));
    let result = state.move_group(&group, destination, &[]);

    assert!(matches!(
        result,
        Err(crate::Error::WindowOwnership(
            OwnershipError::UnsupportedRoute
        ))
    ));
    assert!(
        state
            .record(state.owner(group.primary()).unwrap())
            .unwrap()
            .main
    );
}

#[test]
fn destroying_a_window_returns_offline_primary_and_child_spaces_to_main() {
    let route = SessionRoute::HerdrLocal {
        client_socket: "/tmp/sheprd-test.sock".to_owned(),
    };
    let workspaces = [
        worktree_workspace("primary", false),
        worktree_workspace("linked", true),
    ];
    let mut state = WindowState::default();
    state
        .reconcile_snapshot(route.clone(), Keeper::Herdr1, &workspaces)
        .unwrap();
    let destination = state
        .snapshot
        .directory
        .create_auxiliary(route.clone())
        .unwrap();
    let group =
        SpaceGroup::resolve_primary(&route, Keeper::Herdr1, &workspaces, "primary").unwrap();
    state
        .move_group(&group, destination, std::slice::from_ref(&route))
        .unwrap();
    state
        .reconcile_snapshot(route.clone(), Keeper::Herdr1, &[])
        .unwrap();

    let mut expected = ["linked", "primary"]
        .map(|id| SpaceKey::new(route.clone(), Keeper::Herdr1, id).unwrap())
        .to_vec();
    expected.sort();
    assert_eq!(state.destroy_auxiliary(destination).unwrap(), expected);

    let main = state
        .records()
        .iter()
        .find(|record| record.main)
        .unwrap()
        .id;
    assert!(state.record(destination).is_none());
    assert_eq!(
        state.record(main).unwrap().selected.as_ref(),
        expected
            .iter()
            .find(|space| space.workspace_id == "primary")
    );
    for space in &expected {
        assert_eq!(state.owner(space), Some(main));
    }
}

#[test]
fn moving_after_restart_includes_an_offline_linked_child() {
    let route = SessionRoute::HerdrLocal {
        client_socket: "/tmp/sheprd-test.sock".to_owned(),
    };
    let primary = worktree_workspace("primary", false);
    let linked = worktree_workspace("linked", true);
    let mut source = WindowState::default();
    source
        .reconcile_snapshot(route.clone(), Keeper::Herdr1, &[primary.clone(), linked])
        .unwrap();

    let bytes = serde_json::to_vec(&source.snapshot.saved().unwrap()).unwrap();
    let mut restored = WindowState::from_snapshot(parse(&bytes).unwrap(), None);
    restored
        .reconcile_snapshot(
            route.clone(),
            Keeper::Herdr1,
            std::slice::from_ref(&primary),
        )
        .unwrap();
    let group = SpaceGroup::resolve_primary(&route, Keeper::Herdr1, &[primary], "primary").unwrap();
    assert!(group.children().is_empty());
    let destination = restored
        .snapshot
        .directory
        .create_auxiliary(route.clone())
        .unwrap();

    restored
        .move_group(&group, destination, std::slice::from_ref(&route))
        .unwrap();

    let primary = SpaceKey::new(route.clone(), Keeper::Herdr1, "primary").unwrap();
    let linked = SpaceKey::new(route, Keeper::Herdr1, "linked").unwrap();
    assert_eq!(restored.owner(&primary), Some(destination));
    assert_eq!(restored.owner(&linked), Some(destination));
}

#[test]
fn changed_primary_worktree_does_not_claim_an_offline_child() {
    let route = SessionRoute::HerdrLocal {
        client_socket: "/tmp/sheprd-test.sock".to_owned(),
    };
    let primary = worktree_workspace("primary", false);
    let linked = worktree_workspace("linked", true);
    let mut state = WindowState::default();
    state
        .reconcile_snapshot(route.clone(), Keeper::Herdr1, &[primary, linked])
        .unwrap();
    let changed_primary = Workspace {
        worktree: Some(Worktree {
            key: "different-repo".to_owned(),
            linked: false,
            ..Worktree::default()
        }),
        ..workspace("primary")
    };
    state
        .reconcile_snapshot(
            route.clone(),
            Keeper::Herdr1,
            std::slice::from_ref(&changed_primary),
        )
        .unwrap();
    let group = SpaceGroup::resolve_primary(
        &route,
        Keeper::Herdr1,
        std::slice::from_ref(&changed_primary),
        "primary",
    )
    .unwrap();
    let destination = state
        .snapshot
        .directory
        .create_auxiliary(route.clone())
        .unwrap();

    state
        .move_group(&group, destination, std::slice::from_ref(&route))
        .unwrap();

    let primary = SpaceKey::new(route.clone(), Keeper::Herdr1, "primary").unwrap();
    let linked = SpaceKey::new(route, Keeper::Herdr1, "linked").unwrap();
    let main = state
        .records()
        .iter()
        .find(|record| record.main)
        .unwrap()
        .id;
    assert_eq!(state.owner(&primary), Some(destination));
    assert_eq!(state.owner(&linked), Some(main));
}

#[test]
fn invalid_persisted_parent_associations_are_rejected() {
    let mut bytes = saved_state(
        vec![window(1, true, true, Some(route()), None, None)],
        vec![owner(space("linked"), 1)],
        2,
    );
    let mut saved: Value = serde_json::from_slice(&bytes).unwrap();
    saved["version"] = serde_json::json!(3);
    saved["owners"][0]["parent"] = serde_json::json!({
        "primary": space("missing"),
        "worktree_key": "repo"
    });
    bytes = serde_json::to_vec(&saved).unwrap();

    assert!(matches!(
        parse(&bytes),
        Err(crate::Error::InvalidWindowState)
    ));
}
