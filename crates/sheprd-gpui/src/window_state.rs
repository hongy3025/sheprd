//! Persisted logical-window records and native geometry. Disk work is serialized
//! off the UI thread; shutdown preserves Open records before GPUI releases windows.
//!
//! On macOS GPUI reports window bounds relative to the window's own screen and
//! every display at origin (0, 0), so a position is only meaningful together
//! with its display. Each window records its display's persistent UUID and is
//! reopened on that display, falling back to the primary one when it is gone.
use crate::state_file;
use crate::window_ownership::{
    LogicalWindowId, MAX_WINDOWS, SessionRoute, SpaceKey, WindowDirectory, WindowRecord,
};
use gpui::{App, Bounds, Context, DisplayId, Global, Pixels, Window, WindowId, point, px, size};
use serde::{Deserialize, Serialize};
use sheprd_session::{Keeper, Workspace};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    path::Path,
};
use uuid::Uuid;

const MAX_OWNERS: usize = 4096;
const MAX_STATE_BYTES: u64 = 2 * 1024 * 1024;
const PARENTLESS_STATE_VERSION: u32 = 2;
const STATE_VERSION: u32 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Geometry {
    pub(crate) x: f32,
    pub(crate) y: f32,
    pub(crate) width: f32,
    pub(crate) height: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) display: Option<Uuid>,
}

impl Geometry {
    fn valid(self) -> bool {
        [self.x, self.y, self.width, self.height]
            .into_iter()
            .all(f32::is_finite)
            && self.width > 0.
            && self.height > 0.
    }

    fn bounds(self) -> Bounds<Pixels> {
        Bounds::new(
            point(px(self.x), px(self.y)),
            size(px(self.width), px(self.height)),
        )
    }

    pub(crate) fn from_window(window: &Window, cx: &App) -> Self {
        // In fullscreen GPUI supplies the normal restore rectangle.
        Self {
            display: window.display(cx).and_then(|display| display.uuid().ok()),
            ..Self::from_bounds(window.window_bounds().get_bounds())
        }
    }

    fn from_bounds(bounds: Bounds<Pixels>) -> Self {
        Self {
            x: bounds.origin.x.into(),
            y: bounds.origin.y.into(),
            width: bounds.size.width.into(),
            height: bounds.size.height.into(),
            display: None,
        }
    }
}

/// Index of the saved display among the connected ones, if it is still present.
fn saved_display(saved: Option<Uuid>, connected: &[Option<Uuid>]) -> Option<usize> {
    let saved = saved?;
    connected.iter().position(|uuid| *uuid == Some(saved))
}

