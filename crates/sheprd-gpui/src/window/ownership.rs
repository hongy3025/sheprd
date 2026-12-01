use crate::{
    window::main_window::MainWindow,
    window_ownership::{
        Error as OwnershipError, LogicalWindowId, SessionRoute, SpaceGroup, SpaceKey, WindowRecord,
    },
    window_state::{Geometry, WindowState},
};
use gpui::{App, Context, Window, WindowId};
use sheprd_session::Keeper;
use std::sync::Arc;

pub(crate) fn available_routes_for_window(
    id: LogicalWindowId,
    keeper: Keeper,
    caller: LogicalWindowId,
    cx: &App,
) -> Vec<SessionRoute> {
    let Some((open, routes)) = cx.try_global::<WindowState>().and_then(|state| {
        state
            .record(id)
            .map(|record| (record.open, record.routes.clone()))
    }) else {
        return Vec::new();
    };
    if !open {
        return routes;
    }
    let caller_runtime = cx
        .try_global::<WindowState>()
        .and_then(|state| state.runtime_id_for(caller));
    MainWindow::all(cx)
        .into_iter()
        .filter(|window| Some(window.window_id()) != caller_runtime)
        .find_map(|window| {
            window
                .read_with(cx, |view, _| {
                    (view.logical_window_id == Some(id)).then(|| {
                        view.endpoints
                            .iter()
                            .filter(|endpoint| endpoint.enabled)
                            .filter_map(|endpoint| {
                                SessionRoute::for_endpoint(endpoint, keeper).ok()
                            })
                            .collect()
                    })
                })
                .ok()
                .flatten()
        })
        .unwrap_or_default()
}

impl crate::window::SheprdWindow {
    pub(crate) fn owns_space(
        &self,
        endpoint_index: usize,
        keeper: Keeper,
        workspace_id: &str,
    ) -> bool {
        if self.logical_window_id.is_none() {
            return true;
        }
        let Some(owned_spaces) = &self.owned_spaces else {
            return false;
        };
        let Some(endpoint) = self.endpoints.get(endpoint_index) else {
            return false;
        };
        let Ok(route) = SessionRoute::for_endpoint(endpoint, keeper) else {
            return false;
        };
        let Ok(space) = SpaceKey::new(route, keeper, workspace_id) else {
            return false;
        };
        owned_spaces.contains(&space)
    }

    pub(crate) fn refresh_space_ownership(&mut self, cx: &App) -> bool {
        let Some(logical_id) = self.logical_window_id else {
            return false;
        };
        let mut changed = false;
        if let Some(state) = cx.try_global::<WindowState>() {
            let revision = state.space_revision();
            if self.space_ownership_revision != revision || self.owned_spaces.is_none() {
                let had_owned = self.owned_spaces.is_some();
                let previous = self.owned_spaces.take().unwrap_or_default();
                let current = state.owned_spaces(logical_id);
                if previous != current {
                    self.refresh_browser_layout_ownership(&previous, &current, cx);
                    if had_owned
                        && let Some(selected) = state
                            .record(logical_id)
                            .and_then(|record| record.selected.clone())
                        && !previous.contains(&selected)
                        && current.contains(&selected)
                    {
                        self.pending_space_selection = Some(selected);
                    }
                    changed = true;
                }
                self.owned_spaces = Some(current);
                self.space_ownership_revision = revision;
            }
        }
        self.refresh_surface_owner_authority() || changed
    }

    fn refresh_browser_layout_ownership(
        &mut self,
        previous: &std::collections::HashSet<SpaceKey>,
        current: &std::collections::HashSet<SpaceKey>,
        cx: &App,
    ) {
        for space in previous.symmetric_difference(current) {
            let endpoint = self.endpoints.iter().find(|endpoint| {
                SessionRoute::for_endpoint(endpoint, space.keeper)
                    .is_ok_and(|route| route == space.route)
            });
            let Some(endpoint) = endpoint else {
                continue;
            };
            let Ok(scope) = crate::browser::workspace_scope(endpoint, space.keeper) else {
                continue;
            };
            let key = (scope, space.workspace_id.clone());
            self.browser.forget_space_layout(&key);
            if current.contains(space)
                && let Some(saved) = crate::browser::Layouts::saved(cx, &key)
            {
                self.browser.saved.insert(key, saved);
            }
        }
    }

