use super::*;
use crate::config::CustomCommand;

#[gpui::test]
fn local_workspace_menu_lists_configured_custom_commands(cx: &mut gpui::TestAppContext) {
    let (view, cx) = cx.add_window_view(sidebar::layout_tests::fixture_window);
    cx.update(|window, cx| {
        view.update(cx, |view, cx| {
            view.live.status = crate::state::ConnectionStatus::Connected;
            view.config.custom_commands = vec![
                CustomCommand {
                    name: "Windows Terminal".into(),
                    path: "wt.exe".into(),
                    arguments: "-d \"$PATH\"".into(),
                    terminal: false,
                },
                CustomCommand {
                    name: "Empty Path".into(),
                    path: "   ".into(),
                    arguments: String::new(),
                    terminal: false,
                },
                CustomCommand {
                    name: "VS Code".into(),
                    path: "code".into(),
                    arguments: "$PATH".into(),
                    terminal: false,
                },
            ];
            view.open_workspace_menu("w3", Default::default(), window, cx);
        });
    });
    cx.update(|window, cx| sidebar::layout_tests::full_draw(window, cx).clear(cx));

    let items = cx.update(|_, cx| view.read(cx).workspace_items());
    let custom: Vec<_> = items
        .iter()
        .filter_map(|(action, _)| match action {
            WorkspaceMenuAction::CustomCommand(i) => Some(*i),
            _ => None,
        })
        .collect();
    assert_eq!(custom, vec![0, 2]);
    assert!(cx.debug_bounds("workspace-menu-custom-command-0").is_some());
    assert!(cx.debug_bounds("workspace-menu-custom-command-1").is_none());
    assert!(cx.debug_bounds("workspace-menu-custom-command-2").is_some());
}

#[gpui::test]
fn remote_workspace_menu_omits_custom_commands(cx: &mut gpui::TestAppContext) {
    let (view, cx) = cx.add_window_view(sidebar::layout_tests::fixture_window);
    cx.update(|window, cx| {
        view.update(cx, |view, cx| {
            view.live.status = crate::state::ConnectionStatus::Connected;
            view.config.custom_commands = vec![CustomCommand {
                name: "Terminal".into(),
                path: "wt.exe".into(),
                arguments: String::new(),
                terminal: false,
            }];
            view.endpoints.push(crate::endpoint::Endpoint::new(
                "wsl:Ubuntu".into(),
                "Ubuntu".into(),
                sheprd_client::ConnectTarget::Wsl {
                    distro: "Ubuntu".into(),
                    session: "work".into(),
                },
                true,
            ));
            view.selected_endpoint = 1;
            view.open_workspace_menu("w3", Default::default(), window, cx);
        });
    });
    let items = cx.update(|_, cx| view.read(cx).workspace_items());
    assert!(
        !items
            .iter()
            .any(|(action, _)| matches!(action, WorkspaceMenuAction::CustomCommand(_)))
    );
}

#[gpui::test]
fn invalid_executable_reports_flash_without_blocking(cx: &mut gpui::TestAppContext) {
    let (view, cx) = cx.add_window_view(sidebar::layout_tests::fixture_window);
    cx.update(|window, cx| {
        view.update(cx, |view, cx| {
            view.live.status = crate::state::ConnectionStatus::Connected;
            view.config.custom_commands = vec![CustomCommand {
                name: "Broken".into(),
                path: "__nonexistent_sheprd_custom_cmd_12345__".into(),
                arguments: "$PATH".into(),
                terminal: false,
            }];
            view.open_workspace_menu("w3", Default::default(), window, cx);
            view.activate_workspace_menu(WorkspaceMenuAction::CustomCommand(0), window, cx);
        });
    });
    cx.run_until_parked();
    cx.update(|_, cx| {
        assert!(
            view.read(cx).flash.is_some(),
            "failed spawn should report a flash message"
        );
    });
}

#[gpui::test]
fn terminal_custom_command_runs_in_space_tab_by_default_and_shows_external_button(
    cx: &mut gpui::TestAppContext,
) {
    let (view, cx) = cx.add_window_view(sidebar::layout_tests::fixture_window);
    cx.update(|window, cx| {
        view.update(cx, |view, cx| {
            view.live.status = crate::state::ConnectionStatus::Connected;
            view.config.custom_commands = vec![
                CustomCommand {
                    name: "Lazygit".into(),
                    path: "lazygit".into(),
                    arguments: String::new(),
                    terminal: true,
                },
                CustomCommand {
                    name: "VS Code".into(),
                    path: "code".into(),
                    arguments: "$PATH".into(),
                    terminal: false,
                },
            ];
            view.open_workspace_menu("w3", Default::default(), window, cx);
        });
    });
    cx.update(|window, cx| sidebar::layout_tests::full_draw(window, cx).clear(cx));

    assert!(
        cx.debug_bounds("workspace-menu-custom-command-external-0")
            .is_some(),
        "CLI custom command should render external terminal button"
    );
    assert!(
        cx.debug_bounds("workspace-menu-custom-command-external-1")
            .is_none(),
        "GUI custom command should not render external terminal button"
    );

    cx.update(|window, cx| {
        view.update(cx, |view, cx| {
            view.activate_workspace_menu(WorkspaceMenuAction::CustomCommand(0), window, cx);
        });
    });
    cx.update(|_, cx| {
        let view = view.read(cx);
        let (purpose, spawn) = view
            .core_terminals
            .last_wanted()
            .expect("terminal custom command should queue a new tab");
        assert!(matches!(
            purpose,
            crate::core_terminals::Purpose::Tab { workspace, .. } if workspace == "w3"
        ));
        assert_eq!(spawn.argv, vec!["lazygit".to_owned()]);
        assert_eq!(spawn.name, None);
        assert_eq!(
            spawn.cwd.as_deref(),
            view.workspace_folder("w3")
                .as_deref()
                .map(std::path::Path::new)
        );
    });
}
