#![allow(clippy::unwrap_used)]

use super::super::*;
use super::geometry;
use sheprd_backend::AgentStatus;
use sheprd_session::{Keeper, Workspace};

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

#[test]
fn geometry_array_migrates_to_open_main_and_empty_auxiliary_records() {
    let legacy = serde_json::to_vec(&[geometry(100.), geometry(-1200.), geometry(300.)]).unwrap();
    let mut snapshot = parse(&legacy).unwrap();
    let records = snapshot.startup_records();

    assert_eq!(records.len(), 3);
    assert_eq!(records[0].0.id, snapshot.directory.main_id());
    assert!(records[0].0.main);
    assert!(records.iter().all(|(record, _)| record.open));
    assert!(records.windows(2).all(|pair| pair[0].0.id < pair[1].0.id));
    assert_eq!(
        records
            .iter()
            .map(|(_, geometry)| *geometry)
            .collect::<Vec<_>>(),
        [
            Some(geometry(100.)),
            Some(geometry(-1200.)),
            Some(geometry(300.))
        ]
    );
    assert!(records[1..].iter().all(|(record, _)| !record.main
        && record.routes.is_empty()
        && record.selected.is_none()
        && record.custom_title.is_none()));

    let route = SessionRoute::HerdrLocal {
        client_socket: "/tmp/sheprd-test.sock".to_owned(),
    };
    let spaces = [workspace("discovered")];
    snapshot
        .directory
        .reconcile_snapshot(route.clone(), Keeper::Herdr1, &spaces)
        .unwrap();
    let key = SpaceKey::new(route, Keeper::Herdr1, "discovered").unwrap();
    assert_eq!(
        snapshot.directory.owner(&key),
        Some(snapshot.directory.main_id())
    );
}

#[test]
fn empty_geometry_array_falls_back_to_open_main() {
    let snapshot = parse(b"[]").unwrap();
    let records = snapshot.startup_records();

    assert_eq!(records.len(), 1);
    assert_eq!(records[0].0.id, snapshot.directory.main_id());
    assert!(records[0].0.main);
    assert!(records[0].0.open);
    assert_eq!(records[0].1, None);
}
