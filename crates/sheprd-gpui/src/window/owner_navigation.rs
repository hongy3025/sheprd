use super::SheprdWindow;
use crate::{
    navigation::{NavigationTarget, OwnedNavigationTarget},
    window_ownership::{SessionRoute, SpaceKey},
    window_state::WindowState,
};
use gpui::Context;
use sheprd_session::Keeper;

impl SheprdWindow {
    /// Navigate explicitly to a Space in its owner. A different or Closed
    /// owner is handled after this window's update, where opening and native
    /// activation are safe; the same Open owner navigates in place.
    pub(crate) fn navigate_to_owner(
        &mut self,
        space: SpaceKey,
        target: OwnedNavigationTarget,
        cx: &mut Context<Self>,
    ) -> bool {
        let owner = cx
            .try_global::<WindowState>()
            .and_then(|state| state.owner(&space));
        let Some(owner) = owner else {
            return false;
        };
        let open = cx
            .try_global::<WindowState>()
            .and_then(|state| state.record(owner))
            .is_some_and(|record| record.open);
        if open && self.logical_window_id == Some(owner) {
            let Some(endpoint) = self.endpoints.iter().find(|endpoint| {
                endpoint.enabled
                    && SessionRoute::for_endpoint(endpoint, space.keeper)
                        .is_ok_and(|route| route == space.route)
            }) else {
                return false;
            };
            let endpoint = endpoint.id.clone();
            if !self.navigate_endpoint(&endpoint, target.as_deref(), cx) {
                return false;
            }
            self.remember_space_selection(space, cx);
            return true;
        }
        cx.defer(move |cx| {
            if let Err(error) = crate::window::ownership::navigate_space_owner(space, target, cx) {
                tracing::warn!(%error, "Cannot navigate to Space owner");
            }
        });
        true
    }

    pub(crate) fn remember_space_selection(
        &mut self,
        space: SpaceKey,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(owner) = self.logical_window_id else {
            return false;
        };
        if !cx
            .try_global::<WindowState>()
            .is_some_and(|state| state.owner(&space) == Some(owner))
        {
            return false;
        }
        let route = space.route.clone();
        if let Err(error) = cx
            .global_mut::<WindowState>()
            .set_selected(owner, Some(space))
        {
            tracing::debug!(%error, "Cannot persist selected Space");
            return false;
        }
        self.catalog.select_route(route);
        self.pending_space_selection = None;
        true
    }

    pub(crate) fn restore_pending_space_selection(&mut self, cx: &mut Context<Self>) {
        let Some(space) = self.pending_space_selection.clone() else {
            return;
        };
        let Some(owner) = self.logical_window_id else {
            self.pending_space_selection = None;
            return;
        };
        if !cx.try_global::<WindowState>().is_some_and(|state| {
            state.owner(&space) == Some(owner)
                && state
                    .record(owner)
                    .and_then(|record| record.selected.as_ref())
                    == Some(&space)
        }) {
            self.pending_space_selection = None;
            return;
        }
        let Some(index) = self.endpoints.iter().position(|endpoint| {
            endpoint.enabled
                && SessionRoute::for_endpoint(endpoint, space.keeper)
                    .is_ok_and(|route| route == space.route)
        }) else {
            return;
        };
        let endpoint_id = self.endpoints[index].id.clone();
        if space.keeper == Keeper::Herdr1
            && !self.endpoints[index]
                .live
                .snapshot
                .as_ref()
                .is_some_and(|snapshot| {
                    snapshot
                        .workspaces
                        .iter()
                        .any(|workspace| workspace.workspace_id == space.workspace_id)
                })
        {
            return;
        }
        if self.selected_endpoint != index && !self.switch_endpoint(&endpoint_id, cx) {
            return;
        }
        match space.keeper {
            Keeper::App => {
                if self.focus_kept_workspace(&space.workspace_id, cx) {
                    self.remember_space_selection(space, cx);
                }
            }
            Keeper::Herdr1 => {
                let Some(snapshot) = self.live.snapshot.as_deref() else {
                    return;
                };
                if snapshot.focused_workspace_id.as_deref() == Some(space.workspace_id.as_str()) {
                    self.leave_kept_workspace();
                    self.refresh_surface_owner_authority();
                    self.remember_space_selection(space, cx);
                } else if self.navigate_endpoint(
                    &endpoint_id,
                    NavigationTarget::Workspace(&space.workspace_id),
                    cx,
                ) {
                    self.remember_space_selection(space, cx);
                }
            }
        }
    }
}
