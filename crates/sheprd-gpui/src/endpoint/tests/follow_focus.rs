//! Passive focus is recognized only from an established, non-navigating
//! projection; routing to a logical owner is covered by `window::tests`.
use super::*;
use crate::{sidebar::layout_tests::snapshot, state::SurfaceActivation};
use sheprd_client::protocol::ClientShellSnapshot;

const HOST: &str = "ssh:homelab";

fn on_tab(tab: &str, revision: u64) -> ClientShellSnapshot {
    let mut snapshot = snapshot(1);
    snapshot.focused_workspace_id = Some("w0".into());
    snapshot.focused_tab_id = Some(tab.into());
    snapshot.revision = revision;
    snapshot
}

fn on_space(space: &str, revision: u64) -> ClientShellSnapshot {
    let mut snapshot = snapshot(40);
    snapshot.focused_workspace_id = Some(space.into());
    snapshot.focused_tab_id = None;
    snapshot.revision = revision;
    snapshot
}

fn remote() -> Endpoint {
    let mut endpoint = Endpoint::new(
        HOST.into(),
        "Homelab".into(),
        ConnectTarget::Ssh {
            target: "me@homelab".into(),
            session: "default".into(),
        },
        true,
    );
    endpoint.never_connect();
    endpoint
}

fn receive_at(endpoint: &mut Endpoint, snapshot: ClientShellSnapshot, now: Instant) {
    endpoint
        .connection
        .inbox
        .lock()
        .unwrap()
        .apply(ClientEvent::Snapshot(Arc::new(snapshot)));
    endpoint.poll(now);
}

fn noted(old: ClientShellSnapshot, new: ClientShellSnapshot) -> bool {
    let mut endpoint = remote();
    receive_at(&mut endpoint, old, Instant::now());
    assert!(
        endpoint.focus_requested.is_none(),
        "first snapshots are baselines"
    );
    receive_at(&mut endpoint, new, Instant::now());
    endpoint.focus_requested.is_some()
}

#[test]
fn a_move_between_existing_tabs_is_noted() {
    assert!(noted(on_tab("t0", 1), on_tab("t1", 2)));
}

#[test]
fn a_tabless_focus_between_existing_spaces_is_noted() {
    let mut from = on_space("w0", 1);
    let mut to = on_space("w3", 2);
    from.tabs.clear();
    to.tabs.clear();
    assert!(noted(from, to));
}

#[test]
fn a_workspace_focus_without_a_previous_space_is_a_baseline() {
    let mut first = on_space("w0", 1);
    first.focused_workspace_id = None;
    assert!(!noted(first, on_space("w3", 2)));
}

#[test]
fn a_new_workspace_taking_focus_is_not_a_passive_move() {
    let from = on_tab("t0", 1);
    let mut opened = on_space("w39", 2);
    opened.tabs.clear();
    assert!(!noted(from, opened));
}

#[test]
fn staying_on_a_tab_or_moving_its_pane_is_not_space_focus() {
    assert!(!noted(on_tab("t0", 1), on_tab("t0", 2)));
    let mut other_pane = on_tab("t0", 2);
    other_pane.focused_pane_id = Some("p1".into());
    assert!(!noted(on_tab("t0", 1), other_pane));
}

#[test]
fn closing_or_opening_a_focused_tab_is_not_a_passive_move() {
    let mut closed = on_tab("t1", 2);
    closed.tabs.retain(|tab| tab.tab_id != "t0");
    assert!(!noted(on_tab("t0", 1), closed));

    let mut before = on_tab("t0", 1);
    before.tabs.retain(|tab| tab.tab_id != "t1");
    assert!(!noted(before, on_tab("t1", 2)));
}

#[test]
fn a_restarted_daemon_is_not_a_passive_focus() {
    let mut restarted = on_tab("t1", 2);
    restarted.boot_id = "another-boot".into();
    assert!(!noted(on_tab("t0", 1), restarted));
}

#[test]
fn a_private_navigation_barrier_is_not_a_passive_focus() {
    let mut endpoint = remote();
    receive_at(&mut endpoint, on_space("w0", 1), Instant::now());
    endpoint.live.activation = Some(SurfaceActivation {
        request: "private-focus".into(),
        boot: "boot".into(),
        revision: Some(1),
        failed: false,
        focus: Some(NavigationTarget::Workspace("w3".into())),
        active: true,
    });
    receive_at(&mut endpoint, on_space("w3", 2), Instant::now());
    assert!(endpoint.focus_requested.is_none());
}

#[test]
fn a_focus_shortly_after_leaving_is_ignored_but_a_later_one_is_noted() {
    let mut endpoint = remote();
    let left = Instant::now();
    receive_at(&mut endpoint, on_tab("t0", 1), left);
    endpoint.left_at = Some(left);
    receive_at(
        &mut endpoint,
        on_tab("t1", 2),
        left + Duration::from_millis(500),
    );
    assert!(endpoint.focus_requested.is_none());
    receive_at(
        &mut endpoint,
        on_tab("t0", 3),
        left + Duration::from_secs(5),
    );
    assert!(endpoint.focus_requested.is_some());
}

#[test]
fn replacing_a_connection_forgets_a_focus_it_saw() {
    let mut endpoint = remote();
    receive_at(&mut endpoint, on_tab("t0", 1), Instant::now());
    receive_at(&mut endpoint, on_tab("t1", 2), Instant::now());
    endpoint.stop();
    assert!(endpoint.focus_requested.is_none());
}
