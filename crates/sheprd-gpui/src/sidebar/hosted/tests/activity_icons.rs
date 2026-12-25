use super::*;

#[gpui::test]
fn hosted_panels_and_stamp_follow_icon_visibility_without_disabling_the_section(
    cx: &mut TestAppContext,
) {
    let (view, cx) = cx.add_window_view(crate::sidebar::layout_tests::fixture_window);
    view.update_in(cx, |view, window, cx| {
        view.config.sidebar_style.activity_bar = true;
        let before = view.hosted_stamp();
        view.config
            .sidebar_style
            .activity_icons
            .insert("usage".into(), false);
        assert!(before != view.hosted_stamp());
        let state = view.hosted_state(cx);
        let panels = state.main["panels"].as_array().unwrap();
        assert!(panels.iter().any(|panel| panel["id"] == "workspaces"));
        assert!(!panels.iter().any(|panel| panel["id"] == "usage"));
        view.show_activity_panel(ActivityPanel::Usage, window, cx);
        assert_eq!(view.activity_section(), Some(ActivityPanel::Usage));
    });
}
