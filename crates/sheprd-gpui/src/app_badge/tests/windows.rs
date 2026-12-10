use super::*;
use crate::{
    window_ownership::{SessionRoute, SpaceKey},
    window_state::WindowState,
};
use sheprd_session::Keeper;

fn owned_fixture(
    window: &mut gpui::Window,
    cx: &mut gpui::Context<crate::window::SheprdWindow>,
) -> crate::window::SheprdWindow {
    let mut view = fixture_window(window, cx);
    view.logical_window_id = WindowState::pending_record(cx).map(|record| record.id);
    WindowState::observe(window, cx);
    view.refresh_space_ownership(cx);
    view
}

fn install_window_state(cx: &mut App) {
    WindowState::default().install(cx);
    let bounds = gpui::Bounds::centered(None, gpui::size(gpui::px(1200.), gpui::px(780.)), cx);
    WindowState::placement(bounds, cx).unwrap();
}

/// Two windows count the agents they show themselves; clearing one leaves
/// the other's badge alone.
#[gpui::test]
fn each_window_publishes_its_own_count(cx: &mut gpui::TestAppContext) {
    let first = cx.add_window(fixture_window).window_id();
    let second = cx.add_window(fixture_window).window_id();
    let mut badge = Badge::default();

    let mut one = snapshot(2);
    one.boot_id = "first".into();
    one.agents[0].agent_status = AgentStatus::Blocked;
    let one = Arc::new(one);
    assert!(badge.windows.entry(first).or_default().update(
        std::iter::once((None, &one, local())),
        None,
        None,
        SystemTime::now(),
    ));

    let mut two = snapshot(2);
    two.boot_id = "second".into();
    for agent in &mut two.agents {
        agent.agent_status = AgentStatus::Blocked;
    }
    let two = Arc::new(two);
    assert!(badge.windows.entry(second).or_default().update(
        std::iter::once((None, &two, local())),
        None,
        None,
        SystemTime::now(),
    ));

    badge.publish();
    assert_eq!(badge.published, Some(3));
    assert_eq!(badge.published_windows.get(&first), Some(&1));
    assert_eq!(badge.published_windows.get(&second), Some(&2));

    assert!(badge.windows.entry(first).or_default().update(
        std::iter::once((None, &Arc::new(snapshot(0)), local())),
        None,
        None,
        SystemTime::now(),
    ));
    badge.publish();
    assert_eq!(badge.published, Some(2));
    assert_eq!(badge.published_windows.get(&first), Some(&0));
    assert_eq!(badge.published_windows.get(&second), Some(&2));
}

#[gpui::test]
fn each_window_counts_attention_only_in_its_owned_workspaces(cx: &mut gpui::TestAppContext) {
    cx.update(install_window_state);
    let first = cx.add_window(owned_fixture);
    let first_runtime = first.window_id();
    let first_logical = cx.update(|cx| {
        cx.global::<WindowState>()
            .logical_id_for(first_runtime)
            .unwrap()
    });
    let route = first
        .read_with(cx, |view, _| {
            SessionRoute::for_endpoint(&view.endpoints[0], Keeper::Herdr1).unwrap()
        })
        .unwrap();
    cx.update(|cx| {
        let key = SpaceKey::new(route.clone(), Keeper::Herdr1, "space-a").unwrap();
        assert!(
            cx.global_mut::<WindowState>()
                .claim_created_space(first_logical, &key)
                .unwrap()
        );
        WindowState::begin_explicit(cx).unwrap();
    });

    let second = cx.add_window(owned_fixture);
    let second_runtime = second.window_id();
    let second_logical = cx.update(|cx| {
        cx.global::<WindowState>()
            .logical_id_for(second_runtime)
            .unwrap()
    });
    let second_space = SpaceKey::new(route.clone(), Keeper::Herdr1, "space-b").unwrap();
    cx.update(|cx| {
        assert!(
            cx.global_mut::<WindowState>()
                .claim_created_space(second_logical, &second_space)
                .unwrap()
        );
    });
    first
        .update(cx, |view, _, cx| view.refresh_space_ownership(cx))
        .unwrap();
    second
        .update(cx, |view, _, cx| view.refresh_space_ownership(cx))
        .unwrap();
    assert!(
        second
            .read_with(cx, |view, _| {
                view.owned_spaces
                    .as_ref()
                    .is_some_and(|spaces| spaces.contains(&second_space))
                    && SessionRoute::for_endpoint(&view.endpoints[0], Keeper::Herdr1)
                        .is_ok_and(|route| route == second_space.route)
            })
            .unwrap()
    );

    let mut snapshot = snapshot(3);
    snapshot.boot_id = "badge-ownership".into();
    let mut third = snapshot.agents[0].clone();
    third.pane_id = "p2".into();
    snapshot.agents.push(third);
    for (index, agent) in snapshot.agents.iter_mut().enumerate() {
        agent.agent_status = AgentStatus::Blocked;
        agent.workspace_id = if index == 1 { "space-b" } else { "space-a" }.into();
    }
    let snapshot = Arc::new(snapshot);
    first
        .update(cx, |view, window, cx| {
            view.endpoints[0].live.snapshot = Some(snapshot.clone());
            view.endpoints[0].live.status = ConnectionStatus::Connected;
            sync_scoped(
                window.window_handle().window_id(),
                &view.endpoints,
                view.owned_spaces.as_ref(),
                view.space_ownership_revision,
                cx,
            );
        })
        .unwrap();
    second
        .update(cx, |view, window, cx| {
            view.endpoints[0].live.snapshot = Some(snapshot.clone());
            view.endpoints[0].live.status = ConnectionStatus::Connected;
            sync_scoped(
                window.window_handle().window_id(),
                &view.endpoints,
                view.owned_spaces.as_ref(),
                view.space_ownership_revision,
                cx,
            );
        })
        .unwrap();

    cx.read_global::<Badge, _>(|badge, _| {
        assert_eq!(badge.published_windows.get(&first_runtime), Some(&2));
        assert_eq!(badge.published_windows.get(&second_runtime), Some(&1));
    });
}
