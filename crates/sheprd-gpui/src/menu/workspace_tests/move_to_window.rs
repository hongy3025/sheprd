#![allow(clippy::unwrap_used)]
use super::*;
use crate::{window_ownership::SessionRoute, window_state::WindowState};
use gpui::{App, Bounds, Context, Window, px, size};
use sheprd_session::Keeper;

fn owned_fixture(window: &mut Window, cx: &mut Context<SheprdWindow>) -> SheprdWindow {
    let mut view = sidebar::layout_tests::fixture_window(window, cx);
    view.logical_window_id = WindowState::pending_record(cx).map(|record| record.id);
    WindowState::observe(window, cx);
    view.live.status = crate::state::ConnectionStatus::Connected;
    view
}

fn install_window_state(cx: &mut App) {
    WindowState::default().install(cx);
    let bounds = Bounds::centered(None, size(px(1200.), px(780.)), cx);
    WindowState::placement(bounds, cx).unwrap();
}

#[gpui::test]
fn move_to_window_is_offered_only_for_a_primary(cx: &mut gpui::TestAppContext) {
    cx.update(install_window_state);
    let main = cx.add_window(owned_fixture);
    let (route, workspaces) = main
        .update(cx, |view, _, _| {
            let route = SessionRoute::for_endpoint(&view.endpoints[0], Keeper::Herdr1).unwrap();
            let session = view.live.session().unwrap();
            (route, session.workspaces.clone())
        })
        .unwrap();
    cx.update(|cx| {
        cx.global_mut::<WindowState>()
            .reconcile_snapshot(route, Keeper::Herdr1, &workspaces)
            .unwrap();
        WindowState::begin_explicit(cx).unwrap();
    });
    main.update(cx, |view, _, cx| view.refresh_space_ownership(cx))
        .unwrap();
    let _destination = cx.add_window(owned_fixture);

    let actions = main
        .update(cx, |view, window, cx| {
            view.open_workspace_menu("w3", Default::default(), window, cx);
            view.workspace_menu_actions()
        })
        .unwrap();
    assert!(actions.contains(&WorkspaceMenuAction::MoveToWindow));

    main.update(cx, |view, _, _| view.menu.reset()).unwrap();
    let actions = main
        .update(cx, |view, window, cx| {
            view.open_workspace_menu("w4", Default::default(), window, cx);
            view.workspace_menu_actions()
        })
        .unwrap();
    assert!(!actions.contains(&WorkspaceMenuAction::MoveToWindow));
}

#[gpui::test]
fn move_picker_lists_open_and_closed_logical_windows(cx: &mut gpui::TestAppContext) {
    cx.update(install_window_state);
    let main = cx.add_window(owned_fixture);
    let (route, workspaces) = main
        .update(cx, |view, _, _| {
            let route = SessionRoute::for_endpoint(&view.endpoints[0], Keeper::Herdr1).unwrap();
            (route, view.live.session().unwrap().workspaces.clone())
        })
        .unwrap();
    cx.update(|cx| {
        let bounds = Bounds::centered(None, size(px(1200.), px(780.)), cx);
        WindowState::placement(bounds, cx).unwrap();
    });
    let open = cx.add_window(owned_fixture);
    let open_id = open
        .update(cx, |view, _, _| view.logical_window_id.unwrap())
        .unwrap();
    let closed = cx.update(|cx| {
        let state = cx.global_mut::<WindowState>();
        state
            .reconcile_snapshot(route.clone(), Keeper::Herdr1, &workspaces)
            .unwrap();
        WindowState::begin_explicit(cx).unwrap();
        let id = WindowState::pending_record(cx).unwrap().id;
        cx.global_mut::<WindowState>()
            .register_route(id, route.clone())
            .unwrap();
        cx.global_mut::<WindowState>().cancel_pending_open(id);
        id
    });
    main.update(cx, |view, _, cx| view.refresh_space_ownership(cx))
        .unwrap();

    main.update(cx, |view, window, cx| {
        view.open_workspace_menu("w3", Default::default(), window, cx);
        view.activate_workspace_menu(WorkspaceMenuAction::MoveToWindow, window, cx);
    })
    .unwrap();
    let destinations = main
        .update(cx, |view, _, cx| view.move_window_destinations(cx))
        .unwrap();
    assert_eq!(destinations.len(), 2);
    assert!(
        destinations
            .iter()
            .any(|record| record.id == open_id && record.open)
    );
    assert!(
        destinations
            .iter()
            .any(|record| record.id == closed && !record.open)
    );

    main.update(cx, |view, window, cx| {
        view.move_space_to_window(open_id, window, cx);
    })
    .unwrap();
    cx.update(|cx| {
        let state = cx.global::<WindowState>();
        for id in ["w3", "w4", "w5"] {
            let key =
                crate::window_ownership::SpaceKey::new(route.clone(), Keeper::Herdr1, id).unwrap();
            assert_eq!(state.owner(&key), Some(open_id));
        }
        let record = state.record(open_id).unwrap();
        assert!(record.open);
        assert_eq!(
            record
                .selected
                .as_ref()
                .map(|space| space.workspace_id.as_str()),
            Some("w3")
        );
    });
}

