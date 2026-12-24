use super::*;
use crate::menu::workspace::popover::Label;
use crate::{state::ConnectionStatus, window::MockPeer};
use sheprd_client::protocol::ClientMessage;

/// The workspace menu offers Favorite; once the workspace's folder is in the
/// list the row is disabled and the keyboard walk skips it.
#[gpui::test]
fn favorite_is_offered_and_grayed_once_the_folder_is_listed(cx: &mut gpui::TestAppContext) {
    let (view, cx) = cx.add_window_view(sidebar::layout_tests::fixture_window);
    cx.update(|window, cx| {
        view.update(cx, |view, cx| {
            view.live.status = ConnectionStatus::Connected;
            view.open_workspace_menu("w3", Default::default(), window, cx);
        })
    });
    let folder = cx.update(|_, cx| {
        view.read(cx)
            .menu
            .target
            .as_ref()
            .and_then(|target| target.folder.clone())
            .expect("the fixture workspace names its folder")
    });
    assert_eq!(Label::FAVORITE.english(), "Add to Favorites");
    assert!(
        cx.update(|_, cx| view.read(cx).workspace_items())
            .contains(&(WorkspaceMenuAction::Favorite, Label::FAVORITE))
    );
    assert!(!cx.update(|_, cx| {
        view.read(cx)
            .workspace_action_disabled(WorkspaceMenuAction::Favorite)
    }));
    assert!(
        cx.update(|_, cx| view.read(cx).workspace_menu_actions())
            .contains(&WorkspaceMenuAction::Favorite)
    );

    cx.update(|_, cx| {
        view.update(cx, |view, _| view.config.favorite_spaces.push(folder));
    });
    assert!(cx.update(|_, cx| {
        view.read(cx)
            .workspace_action_disabled(WorkspaceMenuAction::Favorite)
    }));
    assert!(!cx.update(|_, cx| {
        view.read(cx)
            .workspace_menu_actions()
            .contains(&WorkspaceMenuAction::Favorite)
    }));
}

/// Choosing a favorite creates a Space in its folder, even when a Space with
/// that folder is already open.
#[gpui::test]
fn choosing_a_favorite_creates_a_new_space_in_its_folder(cx: &mut gpui::TestAppContext) {
    let mut peer = MockPeer::advertising(&["workspace.create"]);
    let (view, cx) = cx.add_window_view(sidebar::layout_tests::fixture_window);
    cx.update(|_, cx| {
        view.update(cx, |view, _| {
            view.endpoints[0].connection.handle = Some(peer.client.handle.clone());
            view.endpoints[0].live = view.live.clone();
            view.live.status = ConnectionStatus::Connected;
            view.endpoints[0].live.status = ConnectionStatus::Connected;
            *view.endpoints[0].connection.inbox.lock().unwrap() = view.live.clone();
        })
    });
    // The peer's snapshot is the boot the connection accepts requests for.
    cx.run_until_parked();
    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            std::sync::Arc::make_mut(view.live.snapshot.as_mut().unwrap()).boot_id =
                "boot-v1".into();
            view.open_favorite_space(" /src/api ", cx);
            assert!(
                view.pending_space_creation.is_some(),
                "{:?}",
                view.local_error
            );
        })
    });
    cx.run_until_parked();
    let request = loop {
        match peer.receive() {
            ClientMessage::ClientShellHostTheme { .. } => {}
            ClientMessage::ClientShellEndpointRequest { request, .. } => break request,
            message => panic!("expected workspace.create, got {message:?}"),
        }
    };
    let request: serde_json::Value = serde_json::from_str(&request).unwrap();
    assert_eq!(request["method"], "workspace.create");
    assert_eq!(
        request["params"],
        serde_json::json!({
            "cwd": "/src/api",
            "label": "api",
            "focus": true,
            "trust_repository": false,
        })
    );
}
