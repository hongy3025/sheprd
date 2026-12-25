#![allow(clippy::unwrap_used)]

use super::*;
use crate::sidebar::layout_tests::{REPO_KEY, fixture_window, snapshot};
use gpui::TestAppContext;
use std::sync::Arc;

#[test]
fn explicit_api_socket_is_not_shared_with_another_client_target() {
    let pair = super::super::ExplicitApiSocket {
        target: ConnectTarget::Socket("/first/client".into()),
        socket: "/first/api".into(),
    };
    assert_eq!(
        pair.for_target(&ConnectTarget::Socket("/first/client".into())),
        Some(std::path::Path::new("/first/api"))
    );
    assert_eq!(
        pair.for_target(&ConnectTarget::Socket("/other/client".into())),
        None
    );
}

#[gpui::test]
fn orca_requests_visible_worktree_directories_without_changing_other_layouts(
    cx: &mut TestAppContext,
) {
    use crate::config::LayoutMode;
    let (view, cx) = cx.add_window_view(fixture_window);
    view.update(cx, |view, _| {
        view.endpoints[0].live.snapshot = Some(Arc::new(snapshot(7)));
        view.config.layout.mode = LayoutMode::Orca;
        let lookups = |view: &SheprdWindow| view.worktree_path_lookups(0).unwrap().1;
        let rows = lookups(view);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].workspace_ids, ["w4", "w5"]);

        view.collapsed_repos.insert(REPO_KEY.into());
        assert!(lookups(view).is_empty());
        view.collapsed_repos.clear();
        view.config.usage.inline = true;
        view.config.sidebar_layout.spaces.row_gap = 1;
        assert!(lookups(view).is_empty());
        view.config.usage.inline = false;
        assert_eq!(lookups(view).len(), 1);

        for mode in [
            LayoutMode::Superset,
            LayoutMode::Minimal,
            LayoutMode::Devices,
        ] {
            view.config.layout.mode = mode;
            assert!(lookups(view).is_empty(), "{mode:?}");
        }
    });
}

#[gpui::test]
fn worktree_path_lookups_follow_visible_builtin_tree_rows(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(fixture_window);
    view.update(cx, |view, _| {
        view.endpoints[0].live.snapshot = Some(Arc::new(snapshot(7)));
        let lookups = |view: &SheprdWindow, index| view.worktree_path_lookups(index).unwrap().1;
        assert_eq!(lookups(view, 0).len(), 1);

        view.collapsed_repos.insert(REPO_KEY.into());
        assert!(lookups(view, 0).is_empty());
        view.collapsed_repos.clear();

        view.config.usage.inline = true;
        view.config.sidebar_layout.spaces.row_gap = 1;
        assert!(lookups(view, 0).is_empty());
        view.config.sidebar_layout.spaces.row_gap = 0;

        view.sidebar_visible = false;
        assert!(lookups(view, 0).is_empty());
        view.sidebar_visible = true;

        let mut remote = super::super::Endpoint::new(
            "remote".into(),
            "Remote".into(),
            ConnectTarget::Local,
            true,
        );
        remote.live.snapshot = Some(Arc::new(snapshot(7)));
        remote.collapsed = true;
        view.endpoints.push(remote);
        assert!(lookups(view, 1).is_empty());
        view.endpoints[1].collapsed = false;
        assert_eq!(lookups(view, 1).len(), 1);
    });
}

#[gpui::test]
fn inactive_host_resolves_its_checkout_without_switching_surfaces(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(fixture_window);
    view.update(cx, |view, _| {
        let target = ConnectTarget::Session {
            name: "background".into(),
            development: false,
        };
        let mut remote =
            super::super::Endpoint::new("remote".into(), "Remote".into(), target.clone(), true);
        remote.live.snapshot = Some(Arc::new(snapshot(7)));
        remote.live.status = crate::state::ConnectionStatus::Connected;
        let client = sheprd_client::connect_with_connector(
            target.clone(),
            view.options,
            false,
            |_, _| -> std::io::Result<sheprd_client::Stream> {
                Err(std::io::Error::other("test endpoint"))
            },
        )
        .unwrap();
        remote.connection.handle = Some(client.handle);
        view.endpoints.push(remote);
        let response = serde_json::json!({"result": {
            "type": "worktree_list",
            "source": {"repo_key": REPO_KEY, "repo_name": "repo", "source_workspace_id": "w4"},
            "worktrees": [{
                "path": "/repo/worktrees/actual-directory",
                "label": "child", "branch": "feature/child", "open_workspace_id": "w4",
                "is_bare": false, "is_prunable": false, "is_detached": false
            }]
        }});
        assert!(!view.poll_worktree_paths_with(|_, _, _| {
            Ok(super::super::worktree_paths::worker::Background::ready(
                response.clone(),
            ))
        }));
        assert!(view.poll_worktree_paths_with(|_, _, _| {
            panic!("a completed lookup must not start another")
        }));
        assert_eq!(
            view.endpoints[1].worktree_path("w4"),
            Some("/repo/worktrees/actual-directory")
        );
        assert_eq!(view.selected_endpoint, 0);
        assert!(!view.endpoints[1].initial_surface);
    });
}
