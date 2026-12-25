use super::*;
use sheprd_client::protocol::endpoint::{AGENT_STATUS_MESSAGES_CAPABILITY, EndpointServerWelcome};

#[gpui::test]
fn orca_child_shows_checkout_branch_and_status_and_preserves_configured_rows(
    cx: &mut gpui::TestAppContext,
) {
    const DIRECTORY: &str = "c2trunk.wt1";
    const BRANCH: &str = "fix/scroll-view";
    const ALIAS: &str = "checkout-alias";
    const FALLBACK: &str = "feature/unresolved";
    let (fixture, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|cx| fixture_window(window, cx));
        cx.observe(&view, |_, _, cx| cx.notify()).detach();
        SidebarFixture(view)
    });
    let view = cx.update(|_, cx| fixture.read(cx).0.clone());
    cx.simulate_resize(size(px(900.), px(600.)));
    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            let mut snapshot = snapshot(40);
            snapshot.revision += 1;
            snapshot.workspaces[4].label = "daemon-default".into();
            snapshot.workspaces[4].custom_label = false;
            snapshot.workspaces[4].branch = Some(BRANCH.into());
            snapshot.workspaces[4].new_workspace_cwd = "/shell/not-the-checkout".into();
            snapshot.workspaces[5].branch = Some(FALLBACK.into());
            snapshot.workspaces[5].new_workspace_cwd = "/shell/do-not-guess".into();

            let protocol: ClientShellSnapshot = serde_json::from_str(include_str!(
                "../../../../sheprd-protocol/tests/fixtures/endpoint-snapshot-v1.json"
            ))
            .unwrap();
            let mut pane = protocol.panes[0].clone();
            pane.pane_id = "orca-child-pane".into();
            pane.workspace_id = "w4".into();
            pane.tab_id = "t0".into();
            snapshot.panes = vec![pane];
            let mut agent = protocol.agents[0].clone();
            agent.pane_id = "orca-child-pane".into();
            agent.workspace_id = "w4".into();
            agent.tab_id = "t0".into();
            snapshot.agents = vec![agent];
            let welcome = EndpointServerWelcome {
                generation: 1,
                server_version: "test".into(),
                snapshot_codec: String::new(),
                surface_codec: String::new(),
                input_codec: String::new(),
                blob_codec: String::new(),
                methods: Vec::new(),
                capabilities: vec![AGENT_STATUS_MESSAGES_CAPABILITY.into()],
                error: None,
            };
            view.live.agent_sidebar.connected(&welcome);
            let snapshot = Arc::new(snapshot);
            view.live.agent_sidebar.commit_snapshot(snapshot.clone());
            view.live.snapshot = Some(snapshot);
            view.live.status = crate::state::ConnectionStatus::Connected;
            view.endpoints[0].live = view.live.clone();
            view.endpoints[0].seed_worktree_path_for_test("w4", "D:/repo/c2trunk.wt1");
            view.config.sidebar_layout.spaces.pane_strip = true;
            view.config.sidebar_layout.spaces.status_text = true;
            view.config.layout.mode = crate::config::LayoutMode::Orca;
            view.sidebar_width = Some(500.);
            cx.notify();
        });
    });
    cx.run_until_parked();
    cx.update(|window, cx| full_draw(window, cx).clear(cx));

    let name = cx.debug_bounds("name-fix/scroll-view").unwrap();
    let branch = cx.debug_bounds("detail-fix/scroll-view").unwrap();
    let badges = cx.debug_bounds("pane-strip-w4").unwrap();
    let status = cx.debug_bounds("workspace-status-w4").unwrap();
    assert!(name.top() < branch.top() && branch.top() < status.top());
    assert!(badges.top() < branch.top());
    cx.update(|_, cx| {
        let text = &cx.global::<TextProbes>().0;
        for expected in [DIRECTORY, BRANCH, FALLBACK] {
            assert!(
                text.contains_key(expected),
                "missing {expected}: {:?}",
                text.keys()
            );
        }
        assert!(!text.contains_key("not-the-checkout"));
        assert!(!text.contains_key("do-not-guess"));
    });

    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            let snapshot = Arc::make_mut(view.live.snapshot.as_mut().unwrap());
            snapshot.revision += 1;
            snapshot.workspaces[4].label = ALIAS.into();
            snapshot.workspaces[4].custom_label = true;
            let snapshot = view.live.snapshot.as_ref().unwrap().clone();
            view.live.agent_sidebar.commit_snapshot(snapshot);
            view.endpoints[0].live = view.live.clone();
            cx.notify();
        });
    });
    cx.update(|window, cx| {
        cx.default_global::<TextProbes>().0.clear();
        full_draw(window, cx).clear(cx);
    });
    assert!(
        cx.debug_bounds("name-checkout-alias").unwrap().top()
            < cx.debug_bounds("detail-checkout-alias").unwrap().top()
    );
    cx.update(|_, cx| {
        let text = &cx.global::<TextProbes>().0;
        for expected in [DIRECTORY, ALIAS, BRANCH] {
            assert!(
                text.contains_key(expected),
                "missing {expected}: {:?}",
                text.keys()
            );
        }
    });

    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.config.usage.inline = true;
            view.config.sidebar_layout.spaces.row_gap = 1;
            cx.notify();
        });
    });
    cx.update(|window, cx| {
        cx.default_global::<TextProbes>().0.clear();
        full_draw(window, cx).clear(cx);
    });
    cx.update(|_, cx| {
        let text = &cx.global::<TextProbes>().0;
        assert!(text.contains_key(ALIAS));
        assert!(
            !text.contains_key(DIRECTORY),
            "configured rows must stay unchanged"
        );
    });
}
