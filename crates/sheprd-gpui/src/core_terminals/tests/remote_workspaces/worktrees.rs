use super::*;

#[gpui::test]
fn remote_git_metadata_never_uses_the_same_local_path(cx: &mut TestAppContext) {
    let (view, cx) = window(cx, false);
    cx.update(|window, cx| {
        view.update(cx, |view, cx| {
            let folder = "/home/me/api";
            let target = view.endpoints[1].connection.target.clone();
            view.core_terminals.set_remote_hub_for_test(
                scope(),
                target,
                crate::core_terminals::Hub::with_join(|_| {
                    Err(crate::core_terminals::Error::NotBundled)
                }),
            );
            let local = sheprd_vcs::git::Identity {
                branch: Some("local".into()),
                key: "/local/.git".into(),
                label: "local".into(),
                linked: false,
            };
            view.core_terminals
                .seed_checkout_for_test(folder, Some(local));
            let remote = sheprd_vcs::git::Identity {
                branch: Some("remote".into()),
                key: "/remote/.git".into(),
                label: "remote".into(),
                linked: true,
            };
            view.core_terminals
                .remote
                .get_mut(&scope())
                .unwrap()
                .checkouts
                .seed(folder, Some(remote));
            let location =
                Location::core_terminal(Panes::single(TerminalId::new("t1").unwrap()), false);
            let id = view
                .open_kept_workspace(None, Path::new(folder), location, window, cx)
                .unwrap();
            let session = view.sessions(1).core.unwrap();
            let workspace = session.workspace(&id).unwrap();
            assert_eq!(workspace.branch.as_deref(), Some("remote"));
            let tree = workspace.worktree.as_ref().unwrap();
            assert_eq!(tree.key, "/remote/.git");
            assert!(tree.linked);
            let input = crate::pull_request::kept_input(workspace, true).unwrap();
            assert_eq!(input.checkout.as_deref(), Some(folder));
            assert_eq!(input.repo_key.as_deref(), Some("/remote/.git"));
        })
    });
}

#[gpui::test]
fn refresh_polls_remote_kept_workspace_checkout_from_host_scope(cx: &mut TestAppContext) {
    let (view, cx) = window(cx, false);
    let checkout = tempfile::tempdir().unwrap();
    let initialized = std::process::Command::new("git")
        .args(["init", "--quiet", "--initial-branch=fixture"])
        .arg(checkout.path())
        .status()
        .unwrap();
    assert!(initialized.success(), "could not initialize Git fixture");
    let folder = checkout.path().to_string_lossy().into_owned();

    cx.update(|_, cx| {
        Store::default().install(cx);
        view.update(cx, |view, cx| {
            view.core_terminals.set_remote_hub_for_test(
                scope(),
                ConnectTarget::Local,
                crate::core_terminals::Hub::with_join(|_| {
                    Err(crate::core_terminals::Error::NotBundled)
                }),
            );
            let workspace_scope = space_scope();
            let workspace = Store::update(cx, |store| {
                store
                    .keep_workspace(&workspace_scope, "fixture", &folder, false)
                    .unwrap()
            });

            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
            loop {
                view.refresh_core_session(cx);
                let checkout = view.sessions(1).core.is_some_and(|session| {
                    session.workspace(&workspace).is_some_and(|workspace| {
                        workspace.branch.as_deref() == Some("fixture")
                            && workspace.worktree.is_some()
                    })
                });
                if checkout {
                    break;
                }
                assert!(
                    std::time::Instant::now() < deadline,
                    "remote checkout was not populated by session refresh"
                );
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        });
    });
}

#[gpui::test]
fn refresh_polls_a_shown_remote_checkout_without_a_kept_workspace(cx: &mut TestAppContext) {
    let (view, cx) = window(cx, false);
    let checkout = tempfile::tempdir().unwrap();
    let initialized = std::process::Command::new("git")
        .args(["init", "--quiet", "--initial-branch=fixture"])
        .arg(checkout.path())
        .status()
        .unwrap();
    assert!(initialized.success(), "could not initialize Git fixture");
    let folder = checkout.path().to_string_lossy().into_owned();

    cx.update(|_, cx| {
        Store::default().install(cx);
        view.update(cx, |view, cx| {
            let tab = crate::browser::TabId::test(99);
            let terminal = TerminalId::new("shown").unwrap();
            view.core_terminals.set_remote_hub_for_test(
                scope(),
                ConnectTarget::Local,
                crate::core_terminals::Hub::with_join(|_| {
                    Err(crate::core_terminals::Error::NotBundled)
                }),
            );
            view.core_terminals.tabs.insert(
                tab,
                crate::core_terminals::TabPanes::new(
                    Host::Remote(scope()),
                    Panes::single(terminal.clone()),
                    false,
                ),
            );
            view.core_terminals.shown = Some((tab, terminal.clone()));
            view.core_terminals
                .remote
                .get_mut(&scope())
                .unwrap()
                .infos
                .insert(sheprd_backend::TerminalInfo {
                    agent: sheprd_client::protocol::AgentStatus::Unknown,
                    cwd: Some(folder.clone().into()),
                    foreground: None,
                    id: terminal,
                    labels: Default::default(),
                    name: None,
                    reporter: None,
                    state: sheprd_backend::RunState::Running,
                    title: None,
                });

            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
            loop {
                view.refresh_core_session(cx);
                let checkout = view
                    .core_terminals
                    .remote
                    .get(&scope())
                    .and_then(|remote| remote.checkouts.get(&folder))
                    .is_some_and(|identity| identity.branch.as_deref() == Some("fixture"));
                if checkout {
                    break;
                }
                assert!(
                    std::time::Instant::now() < deadline,
                    "shown remote checkout was not populated by session refresh"
                );
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        });
    });
}

#[gpui::test]
fn an_edited_destination_cannot_land_work_on_its_replacement(cx: &mut TestAppContext) {
    let (view, cx) = window(cx, false);
    view.update(cx, |view, cx| {
        let old = view.endpoints[1].connection.target.clone();
        view.endpoints[1].connection.target = ConnectTarget::Wsl {
            distro: "Ubuntu".into(),
            session: "work".into(),
        };
        assert!(!view.select_worktree_host(REMOTE, &old, cx));
        assert!(!view.select_worktree_host("removed", &old, cx));
        assert_eq!(view.selected_endpoint, 1);
        assert!(
            view.sessions(0)
                .core
                .is_none_or(|session| session.workspaces.is_empty())
        );
    });
}
