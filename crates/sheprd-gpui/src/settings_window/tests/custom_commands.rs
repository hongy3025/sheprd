//! Settings > Custom Commands: listing, adding, validating, reordering, and deleting.
use super::*;
use crate::config::CustomCommand;
use gpui::{px, size};

fn cmd(name: &str, path: &str, arguments: &str) -> CustomCommand {
    CustomCommand {
        name: name.into(),
        path: path.into(),
        arguments: arguments.into(),
        terminal: false,
    }
}

fn page(cx: &mut TestAppContext) -> (Entity<SettingsWindow>, &mut VisualTestContext) {
    let (view, cx) = cx.add_window_view(skill_fixture);
    view.update_in(cx, |view, window, cx| {
        view.config.custom_commands = vec![
            cmd("Terminal", "wt.exe", "-d \"$PATH\""),
            cmd("VS Code", "code", "$PATH"),
        ];
        view.select_section(Section::CustomCommands, window, cx);
    });
    cx.simulate_resize(size(px(960.), px(1200.)));
    draw(cx);
    (view, cx)
}

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| crate::sidebar::layout_tests::full_draw(window, cx).clear(cx));
}

fn click(cx: &mut VisualTestContext, selector: &'static str) {
    let point = cx
        .debug_bounds(selector)
        .unwrap_or_else(|| panic!("missing {selector}"))
        .center();
    cx.simulate_click(point, Default::default());
    cx.run_until_parked();
    draw(cx);
}

#[gpui::test]
fn the_page_lists_commands_in_order(cx: &mut TestAppContext) {
    let (_view, cx) = page(cx);
    let first = cx.debug_bounds("custom-command-0").unwrap();
    let second = cx.debug_bounds("custom-command-1").unwrap();
    assert!(first.bottom() <= second.top());
    assert!(cx.debug_bounds("custom-commands-add").is_some());
    assert!(cx.debug_bounds("custom-commands-detect-button").is_some());
    assert!(cx.debug_bounds("custom-commands-empty").is_none());
}

#[gpui::test]
fn adding_reordering_and_deleting_updates_config(cx: &mut TestAppContext) {
    let (view, cx) = page(cx);
    click(cx, "custom-command-down-0");
    cx.update(|_, cx| {
        let names: Vec<_> = view
            .read(cx)
            .config
            .custom_commands
            .iter()
            .map(|c| c.name.as_str())
            .collect();
        assert_eq!(names, ["VS Code", "Terminal"]);
    });

    click(cx, "custom-command-delete-1");
    cx.update(|_, cx| {
        assert_eq!(view.read(cx).config.custom_commands.len(), 1);
    });

    click(cx, "custom-commands-add-button");
    assert!(cx.debug_bounds("custom-command-form").is_some());
    // Empty name & path: Save does nothing.
    click(cx, "custom-command-save");
    assert!(cx.debug_bounds("custom-command-form").is_some());

    view.update_in(cx, |view, window, cx| {
        let focus = view.custom_commands.name_input().unwrap().read(cx).focus.clone();
        window.focus(&focus, cx);
    });
    draw(cx);
    cx.simulate_input("Explorer");
    draw(cx);
    // Still missing path: Save does nothing.
    click(cx, "custom-command-save");
    assert!(cx.debug_bounds("custom-command-form").is_some());

    view.update_in(cx, |view, window, cx| {
        let focus = view.custom_commands.path_input().unwrap().read(cx).focus.clone();
        window.focus(&focus, cx);
    });
    draw(cx);
    cx.simulate_input("explorer.exe");
    draw(cx);
    view.update_in(cx, |view, window, cx| {
        let focus = view.custom_commands.arguments_input().unwrap().read(cx).focus.clone();
        window.focus(&focus, cx);
    });
    draw(cx);
    cx.simulate_input("$PATH");
    draw(cx);

    click(cx, "custom-command-save");
    assert!(cx.debug_bounds("custom-command-form").is_none());
    cx.update(|_, cx| {
        assert_eq!(
            view.read(cx).config.custom_commands,
            vec![
                cmd("VS Code", "code", "$PATH"),
                cmd("Explorer", "explorer.exe", "$PATH"),
            ]
        );
    });
}
