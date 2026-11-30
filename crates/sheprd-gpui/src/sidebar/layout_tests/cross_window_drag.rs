use super::*;
use crate::window_ownership::{LogicalWindowId, SessionRoute, SpaceKey};
use crate::window_state::WindowState;
use gpui::{Bounds, WindowId, point, px, size};
use sheprd_session::Keeper;

fn owned_fixture(window: &mut Window, cx: &mut Context<SheprdWindow>) -> SheprdWindow {
    let mut view = fixture_window(window, cx);
    view.logical_window_id = WindowState::pending_record(cx).map(|record| record.id);
    WindowState::observe(window, cx);
    view.live.status = crate::state::ConnectionStatus::Connected;
    view
}

#[test]
fn find_drop_window_ignores_source_and_empty_desktop() {
    let source_rt = WindowId::from(1);
    let dest_rt = WindowId::from(2);
    let source_id = LogicalWindowId::from_u64(1).unwrap();
    let dest_id = LogicalWindowId::from_u64(2).unwrap();
    let candidates = [
        (
            source_rt,
            Some(source_id),
            Bounds::new(point(px(0.), px(0.)), size(px(800.), px(600.))),
        ),
        (
            dest_rt,
            Some(dest_id),
            Bounds::new(point(px(900.), px(0.)), size(px(800.), px(600.))),
        ),
    ];

    assert_eq!(
        crate::sidebar::reorder::find_drop_window_at(
            source_rt,
            point(px(100.), px(100.)),
            candidates,
        ),
        None
    );
    assert_eq!(
        crate::sidebar::reorder::find_drop_window_at(
            source_rt,
            point(px(850.), px(100.)),
            candidates,
        ),
        None
    );
    assert_eq!(
        crate::sidebar::reorder::find_drop_window_at(
            source_rt,
            point(px(1000.), px(100.)),
            candidates,
        ),
        Some(dest_id)
    );
}

#[gpui::test]
fn dragging_primary_space_onto_another_open_window_moves_the_group(cx: &mut gpui::TestAppContext) {
    cx.update(|cx| {
        WindowState::default().install(cx);
        let bounds = Bounds::centered(None, size(px(1200.), px(780.)), cx);
        WindowState::placement(bounds, cx).unwrap();
    });
    let main = cx.add_window(owned_fixture);
    let (source_id, route, workspaces) = main
        .update(cx, |view, _, _| {
            let route = SessionRoute::for_endpoint(&view.endpoints[0], Keeper::Herdr1).unwrap();
            let session = view.live.session().unwrap();
            (
                view.logical_window_id.unwrap(),
                route,
                session.workspaces.clone(),
            )
        })
        .unwrap();
    cx.update(|cx| {
        cx.global_mut::<WindowState>()
            .reconcile_snapshot(route.clone(), Keeper::Herdr1, &workspaces)
            .unwrap();
        WindowState::begin_explicit(cx).unwrap();
    });
    main.update(cx, |view, _, cx| view.refresh_space_ownership(cx))
        .unwrap();
    let dest = cx.add_window(owned_fixture);
    let dest_id = dest
        .read_with(cx, |view, _| view.logical_window_id.unwrap())
        .unwrap();
    let key = SpaceKey::new(route, Keeper::Herdr1, "w3").unwrap();

    main.update(cx, |view, _, cx| {
        assert_eq!(cx.global::<WindowState>().owner(&key), Some(source_id));
        view.press_workspace("w3", point(px(40.), px(100.)), cx);
        let moved = view.move_workspace_drag(
            point(px(900.), px(100.)),
            true,
            |_| None,
            Some(dest_id),
            cx,
        );
        assert!(moved);
        let drag = view.workspace_drag.as_ref().unwrap();
        assert_eq!(drag.drop_window, Some(dest_id));
        assert!(drag.target.is_none());
        let preview = cx
            .try_global::<crate::sidebar::reorder::CrossWindowDropPreview>()
            .cloned()
            .unwrap();
        assert_eq!(preview.target_window, Some(dest_id));
        assert_eq!(preview.label, "agent-launcher");
        assert_eq!(preview.child_count, 2);
        assert!(view.release_workspace_drag(cx));
        assert_eq!(cx.global::<WindowState>().owner(&key), Some(dest_id));
        assert_eq!(
            cx.global::<crate::sidebar::reorder::CrossWindowDropPreview>()
                .target_window,
            None
        );
    })
    .unwrap();
}

#[gpui::test]
fn dragging_linked_child_worktree_to_another_window_does_not_move_it(
    cx: &mut gpui::TestAppContext,
) {
    cx.update(|cx| {
        WindowState::default().install(cx);
        let bounds = Bounds::centered(None, size(px(1200.), px(780.)), cx);
        WindowState::placement(bounds, cx).unwrap();
    });
    let main = cx.add_window(owned_fixture);
    let dest_id = LogicalWindowId::from_u64(2).unwrap();
    main.update(cx, |view, _, cx| {
        view.press_workspace("w4", point(px(40.), px(140.)), cx);
        let moved = view.move_workspace_drag(
            point(px(900.), px(140.)),
            true,
            |_| None,
            Some(dest_id),
            cx,
        );
        assert!(moved);
        assert_eq!(view.workspace_drag.as_ref().unwrap().drop_window, None);
        assert_eq!(
            cx.try_global::<crate::sidebar::reorder::CrossWindowDropPreview>()
                .and_then(|preview| preview.target_window),
            None
        );
    })
    .unwrap();
}
