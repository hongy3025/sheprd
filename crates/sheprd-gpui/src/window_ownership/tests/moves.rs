use super::super::{Error, SessionRoute, SpaceGroup, SpaceKey, WindowDirectory};
use sheprd_backend::AgentStatus;
use sheprd_session::{Keeper, Workspace, Worktree};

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
        key: "shared-tree".to_owned(),
        linked,
        ..Worktree::default()
    });
    workspace
}

#[test]
fn auxiliary_ids_are_monotonic_and_never_reused() {
    let mut directory = WindowDirectory::new();
    let first = directory
        .create_auxiliary(SessionRoute::CoreLocal {
            client_socket: "/tmp/sheprd-test.sock".to_owned(),
        })
        .unwrap();
    directory.destroy_auxiliary(first).unwrap();
    let second = directory
        .create_auxiliary(SessionRoute::CoreLocal {
            client_socket: "/tmp/sheprd-test.sock".to_owned(),
        })
        .unwrap();

    assert!(second > first);
}

#[test]
fn auxiliary_creation_stops_at_persisted_window_limit() {
    let mut directory = WindowDirectory::new();
    for _ in 1..crate::window_ownership::MAX_WINDOWS {
        directory.create_empty_auxiliary().unwrap();
    }
    let count = directory.records().len();

    assert!(directory.create_empty_auxiliary().is_err());
    assert_eq!(directory.records().len(), count);
}

#[test]
fn absent_workspace_snapshot_preserves_its_owner() {
    let route = SessionRoute::HerdrLocal {
        client_socket: "/tmp/sheprd-test.sock".to_owned(),
    };
    let workspaces = [workspace("offline")];
    let mut directory = WindowDirectory::new();
    directory
        .reconcile_snapshot(route.clone(), Keeper::Herdr1, &workspaces)
        .unwrap();
    let destination = directory.create_auxiliary(route.clone()).unwrap();
    let group =
        SpaceGroup::resolve_primary(&route, Keeper::Herdr1, &workspaces, "offline").unwrap();
    directory.move_group(&group, destination).unwrap();

    directory
        .reconcile_snapshot(route.clone(), Keeper::Herdr1, &[])
        .unwrap();

    let key = SpaceKey::new(route, Keeper::Herdr1, "offline").unwrap();
    assert_eq!(directory.owner(&key), Some(destination));
}

#[test]
fn moving_a_group_to_a_closed_window_keeps_it_closed() {
    let route = SessionRoute::HerdrLocal {
        client_socket: "/tmp/sheprd-test.sock".to_owned(),
    };
    let workspaces = [workspace("primary")];
    let mut directory = WindowDirectory::new();
    directory
        .reconcile_snapshot(route.clone(), Keeper::Herdr1, &workspaces)
        .unwrap();
    let destination = directory.create_auxiliary(route.clone()).unwrap();
    directory.set_open(destination, false).unwrap();
    let group =
        SpaceGroup::resolve_primary(&route, Keeper::Herdr1, &workspaces, "primary").unwrap();

    directory.move_group(&group, destination).unwrap();

    assert_eq!(directory.owner(group.primary()), Some(destination));
    assert!(!directory.window(destination).unwrap().open);
}

#[test]
fn move_validation_does_not_partially_transfer_a_group() {
    let route = SessionRoute::HerdrLocal {
        client_socket: "/tmp/sheprd-test.sock".to_owned(),
    };
    let workspaces = [
        worktree_workspace("primary", false),
        worktree_workspace("missing", true),
    ];
    let mut directory = WindowDirectory::new();
    directory
        .reconcile_snapshot(route.clone(), Keeper::Herdr1, &workspaces[..1])
        .unwrap();
    let destination = directory.create_auxiliary(route.clone()).unwrap();
    let primary = SpaceKey::new(route.clone(), Keeper::Herdr1, "primary").unwrap();
    let group =
        SpaceGroup::resolve_primary(&route, Keeper::Herdr1, &workspaces, "primary").unwrap();

    assert!(matches!(
        directory.move_group(&group, destination),
        Err(Error::MissingOwner)
    ));
    assert_eq!(directory.owner(&primary), Some(directory.main_id()));
}

#[test]
fn a_new_linked_space_inherits_its_primary_window() {
    let route = SessionRoute::HerdrLocal {
        client_socket: "/tmp/sheprd-test.sock".to_owned(),
    };
    let primary_workspace = worktree_workspace("primary", false);
    let mut directory = WindowDirectory::new();
    directory
        .reconcile_snapshot(
            route.clone(),
            Keeper::Herdr1,
            std::slice::from_ref(&primary_workspace),
        )
        .unwrap();
    let primary = SpaceKey::new(route.clone(), Keeper::Herdr1, "primary").unwrap();
    let destination = directory.create_auxiliary(route.clone()).unwrap();
    let group = SpaceGroup::resolve_primary(
        &route,
        Keeper::Herdr1,
        std::slice::from_ref(&primary_workspace),
        "primary",
    )
    .unwrap();
    directory.move_group(&group, destination).unwrap();

    let child = worktree_workspace("linked", true);
    directory
        .reconcile_snapshot(route.clone(), Keeper::Herdr1, &[primary_workspace, child])
        .unwrap();
    let linked = SpaceKey::new(route, Keeper::Herdr1, "linked").unwrap();
    assert_eq!(directory.owner(&primary), Some(destination));
    assert_eq!(directory.owner(&linked), Some(destination));
}

#[test]
fn destroying_a_window_returns_every_owned_space_to_main() {
    let route = SessionRoute::HerdrLocal {
        client_socket: "/tmp/sheprd-test.sock".to_owned(),
    };
    let workspaces = [
        worktree_workspace("primary", false),
        worktree_workspace("linked", true),
    ];
    let mut directory = WindowDirectory::new();
    directory
        .reconcile_snapshot(route.clone(), Keeper::Herdr1, &workspaces)
        .unwrap();
    let destination = directory.create_auxiliary(route.clone()).unwrap();
    let group =
        SpaceGroup::resolve_primary(&route, Keeper::Herdr1, &workspaces, "primary").unwrap();
    directory.move_group(&group, destination).unwrap();

    let moved = directory.destroy_auxiliary(destination).unwrap();
    let mut expected = ["linked", "primary"]
        .map(|id| SpaceKey::new(route.clone(), Keeper::Herdr1, id).unwrap())
        .to_vec();
    expected.sort();
    assert_eq!(moved, expected);
    for id in ["primary", "linked"] {
        let key = SpaceKey::new(route.clone(), Keeper::Herdr1, id).unwrap();
        assert_eq!(directory.owner(&key), Some(directory.main_id()));
    }
    assert!(directory.window(destination).is_none());
}
