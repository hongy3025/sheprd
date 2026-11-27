#![allow(clippy::unwrap_used)]

use super::*;
use crate::{
    navigation::NavigationTarget,
    window::main_window::MainWindow,
    window_ownership::{LogicalWindowId, SessionRoute, SpaceGroup, SpaceKey},
    window_state::WindowState,
};
use gpui::{App, Bounds, Context, Window, WindowHandle, px, size};
use sheprd_client::{
    ClientEvent, ConnectOptions, ConnectTarget, Stream,
    protocol::ClientShellSnapshot,
    protocol::{FrameData, PaneSurfaceFrame},
};
use sheprd_session::Keeper;
use std::{sync::Arc, time::Instant};

fn owned_fixture(window: &mut Window, cx: &mut Context<SheprdWindow>) -> SheprdWindow {
    let mut view = fixture_window(window, cx);
    view.logical_window_id = WindowState::pending_record(cx).map(|record| record.id);
    WindowState::observe(window, cx);
    view.refresh_space_ownership(cx);
    view
}

fn install_window_state(cx: &mut App) {
    WindowState::default().install(cx);
    let bounds = Bounds::centered(None, size(px(1200.), px(780.)), cx);
    WindowState::placement(bounds, cx).unwrap();
}

fn focus_snapshot(workspace: &str, tab: Option<&str>, revision: u64) -> ClientShellSnapshot {
    let mut snapshot = snapshot(40);
    snapshot.focused_workspace_id = Some(workspace.to_owned());
    snapshot.focused_tab_id = tab.map(str::to_owned);
    snapshot.revision = revision;
    snapshot
}

fn deliver(
    view: &WindowHandle<SheprdWindow>,
    cx: &mut gpui::TestAppContext,
    snapshot: ClientShellSnapshot,
) {
    deliver_at(view, 0, cx, snapshot);
}

fn deliver_at(
    view: &WindowHandle<SheprdWindow>,
    endpoint_index: usize,
    cx: &mut gpui::TestAppContext,
    snapshot: ClientShellSnapshot,
) {
    view.update(cx, |view, _, cx| {
        view.endpoints[endpoint_index].never_connect();
        view.endpoints[endpoint_index]
            .connection
            .inbox
            .lock()
            .unwrap()
            .apply(ClientEvent::Snapshot(Arc::new(snapshot)));
        view.poll_endpoints(cx);
    })
    .unwrap();
}

fn follow(view: &WindowHandle<SheprdWindow>, cx: &mut gpui::TestAppContext) {
    view.update(cx, |view, window, cx| {
        view.follow_focus(window, Instant::now(), cx)
    })
    .unwrap();
}

struct OwnedPair {
    main: WindowHandle<SheprdWindow>,
    auxiliary: WindowHandle<SheprdWindow>,
    main_id: LogicalWindowId,
    auxiliary_id: LogicalWindowId,
    key: SpaceKey,
}

fn owned_pair(cx: &mut gpui::TestAppContext) -> OwnedPair {
    cx.update(install_window_state);
    let main = cx.add_window(owned_fixture);
    let main_id = main
        .read_with(cx, |view, _| view.logical_window_id.unwrap())
        .unwrap();
    let (route, workspaces) = main
        .update(cx, |view, _, _| {
            (
                SessionRoute::for_endpoint(&view.endpoints[0], Keeper::Herdr1).unwrap(),
                view.live.session().unwrap().workspaces.clone(),
            )
        })
        .unwrap();
    cx.update(|cx| {
        cx.global_mut::<WindowState>()
            .reconcile_snapshot(route.clone(), Keeper::Herdr1, &workspaces)
            .unwrap();
        WindowState::begin_explicit(cx).unwrap();
    });
    let auxiliary = cx.add_window(owned_fixture);
    let auxiliary_id = auxiliary
        .read_with(cx, |view, _| view.logical_window_id.unwrap())
        .unwrap();
    let group = SpaceGroup::resolve_primary(&route, Keeper::Herdr1, &workspaces, "w3").unwrap();
    let key = SpaceKey::new(route.clone(), Keeper::Herdr1, "w3").unwrap();
    cx.update(|cx| {
        cx.global_mut::<WindowState>()
            .move_group(&group, auxiliary_id, std::slice::from_ref(&route))
            .unwrap();
        cx.global_mut::<WindowState>()
            .set_selected(auxiliary_id, None)
            .unwrap();
    });
    OwnedPair {
        main,
        auxiliary,
        main_id,
        auxiliary_id,
        key,
    }
}