#[gpui::test]
fn moving_to_a_closed_window_keeps_it_closed_and_moves_the_group(cx: &mut gpui::TestAppContext) {
    cx.update(install_window_state);
    let main = cx.add_window(owned_fixture);
    let (route, workspaces) = main
        .update(cx, |view, _, _| {
            let route = SessionRoute::for_endpoint(&view.endpoints[0], Keeper::Herdr1).unwrap();
            (route, view.live.session().unwrap().workspaces.clone())
        })
        .unwrap();
    let source = main
        .update(cx, |view, _, _| view.logical_window_id.unwrap())
        .unwrap();
    let closed = cx.update(|cx| {
        let group_workspaces = workspaces
            .iter()
            .filter(|workspace| matches!(workspace.id.as_str(), "w3" | "w4" | "w5"))
            .cloned()
            .collect::<Vec<_>>();
        cx.global_mut::<WindowState>()
            .reconcile_snapshot(route.clone(), Keeper::Herdr1, &group_workspaces)
            .unwrap();
        cx.global_mut::<WindowState>()
            .set_selected(
                source,
                Some(
                    crate::window_ownership::SpaceKey::new(route.clone(), Keeper::Herdr1, "w3")
                        .unwrap(),
                ),
            )
            .unwrap();
        WindowState::begin_explicit(cx).unwrap();
        let id = WindowState::pending_record(cx).unwrap().id;
        cx.global_mut::<WindowState>()
            .register_route(id, route.clone())
            .unwrap();
        cx.global_mut::<WindowState>().cancel_pending_open(id);
        id
    });
    main.update(cx, |view, _, cx| view.refresh_space_ownership(cx))
        .unwrap();

    main.update(cx, |view, window, cx| {
        view.open_workspace_menu("w3", Default::default(), window, cx);
        view.activate_workspace_menu(WorkspaceMenuAction::MoveToWindow, window, cx);
        view.move_space_to_window(closed, window, cx);
    })
    .unwrap();

    cx.update(|cx| {
        let state = cx.global::<WindowState>();
        for id in ["w3", "w4", "w5"] {
            let key =
                crate::window_ownership::SpaceKey::new(route.clone(), Keeper::Herdr1, id).unwrap();
            assert_eq!(state.owner(&key), Some(closed));
        }
        let record = state.record(closed).unwrap();
        assert!(!record.open);
        assert_eq!(
            record
                .selected
                .as_ref()
                .map(|space| space.workspace_id.as_str()),
            Some("w3")
        );
        assert_eq!(state.record(source).unwrap().selected, None);
    });
}

