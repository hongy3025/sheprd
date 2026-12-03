use super::*;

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