#[gpui::test]
fn passive_focus_selects_only_the_open_owner_without_activating_a_window(
    cx: &mut gpui::TestAppContext,
) {
    let pair = owned_pair(cx);

    let main_active = pair
        .main
        .update(cx, |_, window, _| window.is_window_active())
        .unwrap();
    let auxiliary_active = pair
        .auxiliary
        .update(cx, |_, window, _| window.is_window_active())
        .unwrap();
    deliver(&pair.main, cx, focus_snapshot("w0", Some("t0"), 1));
    deliver(&pair.main, cx, focus_snapshot("w3", None, 2));
    follow(&pair.main, cx);
    cx.update(|cx| {
        cx.global_mut::<WindowState>()
            .set_selected(pair.auxiliary_id, None)
            .unwrap();
    });
    deliver(&pair.auxiliary, cx, focus_snapshot("w0", Some("t0"), 1));
    deliver(&pair.auxiliary, cx, focus_snapshot("w3", None, 2));
    follow(&pair.auxiliary, cx);

    let selected = cx.update(|cx| {
        cx.global::<WindowState>()
            .record(pair.auxiliary_id)
            .unwrap()
            .selected
            .clone()
    });
    assert_eq!(selected, Some(pair.key.clone()));
    assert_eq!(
        cx.update(|cx| {
            cx.global::<WindowState>()
                .record(pair.main_id)
                .unwrap()
                .selected
                .clone()
        }),
        None
    );
    assert_eq!(
        pair.main
            .update(cx, |_, window, _| window.is_window_active())
            .unwrap(),
        main_active
    );
    assert_eq!(
        pair.auxiliary
            .update(cx, |_, window, _| window.is_window_active())
            .unwrap(),
        auxiliary_active
    );
    assert_eq!(
        pair.main
            .read_with(cx, |view, _| view.selected_endpoint)
            .unwrap(),
        0
    );
}

#[gpui::test]
fn passive_focus_is_bound_to_its_observing_route(cx: &mut gpui::TestAppContext) {
    let pair = owned_pair(cx);
    pair.main
        .update(cx, |view, _, _| {
            let mut remote = crate::endpoint::Endpoint::new(
                "ssh:box".into(),
                "Box".into(),
                ConnectTarget::Ssh {
                    target: "unused".into(),
                    session: "default".into(),
                },
                true,
            );
            remote.never_connect();
            view.endpoints.push(remote);
        })
        .unwrap();
    deliver_at(&pair.main, 1, cx, focus_snapshot("w0", Some("t0"), 1));
    deliver_at(&pair.main, 1, cx, focus_snapshot("w3", None, 2));
    follow(&pair.main, cx);

    assert_eq!(
        cx.update(|cx| {
            cx.global::<WindowState>()
                .record(pair.auxiliary_id)
                .unwrap()
                .selected
                .clone()
        }),
        None
    );
}

#[gpui::test]
fn explicit_navigation_persists_the_focused_space(cx: &mut gpui::TestAppContext) {
    let pair = owned_pair(cx);
    let (release, blocked) = std::sync::mpsc::channel();
    let client = sheprd_client::connect_with_connector::<Stream>(
        ConnectTarget::Socket("deferred-test-connection".into()),
        ConnectOptions::default(),
        false,
        move |_, _| {
            blocked.recv().unwrap();
            Err(std::io::Error::other("test connector released"))
        },
    )
    .unwrap();

    let queued = pair
        .auxiliary
        .update(cx, |view, _, cx| {
            let mut snapshot = focus_snapshot("w0", Some("t0"), 7);
            let options = ConnectOptions::default();
            let surface = PaneSurfaceFrame {
                boot_id: snapshot.boot_id.clone(),
                projection_revision: snapshot.revision,
                surface_revision: 1,
                frame: FrameData {
                    cells: vec![],
                    width: options.surface_size.cols,
                    height: options.surface_size.rows,
                    cursor: None,
                    hyperlinks: vec![],
                    graphics: vec![],
                },
                panes: vec![],
                splits: vec![],
                popup: None,
                graphics: Default::default(),
            };
            snapshot.revision = 7;
            view.options = options;
            view.live.snapshot = Some(Arc::new(snapshot));
            view.live.surface = Some(Arc::new(surface));
            view.live.status = crate::state::ConnectionStatus::Connected;
            view.live.supports_surface = false;
            view.endpoints[0].connection.handle = Some(client.handle.clone());
            view.endpoints[0].request_surface_for_test();
            view.refresh_space_ownership(cx);
            view.surface_space = Some(pair.key.clone());
            assert!(view.input_ready());
            view.dispatch_navigation(NavigationTarget::Workspace("w3"), cx)
        })
        .unwrap();
    release.send(()).unwrap();
    drop(client);

    assert!(queued);
    assert_eq!(
        cx.update(|cx| cx
            .global::<WindowState>()
            .record(pair.auxiliary_id)
            .unwrap()
            .selected
            .clone()),
        Some(pair.key)
    );
}

