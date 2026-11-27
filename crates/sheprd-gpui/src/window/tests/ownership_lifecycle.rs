#![allow(clippy::unwrap_used)]
use super::*;
use crate::{
    window::{
        main_window::MainWindow,
        ownership::{close_window_record, reopen_window_record},
    },
    window_ownership::{SessionRoute, SpaceGroup, SpaceKey},
    window_state::WindowState,
};
use gpui::{App, Bounds, Context, Window, px, size};
use sheprd_backend::AgentStatus;
use sheprd_session::{Keeper, Workspace};

fn owned_fixture(window: &mut Window, cx: &mut Context<SheprdWindow>) -> SheprdWindow {
    let view = fixture_window(window, cx);
    WindowState::observe(window, cx);
    view
}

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

fn install_window_state(cx: &mut App) {
    WindowState::default().install(cx);
    let bounds = Bounds::centered(None, size(px(1200.), px(780.)), cx);
    WindowState::placement(bounds, cx).unwrap();
}

#[gpui::test]
fn close_and_reopen_keeps_logical_identity_and_space_ownership(cx: &mut gpui::TestAppContext) {
    cx.update(install_window_state);
    let main = cx.add_window(owned_fixture);
    let original_runtime_id = main.window_id();
    let main_id = cx.update(|cx| {
        cx.global::<WindowState>()
            .logical_id_for(original_runtime_id)
            .unwrap()
    });

    cx.update(|cx| WindowState::begin_explicit(cx).unwrap());
    let auxiliary = cx.add_window(owned_fixture);
    let auxiliary_runtime_id = auxiliary.window_id();
    let auxiliary_id = cx.update(|cx| {
        cx.global::<WindowState>()
            .logical_id_for(auxiliary_runtime_id)
            .unwrap()
    });
    let space = SpaceKey::new(
        SessionRoute::HerdrLocal {
            client_socket: "/stored-session.sock".to_owned(),
        },
        Keeper::Herdr1,
        "w3",
    )
    .unwrap();
    let mut reopened_snapshot = main
        .read_with(cx, |view, _| view.live.snapshot.as_deref().unwrap().clone())
        .unwrap();
    reopened_snapshot.focused_workspace_id = Some("w0".to_owned());
    cx.update(|cx| {
        let state = cx.global_mut::<WindowState>();
        state
            .reconcile_snapshot(space.route.clone(), Keeper::Herdr1, &[workspace("w3")])
            .unwrap();
        assert!(state.set_custom_title(main_id, Some("Main custom title".to_owned())));
        state.set_selected(main_id, Some(space.clone())).unwrap();
        assert_eq!(state.owner(&space), Some(main_id));
    });
    main.update(cx, |view, window, _cx| {
        view.custom_title = Some("Main custom title".to_owned());
        view.live.window_title = Some("Agent title".to_owned());
        view.sync_window_title(window);
        assert_eq!(view.title, "Main custom title");
    })
    .unwrap();

    cx.update(|cx| {
        close_window_record(main_id, original_runtime_id, cx).unwrap();
        let state = cx.global::<WindowState>();
        assert!(!state.record(main_id).unwrap().open);
        assert_eq!(state.owner(&space), Some(main_id));
    });
    cx.run_until_parked();
    assert_eq!(cx.update(main_windows), [auxiliary]);

    let reopened_runtime_id = cx.update(|cx| {
        cx.global_mut::<WindowState>()
            .set_catalog_development(Some(false));
        reopen_window_record(main_id, cx).unwrap()
    });
    let reopened = cx.update(|cx| {
        MainWindow::all(cx)
            .into_iter()
            .find(|window| window.window_id() == reopened_runtime_id)
            .unwrap()
    });
    let pending_navigation = reopened
        .update(cx, |view, window, cx| {
            assert_eq!(view.pending_space_selection.as_ref(), Some(&space));
            view.catalog.disable_polling();
            for endpoint in &mut view.endpoints {
                endpoint.never_connect();
            }
            view.endpoints[0].connection.inbox.lock().unwrap().apply(
                sheprd_client::ClientEvent::Snapshot(Arc::new(reopened_snapshot.clone())),
            );
            view.refresh_space_ownership(cx);
            view.tick(window, cx);
            assert_eq!(view.pending_space_selection, None);
            view.pending_navigation.clone()
        })
        .unwrap();
    assert_eq!(
        pending_navigation,
        Some(crate::navigation::OwnedNavigationTarget::Workspace(
            "w3".to_owned()
        ))
    );
    cx.run_until_parked();
    assert_ne!(reopened_runtime_id, original_runtime_id);
    cx.update(|cx| {
        let reopened = MainWindow::all(cx)
            .into_iter()
            .find(|window| window.window_id() == reopened_runtime_id)
            .unwrap();
        assert_eq!(
            reopened
                .read_with(cx, |view, _| view.logical_window_id)
                .unwrap(),
            Some(main_id)
        );
        assert_eq!(
            reopened
                .read_with(cx, |view, _| view.custom_title.clone())
                .unwrap(),
            Some("Main custom title".to_owned())
        );
        assert_eq!(
            reopened
                .read_with(cx, |view, _| {
                    SessionRoute::for_endpoint(&view.endpoints[0], Keeper::Herdr1).unwrap()
                })
                .unwrap(),
            space.route
        );
        assert_eq!(cx.global::<WindowState>().owner(&space), Some(main_id));
        assert!(cx.global::<WindowState>().record(main_id).unwrap().open);
    });
    assert_ne!(auxiliary_runtime_id, reopened_runtime_id);
    cx.update(|cx| {
        cx.global_mut::<WindowState>().closed(original_runtime_id);
        assert!(cx.global::<WindowState>().record(main_id).unwrap().open);
        assert_eq!(
            cx.global::<WindowState>()
                .logical_id_for(reopened_runtime_id),
            Some(main_id)
        );
    });

    cx.update(|cx| {
        close_window_record(main_id, reopened_runtime_id, cx).unwrap();
        close_window_record(auxiliary_id, auxiliary_runtime_id, cx).unwrap();
        let state = cx.global::<WindowState>();
        assert!(!state.record(main_id).unwrap().open);
        assert!(!state.record(auxiliary_id).unwrap().open);
    });
    cx.run_until_parked();
    assert!(cx.update(main_windows).is_empty());
}

