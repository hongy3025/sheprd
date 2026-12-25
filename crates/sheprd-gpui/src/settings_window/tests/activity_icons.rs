use super::*;
use crate::{
    config::preferences::Preference,
    sidebar::{ActivityPanel, layout_tests::full_draw},
};
use std::collections::BTreeMap;

#[test]
fn every_optional_activity_icon_has_one_searchable_settings_row() {
    for &panel in ActivityPanel::ALL {
        let rows = catalog::CATALOG
            .iter()
            .filter(|entry| entry.activity_icon == Some(panel))
            .collect::<Vec<_>>();
        if panel == ActivityPanel::Workspaces {
            assert!(rows.is_empty());
            continue;
        }
        assert_eq!(rows.len(), 1, "{panel:?}");
        assert!(
            catalog::search(&rows[0].title())
                .iter()
                .any(|&index| catalog::CATALOG[index].id == rows[0].id)
        );
    }
}

#[gpui::test]
fn hiding_icons_updates_all_windows_without_closing_the_selected_section(cx: &mut TestAppContext) {
    let first = cx.add_window(|window, cx| {
        let mut view = crate::sidebar::layout_tests::fixture_window(window, cx);
        view.config.sidebar_style.activity_bar = true;
        view
    });
    let second = cx.add_window(|window, cx| {
        let mut view = crate::sidebar::layout_tests::fixture_window(window, cx);
        view.config.sidebar_style.activity_bar = true;
        view.activity.pick(ActivityPanel::Usage);
        view
    });
    let disk = Arc::new(Mutex::new(BTreeMap::new()));
    let (written, read) = (disk.clone(), disk.clone());
    let io = controls::preferences::PreferenceIo::with_load(
        move |edit| {
            if let Preference::SidebarActivityIcon { name, visible } = edit {
                written.lock().unwrap().insert(name.to_owned(), visible);
            }
        },
        move || {
            let mut loaded = fixture();
            loaded.config.sidebar_style.activity_icons = read.lock().unwrap().clone();
            Ok(loaded)
        },
    );
    let weak = cx.update(|cx| first.update(cx, |_, _, cx| cx.weak_entity()).unwrap());
    let settings = cx.add_window(move |_, cx| {
        let mut view = SettingsWindow::new(weak, cx);
        view.controls.preference_io = Some(io);
        view.initialize_controls(cx);
        view.section = Section::Sidebar;
        view
    });
    let toggle = |cx: &mut TestAppContext, row: &'static str, selector: &'static str| {
        let cx = &mut VisualTestContext::from_window(settings.into(), cx);
        cx.simulate_resize(size(px(960.), px(780.)));
        settings
            .update(cx, |view, _, cx| {
                view.body_scroll.set_offset(Point::default());
                cx.notify();
            })
            .unwrap();
        cx.update(|window, cx| full_draw(window, cx).clear(cx));
        settings
            .update(cx, |view, _, cx| view.scroll_to_row(row, cx))
            .unwrap();
        cx.update(|window, cx| full_draw(window, cx).clear(cx));
        let bounds = cx.debug_bounds(selector).unwrap();
        cx.simulate_click(bounds.center(), Default::default());
        cx.run_until_parked();
    };
    let drawn = |cx: &mut TestAppContext, handle: WindowHandle<SheprdWindow>, id: &'static str| {
        let cx = &mut VisualTestContext::from_window(handle.into(), cx);
        cx.simulate_resize(size(px(1000.), px(700.)));
        cx.update(|window, cx| full_draw(window, cx).clear(cx));
        (
            cx.debug_bounds(id).is_some(),
            cx.debug_bounds("activity-workspaces").is_some(),
            cx.debug_bounds("activity-settings").is_some(),
        )
    };

    assert_eq!(drawn(cx, first, "activity-usage"), (true, true, true));
    assert_eq!(drawn(cx, second, "activity-usage"), (true, true, true));
    toggle(cx, "sidebar-icon-usage", "sidebar-icon-usage-toggle");
    assert_eq!(drawn(cx, first, "activity-usage"), (false, true, true));
    assert_eq!(drawn(cx, second, "activity-usage"), (false, true, true));
    second
        .update(cx, |view, _, _| {
            assert_eq!(view.activity_section(), Some(ActivityPanel::Usage));
        })
        .unwrap();
    toggle(cx, "sidebar-icon-ports", "sidebar-icon-ports-toggle");
    second
        .update(cx, |view, window, cx| {
            view.show_activity_panel(ActivityPanel::Ports, window, cx);
            assert_eq!(view.activity_section(), Some(ActivityPanel::Ports));
        })
        .unwrap();
    assert_eq!(drawn(cx, second, "activity-ports"), (false, true, true));
    toggle(cx, "sidebar-icon-usage", "sidebar-icon-usage-toggle");
    assert_eq!(drawn(cx, first, "activity-usage"), (true, true, true));
}
