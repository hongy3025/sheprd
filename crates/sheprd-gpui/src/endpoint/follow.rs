//! A passive Herdr focus selects its Space in the owning Sheprd window.
//!
//! `herdr agent focus` and its kin move every client of the daemon, so the
//! connection this window keeps to a background host sees the move in its
//! snapshot. It does not name the asker, so only an established, non-navigating
//! projection changing focus within one daemon boot is evidence to follow.
use super::{Endpoint, SheprdWindow};
use crate::window::main_window::MainWindow;
use crate::{
    window_ownership::{LogicalWindowId, SessionRoute, SpaceKey},
    window_state::WindowState,
};
use gpui::{App, Context, Window, WindowId};
use sheprd_client::protocol::ClientShellSnapshot;
use sheprd_session::Keeper;
use std::time::{Duration, Instant};

/// How long after the window leaves a host that host's moves are still taken
/// for the window's own: a click just before leaving is answered after it.
const LEAVING: Duration = Duration::from_secs(2);

/// How long the window's input must have been quiet before a focus moves it.
/// A host is not trusted with what is typed for another: anything on it can
/// ask for a focus, and keys following the switch would go there.
const TYPING: Duration = Duration::from_secs(1);

/// Whether `new` changes the focus to an already-existing Space or tab in the
/// same boot. A new workspace/tab taking initial focus is not a passive move.
fn focused_space<'a>(
    old: &'a ClientShellSnapshot,
    new: &'a ClientShellSnapshot,
) -> Option<&'a str> {
    if old.boot_id != new.boot_id {
        return None;
    }
    let (Some(from_workspace), Some(to_workspace)) = (
        old.focused_workspace_id.as_deref(),
        new.focused_workspace_id.as_deref(),
    ) else {
        return None;
    };
    let lists_workspace = |snapshot: &ClientShellSnapshot, id: &str| {
        snapshot
            .workspaces
            .iter()
            .any(|workspace| workspace.workspace_id == id)
    };
    if from_workspace != to_workspace
        && lists_workspace(old, to_workspace)
        && lists_workspace(new, from_workspace)
    {
        return Some(to_workspace);
    }
    if from_workspace == to_workspace {
        let (Some(from_tab), Some(to_tab)) =
            (old.focused_tab_id.as_deref(), new.focused_tab_id.as_deref())
        else {
            return None;
        };
        let lists_tab = |snapshot: &ClientShellSnapshot, id: &str| {
            snapshot.tabs.iter().any(|tab| tab.tab_id == id)
        };
        if from_tab != to_tab && lists_tab(old, to_tab) && lists_tab(new, from_tab) {
            return Some(to_workspace);
        }
    }
    None
}

impl Endpoint {
    /// Notes a focus asked for in the update `new` about to replace `live`,
    /// received at `now`. The window's own click is ruled out here, as it
    /// arrives: a focus can wait out the typing for longer than `LEAVING`.
    pub(super) fn observe_focus(&mut self, new: &crate::LiveState, now: Instant) {
        if self
            .left_at
            .is_some_and(|left| now.saturating_duration_since(left) < LEAVING)
        {
            return;
        }
        if self.live.activation_pending() || new.activation_pending() {
            return;
        }
        let Some(workspace) = self
            .live
            .latest_snapshot()
            .zip(new.latest_snapshot())
            .and_then(|(old, new)| focused_space(old, new))
        else {
            return;
        };
        let keeper = Keeper::Herdr1;
        self.focus_requested = SessionRoute::for_endpoint(self, keeper)
            .and_then(|route| SpaceKey::new(route, keeper, workspace))
            .ok();
    }
}