#[gpui::test]
fn stale_move_action_cannot_move_a_primary_after_ownership_changes(cx: &mut gpui::TestAppContext) {
    cx.update(install_window_state);
    let main = cx.add_window(owned_fixture);
    let (route, workspaces) = main
        .update(cx, |view, _, _| {
            let route = SessionRoute::for_endpoint(&view.endpoints[0], Keeper::Herdr1).unwrap();
            (route, view.live.session().unwrap().workspaces.clone())
        })
        .unwrap();
    let (first, second) = cx.update(|cx| {
        cx.global_mut::<WindowState>()
            .reconcile_snapshot(route.clone(), Keeper::Herdr1, &workspaces)
            .unwrap();
        let mut ids = Vec::new();
        for _ in 0..2 {
            WindowState::begin_explicit(cx).unwrap();
            let id = WindowState::pending_record(cx).unwrap().id;
            cx.global_mut::<WindowState>().cancel_pending_open(id);
            ids.push(id);
        }
        (ids[0], ids[1])
    });
    main.update(cx, |view, _, cx| view.refresh_space_ownership(cx))
        .unwrap();

    main.update(cx, |view, window, cx| {
        view.open_workspace_menu("w3", Default::default(), window, cx);
        view.activate_workspace_menu(WorkspaceMenuAction::MoveToWindow, window, cx);
    })
    .unwrap();
    let group = main
        .update(cx, |view, _, _| {
            view.menu
                .target
                .as_ref()
                .unwrap()
                .move_group
                .as_ref()
                .unwrap()
                .clone()
        })
        .unwrap();
    cx.update(|cx| {
        cx.global_mut::<WindowState>()
            .move_group(&group, first, std::slice::from_ref(&route))
            .unwrap();
    });
    main.update(cx, |view, window, cx| {
        view.move_space_to_window(second, window, cx);
    })
    .unwrap();

    cx.update(|cx| {
        let state = cx.global::<WindowState>();
        for id in ["w3", "w4", "w5"] {
            let key =
                crate::window_ownership::SpaceKey::new(route.clone(), Keeper::Herdr1, id).unwrap();
            assert_eq!(state.owner(&key), Some(first));
        }
    });
}

#[gpui::test]
fn move_picker_rejects_a_window_without_the_space_route(cx: &mut gpui::TestAppContext) {
    cx.update(install_window_state);
    let main = cx.add_window(owned_fixture);
    let (route, workspaces) = main
        .update(cx, |view, _, _| {
            let route = SessionRoute::for_endpoint(&view.endpoints[0], Keeper::Herdr1).unwrap();
            (route, view.live.session().unwrap().workspaces.clone())
        })
        .unwrap();
    let source = main
        .update(cx, |view, _, _| view.logical_window_id.unwrap())
        .unwrap();
    let destination = cx.update(|cx| {
        cx.global_mut::<WindowState>()
            .reconcile_snapshot(route.clone(), Keeper::Herdr1, &workspaces)
            .unwrap();
        WindowState::begin_explicit(cx).unwrap();
        let id = WindowState::pending_record(cx).unwrap().id;
        cx.global_mut::<WindowState>()
            .register_route(
                id,
                SessionRoute::HerdrLocal {
                    client_socket: "/tmp/sheprd-other.sock".to_owned(),
                },
            )
            .unwrap();
        cx.global_mut::<WindowState>().cancel_pending_open(id);
        id
    });
    main.update(cx, |view, _, cx| view.refresh_space_ownership(cx))
        .unwrap();

    main.update(cx, |view, window, cx| {
        view.open_workspace_menu("w3", Default::default(), window, cx);
        view.activate_workspace_menu(WorkspaceMenuAction::MoveToWindow, window, cx);
        view.move_space_to_window(destination, window, cx);
    })
    .unwrap();

    let destinations = main
        .update(cx, |view, _, cx| view.move_window_destinations(cx))
        .unwrap();
    assert!(!destinations.iter().any(|record| record.id == destination));
    cx.update(|cx| {
        let key = crate::window_ownership::SpaceKey::new(route, Keeper::Herdr1, "w3").unwrap();
        assert_eq!(cx.global::<WindowState>().owner(&key), Some(source));
    });
}