#[gpui::test]
fn reopening_restores_the_saved_remote_session_route(cx: &mut gpui::TestAppContext) {
    cx.update(install_window_state);
    let main = cx.add_window(owned_fixture);
    let main_id = cx.update(|cx| {
        cx.global::<WindowState>()
            .logical_id_for(main.window_id())
            .unwrap()
    });
    let route = SessionRoute::HerdrRemote {
        endpoint_id: "ssh:builder".to_owned(),
        session: "work".to_owned(),
    };
    let workspace = workspace("remote-workspace");
    let destination = cx.update(|cx| {
        WindowState::begin_explicit(cx).unwrap();
        let id = WindowState::pending_record(cx).unwrap().id;
        let state = cx.global_mut::<WindowState>();
        state.register_route(id, route.clone()).unwrap();
        state
            .reconcile_snapshot_for(main_id, route.clone(), Keeper::Herdr1, &[workspace.clone()])
            .unwrap();
        let group = SpaceGroup::resolve_primary(
            &route,
            Keeper::Herdr1,
            std::slice::from_ref(&workspace),
            &workspace.id,
        )
        .unwrap();
        state
            .move_group(&group, id, std::slice::from_ref(&route))
            .unwrap();
        state.cancel_pending_open(id);
        state.set_catalog_development(Some(false));
        id
    });

    let runtime_id = cx.update(|cx| reopen_window_record(destination, cx).unwrap());
    let reopened = cx.update(|cx| {
        MainWindow::all(cx)
            .into_iter()
            .find(|window| window.window_id() == runtime_id)
            .unwrap()
    });
    let restored = reopened
        .update(cx, |view, _, cx| {
            view.catalog.disable_polling();
            for endpoint in &mut view.endpoints {
                endpoint.never_connect();
            }
            view.reconcile_catalog(
                vec![sheprd_client::SavedHost {
                    id: "builder".to_owned(),
                    label: "Builder".to_owned(),
                    target: "builder.example".to_owned(),
                    session: "default".to_owned(),
                    enabled: true,
                }],
                Vec::new(),
                cx,
            );
            view.endpoints
                .iter()
                .find(|endpoint| endpoint.id == "ssh:builder")
                .map(|endpoint| SessionRoute::for_endpoint(endpoint, Keeper::Herdr1).unwrap())
        })
        .unwrap();
    assert_eq!(restored, Some(route));
}

#[gpui::test]
fn explicit_quit_preserves_open_logical_records(cx: &mut gpui::TestAppContext) {
    cx.update(install_window_state);
    let main = cx.add_window(owned_fixture);
    let main_id = cx.update(|cx| {
        cx.global::<WindowState>()
            .logical_id_for(main.window_id())
            .unwrap()
    });
    cx.update(|cx| {
        WindowState::begin_explicit(cx).unwrap();
    });
    let auxiliary = cx.add_window(owned_fixture);
    let auxiliary_id = cx.update(|cx| {
        cx.global::<WindowState>()
            .logical_id_for(auxiliary.window_id())
            .unwrap()
    });

    cx.update(|cx| cx.quit());
    cx.run_until_parked();
    cx.update(|cx| {
        assert!(cx.global::<WindowState>().record(main_id).unwrap().open);
        assert!(
            cx.global::<WindowState>()
                .record(auxiliary_id)
                .unwrap()
                .open
        );
    });
}

#[gpui::test]
fn custom_title_overrides_dynamic_daemon_title(cx: &mut gpui::TestAppContext) {
    let (view, cx) = cx.add_window_view(fixture_window);
    cx.update(|window, cx| {
        view.update(cx, |view, _| {
            view.custom_title = Some("Pinned title".to_owned());
            view.live.window_title = Some("Daemon title".to_owned());
            view.sync_window_title(window);
            assert_eq!(view.title, "Pinned title");
            view.custom_title = None;
            view.sync_window_title(window);
            assert_eq!(view.title, "Daemon title");
        });
    });
}