#[gpui::test]
fn explicit_navigation_activates_the_open_space_owner(cx: &mut gpui::TestAppContext) {
    let pair = owned_pair(cx);
    cx.update(|cx| cx.activate(true));
    pair.main
        .update(cx, |_, window, _| window.activate_window())
        .unwrap();
    pair.main
        .update(cx, |view, _, cx| {
            assert!(view.navigate_to_owner(
                pair.key.clone(),
                NavigationTarget::Workspace("w3".into()),
                cx,
            ));
        })
        .unwrap();
    cx.run_until_parked();

    assert_eq!(
        cx.update(|cx| {
            cx.global::<WindowState>()
                .record(pair.auxiliary_id)
                .unwrap()
                .selected
                .clone()
        }),
        Some(pair.key)
    );
    assert!(
        pair.auxiliary
            .update(cx, |_, window, _| window.is_window_active())
            .unwrap()
    );
    assert!(
        !pair
            .main
            .update(cx, |_, window, _| window.is_window_active())
            .unwrap()
    );
}

#[gpui::test]
fn explicit_navigation_reopens_a_closed_space_owner(cx: &mut gpui::TestAppContext) {
    let pair = owned_pair(cx);
    let closed_runtime = pair.auxiliary.window_id();
    cx.update(|cx| {
        crate::window::ownership::close_window_record(pair.auxiliary_id, closed_runtime, cx)
            .unwrap();
        cx.activate(true);
    });
    pair.main
        .update(cx, |_, window, _| window.activate_window())
        .unwrap();
    pair.main
        .update(cx, |view, _, cx| {
            assert!(view.navigate_to_owner(
                pair.key.clone(),
                NavigationTarget::Workspace("w3".into()),
                cx,
            ));
        })
        .unwrap();
    cx.run_until_parked();

    let reopened = cx.update(|cx| {
        MainWindow::all(cx)
            .into_iter()
            .find(|window| {
                window
                    .read(cx)
                    .is_ok_and(|view| view.logical_window_id == Some(pair.auxiliary_id))
            })
            .unwrap()
    });
    assert_ne!(reopened.window_id(), closed_runtime);
    assert!(cx.update(|cx| {
        cx.global::<WindowState>()
            .record(pair.auxiliary_id)
            .unwrap()
            .open
    }));
    assert_eq!(
        cx.update(|cx| {
            cx.global::<WindowState>()
                .record(pair.auxiliary_id)
                .unwrap()
                .selected
                .clone()
        }),
        Some(pair.key)
    );
    assert!(
        reopened
            .update(cx, |_, window, _| window.is_window_active())
            .unwrap()
    );
}

#[gpui::test]
fn passive_focus_does_not_reopen_a_closed_owner(cx: &mut gpui::TestAppContext) {
    let pair = owned_pair(cx);
    let runtime = pair.auxiliary.window_id();
    cx.update(|cx| {
        crate::window::ownership::close_window_record(pair.auxiliary_id, runtime, cx).unwrap();
    });
    deliver(&pair.main, cx, focus_snapshot("w0", Some("t0"), 1));
    deliver(&pair.main, cx, focus_snapshot("w3", None, 2));
    follow(&pair.main, cx);

    assert!(!cx.update(|cx| {
        cx.global::<WindowState>()
            .record(pair.auxiliary_id)
            .unwrap()
            .open
    }));
    assert!(cx.update(|cx| {
        !MainWindow::all(cx)
            .iter()
            .any(|window| window.window_id() == runtime)
    }));
    assert_eq!(
        cx.update(|cx| {
            cx.global::<WindowState>()
                .record(pair.auxiliary_id)
                .unwrap()
                .selected
                .clone()
        }),
        None
    );
}

#[gpui::test]
fn a_delayed_focus_from_a_closed_runtime_cannot_update_its_reopened_owner(
    cx: &mut gpui::TestAppContext,
) {
    let pair = owned_pair(cx);
    deliver(&pair.main, cx, focus_snapshot("w0", Some("t0"), 1));
    deliver(&pair.main, cx, focus_snapshot("w3", None, 2));
    let source_runtime = pair.main.window_id();
    let source_owner = pair.main_id;
    pair.main
        .update(cx, |view, window, cx| {
            cx.defer(move |cx| {
                crate::window::ownership::close_window_record(source_owner, source_runtime, cx)
                    .unwrap();
            });
            view.follow_focus(window, Instant::now(), cx);
        })
        .unwrap();
    cx.run_until_parked();
    let reopened_runtime =
        cx.update(|cx| crate::window::ownership::reopen_window_record(source_owner, cx).unwrap());
    cx.run_until_parked();

    assert_eq!(
        cx.update(|cx| {
            cx.global::<WindowState>()
                .record(pair.auxiliary_id)
                .unwrap()
                .selected
                .clone()
        }),
        None
    );
    assert!(cx.update(|cx| {
        MainWindow::all(cx).into_iter().any(|window| {
            window
                .read(cx)
                .is_ok_and(|view| view.logical_window_id == Some(source_owner))
                && window.window_id() != source_runtime
        })
    }));
    assert_ne!(reopened_runtime, source_runtime);
}
