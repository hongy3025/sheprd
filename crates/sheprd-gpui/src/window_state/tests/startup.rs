#![allow(clippy::unwrap_used)]

use super::super::*;
use super::{geometry, owner, saved_state, space, window};
use crate::browser::Scope;
use gpui::WindowId;
use std::path::Path;

#[test]
fn startup_restores_only_open_records_and_their_geometry() {
    let saved = saved_state(
        vec![
            window(1, true, true, None, None, Some(geometry(10.))),
            window(2, false, false, None, None, Some(geometry(30.))),
        ],
        Vec::new(),
        3,
    );
    let snapshot = parse(&saved).unwrap();
    let records = snapshot.startup_records();

    assert_eq!(records.len(), 1);
    assert_eq!(records[0].0.id, snapshot.directory.main_id());
    assert!(records[0].0.open);
    assert_eq!(records[0].1, Some(geometry(10.)));
}

#[test]
fn no_open_records_reopen_main_without_opening_closed_auxiliaries() {
    let saved = saved_state(
        vec![
            window(1, true, false, None, None, Some(geometry(10.))),
            window(2, false, false, None, None, Some(geometry(30.))),
        ],
        Vec::new(),
        3,
    );
    let snapshot = parse(&saved).unwrap();
    let records = snapshot.startup_records();

    assert_eq!(records.len(), 1);
    assert_eq!(records[0].0.id, snapshot.directory.main_id());
    assert!(records[0].0.open);
    assert!(!snapshot.directory.records()[1].open);
}

#[test]
fn explicit_quit_preserves_open_records_and_closed_records() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("window-state.json");
    let saved = saved_state(
        vec![
            window(1, true, true, None, None, Some(geometry(10.))),
            window(2, false, true, None, None, Some(geometry(30.))),
        ],
        Vec::new(),
        3,
    );
    let snapshot = parse(&saved).unwrap();
    let mut state = WindowState::from_snapshot(
        snapshot,
        Some(Writer::start_bounded("window-state-test", path.clone(), MAX_STATE_BYTES).unwrap()),
    );

    let auxiliary = state.snapshot.directory.records()[1].id;
    state.mark_closed(auxiliary).unwrap();
    state.flush();
    state.shutdown().unwrap().finish();

    let restored = read(&path).unwrap();
    assert!(restored.directory.records()[0].open);
    assert!(!restored.directory.window(auxiliary).unwrap().open);
    assert_eq!(restored.startup_records().len(), 1);
}

#[test]
fn final_close_persists_geometry_without_marking_main_closed() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("window-state.json");
    let snapshot = parse(&saved_state(
        vec![window(1, true, true, None, None, None)],
        Vec::new(),
        2,
    ))
    .unwrap();
    let main = snapshot.directory.main_id();
    let runtime_id = WindowId::from(1);
    let mut state = WindowState::from_snapshot(
        snapshot,
        Some(Writer::start_bounded("window-state-test", path.clone(), MAX_STATE_BYTES).unwrap()),
    );
    state.live.push((runtime_id, main, geometry(50.)));
    state.save_geometry(main, geometry(50.));
    state.closed(runtime_id);
    state.shutdown().unwrap().finish();

    let restored = read(&path).unwrap();
    assert!(restored.directory.window(main).unwrap().open);
    assert_eq!(restored.startup_records()[0].1, Some(geometry(50.)));
}

#[test]
fn restored_route_space_keys_are_available_to_legacy_scope_migration() {
    let space = space("w1");
    let saved = saved_state(
        vec![window(
            1,
            true,
            true,
            Some(super::route()),
            Some(space.clone()),
            Some(geometry(0.)),
        )],
        vec![owner(space, 1)],
        2,
    );
    let snapshot = parse(&saved).unwrap();
    let keys = snapshot.space_keys();

    assert_eq!(keys.len(), 1);
    assert_eq!(keys[0].workspace_id, "w1");
    assert_eq!(
        Scope::migrate_legacy(
            &Scope::local(Path::new("/tmp/sheprd-test.sock")),
            "w1",
            &keys,
        )
        .unwrap()
        .keeper(),
        Some(Keeper::Herdr1)
    );
}

#[test]
fn windows_return_to_their_saved_display_or_the_primary_one() {
    let (main, external) = (Uuid::from_u128(1), Uuid::from_u128(2));
    let connected = [Some(main), None, Some(external)];
    assert_eq!(saved_display(Some(external), &connected), Some(2));
    assert_eq!(saved_display(Some(Uuid::from_u128(3)), &connected), None);
    assert_eq!(saved_display(None, &connected), None);
}

#[test]
fn display_relative_positions_are_kept_on_screen() {
    let external = Bounds::new(point(px(0.), px(0.)), size(px(2560.), px(1440.)));
    let laptop = Bounds::new(point(px(0.), px(0.)), size(px(1512.), px(982.)));
    let saved = Geometry {
        width: 1400.,
        ..geometry(1000.)
    };
    assert_eq!(fit(saved, Some(external)), saved);
    let fitted = fit(saved, Some(laptop));
    assert_eq!((fitted.x, fitted.width), (112., 1400.));
    let fitted = fit(geometry(-1200.), Some(laptop));
    assert_eq!((fitted.x, fitted.y), (0., 50.));
    let tall = Geometry {
        height: 1300.,
        ..geometry(0.)
    };
    assert_eq!(fit(tall, Some(laptop)).height, 982.);
}

#[test]
fn global_monitor_coordinates_are_kept_on_their_display() {
    let left = Bounds::new(point(px(-1600.), px(0.)), size(px(1600.), px(1000.)));
    assert_eq!(fit(geometry(-1200.), Some(left)), geometry(-1200.));
    let small = Geometry {
        width: 20.,
        height: 20.,
        ..geometry(-300.)
    };
    let fitted = fit(small, Some(left));
    assert_eq!((fitted.width, fitted.height), (640., 400.));
    assert_eq!(fit(geometry(5000.), None).x, 5000.);
}