    pub(crate) fn surface_owner_allowed(&self) -> bool {
        if self.logical_window_id.is_none() {
            return true;
        }
        self.surface_space.as_ref().is_some_and(|space| {
            self.owned_spaces
                .as_ref()
                .is_some_and(|owned| owned.contains(space))
        })
    }

    pub(crate) fn refresh_surface_owner_authority(&mut self) -> bool {
        let was_allowed = self.surface_owner_allowed();
        if let Some(space) = self.current_surface_space() {
            self.surface_space = Some(space);
        } else if self.live.snapshot.is_some() {
            self.surface_space = None;
        }
        let allowed = self.surface_owner_allowed();
        if was_allowed && !allowed {
            self.presentation.clear();
            self.selection_epoch += 1;
            self.selection = None;
            self.terminal_mouse = None;
            self.pressed_terminal_link = None;
            self.workspace_drag = None;
        } else if !was_allowed && allowed && !self.surface_matches_options() {
            self.last_queued_options = None;
            self.pending_resize = None;
        }
        was_allowed != allowed
    }

    pub(super) fn sync_control_resize(&mut self) {
        if !self.surface_owner_allowed()
            && self.last_queued_options != Some(self.options)
            && let (Some(handle), Some(snapshot)) = (
                &self.endpoints[self.selected_endpoint].connection.handle,
                &self.live.snapshot,
            )
            && handle.resize(&snapshot.boot_id, self.options).is_ok()
        {
            self.last_queued_options = Some(self.options);
            self.pending_resize = None;
        }
    }

    fn current_surface_space(&self) -> Option<SpaceKey> {
        let (_, workspace) = self.browser_key()?;
        let keeper = if self.kept_in_front().is_some() {
            Keeper::App
        } else {
            Keeper::Herdr1
        };
        let endpoint = self.endpoints.get(self.selected_endpoint)?;
        let route = SessionRoute::for_endpoint(endpoint, keeper).ok()?;
        SpaceKey::new(route, keeper, &workspace).ok()
    }

    pub(crate) fn reconcile_space_owners(&mut self, cx: &mut Context<Self>) {
        let Some(logical_id) = self.logical_window_id else {
            return;
        };
        let Some(state) = cx.try_global::<WindowState>() else {
            return;
        };
        if state.record(logical_id).is_none() {
            return;
        }
        let force = self.reconciled_space_revision != state.space_revision();
        let mut seen = std::collections::HashSet::new();
        for index in 0..self.endpoints.len() {
            let sessions = self.sessions(index);
            for keeper in [Keeper::Herdr1, Keeper::App] {
                let Some(route) = SessionRoute::for_endpoint(&self.endpoints[index], keeper).ok()
                else {
                    continue;
                };
                if let Err(error) = cx
                    .global_mut::<WindowState>()
                    .register_route(logical_id, route.clone())
                {
                    tracing::debug!(%error, "Cannot register window connection route");
                    continue;
                }
                let session = match keeper {
                    Keeper::Herdr1 => sessions.herdr_1.as_ref(),
                    Keeper::App => sessions.core.as_ref(),
                };
                let Some(session) = session else {
                    continue;
                };
                let key = (route, keeper);
                seen.insert(key.clone());
                let unchanged = self
                    .reconciled_sessions
                    .get(&key)
                    .is_some_and(|old| Arc::ptr_eq(old, session));
                if !force && unchanged {
                    continue;
                }
                if let Err(error) = cx.global_mut::<WindowState>().reconcile_snapshot_for(
                    logical_id,
                    key.0.clone(),
                    keeper,
                    &session.workspaces,
                ) {
                    tracing::warn!(%error, "Cannot reconcile window Space ownership");
                }
                self.reconciled_sessions.insert(key, Arc::clone(session));
            }
        }
        self.reconciled_sessions.retain(|key, _| seen.contains(key));
        if let Some(state) = cx.try_global::<WindowState>() {
            self.reconciled_space_revision = state.space_revision();
        }
        if self.refresh_space_ownership(cx) {
            cx.notify();
        }
    }

