use super::*;
use crate::config::preferences::Preference;
use crate::settings_window::controls::preferences::PreferenceIo;
use crate::sidebar::ActivityPanel;
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};

#[gpui::test]
fn every_optional_activity_icon_can_be_hidden_and_restored(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(skill_fixture);
    let edits = Arc::new(Mutex::new(Vec::new()));
    let disk = Arc::new(Mutex::new(BTreeMap::new()));
    let (captured, written, read) = (edits.clone(), disk.clone(), disk.clone());
    view.update(cx, |view, cx| {
        view.controls.preference_io = Some(PreferenceIo {
            write: Arc::new(move |edit| {
                if let Preference::SidebarActivityIcon { name, visible } = edit {
                    written.lock().unwrap().insert(name.to_owned(), visible);
                }
                captured.lock().unwrap().push(edit);
                Ok(())
            }),
            load: Arc::new(move || {
                let mut loaded = skill_load()?;
                loaded.config.sidebar_style.activity_icons = read.lock().unwrap().clone();
                Ok(loaded)
            }),
        });
        view.section = Section::Sidebar;
        cx.notify();
    });
    cx.simulate_resize(size(px(960.), px(780.)));
    for &panel in ActivityPanel::ALL {
        if panel == ActivityPanel::Workspaces {
            continue;
        }
        let row = crate::settings_window::catalog::CATALOG
            .iter()
            .find(|entry| entry.activity_icon == Some(panel))
            .unwrap()
            .id;
        let selector: &'static str = format!("sidebar-icon-{}-toggle", panel.name()).leak();
        for visible in [false, true] {
            cx.update(|window, cx| crate::sidebar::layout_tests::full_draw(window, cx).clear(cx));
            view.update(cx, |view, cx| view.scroll_to_row(row, cx));
            cx.update(|window, cx| crate::sidebar::layout_tests::full_draw(window, cx).clear(cx));
            let toggle = cx.debug_bounds(selector).unwrap();
            cx.simulate_click(toggle.center(), Default::default());
            cx.run_until_parked();
            assert_eq!(
                edits.lock().unwrap().pop(),
                Some(Preference::SidebarActivityIcon {
                    name: panel.name(),
                    visible,
                })
            );
            view.read_with(cx, |view, _| {
                assert_eq!(
                    view.config.sidebar_style.activity_icon_visible(panel),
                    visible,
                    "{panel:?}"
                );
            });
        }
    }
    assert!(cx.debug_bounds("sidebar-icon-workspaces-toggle").is_none());
}
