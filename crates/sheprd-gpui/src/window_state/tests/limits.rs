#![allow(clippy::unwrap_used)]

use super::super::*;
use super::{geometry, owner, route, saved_state, space, window};
use serde_json::json;

#[test]
fn duplicate_window_ids_and_duplicate_space_owners_are_rejected() {
    let duplicate_ids = saved_state(
        vec![
            window(1, true, true, None, None, Some(geometry(0.))),
            window(1, false, true, None, None, Some(geometry(20.))),
        ],
        Vec::new(),
        2,
    );
    assert!(matches!(
        parse(&duplicate_ids),
        Err(crate::Error::InvalidWindowState)
    ));

    let space = space("w1");
    let duplicate_owners = saved_state(
        vec![window(
            1,
            true,
            true,
            Some(route()),
            Some(space.clone()),
            Some(geometry(0.)),
        )],
        vec![owner(space.clone(), 1), owner(space, 1)],
        2,
    );
    assert!(matches!(
        parse(&duplicate_owners),
        Err(crate::Error::InvalidWindowState)
    ));
}

#[test]
fn invalid_owner_and_selection_associations_are_rejected() {
    let space = space("w1");
    let missing_window = saved_state(
        vec![window(
            1,
            true,
            true,
            Some(route()),
            None,
            Some(geometry(0.)),
        )],
        vec![owner(space.clone(), 99)],
        2,
    );
    assert!(matches!(
        parse(&missing_window),
        Err(crate::Error::InvalidWindowState)
    ));

    let missing_owner = saved_state(
        vec![window(
            1,
            true,
            true,
            Some(route()),
            Some(space),
            Some(geometry(0.)),
        )],
        Vec::new(),
        2,
    );
    assert!(matches!(
        parse(&missing_owner),
        Err(crate::Error::InvalidWindowState)
    ));
}

#[test]
fn invalid_geometries_and_unknown_versions_are_rejected() {
    let invalid_geometry = saved_state(
        vec![window(
            1,
            true,
            true,
            None,
            None,
            Some(Geometry {
                width: -1.,
                ..geometry(0.)
            }),
        )],
        Vec::new(),
        2,
    );
    assert!(matches!(
        parse(&invalid_geometry),
        Err(crate::Error::InvalidWindowState)
    ));

    let unknown_version = serde_json::to_vec(&json!({
        "version": 4,
        "next_id": 2,
        "windows": [],
        "owners": []
    }))
    .unwrap();
    assert!(matches!(
        parse(&unknown_version),
        Err(crate::Error::InvalidWindowState)
    ));
}

#[test]
fn window_owner_and_file_byte_limits_reject_the_whole_state() {
    let windows = (1..=MAX_WINDOWS as u64 + 1)
        .map(|id| window(id, id == 1, true, None, None, None))
        .collect();
    let too_many_windows = saved_state(windows, Vec::new(), MAX_WINDOWS as u64 + 2);
    assert!(matches!(
        parse(&too_many_windows),
        Err(crate::Error::InvalidWindowState)
    ));

    let route = route();
    let owners = (0..=MAX_OWNERS)
        .map(|index| {
            owner(
                json!({
                    "route": route.clone(),
                    "keeper": "herdr1",
                    "workspace_id": format!("w{index}")
                }),
                1,
            )
        })
        .collect();
    let too_many_owners = saved_state(
        vec![window(1, true, true, Some(route), None, Some(geometry(0.)))],
        owners,
        2,
    );
    assert!(matches!(
        parse(&too_many_owners),
        Err(crate::Error::InvalidWindowState)
    ));

    let oversized = vec![b' '; MAX_STATE_BYTES as usize + 1];
    assert!(parse(&oversized).is_err());
}

#[test]
fn oversized_serialized_state_is_not_persisted() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("window-state.json");
    let snapshot = parse(b"[]").unwrap();
    let mut state = WindowState::from_snapshot(
        snapshot,
        Some(Writer::start_bounded("window-state-test", path.clone(), 1).unwrap()),
    );

    state.flush();
    state.shutdown().unwrap().finish();

    assert!(state_file::read(&path, MAX_STATE_BYTES).unwrap().is_none());
}

#[test]
fn reconciliation_rejects_owner_overflow_without_replacing_the_snapshot() {
    let mut state = WindowState::default();
    let main = state.snapshot.directory.main_id();
    let route = |socket: &str| SessionRoute::HerdrLocal {
        client_socket: socket.into(),
    };
    let workspaces = |prefix: &str, count: usize| {
        (0..count)
            .map(|index| {
                let id = format!("{prefix}-{index}");
                Workspace {
                    ahead_behind: None,
                    branch: None,
                    cwd: String::new(),
                    custom_label: false,
                    id: id.clone(),
                    keeper: Keeper::Herdr1,
                    label: id,
                    status: sheprd_backend::AgentStatus::Idle,
                    tabs: Vec::new(),
                    tokens: Vec::new(),
                    worktree: None,
                }
            })
            .collect::<Vec<_>>()
    };
    let existing = workspaces("existing", MAX_OWNERS - 1);
    let first_route = route("/tmp/sheprd-first.sock");
    state
        .reconcile_snapshot_for(main, first_route, Keeper::Herdr1, &existing)
        .unwrap();
    let additional = workspaces("additional", 2);
    let overflowing_route = route("/tmp/sheprd-overflow.sock");

    let result =
        state.reconcile_snapshot_for(main, overflowing_route.clone(), Keeper::Herdr1, &additional);

    assert!(matches!(result, Err(crate::Error::InvalidWindowState)));
    assert_eq!(state.owned_space_keys().count(), MAX_OWNERS - 1);
    assert!(
        !state
            .record(main)
            .unwrap()
            .routes
            .contains(&overflowing_route)
    );
}
