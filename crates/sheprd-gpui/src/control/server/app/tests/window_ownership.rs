use super::*;
use crate::window_ownership::{LogicalWindowId, SessionRoute, SpaceKey};
use sheprd_session::Keeper;

fn owned_fixture(window: &mut Window, cx: &mut gpui::Context<SheprdWindow>) -> SheprdWindow {
    let view = crate::sidebar::layout_tests::fixture_window(window, cx);
    WindowState::observe(window, cx);
    view
}

fn install_window_state(cx: &mut App) {
    WindowState::default().install(cx);
    let bounds = gpui::Bounds::centered(None, size(px(1200.), px(780.)), cx);
    WindowState::placement(bounds, cx).unwrap();
}

#[test]
fn ambiguous_space_ids_need_a_host_and_host_selects_one_route() {
    let host_a = SpaceKey::new(
        SessionRoute::CoreRemote {
            endpoint_id: "host-a".into(),
        },
        Keeper::App,
        "shared-space",
    )
    .unwrap();
    let host_b = SpaceKey::new(
        SessionRoute::CoreRemote {
            endpoint_id: "host-b".into(),
        },
        Keeper::App,
        "shared-space",
    )
    .unwrap();
    let keys = [host_a.clone(), host_b.clone()];

    assert_eq!(
        select_space_key(keys.iter(), "shared-space", None, |_, _| false),
        Err(SpaceResolutionError::Ambiguous)
    );
    assert_eq!(
        select_space_key(
            keys.iter(),
            "shared-space",
            Some("host-b"),
            |space, host| { route_id_matches_host(&space.route, host) }
        ),
        Ok(host_b)
    );
}

#[test]
fn explicit_window_scope_must_match_the_space_owner() {
    let owner = LogicalWindowId::from_u64(8).unwrap();
    assert!(caller_window_matches_owner(owner, Some(owner)));
    assert!(!caller_window_matches_owner(
        owner,
        LogicalWindowId::from_u64(12)
    ));
    assert!(!caller_window_matches_owner(owner, None));
}

#[gpui::test]
fn window_list_includes_closed_logical_records_and_custom_titles(cx: &mut gpui::TestAppContext) {
    cx.update(|cx| {
        WindowState::default().install(cx);
        WindowState::begin_explicit(cx).unwrap();
        let closed = WindowState::pending_record(cx).unwrap();
        let id = closed.id;
        let state = cx.global_mut::<WindowState>();
        state.mark_closed(id).unwrap();
        assert!(state.set_custom_title(id, Some("Kept window".into())));

        let Response::App {
            reply: Reply::WindowDirectory { entries },
        } = window(call(WindowOp::List), cx)
        else {
            panic!("window list must return the logical directory");
        };
        assert_eq!(entries.first().unwrap().logical_id, 1);
        let closed = entries
            .iter()
            .find(|entry| entry.logical_id == id.as_u64())
            .unwrap();
        assert!(!closed.open);
        assert_eq!(closed.runtime_id, None);
        assert_eq!(closed.title, "Kept window");
    });
}

#[gpui::test]
fn destroying_a_closed_window_opens_confirmation_without_reopening_it(
    cx: &mut gpui::TestAppContext,
) {
    cx.update(install_window_state);
    let main = cx.add_window(owned_fixture);
    let runtime_id = main.window_id();
    let caller = Caller {
        window: Some(runtime_id.as_u64()),
        ..Caller::default()
    };
    cx.update(|cx| {
        let owner = cx
            .global::<WindowState>()
            .logical_id_for(runtime_id)
            .unwrap();
        assert_eq!(caller_logical_window(&caller, cx).unwrap(), Some(owner));
    });
    let logical_id = cx.update(|cx| {
        WindowState::begin_explicit(cx).unwrap();
        let id = WindowState::pending_record(cx).unwrap().id;
        cx.global_mut::<WindowState>().mark_closed(id).unwrap();
        id
    });

    let response = cx.update(|cx| {
        window(
            Call {
                caller,
                op: WindowOp::Destroy {
                    logical_id: logical_id.as_u64(),
                },
            },
            cx,
        )
    });
    assert!(matches!(response, Response::Done { .. }));
    cx.update(|cx| {
        let state = cx.global::<WindowState>();
        assert!(!state.record(logical_id).unwrap().open);
        assert_eq!(state.runtime_id_for(logical_id), None);
        let dialog_open = main
            .read_with(cx, |view, _| {
                matches!(
                    view.menu.window_dialog.as_ref(),
                    Some(crate::window::rename::WindowDialog::Destroy { id, .. })
                        if *id == logical_id
                )
            })
            .unwrap();
        assert!(dialog_open);
    });
}
