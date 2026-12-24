use super::*;
use crate::sidebar::layout_tests::{REPO_KEY, fixture_window, snapshot};
use gpui::TestAppContext;
use std::sync::Arc;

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
