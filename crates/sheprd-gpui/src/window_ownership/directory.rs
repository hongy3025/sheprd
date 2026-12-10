use super::{Error, SessionRoute, SpaceGroup, SpaceKey};
use sheprd_session::{Keeper, Workspace};
use std::collections::{HashMap, HashSet};

const MAIN_WINDOW_ID: u64 = 1;
pub(crate) const MAX_CUSTOM_TITLE_BYTES: usize = 256;
pub(crate) const MAX_WINDOWS: usize = 64;

pub(crate) fn clean_title(value: &str) -> Option<String> {
    if value.chars().any(char::is_control) {
        return None;
    }
    let title = value.trim();
    (!title.is_empty() && title.len() <= MAX_CUSTOM_TITLE_BYTES).then(|| title.to_owned())
}

/// Persistent identity for one logical Sheprd window.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
#[serde(transparent)]
pub(crate) struct LogicalWindowId(u64);

impl LogicalWindowId {
    pub(crate) fn from_u64(value: u64) -> Option<Self> {
        (value != 0).then_some(Self(value))
    }

    pub(crate) fn as_u64(self) -> u64 {
        self.0
    }
}

impl std::fmt::Display for LogicalWindowId {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}", self.0)
    }
}

/// Persisted properties of a logical window; GPUI's native ID is not stored.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct WindowRecord {
    pub(crate) id: LogicalWindowId,
    pub(crate) main: bool,
    pub(crate) open: bool,
    pub(crate) routes: Vec<SessionRoute>,
    pub(crate) selected: Option<SpaceKey>,
    pub(crate) custom_title: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct ParentMembership {
    primary: SpaceKey,
    worktree_key: String,
}

#[derive(Clone, Debug)]
pub(crate) struct WindowDirectory {
    windows: Vec<WindowRecord>,
    owners: HashMap<SpaceKey, LogicalWindowId>,
    parents: HashMap<SpaceKey, ParentMembership>,
    next_id: u64,
}

impl WindowDirectory {
    pub(crate) fn new() -> Self {
        Self {
            windows: vec![WindowRecord {
                id: LogicalWindowId(MAIN_WINDOW_ID),
                main: true,
                open: true,
                routes: Vec::new(),
                selected: None,
                custom_title: None,
            }],
            owners: HashMap::new(),
            parents: HashMap::new(),
            next_id: MAIN_WINDOW_ID + 1,
        }
    }

    pub(crate) fn main_id(&self) -> LogicalWindowId {
        LogicalWindowId(MAIN_WINDOW_ID)
    }

    pub(crate) fn window(&self, id: LogicalWindowId) -> Option<&WindowRecord> {
        self.windows.iter().find(|record| record.id == id)
    }

    pub(crate) fn records(&self) -> &[WindowRecord] {
        &self.windows
    }

    pub(crate) fn add_route(
        &mut self,
        id: LogicalWindowId,
        route: SessionRoute,
    ) -> Result<bool, Error> {
        let record = self
            .windows
            .iter_mut()
            .find(|record| record.id == id)
            .ok_or(Error::WindowUnavailable)?;
        if record.routes.contains(&route) {
            return Ok(false);
        }
        record.routes.push(route);
        Ok(true)
    }

    pub(crate) fn next_id(&self) -> u64 {
        self.next_id
    }