/// Keeps a window on `display`, whose bounds share the window's coordinate
/// space: display-relative on macOS, global on other platforms.
fn fit(mut geometry: Geometry, display: Option<Bounds<Pixels>>) -> Geometry {
    geometry.width = geometry.width.max(640.);
    geometry.height = geometry.height.max(400.);
    if let Some(display) = display {
        let display = Geometry::from_bounds(display);
        geometry.width = geometry.width.min(display.width.max(640.));
        geometry.height = geometry.height.min(display.height.max(400.));
        geometry.x = geometry.x.clamp(
            display.x,
            display.x + (display.width - geometry.width).max(0.),
        );
        geometry.y = geometry.y.clamp(
            display.y,
            display.y + (display.height - geometry.height).max(0.),
        );
    }
    geometry
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedState {
    version: u32,
    next_id: u64,
    windows: Vec<SavedWindow>,
    owners: Vec<SavedOwner>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedWindow {
    record: WindowRecord,
    #[serde(default)]
    geometry: Option<Geometry>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedOwner {
    space: SpaceKey,
    window: LogicalWindowId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    parent: Option<SavedParent>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedParent {
    primary: SpaceKey,
    worktree_key: String,
}

#[derive(Clone)]
struct Snapshot {
    directory: WindowDirectory,
    geometries: HashMap<LogicalWindowId, Geometry>,
}

impl Snapshot {
    fn empty() -> Self {
        Self {
            directory: WindowDirectory::new(),
            geometries: HashMap::new(),
        }
    }

    fn from_saved(saved: SavedState) -> crate::Result<Self> {
        if !matches!(saved.version, PARENTLESS_STATE_VERSION | STATE_VERSION)
            || saved.windows.is_empty()
            || saved.windows.len() > MAX_WINDOWS
            || saved.owners.len() > MAX_OWNERS
        {
            return Err(crate::Error::InvalidWindowState);
        }

        let mut ids = HashSet::with_capacity(saved.windows.len());
        let mut windows = Vec::with_capacity(saved.windows.len());
        let mut geometries = HashMap::with_capacity(saved.windows.len());
        for saved_window in saved.windows {
            let id = saved_window.record.id;
            if !ids.insert(id)
                || saved_window
                    .geometry
                    .is_some_and(|geometry| !geometry.valid())
            {
                return Err(crate::Error::InvalidWindowState);
            }
            if let Some(geometry) = saved_window.geometry {
                geometries.insert(id, geometry);
            }
            windows.push(saved_window.record);
        }
        let owners = saved
            .owners
            .into_iter()
            .map(|owner| {
                (
                    owner.space,
                    owner.window,
                    owner
                        .parent
                        .map(|parent| (parent.primary, parent.worktree_key)),
                )
            })
            .collect();
        let mut directory = WindowDirectory::from_persisted(windows, owners, saved.next_id)
            .ok_or(crate::Error::InvalidWindowState)?;
        if !directory.records().iter().any(|record| record.open) {
            directory.ensure_main_open();
        }
        Ok(Self {
            directory,
            geometries,
        })
    }

    fn startup_records(&self) -> Vec<(WindowRecord, Option<Geometry>)> {
        self.directory
            .records()
            .iter()
            .filter(|record| record.open)
            .map(|record| (record.clone(), self.geometries.get(&record.id).copied()))
            .collect()
    }

    fn space_keys(&self) -> Vec<SpaceKey> {
        self.directory.owned_spaces().cloned().collect()
    }

    fn saved(&self) -> crate::Result<SavedState> {
        let records = self.directory.records();
        if records.len() > MAX_WINDOWS || self.directory.owner_entries().count() > MAX_OWNERS {
            return Err(crate::Error::InvalidWindowState);
        }
        let windows = records
            .iter()
            .map(|record| SavedWindow {
                record: record.clone(),
                geometry: self.geometries.get(&record.id).copied(),
            })
            .collect();
        let mut owners = self
            .directory
            .owner_entries()
            .map(|(space, window)| {
                let parent =
                    self.directory
                        .parent(space)
                        .map(|(primary, worktree_key)| SavedParent {
                            primary: primary.clone(),
                            worktree_key: worktree_key.to_owned(),
                        });
                SavedOwner {
                    space: space.clone(),
                    window,
                    parent,
                }
            })
            .collect::<Vec<_>>();
        owners.sort_by(|left, right| left.space.cmp(&right.space));
        Ok(SavedState {
            version: STATE_VERSION,
            next_id: self.directory.next_id(),
            windows,
            owners,
        })
    }
}

fn parse(bytes: &[u8]) -> crate::Result<Snapshot> {
    if bytes.len() as u64 > MAX_STATE_BYTES {
        return Err(crate::Error::InvalidWindowState);
    }
    let first = bytes
        .iter()
        .copied()
        .find(|byte| !byte.is_ascii_whitespace())
        .ok_or(crate::Error::InvalidWindowState)?;
    match first {
        b'[' => {
            let geometries: Vec<Geometry> = serde_json::from_slice(bytes)?;
            if geometries.len() > MAX_WINDOWS || geometries.iter().any(|geometry| !geometry.valid())
            {
                return Err(crate::Error::InvalidWindowState);
            }
            let mut directory = WindowDirectory::new();
            let mut saved = HashMap::with_capacity(geometries.len());
            let mut geometries = geometries.into_iter();
            if let Some(geometry) = geometries.next() {
                saved.insert(directory.main_id(), geometry);
            }
            for geometry in geometries {
                let id = directory.create_empty_auxiliary()?;
                saved.insert(id, geometry);
            }
            Ok(Snapshot {
                directory,
                geometries: saved,
            })
        }
        b'{' => Snapshot::from_saved(serde_json::from_slice(bytes)?),
        _ => Err(crate::Error::InvalidWindowState),
    }
}

fn read(path: &Path) -> crate::Result<Snapshot> {
    let Some(bytes) = state_file::read(path, MAX_STATE_BYTES)? else {
        return Ok(Snapshot::empty());
    };
    parse(&bytes)
}

type Writer = state_file::Writer<SavedState>;

pub(crate) struct WindowState {
    catalog_development: Option<bool>,
    snapshot: Snapshot,
    startup: VecDeque<LogicalWindowId>,
    pending: Option<LogicalWindowId>,
    live: Vec<(WindowId, LogicalWindowId, Geometry)>,
    live_titles: HashMap<LogicalWindowId, String>,
    space_revision: u64,
    writer: Option<Writer>,
    quitting: bool,
}

impl Global for WindowState {}

impl Default for WindowState {
    fn default() -> Self {
        Self::from_snapshot(Snapshot::empty(), None)
    }
}

impl WindowState {
    /// Called before starting GPUI. Fixtures never call this or install the global.
    pub(crate) fn load() -> Self {
        let path = crate::preferences::state_dir().map(|dir| dir.join("window-state.json"));
        let snapshot = path
            .as_ref()
            .map_or_else(Snapshot::empty, |path| match read(path) {
                Ok(windows) => windows,
                Err(error) => {
                    tracing::warn!(%error, "Cannot restore window state");
                    Snapshot::empty()
                }
            });
        let writer = path.and_then(|path| {
            match Writer::start_bounded("window-state", path, MAX_STATE_BYTES) {
                Ok(writer) => Some(writer),
                Err(error) => {
                    tracing::warn!(%error, "Cannot start window-state worker");
                    None
                }
            }
        });
        Self::from_snapshot(snapshot, writer)
    }

    pub(crate) fn default_startup_records() -> Vec<(WindowRecord, Option<Geometry>)> {
        Snapshot::empty().startup_records()
    }

    fn from_snapshot(snapshot: Snapshot, writer: Option<Writer>) -> Self {
        let startup = snapshot
            .directory
            .records()
            .iter()
            .filter(|record| record.open)
            .map(|record| record.id)
            .collect();
        Self {
            catalog_development: None,
            snapshot,
            startup,
            pending: None,
            live: Vec::new(),
            live_titles: HashMap::new(),
            space_revision: 0,
            writer,
            quitting: false,
        }
    }

    pub(crate) fn pending_record(cx: &App) -> Option<WindowRecord> {
        let state = cx.try_global::<Self>()?;
        state.pending.and_then(|id| state.record(id).cloned())
    }

    pub(crate) fn startup_records(&self) -> Vec<(WindowRecord, Option<Geometry>)> {
        self.snapshot.startup_records()
    }

    pub(crate) fn set_catalog_development(&mut self, development: Option<bool>) {
        self.catalog_development = development;
    }

    pub(crate) fn catalog_development(&self) -> Option<bool> {
        self.catalog_development
    }

    pub(crate) fn space_keys(&self) -> Vec<SpaceKey> {
        self.snapshot.space_keys()
    }

    pub(crate) fn owned_space_keys(&self) -> impl Iterator<Item = &SpaceKey> {
        self.snapshot.directory.owned_spaces()
    }

    pub(crate) fn install(self, cx: &mut App) {
        cx.set_global(self);
        cx.on_app_quit(|cx| {
            let writer = cx.global_mut::<Self>().shutdown();
            cx.background_executor().spawn(async move {
                if let Some(writer) = writer {
                    writer.finish();
                }
            })
        })
        .detach();
    }

    fn shutdown(&mut self) -> Option<Writer> {
        self.flush();
        self.quitting = true;
        self.writer.take()
    }

    /// Chooses the next main window's bounds and the display they refer to.
    pub(crate) fn placement(
        default: Bounds<Pixels>,
        cx: &mut App,
    ) -> crate::Result<(Bounds<Pixels>, Option<DisplayId>)> {
        if !cx.has_global::<Self>() {
            return Ok((default, None));
        }
        let state = cx.global_mut::<Self>();
        let (id, restored) = if let Some(id) = state.startup.pop_front() {
            (id, state.snapshot.geometries.get(&id).copied())
        } else {
            let id = state.snapshot.directory.create_empty_auxiliary()?;
            let geometry = state.live.last().map(|(_, _, geometry)| {
                let mut geometry = *geometry;
                geometry.x += 28.;
                geometry.y += 28.;
                geometry
            });
            state.pending = Some(id);
            state.save();
            (id, geometry)
        };
        let geometry = restored.unwrap_or_else(|| {
            if let Some(geometry) = state.live.last().map(|(_, _, geometry)| *geometry) {
                geometry
            } else {
                Geometry::from_bounds(default)
            }
        });
        state.pending = Some(id);
        let displays = cx.displays();
        let uuids: Vec<_> = displays.iter().map(|display| display.uuid().ok()).collect();
        // A missing display falls back to the primary one, where GPUI opens
        // windows without an explicit display.
        let display = saved_display(geometry.display, &uuids)
            .and_then(|index| displays.get(index).cloned())
            .or_else(|| cx.primary_display());
        let bounds = fit(geometry, display.as_ref().map(|display| display.bounds())).bounds();
        Ok((bounds, display.map(|display| display.id())))
    }

    pub(crate) fn open_record_placement(
        id: LogicalWindowId,
        expected: &WindowRecord,
        geometry: Option<Geometry>,
        default: Bounds<Pixels>,
        cx: &mut App,
    ) -> crate::Result<(Bounds<Pixels>, Option<DisplayId>)> {
        if !cx.has_global::<Self>() {
            return Err(crate::window_ownership::Error::WindowUnavailable.into());
        }
        let geometry = {
            let state = cx.global_mut::<Self>();
            if state.pending.is_some()
                || state
                    .live
                    .iter()
                    .any(|(_, logical_id, _)| *logical_id == id)
                || state.record(id) != Some(expected)
                || expected.open
            {
                return Err(crate::window_ownership::Error::WindowUnavailable.into());
            }
            let geometry = geometry
                .or_else(|| state.snapshot.geometries.get(&id).copied())
                .unwrap_or_else(|| Geometry::from_bounds(default));
            state.snapshot.directory.set_open(id, true)?;
            state.pending = Some(id);
            state.save();
            geometry
        };
        let displays = cx.displays();
        let uuids: Vec<_> = displays.iter().map(|display| display.uuid().ok()).collect();
        let display = saved_display(geometry.display, &uuids)
            .and_then(|index| displays.get(index).cloned())
            .or_else(|| cx.primary_display());
        let bounds = fit(geometry, display.as_ref().map(|display| display.bounds())).bounds();
        Ok((bounds, display.map(|display| display.id())))
    }

    pub(crate) fn cancel_pending_open(&mut self, id: LogicalWindowId) {
        if self.pending != Some(id) {
            return;
        }
        self.pending = None;
        if self.snapshot.directory.set_open(id, false).is_ok() {
            self.save();
        }
    }

    pub(crate) fn begin_explicit(cx: &mut App) -> crate::Result<()> {
        if cx.has_global::<Self>() {
            let state = cx.global_mut::<Self>();
            let id = state.snapshot.directory.create_empty_auxiliary()?;
            state.pending = Some(id);
            state.save();
        }
        Ok(())
    }

    fn save(&self) {
        if let Some(writer) = &self.writer {
            match self.snapshot.saved() {
                Ok(saved) => writer.save(saved),
                Err(error) => tracing::warn!(%error, "Cannot save window state"),
            }
        }
    }

    fn update(&mut self, id: WindowId, geometry: Geometry) {
        if self.quitting || !geometry.valid() {
            return;
        }
        if let Some((_, logical_id, old)) = self.live.iter_mut().find(|(key, _, _)| *key == id) {
            if *old == geometry {
                return;
            }
            *old = geometry;
            self.snapshot.geometries.insert(*logical_id, geometry);
        } else {
            return;
        }
        self.save();
    }

    pub(crate) fn closed(&mut self, id: WindowId) {
        if self.quitting {
            return;
        }
        let logical_id = self
            .live
            .iter()
            .find(|(key, _, _)| *key == id)
            .map(|(_, logical_id, _)| *logical_id);
        self.live.retain(|(key, _, _)| *key != id);
        if let Some(logical_id) = logical_id {
            self.live_titles.remove(&logical_id);
            if self
                .snapshot
                .directory
                .window(logical_id)
                .is_some_and(|record| record.open)
            {
                let _ = self.snapshot.directory.set_open(logical_id, false);
                self.save();
            }
        }
    }

    pub(crate) fn close_instance(
        &mut self,
        logical_id: LogicalWindowId,
        window_id: WindowId,
        geometry: Geometry,
    ) -> crate::Result<()> {
        if self.logical_id_for(window_id) != Some(logical_id) {
            return Err(crate::window_ownership::Error::WindowUnavailable.into());
        }
        if geometry.valid() {
            self.snapshot.geometries.insert(logical_id, geometry);
        }
        self.snapshot.directory.set_open(logical_id, false)?;
        self.save();
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn mark_closed(&mut self, id: LogicalWindowId) -> crate::Result<()> {
        self.snapshot.directory.set_open(id, false)?;
        self.save();
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn save_geometry(&mut self, id: LogicalWindowId, geometry: Geometry) {
        if geometry.valid() {
            self.snapshot.geometries.insert(id, geometry);
            self.save();
        }
    }

    #[cfg(test)]
    pub(crate) fn reconcile_snapshot(
        &mut self,
        route: SessionRoute,
        keeper: Keeper,
        workspaces: &[Workspace],
    ) -> crate::Result<()> {
        let main = self.snapshot.directory.main_id();
        self.reconcile_snapshot_for(main, route, keeper, workspaces)?;
        Ok(())
    }

    pub(crate) fn reconcile_snapshot_for(
        &mut self,
        id: LogicalWindowId,
        route: SessionRoute,
        keeper: Keeper,
        workspaces: &[Workspace],
    ) -> crate::Result<()> {
        if self.snapshot.directory.window(id).is_none() {
            return Err(crate::window_ownership::Error::WindowUnavailable.into());
        }
        if workspaces.len() > MAX_OWNERS {
            return Err(crate::Error::InvalidWindowState);
        }
        let mut directory = self.snapshot.directory.clone();
        let owners = directory.owner_entries().count();
        let mut changed = directory.add_route(id, route.clone())?;
        changed |= directory.reconcile_snapshot(route, keeper, workspaces)?;
        if directory.owner_entries().count() > MAX_OWNERS {
            return Err(crate::Error::InvalidWindowState);
        }
        let ownership_changed = owners != directory.owner_entries().count();
        changed |= ownership_changed;
        if changed {
            self.snapshot.directory = directory;
            if ownership_changed {
                self.space_revision = self.space_revision.saturating_add(1);
            }
            self.save();
        }
        Ok(())
    }

    pub(crate) fn register_route(
        &mut self,
        id: LogicalWindowId,
        route: SessionRoute,
    ) -> crate::Result<()> {
        if self.snapshot.directory.add_route(id, route)? {
            self.save();
        }
        Ok(())
    }

    pub(crate) fn move_group(
        &mut self,
        group: &crate::window_ownership::SpaceGroup,
        destination: LogicalWindowId,
        destination_routes: &[SessionRoute],
    ) -> crate::Result<()> {
        if self.snapshot.directory.group_owner(group)? == destination {
            return Ok(());
        }
        let route = group.primary().route.clone();
        let mut directory = self.snapshot.directory.clone();
        let target = directory
            .window(destination)
            .ok_or(crate::window_ownership::Error::WindowUnavailable)?;
        if (target.open || !target.main) && !destination_routes.contains(&route) {
            return Err(crate::window_ownership::Error::UnsupportedRoute.into());
        }
        if !target.routes.contains(&route) {
            directory.add_route(destination, route)?;
        }
        directory.move_group(group, destination)?;
        self.snapshot.directory = directory;
        self.space_revision = self.space_revision.saturating_add(1);
        self.save();
        Ok(())
    }

    pub(crate) fn claim_created_space(
        &mut self,
        destination: LogicalWindowId,
        key: &SpaceKey,
    ) -> crate::Result<bool> {
        let previous_owner = self.snapshot.directory.owner(key);
        let mut directory = self.snapshot.directory.clone();
        let changed = directory.claim_created_space(key, destination)?;
        if !changed {
            return Ok(false);
        }
        if directory.owner_entries().count() > MAX_OWNERS {
            return Err(crate::Error::InvalidWindowState);
        }
        let ownership_changed = previous_owner != directory.owner(key);
        self.snapshot.directory = directory;
        if ownership_changed {
            self.space_revision = self.space_revision.saturating_add(1);
        }
        self.save();
        Ok(true)
    }

    pub(crate) fn destroy_auxiliary(
        &mut self,
        id: LogicalWindowId,
    ) -> crate::Result<Vec<SpaceKey>> {
        let moved = self.snapshot.directory.destroy_auxiliary(id)?;
        self.live.retain(|(_, logical_id, _)| *logical_id != id);
        self.live_titles.remove(&id);
        self.snapshot.geometries.remove(&id);
        if !moved.is_empty() {
            self.space_revision = self.space_revision.saturating_add(1);
        }
        self.save();
        Ok(moved)
    }

    pub(crate) fn set_selected(
        &mut self,
        id: LogicalWindowId,
        selected: Option<SpaceKey>,
    ) -> crate::Result<()> {
        self.snapshot.directory.set_selected(id, selected)?;
        self.save();
        Ok(())
    }

    pub(crate) fn logical_id_for(&self, window: WindowId) -> Option<LogicalWindowId> {
        self.live
            .iter()
            .find(|(id, _, _)| *id == window)
            .map(|(_, logical_id, _)| *logical_id)
    }

    pub(crate) fn runtime_id_for(&self, logical_id: LogicalWindowId) -> Option<WindowId> {
        self.live
            .iter()
            .find(|(_, candidate, _)| *candidate == logical_id)
            .map(|(window, _, _)| *window)
    }

    pub(crate) fn set_live_title(&mut self, window: WindowId, title: String) {
        if let Some(logical_id) = self.logical_id_for(window) {
            self.live_titles.insert(logical_id, title);
        }
    }

    pub(crate) fn live_title(&self, logical_id: LogicalWindowId) -> Option<&str> {
        self.live_titles.get(&logical_id).map(String::as_str)
    }

    pub(crate) fn record(&self, id: LogicalWindowId) -> Option<&WindowRecord> {
        self.snapshot.directory.window(id)
    }

    pub(crate) fn records(&self) -> &[WindowRecord] {
        self.snapshot.directory.records()
    }

    pub(crate) fn geometry(&self, id: LogicalWindowId) -> Option<Geometry> {
        self.snapshot.geometries.get(&id).copied()
    }

    pub(crate) fn owner(&self, key: &SpaceKey) -> Option<LogicalWindowId> {
        self.snapshot.directory.owner(key)
    }

    pub(crate) fn owns_group(
        &self,
        group: &crate::window_ownership::SpaceGroup,
        id: LogicalWindowId,
    ) -> bool {
        self.snapshot
            .directory
            .group_owner(group)
            .is_ok_and(|owner| owner == id)
    }

    pub(crate) fn owned_spaces(&self, id: LogicalWindowId) -> HashSet<SpaceKey> {
        self.snapshot
            .directory
            .owner_entries()
            .filter_map(|(space, owner)| (owner == id).then(|| space.clone()))
            .collect()
    }

    pub(crate) fn owned_space_count(&self, id: LogicalWindowId) -> usize {
        self.snapshot
            .directory
            .owner_entries()
            .filter(|(_, owner)| *owner == id)
            .count()
    }

    pub(crate) fn space_revision(&self) -> u64 {
        self.space_revision
    }

    pub(crate) fn set_custom_title(&mut self, id: LogicalWindowId, title: Option<String>) -> bool {
        let Some(changed) = self.snapshot.directory.set_custom_title(id, title) else {
            return false;
        };
        if changed {
            self.save();
        }
        true
    }

    pub(crate) fn flush(&self) {
        self.save();
    }

    pub(crate) fn observe<T: 'static>(window: &mut Window, cx: &mut Context<T>) {
        let id = window.window_handle().window_id();
        if !cx.has_global::<Self>() {
            return;
        }
        let geometry = Geometry::from_window(window, cx);
        {
            let state = cx.global_mut::<Self>();
            let Some(logical_id) = state.pending.take() else {
                tracing::warn!("Opened native window without a logical window record");
                return;
            };
            state.live.push((id, logical_id, geometry));
            state
                .live_titles
                .insert(logical_id, crate::WINDOW_TITLE.to_owned());
            state.snapshot.geometries.insert(logical_id, geometry);
            state.save();
        }
        cx.observe_window_bounds(window, move |_, window, cx| {
            let geometry = Geometry::from_window(window, cx);
            cx.global_mut::<Self>().update(id, geometry);
        })
        .detach();
        cx.on_release(move |_, cx| {
            cx.global_mut::<Self>().closed(id);
        })
        .detach();
    }
}

#[cfg(test)]
mod tests;
