#![allow(clippy::unwrap_used)]
use super::*;
use crate::{window_ownership::SessionRoute, window_state::WindowState};
use gpui::{App, Bounds, Context, Window, px, size};
use sheprd_backend::AgentStatus;
use sheprd_client::protocol::FrameData;
use sheprd_session::{Keeper, Workspace};

fn owned_fixture(window: &mut Window, cx: &mut Context<SheprdWindow>) -> SheprdWindow {
    let mut view = fixture_window(window, cx);
    view.logical_window_id = WindowState::pending_record(cx).map(|record| record.id);
    WindowState::observe(window, cx);
    view.refresh_space_ownership(cx);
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
fn only_the_logical_owner_projects_a_space(cx: &mut gpui::TestAppContext) {
    cx.update(install_window_state);
    let main = cx.add_window(owned_fixture);
    let (route, mut workspaces) = main
        .update(cx, |view, _, _| {
            let route = SessionRoute::for_endpoint(&view.endpoints[0], Keeper::Herdr1).unwrap();
            let mut snapshot = view.live.snapshot.as_deref().unwrap().clone();
            snapshot.focused_workspace_id = Some("w3".to_owned());
            view.live.snapshot = Some(Arc::new(snapshot));
            (route, view.live.session().unwrap().workspaces.clone())
        })
        .unwrap();
    workspaces.push(workspace("space-a"));
    cx.update(|cx| {
        cx.global_mut::<WindowState>()
            .reconcile_snapshot(route, Keeper::Herdr1, &workspaces)
            .unwrap();
        WindowState::begin_explicit(cx).unwrap();
    });
    main.update(cx, |view, _, cx| view.refresh_space_ownership(cx))
        .unwrap();
    let auxiliary = cx.add_window(owned_fixture);
    auxiliary
        .update(cx, |view, _, _| {
            let mut snapshot = view.live.snapshot.as_deref().unwrap().clone();
            snapshot.focused_workspace_id = Some("w3".to_owned());
            view.live.snapshot = Some(Arc::new(snapshot));
        })
        .unwrap();

    assert!(
        main.update(cx, |view, _, _| {
            view.owns_space(0, Keeper::Herdr1, "space-a")
        })
        .unwrap()
    );
    assert!(
        !auxiliary
            .update(cx, |view, _, _| {
                view.owns_space(0, Keeper::Herdr1, "space-a")
            })
            .unwrap()
    );
    assert!(
        main.update(cx, |view, _, _| view.browser_key().is_some())
            .unwrap()
    );
    assert!(
        auxiliary
            .update(cx, |view, _, _| view.browser_key().is_none())
            .unwrap()
    );
    let auxiliary_title = auxiliary
        .update(cx, |view, window, _| {
            view.live.window_title = Some("Foreign agent title".to_owned());
            view.sync_window_title(window);
            view.title.clone()
        })
        .unwrap();
    assert_eq!(auxiliary_title, WINDOW_TITLE);
    let (surface_ready, ordinary_picture, owner_picture) = auxiliary
        .update(cx, |view, _, _| {
            let snapshot = view.live.snapshot.as_deref().unwrap();
            view.live.surface = Some(Arc::new(sheprd_client::protocol::PaneSurfaceFrame {
                boot_id: snapshot.boot_id.clone(),
                projection_revision: snapshot.revision,
                surface_revision: 1,
                frame: FrameData {
                    cells: vec![],
                    width: 0,
                    height: 0,
                    cursor: None,
                    hyperlinks: vec![],
                    graphics: vec![],
                },
                panes: vec![],
                splits: vec![],
                popup: None,
                graphics: Default::default(),
            }));
            let ordinary_picture = view.presentation.picture(&view.live).is_some();
            view.refresh_surface_owner_authority();
            (
                view.live.surface_ready(),
                ordinary_picture,
                view.owner_picture().is_some(),
            )
        })
        .unwrap();
    assert!(surface_ready);
    assert!(ordinary_picture);
    assert!(!owner_picture);
    let main_rows = main
        .update(cx, |view, _, _| view.sidebar_workspaces())
        .unwrap();
    let auxiliary_rows = auxiliary
        .update(cx, |view, _, _| view.sidebar_workspaces())
        .unwrap();
    assert!(main_rows.iter().any(|(_, id)| id == "w3"));
    assert!(!auxiliary_rows.iter().any(|(_, id)| id == "w3"));
    let auxiliary_visible = auxiliary
        .update(cx, |view, _, _| {
            let session = view.live.session().unwrap();
            crate::sidebar::visible_owned(view, 0, &session.workspaces, &Default::default())
                .into_iter()
                .map(|(row, _, _)| session.workspaces[row].id.clone())
                .collect::<Vec<_>>()
        })
        .unwrap();
    assert!(!auxiliary_visible.iter().any(|id| id == "w3"));
}

#[gpui::test]
fn kept_workspace_actions_require_the_logical_owner(cx: &mut gpui::TestAppContext) {
    cx.update(install_window_state);
    let main = cx.add_window(owned_fixture);
    let (route, core) = main
        .update(cx, |view, _, _| {
            let route = SessionRoute::for_endpoint(&view.endpoints[0], Keeper::App).unwrap();
            let mut core = view.live.session().unwrap().as_ref().clone();
            for workspace in &mut core.workspaces {
                workspace.keeper = Keeper::App;
            }
            (route, core)
        })
        .unwrap();
    let workspaces = core.workspaces.clone();
    cx.update(|cx| {
        cx.global_mut::<WindowState>()
            .reconcile_snapshot(route, Keeper::App, &workspaces)
            .unwrap();
        WindowState::begin_explicit(cx).unwrap();
    });
    main.update(cx, |view, _, cx| {
        view.set_core_session_for_test(core.clone());
        view.refresh_space_ownership(cx);
    })
    .unwrap();
    let auxiliary = cx.add_window(owned_fixture);
    auxiliary
        .update(cx, |view, _, cx| {
            view.set_core_session_for_test(core.clone());
            view.refresh_space_ownership(cx);
        })
        .unwrap();

    assert!(
        main.update(cx, |view, _, _| view.is_kept_workspace("w3"))
            .unwrap()
    );
    assert!(
        !auxiliary
            .update(cx, |view, _, _| view.is_kept_workspace("w3"))
            .unwrap()
    );
}

#[gpui::test]
fn moving_a_space_reloads_the_latest_saved_layout_in_its_new_window(cx: &mut gpui::TestAppContext) {
    const LATEST: &str = r#"{"groups":[{"pick":{"kind":"herdr","id":"t0"},"share":0.3,"tabs":[{"kind":"herdr","id":"t0"}]},{"pick":{"kind":"herdr","id":"t1"},"share":0.7,"tabs":[{"kind":"herdr","id":"t1"}]}],"active":0}"#;
    const STALE: &str = r#"{"groups":[{"pick":{"kind":"herdr","id":"t2"},"share":0.4,"tabs":[{"kind":"herdr","id":"t2"}]},{"pick":{"kind":"herdr","id":"t3"},"share":0.6,"tabs":[{"kind":"herdr","id":"t3"}]}],"active":1}"#;
    cx.update(install_window_state);
    cx.update(|cx| cx.set_global(crate::browser::Layouts::default()));
    let main = cx.add_window(owned_fixture);
    let (route, workspaces) = main
        .update(cx, |view, _, _| {
            let route = SessionRoute::for_endpoint(&view.endpoints[0], Keeper::Herdr1).unwrap();
            let mut snapshot = view.live.snapshot.as_deref().unwrap().clone();
            snapshot.focused_workspace_id = Some("w3".to_owned());
            view.live.snapshot = Some(Arc::new(snapshot));
            (route, view.live.session().unwrap().workspaces.clone())
        })
        .unwrap();
    cx.update(|cx| {
        cx.global_mut::<WindowState>()
            .reconcile_snapshot(route.clone(), Keeper::Herdr1, &workspaces)
            .unwrap();
        WindowState::begin_explicit(cx).unwrap();
    });
    main.update(cx, |view, _, cx| {
        view.refresh_space_ownership(cx);
        let key = view.browser_key().unwrap();
        view.browser
            .saved
            .insert(key.clone(), serde_json::from_str(LATEST).unwrap());
        view.ensure_layout();
        view.save_group_layouts(cx);
    })
    .unwrap();
    let auxiliary = cx.add_window(owned_fixture);
    let destination = auxiliary
        .read_with(cx, |view, _| view.logical_window_id.unwrap())
        .unwrap();
    let key = main
        .update(cx, |view, _, _| view.browser_key().unwrap())
        .unwrap();
    auxiliary
        .update(cx, |view, _, _| {
            let mut snapshot = view.live.snapshot.as_deref().unwrap().clone();
            snapshot.focused_workspace_id = Some("w3".to_owned());
            view.live.snapshot = Some(Arc::new(snapshot));
            view.browser
                .saved
                .insert(key.clone(), serde_json::from_str(STALE).unwrap());
            let logical_id = view.logical_window_id.take();
            view.ensure_layout();
            view.logical_window_id = logical_id;
        })
        .unwrap();
    let group = crate::window_ownership::SpaceGroup::resolve_primary(
        &route,
        Keeper::Herdr1,
        &workspaces,
        "w3",
    )
    .unwrap();
    cx.update(|cx| {
        cx.global_mut::<WindowState>()
            .move_group(&group, destination, std::slice::from_ref(&route))
            .unwrap();
    });
    main.update(cx, |view, _, cx| view.refresh_space_ownership(cx))
        .unwrap();
    auxiliary
        .update(cx, |view, _, cx| view.refresh_space_ownership(cx))
        .unwrap();
    auxiliary
        .update(cx, |view, _, cx| view.save_group_layouts(cx))
        .unwrap();

    let (target_layout, target_saved) = auxiliary
        .update(cx, |view, _, _| {
            (
                view.browser.layouts.contains_key(&key),
                view.browser
                    .saved
                    .get(&key)
                    .and_then(|saved| serde_json::to_string(saved).ok()),
            )
        })
        .unwrap();
    assert!(!target_layout);
    assert_eq!(target_saved.as_deref(), Some(LATEST));
    let persisted = cx.update(|cx| {
        crate::browser::Layouts::snapshot(cx)
            .get(&key)
            .and_then(|saved| serde_json::to_string(saved).ok())
    });
    assert_eq!(persisted.as_deref(), Some(LATEST));
}

#[gpui::test]
fn a_created_workspace_moves_to_the_window_that_created_it(cx: &mut gpui::TestAppContext) {
    cx.update(install_window_state);
    let main = cx.add_window(owned_fixture);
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
    main.update(cx, |view, _, cx| view.refresh_space_ownership(cx))
        .unwrap();
    let auxiliary = cx.add_window(owned_fixture);
    let mut updated_workspaces = main
        .read_with(cx, |view, _| {
            view.live.snapshot.as_deref().unwrap().workspaces.clone()
        })
        .unwrap();
    let mut created_workspace = updated_workspaces[0].clone();
    created_workspace.workspace_id = "created".to_owned();
    created_workspace.number = updated_workspaces.len() + 1;
    created_workspace.label = "created".to_owned();
    created_workspace.worktree = None;
    created_workspace.focused = true;
    updated_workspaces.push(created_workspace);
    main.update(cx, |view, _, cx| {
        let mut snapshot = view.live.snapshot.as_deref().unwrap().clone();
        snapshot.workspaces = updated_workspaces.clone();
        snapshot.focused_workspace_id = Some("created".to_owned());
        view.live.snapshot = Some(Arc::new(snapshot));
        view.reconcile_space_owners(cx);
    })
    .unwrap();
    auxiliary
        .update(cx, |view, _, cx| {
            let mut snapshot = view.live.snapshot.as_deref().unwrap().clone();
            snapshot.workspaces = updated_workspaces;
            snapshot.focused_workspace_id = Some("created".to_owned());
            view.live.snapshot = Some(Arc::new(snapshot));
            view.reconcile_space_owners(cx);
        })
        .unwrap();

    let (created, auxiliary_id) = auxiliary
        .read_with(cx, |view, _| {
            (
                crate::window_ownership::SpaceKey::new(route.clone(), Keeper::Herdr1, "created")
                    .unwrap(),
                view.logical_window_id.unwrap(),
            )
        })
        .unwrap();
    assert_eq!(
        cx.update(|cx| cx.global::<WindowState>().owner(&created)),
        Some(
            main.read_with(cx, |view, _| view.logical_window_id.unwrap())
                .unwrap()
        ),
        "a snapshot may register the new Space before its create response arrives"
    );

    auxiliary
        .update(cx, |view, window, cx| {
            view.live.status = crate::state::ConnectionStatus::Connected;
            view.pending_space_creation =
                Some(crate::window::space_creation::PendingSpaceCreation {
                    boot_id: view.live.snapshot.as_deref().unwrap().boot_id.clone(),
                    endpoint_id: view.endpoints[0].id.clone(),
                    owner: Some(auxiliary_id),
                    request_id: "create-request".to_owned(),
                });
            view.live.workspace_creation_response = Some((
                "create-request".to_owned(),
                Some(Ok(serde_json::json!({
                    "result": {
                        "type": "workspace_created",
                        "workspace": {"workspace_id": "created"}
                    }
                }))),
            ));
            view.update_workspace_dialog(window, cx);
            view.refresh_space_ownership(cx);
        })
        .unwrap();
    let (pending, error) = auxiliary
        .read_with(cx, |view, _| {
            (
                view.pending_space_creation.is_some(),
                view.local_error.clone(),
            )
        })
        .unwrap();
    assert!(!pending, "matching creation response was not consumed");
    assert!(error.is_none(), "creation response failed: {error:?}");
    main.update(cx, |view, _, cx| view.refresh_space_ownership(cx))
        .unwrap();

    assert_eq!(
        cx.update(|cx| cx.global::<WindowState>().owner(&created)),
        Some(auxiliary_id)
    );
    assert!(
        auxiliary
            .update(cx, |view, _, _| view.owns_space(
                0,
                Keeper::Herdr1,
                "created"
            ))
            .unwrap()
    );
    assert!(
        !main
            .update(cx, |view, _, _| view.owns_space(
                0,
                Keeper::Herdr1,
                "created"
            ))
            .unwrap()
    );
}

#[gpui::test]
fn moving_a_herdr_space_to_an_auxiliary_window_navigates_and_shows_its_tabs_and_surface(
    cx: &mut gpui::TestAppContext,
) {
    cx.update(install_window_state);
    let main = cx.add_window(owned_fixture);
    let (route, workspaces, base_snapshot) = main
        .update(cx, |view, _, _| {
            let route = SessionRoute::for_endpoint(&view.endpoints[0], Keeper::Herdr1).unwrap();
            let snapshot = view.live.snapshot.as_deref().unwrap().clone();
            (
                route,
                view.live.session().unwrap().workspaces.clone(),
                snapshot,
            )
        })
        .unwrap();
    cx.update(|cx| {
        cx.global_mut::<WindowState>()
            .reconcile_snapshot(route.clone(), Keeper::Herdr1, &workspaces)
            .unwrap();
        WindowState::begin_explicit(cx).unwrap();
    });
    main.update(cx, |view, _, cx| view.refresh_space_ownership(cx))
        .unwrap();

    let (release, blocked) = std::sync::mpsc::channel();
    let client = sheprd_client::connect_with_connector::<sheprd_client::Stream>(
        sheprd_client::ConnectTarget::Socket("move-space-herdr-test".into()),
        sheprd_client::ConnectOptions::default(),
        false,
        move |_, _| {
            let _ = blocked.recv();
            Err(std::io::Error::other("test connector released"))
        },
    )
    .unwrap();

    let auxiliary = cx.add_window(owned_fixture);
    let auxiliary_id = auxiliary
        .read_with(cx, |view, _| view.logical_window_id.unwrap())
        .unwrap();
    let foreign_surface = |snapshot: &sheprd_client::protocol::ClientShellSnapshot,
                           cols: u16,
                           rows: u16| {
        Arc::new(sheprd_client::protocol::PaneSurfaceFrame {
            boot_id: snapshot.boot_id.clone(),
            projection_revision: snapshot.revision,
            surface_revision: 1,
            frame: FrameData {
                cells: vec![],
                width: cols,
                height: rows,
                cursor: None,
                hyperlinks: vec![],
                graphics: vec![],
            },
            panes: vec![],
            splits: vec![],
            popup: None,
            graphics: Default::default(),
        })
    };
    let foreign_snapshot = {
        let mut snapshot = base_snapshot.clone();
        snapshot.focused_workspace_id = Some("w0".to_owned());
        snapshot.focused_tab_id = Some("t0".to_owned());
        snapshot.revision = 10;
        snapshot
    };
    let auxiliary_options = sheprd_client::ConnectOptions::default();
    let foreign_frame = foreign_surface(
        &foreign_snapshot,
        auxiliary_options.surface_size.cols + 5,
        auxiliary_options.surface_size.rows,
    );
    auxiliary
        .update(cx, |view, _, cx| {
            view.options = auxiliary_options;
            view.endpoints[0].never_connect();
            view.endpoints[0].connection.handle = Some(client.handle.clone());
            view.endpoints[0].request_surface_for_test();
            {
                let mut state = view.endpoints[0].connection.inbox.lock().unwrap();
                state.status = crate::state::ConnectionStatus::Connected;
                state.supports_surface = false;
                state.snapshot = Some(Arc::new(foreign_snapshot));
                state.surface = Some(foreign_frame);
                state.activation = None;
                state.dirty = true;
            }
            view.activation_deadline = Some(std::time::Instant::now());
            view.refresh_space_ownership(cx);
            view.poll_endpoints(cx);
            assert_eq!(view.activation_deadline, None);
            assert!(!view.surface_owner_allowed());
            assert!(!view.dispatch_navigation(
                crate::navigation::NavigationTarget::Workspace("w0"),
                cx,
            ));
            assert!(view.herdr_tabs_in_front().next().is_none());
            assert!(view.owner_picture().is_none());
        })
        .unwrap();

    let group = crate::window_ownership::SpaceGroup::resolve_primary(
        &route,
        Keeper::Herdr1,
        &workspaces,
        "w3",
    )
    .unwrap();
    main.update(cx, |view, _, cx| {
        view.move_space_group(&group, auxiliary_id, cx).unwrap();
    })
    .unwrap();

    auxiliary
        .update(cx, |view, _, cx| {
            view.refresh_space_ownership(cx);
            assert_eq!(
                view.pending_space_selection.as_ref().map(|s| s.workspace_id.as_str()),
                Some("w3")
            );
            view.restore_pending_space_selection(cx);
            assert_eq!(view.pending_space_selection, None);
            assert_eq!(view.pending_navigation, None);
        })
        .unwrap();

    let owned_snapshot = {
        let mut snapshot = base_snapshot;
        let mut t3 = snapshot.tabs[0].clone();
        t3.tab_id = "t3".to_owned();
        t3.workspace_id = "w3".to_owned();
        t3.focused = true;
        snapshot.tabs.push(t3);
        snapshot.focused_workspace_id = Some("w3".to_owned());
        snapshot.focused_tab_id = Some("t3".to_owned());
        snapshot.revision = 11;
        snapshot
    };
    let owned_frame = foreign_surface(
        &owned_snapshot,
        auxiliary_options.surface_size.cols,
        auxiliary_options.surface_size.rows,
    );
    auxiliary
        .update(cx, |view, _, cx| {
            {
                let mut state = view.endpoints[0].connection.inbox.lock().unwrap();
                state.snapshot = Some(Arc::new(owned_snapshot));
                state.surface = Some(owned_frame);
                state.activation = None;
                state.dirty = true;
            }
            view.poll_endpoints(cx);
            assert!(view.surface_owner_allowed());
            assert_eq!(
                view.browser_key().map(|(_, workspace)| workspace).as_deref(),
                Some("w3")
            );
            assert!(view.herdr_tabs_in_front().any(|tab| tab.tab_id == "t3"));
            assert!(view.owner_picture().is_some());
        })
        .unwrap();

    let _ = release.send(());
    drop(client);
}

#[gpui::test]
fn moving_a_kept_space_to_an_auxiliary_window_focuses_it_and_shows_its_tabs(
    cx: &mut gpui::TestAppContext,
) {
    cx.update(install_window_state);
    let main = cx.add_window(owned_fixture);
    let (route, core, scope) = main
        .update(cx, |view, _, _| {
            let route = SessionRoute::for_endpoint(&view.endpoints[0], Keeper::App).unwrap();
            let mut core = view.live.session().unwrap().as_ref().clone();
            for workspace in &mut core.workspaces {
                workspace.keeper = Keeper::App;
            }
            let scope = crate::browser::core_scope(&view.endpoints[0]);
            (route, core, scope)
        })
        .unwrap();
    let workspaces = core.workspaces.clone();
    let tab_id = cx.update(|cx| {
        crate::browser::Store::update(cx, |store| store.open(scope, "w3", None, None)).unwrap()
    });
    cx.update(|cx| {
        cx.global_mut::<WindowState>()
            .reconcile_snapshot(route.clone(), Keeper::App, &workspaces)
            .unwrap();
        WindowState::begin_explicit(cx).unwrap();
    });
    main.update(cx, |view, _, cx| {
        view.set_core_session_for_test(core.clone());
        view.refresh_space_ownership(cx);
    })
    .unwrap();

    let auxiliary = cx.add_window(owned_fixture);
    let auxiliary_id = auxiliary
        .read_with(cx, |view, _| view.logical_window_id.unwrap())
        .unwrap();
    auxiliary
        .update(cx, |view, _, cx| {
            view.set_core_session_for_test(core);
            view.refresh_space_ownership(cx);
            assert_eq!(view.kept_in_front(), None);
        })
        .unwrap();

    let group = crate::window_ownership::SpaceGroup::resolve_primary(
        &route,
        Keeper::App,
        &workspaces,
        "w3",
    )
    .unwrap();
    main.update(cx, |view, _, cx| {
        view.move_space_group(&group, auxiliary_id, cx).unwrap();
    })
    .unwrap();

    auxiliary
        .update(cx, |view, _, cx| {
            view.refresh_space_ownership(cx);
            assert_eq!(
                view.pending_space_selection.as_ref().map(|s| s.workspace_id.as_str()),
                Some("w3")
            );
            view.restore_pending_space_selection(cx);
            assert_eq!(view.pending_space_selection, None);
            assert_eq!(view.kept_in_front(), Some("w3"));
            assert_eq!(
                view.browser_key().map(|(_, workspace)| workspace).as_deref(),
                Some("w3")
            );
            assert!(view.browser_tab_ids(cx).contains(&tab_id));
            assert!(view.surface_owner_allowed());
        })
        .unwrap();
}
