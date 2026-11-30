use super::super::{Error, SessionRoute, SpaceGroup, SpaceKey, WindowDirectory};
use sheprd_backend::AgentStatus;
use sheprd_session::{Keeper, Workspace, Worktree};

fn route() -> SessionRoute {
    SessionRoute::HerdrLocal {
        client_socket: "/tmp/sheprd-test.sock".to_owned(),
    }
}

fn workspace(id: &str, worktree: Option<Worktree>) -> Workspace {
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
        worktree,
    }
}

fn worktree(linked: bool) -> Worktree {
    Worktree {
        key: "repo".to_owned(),
        linked,
        ..Worktree::default()
    }
}

#[test]
fn standalone_workspace_is_a_movable_primary() {
    let route = route();
    let workspaces = [workspace("standalone", None)];
    let group =
        SpaceGroup::resolve_primary(&route, Keeper::Herdr1, &workspaces, "standalone").unwrap();

    assert_eq!(group.primary().workspace_id, "standalone");
    assert!(group.children().is_empty());

    let mut directory = WindowDirectory::new();
    directory
        .reconcile_snapshot(route.clone(), Keeper::Herdr1, &workspaces)
        .unwrap();
    let destination = directory.create_auxiliary(route.clone()).unwrap();
    directory.move_group(&group, destination).unwrap();
    let key = SpaceKey::new(route, Keeper::Herdr1, "standalone").unwrap();
    assert_eq!(directory.owner(&key), Some(destination));
}

#[test]
fn primary_group_contains_linked_children_but_child_cannot_move_alone() {
    let route = route();
    let workspaces = [
        workspace("primary", Some(worktree(false))),
        workspace("linked-a", Some(worktree(true))),
        workspace("linked-b", Some(worktree(true))),
    ];
    let group =
        SpaceGroup::resolve_primary(&route, Keeper::Herdr1, &workspaces, "primary").unwrap();
    let child_ids = group
        .children()
        .iter()
        .map(|child| child.workspace_id.as_str())
        .collect::<Vec<_>>();
    assert!(child_ids.contains(&"linked-a"));
    assert!(child_ids.contains(&"linked-b"));

    let mut directory = WindowDirectory::new();
    directory
        .reconcile_snapshot(route.clone(), Keeper::Herdr1, &workspaces)
        .unwrap();
    let destination = directory.create_auxiliary(route.clone()).unwrap();
    directory.move_group(&group, destination).unwrap();
    for id in ["primary", "linked-a", "linked-b"] {
        let key = SpaceKey::new(route.clone(), Keeper::Herdr1, id).unwrap();
        assert_eq!(directory.owner(&key), Some(destination));
    }

    assert!(matches!(
        SpaceGroup::resolve_primary(&route, Keeper::Herdr1, &workspaces, "linked-a"),
        Err(Error::LinkedSpaceCannotMove)
    ));
}

#[test]
fn missing_or_ambiguous_parent_does_not_change_ownership() {
    let route = route();
    let missing_parent = [workspace("orphan", Some(worktree(true)))];
    assert!(matches!(
        SpaceGroup::resolve_primary(&route, Keeper::Herdr1, &missing_parent, "orphan"),
        Err(Error::LinkedSpaceCannotMove)
    ));

    let workspaces = [
        workspace("primary-a", Some(worktree(false))),
        workspace("primary-b", Some(worktree(false))),
        workspace("child", Some(worktree(true))),
    ];
    let mut directory = WindowDirectory::new();
    directory
        .reconcile_snapshot(route.clone(), Keeper::Herdr1, &workspaces)
        .unwrap();
    let main = directory.main_id();
    let keys = ["primary-a", "primary-b", "child"]
        .map(|id| SpaceKey::new(route.clone(), Keeper::Herdr1, id).unwrap());

    assert!(matches!(
        SpaceGroup::resolve_primary(&route, Keeper::Herdr1, &workspaces, "primary-a"),
        Err(Error::AmbiguousWorktreeGroup)
    ));
    for key in keys {
        assert_eq!(directory.owner(&key), Some(main));
    }
}