    pub(crate) fn owner_entries(&self) -> impl Iterator<Item = (&SpaceKey, LogicalWindowId)> + '_ {
        self.owners.iter().map(|(space, window)| (space, *window))
    }

    pub(crate) fn owners_differ(&self, other: &Self) -> bool {
        self.owners != other.owners
    }

    pub(crate) fn owned_spaces(&self) -> impl Iterator<Item = &SpaceKey> {
        self.owners.keys()
    }

    pub(crate) fn owner(&self, key: &SpaceKey) -> Option<LogicalWindowId> {
        self.owners.get(key).copied()
    }

    pub(crate) fn parent(&self, child: &SpaceKey) -> Option<(&SpaceKey, &str)> {
        self.parents
            .get(child)
            .map(|membership| (&membership.primary, membership.worktree_key.as_str()))
    }

    fn group_members(&self, group: &SpaceGroup) -> Result<Vec<SpaceKey>, Error> {
        let primary = group.primary();
        if !primary.is_valid()
            || group.worktree_key().is_some_and(str::is_empty)
            || (group.worktree_key().is_none() && !group.children().is_empty())
        {
            return Err(Error::InvalidSpaceGroup);
        }

        let mut keys = Vec::with_capacity(group.children().len() + 1);
        keys.push(primary.clone());
        keys.extend(group.children().iter().cloned());
        let mut unique = HashSet::with_capacity(keys.len());
        for child in group.children() {
            if !child.is_valid()
                || child.route != primary.route
                || child.keeper != primary.keeper
                || !unique.insert(child.clone())
            {
                return Err(Error::InvalidSpaceGroup);
            }
            if self.parents.get(child).is_some_and(|membership| {
                membership.primary != *primary
                    || Some(membership.worktree_key.as_str()) != group.worktree_key()
            }) {
                return Err(Error::OwnershipConflict);
            }
        }
        if !unique.insert(primary.clone()) {
            return Err(Error::InvalidSpaceGroup);
        }
        if let Some(worktree_key) = group.worktree_key() {
            for (child, membership) in &self.parents {
                if membership.primary == *primary
                    && membership.worktree_key == worktree_key
                    && unique.insert(child.clone())
                {
                    keys.push(child.clone());
                }
            }
        }
        keys[1..].sort_unstable();
        Ok(keys)
    }

    pub(crate) fn group_owner(&self, group: &SpaceGroup) -> Result<LogicalWindowId, Error> {
        let primary = group.primary();
        if !primary.is_valid()
            || group.worktree_key().is_some_and(str::is_empty)
            || (group.worktree_key().is_none() && !group.children().is_empty())
        {
            return Err(Error::InvalidSpaceGroup);
        }
        let owner = self
            .owners
            .get(primary)
            .copied()
            .ok_or(Error::MissingOwner)?;
        for child in group.children() {
            if !child.is_valid()
                || child == primary
                || child.route != primary.route
                || child.keeper != primary.keeper
            {
                return Err(Error::InvalidSpaceGroup);
            }
            if self.parents.get(child).is_some_and(|membership| {
                membership.primary != *primary
                    || Some(membership.worktree_key.as_str()) != group.worktree_key()
            }) {
                return Err(Error::OwnershipConflict);
            }
            let child_owner = self.owners.get(child).copied().ok_or(Error::MissingOwner)?;
            if owner != child_owner {
                return Err(Error::OwnershipConflict);
            }
        }
        if let Some(worktree_key) = group.worktree_key() {
            for (child, membership) in &self.parents {
                if membership.primary == *primary && membership.worktree_key == worktree_key {
                    let child_owner = self.owners.get(child).copied().ok_or(Error::MissingOwner)?;
                    if child_owner != owner {
                        return Err(Error::OwnershipConflict);
                    }
                }
            }
        }
        Ok(owner)
    }

    pub(crate) fn from_persisted(
        windows: Vec<WindowRecord>,
        owners: Vec<(SpaceKey, LogicalWindowId, Option<(SpaceKey, String)>)>,
        next_id: u64,
    ) -> Option<Self> {
        let mut ids = HashSet::with_capacity(windows.len());
        let mut main = None;
        let mut max_id = 0;
        for record in &windows {
            if record.id.0 == 0
                || !ids.insert(record.id)
                || record.main != (record.id.0 == MAIN_WINDOW_ID)
                || record.custom_title.as_ref().is_some_and(|title| {
                    title.len() > MAX_CUSTOM_TITLE_BYTES || title.chars().any(char::is_control)
                })
            {
                return None;
            }
            if record.main && main.replace(record.id).is_some() {
                return None;
            }
            let mut routes = HashSet::with_capacity(record.routes.len());
            if record
                .routes
                .iter()
                .any(|route| !route.is_valid() || !routes.insert(route))
                || record
                    .selected
                    .as_ref()
                    .is_some_and(|selected| !selected.is_valid())
            {
                return None;
            }
            max_id = max_id.max(record.id.0);
        }
        if windows.is_empty() || main != Some(LogicalWindowId(MAIN_WINDOW_ID)) || next_id <= max_id
        {
            return None;
        }

        let mut owner_map = HashMap::with_capacity(owners.len());
        let mut parent_entries = Vec::new();
        for (space, window, parent) in owners {
            if !space.is_valid() || !ids.contains(&window) {
                return None;
            }
            let record = windows.iter().find(|record| record.id == window)?;
            if !record.routes.contains(&space.route) || owner_map.contains_key(&space) {
                return None;
            }
            owner_map.insert(space.clone(), window);
            if let Some(parent) = parent {
                parent_entries.push((space, window, parent));
            }
        }
        let mut parents = HashMap::with_capacity(parent_entries.len());
        for (child, owner, (primary, worktree_key)) in parent_entries {
            if !primary.is_valid()
                || child == primary
                || child.route != primary.route
                || child.keeper != primary.keeper
                || worktree_key.is_empty()
                || owner_map.get(&primary) != Some(&owner)
                || parents
                    .insert(
                        child,
                        ParentMembership {
                            primary,
                            worktree_key,
                        },
                    )
                    .is_some()
            {
                return None;
            }
        }
        if parents
            .values()
            .any(|membership| parents.contains_key(&membership.primary))
        {
            return None;
        }
        if windows.iter().any(|record| {
            record.selected.as_ref().is_some_and(|space| {
                owner_map.get(space) != Some(&record.id) || !record.routes.contains(&space.route)
            })
        }) {
            return None;
        }

        Some(Self {
            windows,
            owners: owner_map,
            parents,
            next_id,
        })
    }

    pub(crate) fn set_open(&mut self, id: LogicalWindowId, open: bool) -> Result<(), Error> {
        let record = self
            .windows
            .iter_mut()
            .find(|record| record.id == id)
            .ok_or(Error::WindowUnavailable)?;
        record.open = open;
        Ok(())
    }

    pub(crate) fn set_selected(
        &mut self,
        id: LogicalWindowId,
        selected: Option<SpaceKey>,
    ) -> Result<(), Error> {
        if selected
            .as_ref()
            .is_some_and(|space| self.owners.get(space) != Some(&id))
        {
            return Err(Error::WorkspaceUnavailable);
        }
        let record = self
            .windows
            .iter_mut()
            .find(|record| record.id == id)
            .ok_or(Error::WindowUnavailable)?;
        record.selected = selected;
        Ok(())
    }

    pub(crate) fn set_custom_title(
        &mut self,
        id: LogicalWindowId,
        title: Option<String>,
    ) -> Option<bool> {
        if title.as_ref().is_some_and(|title| {
            title.len() > MAX_CUSTOM_TITLE_BYTES || title.chars().any(char::is_control)
        }) {
            return None;
        }
        let record = self.windows.iter_mut().find(|record| record.id == id)?;
        let changed = record.custom_title != title;
        record.custom_title = title;
        Some(changed)
    }

    pub(crate) fn ensure_main_open(&mut self) {
        if let Some(main) = self.windows.iter_mut().find(|record| record.main) {
            main.open = true;
        }
    }

    pub(crate) fn create_empty_auxiliary(&mut self) -> Result<LogicalWindowId, Error> {
        self.create_auxiliary_with_routes(Vec::new())
    }

    #[cfg(test)]
    pub(crate) fn create_auxiliary(
        &mut self,
        route: SessionRoute,
    ) -> Result<LogicalWindowId, Error> {
        self.create_auxiliary_with_routes(vec![route])
    }

    fn create_auxiliary_with_routes(
        &mut self,
        routes: Vec<SessionRoute>,
    ) -> Result<LogicalWindowId, Error> {
        if self.windows.len() >= MAX_WINDOWS {
            return Err(Error::WindowLimit);
        }
        let id = LogicalWindowId(self.next_id);
        let next_id = self
            .next_id
            .checked_add(1)
            .ok_or(Error::WindowIdExhausted)?;
        self.windows.push(WindowRecord {
            id,
            main: false,
            open: true,
            routes,
            selected: None,
            custom_title: None,
        });
        self.next_id = next_id;
        Ok(id)
    }

    /// Move a whole prevalidated group only after every owner and destination
    /// check succeeds.
    pub(crate) fn move_group(
        &mut self,
        group: &SpaceGroup,
        destination: LogicalWindowId,
    ) -> Result<(), Error> {
        let source = self.group_owner(group)?;
        let keys = self.group_members(group)?;
        let target = self.window(destination).ok_or(Error::WindowUnavailable)?;
        if !target.main && keys.iter().any(|key| !target.routes.contains(&key.route)) {
            return Err(Error::UnsupportedRoute);
        }
        if source == destination {
            return Ok(());
        }
        for key in &keys {
            self.owners.insert(key.clone(), destination);
        }
        if let Some(record) = self.windows.iter_mut().find(|record| record.id == source)
            && record
                .selected
                .as_ref()
                .is_some_and(|selected| keys.contains(selected))
        {
            record.selected = None;
        }
        if let Some(record) = self
            .windows
            .iter_mut()
            .find(|record| record.id == destination)
        {
            record.selected = Some(group.primary().clone());
        }
        Ok(())
    }

    /// Assign a newly created primary Space and any already-known children to
    /// its creating window. Snapshot discovery still defaults to main.
    pub(crate) fn claim_created_space(
        &mut self,
        key: &SpaceKey,
        destination: LogicalWindowId,
    ) -> Result<bool, Error> {
        let main = self.main_id();
        let owner = self.owners.get(key).copied();
        let source = owner.unwrap_or(main);
        if self.window(destination).is_none() {
            return Err(Error::WindowUnavailable);
        }
        if self.parents.contains_key(key) {
            return Err(Error::LinkedSpaceCannotMove);
        }
        if owner == Some(destination) {
            return Ok(false);
        }
        if source != main {
            return Err(Error::OwnershipConflict);
        }
        for (child, membership) in &self.parents {
            if membership.primary == *key && self.owners.get(child) != Some(&source) {
                return Err(Error::OwnershipConflict);
            }
        }
        let destination_needs_route = self
            .window(destination)
            .is_some_and(|window| !window.routes.contains(&key.route));
        if destination_needs_route {
            self.add_route(destination, key.route.clone())?;
        }
        self.owners.insert(key.clone(), destination);
        for (child, membership) in &self.parents {
            if membership.primary == *key {
                self.owners.insert(child.clone(), destination);
            }
        }
        let source_selected = self
            .window(source)
            .and_then(|window| window.selected.as_ref())
            .is_some_and(|selected| {
                selected == key
                    || self
                        .parents
                        .get(selected)
                        .is_some_and(|membership| membership.primary == *key)
            });
        if source_selected
            && let Some(record) = self.windows.iter_mut().find(|record| record.id == source)
        {
            record.selected = None;
        }
        if let Some(record) = self
            .windows
            .iter_mut()
            .find(|record| record.id == destination)
        {
            record.selected = Some(key.clone());
        }
        Ok(true)
    }

    /// Return every Space to main before removing an auxiliary record.
    pub(crate) fn destroy_auxiliary(
        &mut self,
        id: LogicalWindowId,
    ) -> Result<Vec<SpaceKey>, Error> {
        let index = self
            .windows
            .iter()
            .position(|record| record.id == id)
            .ok_or(Error::WindowUnavailable)?;
        if self.windows[index].main {
            return Err(Error::MainWindow);
        }
        let main = self.main_id();
        let main_index = self
            .windows
            .iter()
            .position(|record| record.id == main)
            .ok_or(Error::WindowUnavailable)?;
        let mut moved: Vec<SpaceKey> = self
            .owners
            .iter()
            .filter_map(|(key, owner)| (*owner == id).then_some(key.clone()))
            .collect();
        moved.sort();
        for key in &moved {
            self.owners.insert(key.clone(), main);
        }
        let selected = self.windows[index]
            .selected
            .as_ref()
            .filter(|space| moved.contains(space))
            .cloned();
        let routes = self.windows[index].routes.clone();
        let main_record = &mut self.windows[main_index];
        for route in routes
            .into_iter()
            .chain(moved.iter().map(|key| key.route.clone()))
        {
            if !main_record.routes.contains(&route) {
                main_record.routes.push(route);
            }
        }
        if let Some(selected) = selected {
            main_record.selected = Some(selected);
        }
        self.windows.remove(index);
        Ok(moved)
    }

    /// Add newly observed Spaces to main; a missing snapshot never removes
    /// owners, and a new linked child inherits its unique primary's owner.
    /// Returns whether ownership, route, or parent metadata changed.
    pub(crate) fn reconcile_snapshot(
        &mut self,
        route: SessionRoute,
        keeper: Keeper,
        workspaces: &[Workspace],
    ) -> Result<bool, Error> {
        if route.keeper() != keeper {
            return Err(Error::KeeperMismatch);
        }
        let mut keys = Vec::with_capacity(workspaces.len());
        let mut unique = HashSet::with_capacity(workspaces.len());
        for workspace in workspaces {
            if workspace.keeper != keeper {
                return Err(Error::KeeperMismatch);
            }
            let key = SpaceKey::new(route.clone(), keeper, workspace.id.clone())?;
            if !unique.insert(key.clone()) {
                return Err(Error::DuplicateWorkspace);
            }
            keys.push(key);
        }

        let mut primary_by_worktree = HashMap::new();
        for (index, workspace) in workspaces.iter().enumerate() {
            if let Some(worktree) = workspace.worktree.as_ref()
                && !worktree.linked
                && !worktree.key.is_empty()
            {
                let entry = primary_by_worktree
                    .entry(worktree.key.as_str())
                    .or_insert(Some(index));
                if entry.is_some() && *entry != Some(index) {
                    *entry = None;
                }
            }
        }
        let mut current_primary_worktrees = HashMap::with_capacity(workspaces.len());
        for (index, workspace) in workspaces.iter().enumerate() {
            if !workspace
                .worktree
                .as_ref()
                .is_some_and(|worktree| worktree.linked)
            {
                let worktree_key = workspace
                    .worktree
                    .as_ref()
                    .filter(|worktree| !worktree.key.is_empty())
                    .map(|worktree| worktree.key.as_str());
                current_primary_worktrees.insert(keys[index].clone(), worktree_key);
            }
        }

        let main = self.main_id();
        let mut additions = Vec::new();
        for (index, workspace) in workspaces.iter().enumerate() {
            let linked = workspace
                .worktree
                .as_ref()
                .is_some_and(|worktree| worktree.linked);
            if linked || self.owners.contains_key(&keys[index]) {
                continue;
            }
            additions.push((keys[index].clone(), main));
        }
        let mut ownership_migrations = Vec::new();
        for (index, workspace) in workspaces.iter().enumerate() {
            let Some(worktree) = workspace
                .worktree
                .as_ref()
                .filter(|worktree| worktree.linked)
            else {
                continue;
            };
            if self.owners.contains_key(&keys[index]) {
                continue;
            }
            let parent = primary_by_worktree
                .get(worktree.key.as_str())
                .and_then(|parent| *parent);
            let owner = parent.map_or(main, |parent| {
                self.owners.get(&keys[parent]).copied().unwrap_or(main)
            });
            if let Some(existing) = parent.and_then(|parent| self.owners.get(&keys[parent]))
                && *existing != owner
            {
                return Err(Error::OwnershipConflict);
            }
            additions.push((keys[index].clone(), owner));
        }
        for (index, workspace) in workspaces.iter().enumerate() {
            let Some(worktree) = workspace
                .worktree
                .as_ref()
                .filter(|worktree| worktree.linked)
            else {
                continue;
            };
            let parent = primary_by_worktree
                .get(worktree.key.as_str())
                .and_then(|parent| *parent);
            let Some(parent) = parent else {
                continue;
            };
            let parent_owner = self
                .owners
                .get(&keys[parent])
                .copied()
                .or_else(|| {
                    additions
                        .iter()
                        .find(|(key, _)| key == &keys[parent])
                        .map(|(_, owner)| *owner)
                })
                .unwrap_or(main);
            let child_owner = self
                .owners
                .get(&keys[index])
                .copied()
                .or_else(|| {
                    additions
                        .iter()
                        .find(|(key, _)| key == &keys[index])
                        .map(|(_, owner)| *owner)
                })
                .unwrap_or(parent_owner);
            if child_owner != parent_owner {
                if child_owner == main && self.owners.get(&keys[index]) == Some(&main) {
                    ownership_migrations.push((keys[index].clone(), parent_owner));
                } else {
                    return Err(Error::OwnershipConflict);
                }
            }
        }

        let mut changed = false;
        self.parents.retain(|_, membership| {
            match current_primary_worktrees.get(&membership.primary) {
                Some(Some(worktree_key)) => {
                    let keep = membership.worktree_key.as_str() == *worktree_key;
                    changed |= !keep;
                    keep
                }
                Some(None) => {
                    changed = true;
                    false
                }
                None => true,
            }
        });
        for (index, workspace) in workspaces.iter().enumerate() {
            let parent = match workspace
                .worktree
                .as_ref()
                .filter(|worktree| worktree.linked)
            {
                Some(worktree) => match primary_by_worktree.get(worktree.key.as_str()) {
                    Some(Some(parent)) => Some(ParentMembership {
                        primary: keys[*parent].clone(),
                        worktree_key: worktree.key.clone(),
                    }),
                    Some(None) => None,
                    None => self
                        .parents
                        .get(&keys[index])
                        .filter(|parent| parent.worktree_key == worktree.key)
                        .cloned(),
                },
                None => None,
            };
            match parent {
                Some(parent) if self.parents.get(&keys[index]) != Some(&parent) => {
                    self.parents.insert(keys[index].clone(), parent);
                    changed = true;
                }
                None if self.parents.remove(&keys[index]).is_some() => changed = true,
                _ => {}
            }
        }
        for (key, owner) in additions {
            self.owners.insert(key, owner);
            changed = true;
        }
        for (key, owner) in ownership_migrations {
            let selected = self
                .window(main)
                .and_then(|record| record.selected.as_ref())
                .is_some_and(|selected| selected == &key);
            self.owners.insert(key.clone(), owner);
            if selected {
                self.windows
                    .iter_mut()
                    .find(|record| record.id == main)
                    .expect("main window is present")
                    .selected = None;
                self.windows
                    .iter_mut()
                    .find(|record| record.id == owner)
                    .expect("owner window is present")
                    .selected = Some(key);
            }
            changed = true;
        }
        if let Some(main_record) = self.windows.iter_mut().find(|record| record.main)
            && !main_record.routes.contains(&route)
        {
            main_record.routes.push(route);
            changed = true;
        }
        Ok(changed)
    }
}