    pub(crate) fn move_space_group(
        &mut self,
        expected: &SpaceGroup,
        destination: LogicalWindowId,
        cx: &mut Context<Self>,
    ) -> crate::Result<()> {
        let source = self
            .logical_window_id
            .ok_or(OwnershipError::WindowUnavailable)?;
        let group = resolve_space_group(self, expected.primary())?;
        if group != *expected
            || !cx
                .try_global::<WindowState>()
                .is_some_and(|state| state.owns_group(&group, source))
        {
            return Err(OwnershipError::WorkspaceUnavailable.into());
        }

        let destination_routes =
            available_routes_for_window(destination, group.primary().keeper, source, cx);
        let destination_record = cx
            .try_global::<WindowState>()
            .and_then(|state| state.record(destination))
            .ok_or(OwnershipError::WindowUnavailable)?;
        if (destination_record.open || !destination_record.main)
            && !destination_routes.contains(&group.primary().route)
        {
            return Err(OwnershipError::UnsupportedRoute.into());
        }
        self.save_group_layouts(cx);
        cx.global_mut::<WindowState>()
            .move_group(&group, destination, &destination_routes)?;
        self.refresh_space_ownership(cx);

        let selected = cx
            .global::<WindowState>()
            .record(source)
            .and_then(|record| record.selected.as_ref());
        let still_owned = selected.is_some_and(|selected| {
            self.endpoints.iter().enumerate().any(|(index, endpoint)| {
                SessionRoute::for_endpoint(endpoint, selected.keeper)
                    .is_ok_and(|route| route == selected.route)
                    && self.owns_space(index, selected.keeper, &selected.workspace_id)
            })
        });
        if !still_owned && let Some(fallback) = self.first_owned_primary() {
            cx.global_mut::<WindowState>()
                .set_selected(source, Some(fallback.clone()))?;
            self.pending_space_selection = Some(fallback);
        }
        Ok(())
    }

    fn first_owned_primary(&self) -> Option<SpaceKey> {
        for index in 0..self.endpoints.len() {
            let sessions = self.sessions(index);
            for (keeper, session) in sessions.keyed() {
                let Ok(route) = SessionRoute::for_endpoint(&self.endpoints[index], keeper) else {
                    continue;
                };
                for workspace in &session.workspaces {
                    if workspace
                        .worktree
                        .as_ref()
                        .is_some_and(|worktree| worktree.linked)
                        || !self.owns_space(index, keeper, &workspace.id)
                    {
                        continue;
                    }
                    if let Ok(space) = SpaceKey::new(route.clone(), keeper, workspace.id.clone()) {
                        return Some(space);
                    }
                }
            }
        }
        None
    }
}

pub(crate) fn resolve_space_group(
    view: &crate::window::SheprdWindow,
    space: &SpaceKey,
) -> Result<SpaceGroup, OwnershipError> {
    for (index, endpoint) in view.endpoints.iter().enumerate() {
        let Ok(route) = SessionRoute::for_endpoint(endpoint, space.keeper) else {
            continue;
        };
        if route != space.route {
            continue;
        }
        let sessions = view.sessions(index);
        let session = match space.keeper {
            Keeper::Herdr1 => sessions.herdr_1.as_ref(),
            Keeper::App => sessions.core.as_ref(),
        }
        .ok_or(OwnershipError::WorkspaceUnavailable)?;
        return SpaceGroup::resolve_primary(
            &space.route,
            space.keeper,
            &session.workspaces,
            &space.workspace_id,
        );
    }
    Err(OwnershipError::UnsupportedRoute)
}

pub(crate) fn close_current_window(window: &mut Window, cx: &mut App) {
    let runtime_id = window.window_handle().window_id();
    let logical_id = cx
        .try_global::<WindowState>()
        .and_then(|state| state.logical_id_for(runtime_id));
    if let Some(logical_id) = logical_id {
        if let Err(error) = close_window_record(logical_id, runtime_id, cx) {
            tracing::warn!(%error, "Cannot close logical window cleanly");
            window.remove_window();
        }
    } else {
        window.remove_window();
    }
}

pub(crate) fn close_window_record(
    logical_id: LogicalWindowId,
    runtime_id: WindowId,
    cx: &mut App,
) -> anyhow::Result<()> {
    if !cx.has_global::<WindowState>() {
        return Err(OwnershipError::WindowUnavailable.into());
    }
    let Some(main_window) = MainWindow::all(cx)
        .into_iter()
        .find(|window| window.window_id() == runtime_id)
    else {
        return Err(OwnershipError::WindowUnavailable.into());
    };
    main_window
        .update(cx, |view, window, cx| {
            view.flush_undo_close();
            view.save_group_layouts(cx);
            let geometry = Geometry::from_window(window, cx);
            cx.global_mut::<WindowState>()
                .close_instance(logical_id, runtime_id, geometry)?;
            window.remove_window();
            Ok::<(), crate::Error>(())
        })
        .map_err(anyhow::Error::from)??;
    crate::menus::install(cx);
    Ok(())
}