impl SheprdWindow {
    /// Routes passive Herdr focus to the Space's open logical owner. Updating
    /// that window's selection never activates, shows, or restores its native
    /// window; a Closed owner is deliberately ignored.
    pub(crate) fn follow_focus(
        &mut self,
        window: &mut Window,
        now: Instant,
        cx: &mut Context<Self>,
    ) {
        let own = window.window_handle().window_id();
        for index in 0..self.endpoints.len() {
            let Some(space) = self.endpoints[index].focus_requested.take() else {
                continue;
            };
            let owner = cx.try_global::<WindowState>().and_then(|state| {
                let owner = state.owner(&space)?;
                state
                    .record(owner)
                    .is_some_and(|record| record.open)
                    .then_some(owner)
            });
            let Some(owner) = owner else {
                continue;
            };
            if self.logical_window_id == Some(owner) {
                apply_passive_focus(self, own, owner, &space, now, window, cx);
            } else if let Some(source_owner) = self.logical_window_id {
                cx.defer(move |cx| route_passive_focus(own, source_owner, owner, space, now, cx));
            }
        }
    }

    /// Notes the window leaving the host it shows at `now`. A change of host
    /// settles every focus still waiting for the typing to stop: the shown
    /// host's was the window's own click, and another's is older than the
    /// user's choice.
    pub(super) fn leave_selected(&mut self, now: Instant) {
        self.endpoints[self.selected_endpoint].left_at = Some(now);
        for endpoint in &mut self.endpoints {
            endpoint.focus_requested = None;
        }
    }
}

fn route_passive_focus(
    source_runtime: WindowId,
    source_owner: LogicalWindowId,
    owner: LogicalWindowId,
    space: SpaceKey,
    now: Instant,
    cx: &mut App,
) {
    let windows = MainWindow::all(cx);
    if !windows
        .iter()
        .any(|handle| handle.window_id() == source_runtime)
    {
        return;
    }
    let owner_is_open = cx.try_global::<WindowState>().is_some_and(|state| {
        state.logical_id_for(source_runtime) == Some(source_owner)
            && state.record(owner).is_some_and(|record| record.open)
            && state.owner(&space) == Some(owner)
    });
    if !owner_is_open {
        return;
    }
    let Some(handle) = windows.into_iter().find(|handle| {
        cx.try_global::<WindowState>()
            .is_some_and(|state| state.logical_id_for(handle.window_id()) == Some(owner))
    }) else {
        return;
    };
    let runtime = handle.window_id();
    let _ = handle.update(cx, |view, window, cx| {
        apply_passive_focus(view, runtime, owner, &space, now, window, cx);
    });
}

fn apply_passive_focus(
    view: &mut SheprdWindow,
    runtime: WindowId,
    owner: LogicalWindowId,
    space: &SpaceKey,
    now: Instant,
    window: &mut Window,
    cx: &mut Context<SheprdWindow>,
) -> bool {
    let valid_owner = window.window_handle().window_id() == runtime
        && view.logical_window_id == Some(owner)
        && cx.try_global::<WindowState>().is_some_and(|state| {
            state.logical_id_for(runtime) == Some(owner)
                && state.owner(space) == Some(owner)
                && state.record(owner).is_some_and(|record| record.open)
        });
    if !valid_owner || view.menu.page.is_some() {
        return false;
    }
    let Some(index) = view.endpoints.iter().position(|endpoint| {
        SessionRoute::for_endpoint(endpoint, space.keeper).is_ok_and(|route| route == space.route)
    }) else {
        return false;
    };
    if !view.marked.is_empty()
        || view
            .last_input
            .is_some_and(|last| now.saturating_duration_since(last) < TYPING)
    {
        view.endpoints[index].focus_requested = Some(space.clone());
        return false;
    }
    if index != view.selected_endpoint {
        let endpoint = view.endpoints[index].id.clone();
        if !view.switch_endpoint(&endpoint, cx) {
            return false;
        }
    }
    let selection_changed = cx
        .try_global::<WindowState>()
        .and_then(|state| state.record(owner))
        .is_some_and(|record| record.selected.as_ref() != Some(space));
    if selection_changed {
        if let Err(error) = cx
            .global_mut::<WindowState>()
            .set_selected(owner, Some(space.clone()))
        {
            tracing::debug!(%error, "Cannot persist passive Space selection");
            return false;
        }
    }
    if selection_changed {
        cx.notify();
    }
    true
}
