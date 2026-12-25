use super::*;
use crate::sidebar::layout_tests::{SidebarFixture, fixture_window, full_draw};
use gpui::{AppContext as _, px, size};

#[gpui::test]
fn hiding_all_optional_icons_keeps_workspaces_and_settings_accessible(
    cx: &mut gpui::TestAppContext,
) {
    let (fixture, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|cx| {
            let mut view = fixture_window(window, cx);
            view.config.sidebar_style.activity_bar = true;
            view.activity.tasks_listed = true;
            for &panel in ActivityPanel::ALL {
                if panel != ActivityPanel::Workspaces {
                    view.config
                        .sidebar_style
                        .activity_icons
                        .insert(panel.name().to_owned(), false);
                }
            }
            view
        });
        cx.observe(&view, |_, _, cx| cx.notify()).detach();
        SidebarFixture(view)
    });
    cx.simulate_resize(size(px(1000.), px(700.)));
    cx.update(|window, cx| full_draw(window, cx).clear(cx));
    assert!(cx.debug_bounds("activity-workspaces").is_some());
    assert!(cx.debug_bounds("activity-settings").is_some());
    for &panel in ActivityPanel::ALL {
        if panel != ActivityPanel::Workspaces {
            assert!(
                cx.debug_bounds(super::super::panel_selector(panel))
                    .is_none(),
                "{panel:?}"
            );
        }
    }
    let view = cx.update(|_, cx| fixture.read(cx).0.clone());
    view.update_in(cx, |view, window, cx| {
        view.show_activity_panel(ActivityPanel::Issues, window, cx);
        assert_eq!(view.activity_section(), Some(ActivityPanel::Issues));
    });
}