pub(crate) fn open_window_record(
    record: WindowRecord,
    geometry: Option<Geometry>,
    cx: &mut App,
) -> anyhow::Result<WindowId> {
    let target = MainWindow::all(cx)
        .into_iter()
        .find_map(|window| {
            window
                .read_with(cx, |view, _| {
                    view.endpoints
                        .first()
                        .map(|endpoint| endpoint.connection.target.clone())
                })
                .ok()
                .flatten()
        })
        .ok_or(OwnershipError::WindowUnavailable)?;
    crate::app::open_record_window(target, record, geometry, cx)
}

pub(crate) fn reopen_window_record(
    logical_id: LogicalWindowId,
    cx: &mut App,
) -> anyhow::Result<WindowId> {
    let (record, geometry) = {
        let state = cx
            .try_global::<WindowState>()
            .ok_or(OwnershipError::WindowUnavailable)?;
        let record = state
            .record(logical_id)
            .cloned()
            .ok_or(OwnershipError::WindowUnavailable)?;
        (record, state.geometry(logical_id))
    };
    open_window_record(record, geometry, cx)
}

pub(crate) fn activate_window_record(
    logical_id: LogicalWindowId,
    cx: &mut App,
) -> anyhow::Result<WindowId> {
    let open = cx
        .try_global::<WindowState>()
        .and_then(|state| state.record(logical_id))
        .map(|record| record.open)
        .ok_or(OwnershipError::WindowUnavailable)?;
    let runtime_id = if open {
        cx.try_global::<WindowState>()
            .and_then(|state| state.runtime_id_for(logical_id))
            .ok_or(OwnershipError::WindowUnavailable)?
    } else {
        reopen_window_record(logical_id, cx)?
    };
    let handle = MainWindow::all(cx)
        .into_iter()
        .find(|handle| handle.window_id() == runtime_id)
        .ok_or(OwnershipError::WindowUnavailable)?;
    cx.activate(true);
    handle.update(cx, |view, window, _| {
        if view.logical_window_id != Some(logical_id) {
            return Err(OwnershipError::WindowUnavailable.into());
        }
        window.activate_window();
        Ok::<_, crate::Error>(())
    })??;
    Ok(runtime_id)
}

pub(crate) fn navigate_space_owner(
    space: SpaceKey,
    target: crate::navigation::OwnedNavigationTarget,
    cx: &mut App,
) -> anyhow::Result<WindowId> {
    let owner = cx
        .try_global::<WindowState>()
        .and_then(|state| state.owner(&space))
        .ok_or(OwnershipError::WorkspaceUnavailable)?;
    let open = cx
        .try_global::<WindowState>()
        .and_then(|state| state.record(owner))
        .is_some_and(|record| record.open);
    let runtime = if open {
        cx.try_global::<WindowState>()
            .and_then(|state| state.runtime_id_for(owner))
            .ok_or(OwnershipError::WindowUnavailable)?
    } else {
        reopen_window_record(owner, cx)?
    };
    let handle = MainWindow::all(cx)
        .into_iter()
        .find(|handle| handle.window_id() == runtime)
        .ok_or(OwnershipError::WindowUnavailable)?;
    cx.activate(true);
    handle.update(cx, |view, window, cx| {
        if view.logical_window_id != Some(owner)
            || cx
                .try_global::<WindowState>()
                .is_none_or(|state| state.owner(&space) != Some(owner))
        {
            return Err(OwnershipError::WindowUnavailable.into());
        }
        let endpoint = view
            .endpoints
            .iter()
            .find(|endpoint| {
                endpoint.enabled
                    && SessionRoute::for_endpoint(endpoint, space.keeper)
                        .is_ok_and(|route| route == space.route)
            })
            .map(|endpoint| endpoint.id.clone())
            .ok_or(OwnershipError::UnsupportedRoute)?;
        if !view.navigate_endpoint(&endpoint, target.as_deref(), cx) {
            return Err(OwnershipError::UnsupportedRoute.into());
        }
        cx.global_mut::<WindowState>()
            .set_selected(owner, Some(space))?;
        window.activate_window();
        Ok::<_, crate::Error>(())
    })??;
    Ok(runtime)
}
