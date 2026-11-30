# Space Ownership Across Windows Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Give each Space one persistent logical window owner, with explicit move, close/reopen, destroy, title, focus, menu, and CLI behavior.

**Architecture:** A pure `WindowDirectory` owns stable logical IDs and `SpaceKey` assignments. `WindowState` persists that directory with geometry and Open/Closed status; GPUI `WindowId`s remain ephemeral instance handles. Views, navigation, menus, and CLI resolve through the same directory.

**Tech Stack:** Rust, pinned GPUI, AccessKit macOS adapter, serde/JSON and the existing `state_file` writer, `sheprd-control-protocol`.

**Spec:** `docs/superpowers/specs/2026-11-25-space-window-ownership-design.md`

## Global Constraints

- Do not change Herdr or herdr-core. Closing a Sheprd window must not stop daemon-owned sessions or terminals.
- `LogicalWindowId(u64)` is persistent, starts with main ID `1`, increases monotonically, and is never reused after destruction. Existing runtime `WindowInfo.id` and `--window` semantics remain unchanged.
- A `Worktree == None` workspace is a standalone primary. A linked workspace is never movable by itself. Move a keyed parent and linked children only when the relationship is unambiguous.
- Closing destroys the GPUI/native instance but retains its logical record and Spaces. Reopening creates a new native instance with the same logical ID. Destroying an auxiliary record moves all its Spaces to main.
- Herdr focus observations update only an Open owner’s selection and never activate or create a native window. Explicit Sheprd navigation may open and activate the owner.
- Keep cross-window Space dragging out of phase one; remove the existing tab tear-out path that would create a mirrored Space.
- Preserve the existing 64-window geometry bound; cap the v2 file at 2 MiB, owner records at 4,096, and custom titles at 256 UTF-8 bytes. Reject a whole invalid or oversized state, never a partial owner map.
- No unsafe accessibility workaround, disabled accessibility, or leaked native window. At the user's direction, Task 1's AccessKit compatibility work and native macOS gate are deferred; continue the other tasks without claiming macOS teardown safety. Resolve and validate this risk before claiming macOS close/recreate support.
- No Rust or Swift file over 1,000 lines. Put new tests in topic files under module `tests/` directories. No commit steps: a commit has not been requested.

## Review Focus

1. Legacy geometry arrays, malformed JSON, duplicate IDs/owners, and size limits must migrate all-or-nothing; owned by the `window_state` migration tests.
2. Equal workspace IDs on different devices, sessions, or backends must never collide; owned by route-identity and browser-scope tests.
3. `Worktree == None`, one parent with linked children, linked-only groups, and multiple parents must follow the exact move/reject rules; owned by hierarchy tests.
4. Passive Herdr focus while an owner is Open, Closed, or minimized must not activate a native window; explicit Sheprd navigation to a Closed owner must create it; owned by focus/navigation tests.
5. Closing the final instance, explicit Quit, rapid close/reopen, and delayed old-connection events must not restore the wrong Open set or route input to another owner; owned by lifecycle tests.

---

### Task 1: Fix macOS AccessKit teardown before native close work

**Status:** Deferred at the user's direction on 2026-11-25. Do not modify AccessKit or use the separate `macmini` host in this pass. This remains a known macOS close/recreate risk, not a completed compatibility fix.

**Files:**
- Create: `vendor/accesskit_macos/` from the pinned 0.26.3 crate, retaining its license and notices
- Modify: `Cargo.toml`, `Cargo.lock`, `docs/macos-window-close.md`
- Test: `vendor/accesskit_macos/tests/integration/subclassing_adapter.rs`

**Interfaces:**
- Produces a patched `accesskit_macos 0.26.x` package compatible with GPUI 0.3.10 and its AccessKit 0.24 types.
- Does not change Sheprd’s accessibility API or add an app-level close workaround.

- [ ] **Step 1: Add the upstream observer-lifetime regression tests**

Carry `observers_can_be_removed_after_dropping` and the upstream adapter reattach, ordinary teardown, activation, and pre-observed-view cases into the vendored 0.26 package. Keep the tests on AppKit’s main thread.

- [ ] **Step 2: Run the regression test on macOS before the fix**

Run: `cargo test --locked -p accesskit_macos --test integration`
Expected: the observer-drop regression reproduces the known failure on the unfixed adapter; the other cases document the supported lifecycle.

- [ ] **Step 3: Backport the upstream observer-lifetime fix to the 0.26 API**

Patch the vendored adapter implementation, add the crates.io path patch, and register the patched package so its integration test runs as part of the workspace. Do not update GPUI or Herdr as a shortcut.

- [ ] **Step 4: Re-run adapter and dependency-resolution checks**

Run: `cargo test --locked -p accesskit_macos --test integration`
Expected: all adapter integration cases pass.

Run: `cargo tree --locked -p sheprd-gpui -i accesskit_macos@0.26.3`
Expected: GPUI resolves to the local patched 0.26 package; the app’s direct 0.27 dependency remains separate.

- [ ] **Step 5: Prove native startup and repeated close on macOS**

Use a private test sandbox and explicit test daemon socket. Open, close, and recreate Sheprd windows repeatedly with accessibility enabled; verify VoiceOver queries still work and no KVO exception or leaked window occurs. Record the OS, adapter versions, and result in `docs/macos-window-close.md`. This gate is deferred per the user; proceeding to Task 4 leaves the known teardown risk unresolved. Do not claim macOS close/recreate safety until this gate passes.

### Task 2: Add the route-qualified ownership model

**Files:**
- Create: `crates/sheprd-gpui/src/window_ownership.rs`
- Create: `crates/sheprd-gpui/src/window_ownership/{directory.rs,error.rs,hierarchy.rs,identity.rs,tests.rs}`
- Create: `crates/sheprd-gpui/src/window_ownership/tests/{identity.rs,hierarchy.rs,moves.rs}`
- Modify: `crates/sheprd-gpui/src/lib.rs`, `crates/sheprd-gpui/src/error.rs`
- Modify: `crates/sheprd-gpui/src/browser/{scope.rs,store.rs,view.rs}` and `browser/view/{agent_tab.rs,requests.rs}`
- Modify: route/host scope consumers in `agent_notes.rs`, `browser/{annotate_view/delivery.rs,annotate_view/remote.rs,code_host.rs}`, `control/server/{hosts.rs,tabs/arrive.rs,work.rs,work/remote.rs}`, `core_terminals/{adopt.rs,context.rs,hosts.rs,mutes.rs,phone/workspaces.rs,recent.rs,session.rs,workspaces.rs}`, `listening_ports/render.rs`, `menu/{mute.rs,workspace/kept_worktrees.rs}`, `remote_browser/{core.rs,window.rs}`, `remote_work.rs`, `window/{links/core.rs,monitors.rs}`, and `worktree_scripts/kept.rs`
- Modify: `crates/sheprd-session/src/session.rs` to serialize the existing `Keeper` type in saved window ownership records
- Modify: `crates/sheprd-gpui/src/browser/view/tests.rs`
- Create: `crates/sheprd-gpui/src/browser/view/tests/session_scope.rs`
- Modify: `crates/sheprd-gpui/src/i18n/errors/{root.rs,tests.rs,tests/root.rs}` and localized ownership errors
- Test: `crates/sheprd-gpui/src/window_ownership/tests/`

**Interfaces:**
- `LogicalWindowId(u64)` is the persistent ID. `WindowDirectory` stores window records, `next_id`, and one owner for every `SpaceKey`.
- `SpaceKey` is `{ route: SessionRoute, keeper: Keeper, workspace_id: String }`. `SessionRoute` distinguishes resolved local Herdr client sockets, remote device/session pairs, and herdr-core hosts without storing credentials or transient connection state. Serialize the existing `Keeper` type rather than introducing a mirror backend enum.
- `WindowRecord` is `{ id: LogicalWindowId, main: bool, open: bool, routes: Vec<SessionRoute>, selected: Option<SpaceKey>, custom_title: Option<String> }`; geometry remains in the GPUI persistence layer.
- `SpaceGroup` is `{ primary: SpaceKey, children: Vec<SpaceKey> }`; the primary is separate from its children. `WindowDirectory::owner(&SpaceKey) -> Option<LogicalWindowId>`, `create_auxiliary(SessionRoute) -> Result<LogicalWindowId, Error>`, `move_group(&SpaceGroup, LogicalWindowId) -> Result<(), Error>`, and `destroy_auxiliary(LogicalWindowId) -> Result<Vec<SpaceKey>, Error>` return typed results.
- Snapshot absence preserves ownership for offline Spaces. Only explicit deletion/replacement evidence removes an owner record; route and workspace IDs are never inferred from labels.
- `window_ownership::Error` is wrapped once by the crate root `Error`.

- [ ] **Step 1: Add failing directory and hierarchy tests**

Test monotonic IDs and no reuse; standalone `Worktree == None` primary moves alone; one non-linked `Worktree.key` with linked siblings moves as a group; a linked child cannot move alone; missing or multiple parents fail without changing any owner; a temporarily absent/offline workspace retains its owner; same workspace ID on different routes/backends remains distinct.

- [ ] **Step 2: Run the focused tests**

Run: `cargo test --locked -p sheprd-gpui window_ownership::tests --lib`
Expected: FAIL because the ownership model and group resolver are not implemented.

- [ ] **Step 3: Implement `SessionRoute`, `SpaceKey`, `SpaceGroup`, and `WindowDirectory`**

Normalize `ConnectTarget::Local` to the resolved client socket before persisting identity. Reuse `sheprd_session::Workspace.worktree` (`key` / `linked`) for hierarchy; never infer membership from UI indentation. Keep `SpaceGroup` fields private and expose read-only accessors so callers cannot construct an arbitrary partial group. Validate the full group before applying one atomic owner-map update.

- [ ] **Step 4: Route browser state through the same identity**

Use `browser::view::workspace_scope(endpoint, keeper)` to build route- and backend-qualified browser scopes; keep `scope(endpoint)` as the existing Herdr-1 default and use `core_scope(endpoint)` for app-managed herdr-core workspaces. `CoreLocal` records the resolved client socket path so existing local `Scope::as_str()` values used by saved core workspaces remain identifiable. Preserve base host identity separately: `core_terminals::Host` remains one core per host, and `tab list` continues to report the host rather than the session key. Migrate legacy local scopes from their socket path. Add a migration helper for endpoint-only scope values that maps only when the complete logical-window route set identifies exactly one route; otherwise retain the old value as an isolated legacy entry and never fan it out. Run persisted-store migration after Task 3 has loaded all logical-window records, not while one window's endpoint catalog is still arriving. Do not overwrite a destination scope that already has data.

- [ ] **Step 5: Re-run ownership and browser-scope tests**

Run: `cargo test --locked -p sheprd-gpui window_ownership::tests --lib`
Run: `cargo test --locked -p sheprd-gpui browser::view --lib`
Expected: all hierarchy, collision, migration, and move-atomicity tests pass.

### Task 3: Persist logical records and migrate geometry-only state

**Files:**
- Modify: `crates/sheprd-gpui/src/window_state.rs`
- Modify: `crates/sheprd-gpui/src/state_file.rs`, `crates/sheprd-gpui/src/window_ownership/directory.rs`
- Modify: `crates/sheprd-gpui/src/app/stores.rs`, `crates/sheprd-gpui/src/app.rs`
- Modify: `crates/sheprd-gpui/src/browser/store.rs`, `crates/sheprd-gpui/src/browser/layouts.rs`
- Create: `crates/sheprd-gpui/src/window_state/tests.rs`
- Create: `crates/sheprd-gpui/src/window_state/tests/{migration.rs,limits.rs,startup.rs}`
- Test: `crates/sheprd-gpui/src/window_state/tests/`

**Interfaces:**
- `WindowState::startup_records() -> Vec<(WindowRecord, Option<Geometry>)>` returns only records to materialize.
- `WindowState::mark_open(&mut self, LogicalWindowId) -> Result<(), Error>`, `mark_closed(&mut self, LogicalWindowId) -> Result<(), Error>`, `save_geometry(&mut self, LogicalWindowId, Geometry)`, `reconcile_snapshot(&mut self, &SessionRoute, Keeper, &[Workspace]) -> Result<(), Error>`, and `flush(&mut self)` update the single persisted snapshot through the existing asynchronous `state_file::Writer`.
- The file remains `preferences::state_dir()/window-state.json`; the new object has an explicit schema version, `next_id`, window records, and owner records.

- [ ] **Step 1: Add failing migration and persistence tests**

Test v1 geometry-array migration (first record becomes main; remaining windows are empty Open auxiliaries; newly discovered Spaces default to main), v2 Open/Closed restoration, no-Open fallback to main, explicit Quit retaining Open records, final-close persistence, duplicate IDs/owners, invalid associations, oversized input rejection, and invoking browser/layout legacy-scope migration with all restored routes before browser snapshots are created.

- [ ] **Step 2: Run the focused state tests**

Run: `cargo test --locked -p sheprd-gpui window_state::tests --lib`
Expected: FAIL on the v1/v2 state shapes and Open/Closed semantics.

- [ ] **Step 3: Implement bounded v2 state and migration**

Keep `MAX_WINDOWS = 64`; cap ownership entries at 4,096 and serialized state at 2 MiB. Validate the whole snapshot before accepting it. Use the existing background writer; persist Closed status before the final-window quit path. Move test bodies out of `window_state.rs` into the module test files.

- [ ] **Step 4: Restore only Open records at startup**

Replace `Stores::window_count()` and geometry-only repeated window creation in `app.rs` with `startup_records()`. Materialize only Open records in stable order, restore geometry, and associate each runtime window ID with its logical record; retain each record's route, selected Space, and title for the record-aware construction and focus work in Tasks 4–6. Leave Closed auxiliaries uninstantiated. If no record is Open, open main. Preserve explicit-socket isolation.

- [ ] **Step 5: Re-run the state tests**

Run: `cargo test --locked -p sheprd-gpui window_state::tests --lib`
Expected: migration, bounds, flush, and startup assertions pass.

### Task 4: Implement native instance close, reopen, and title state

**Files:**
- Modify: `crates/sheprd-gpui/src/app.rs`, `crates/sheprd-gpui/src/window/construct.rs`
- Modify: `crates/sheprd-gpui/src/window/{lifecycle.rs,commands.rs,main_window.rs}`
- Modify: `crates/sheprd-gpui/src/window/tests.rs`
- Modify: `crates/sheprd-gpui/src/titlebar.rs`
- Create: `crates/sheprd-gpui/src/window/ownership.rs`
- Create: `crates/sheprd-gpui/src/window/tests/ownership_lifecycle.rs`
- Test: `crates/sheprd-gpui/src/window/tests/ownership_lifecycle.rs`

**Interfaces:**
- `open_window_record(WindowRecord, Option<Geometry>, &mut App) -> Result<WindowId>` creates a fresh GPUI instance for a logical record.
- `close_window_record(LogicalWindowId, WindowId, &mut App) -> Result<()>` persists Closed before removing the native instance.
- `reopen_window_record(LogicalWindowId, &mut App) -> Result<WindowId>` reuses the logical ID and stored route, geometry, selected Space, and title.

- [ ] **Step 1: Add failing headless lifecycle tests**

Assert that close removes the GPUI instance but keeps its logical record and Space owners; reopen uses the same `LogicalWindowId` and a different runtime `WindowId`; Closed records are not restored on startup; final close persists Closed before app quit; explicit Quit preserves Open records; pending undo-close work is canceled; delayed old-connection events cannot affect a reopened instance; daemon sessions are untouched.

- [ ] **Step 2: Run the focused lifecycle tests**

Run: `cargo test --locked -p sheprd-gpui window::tests::ownership_lifecycle --lib`
Expected: FAIL because instance lifecycle is not connected to logical records.

- [ ] **Step 3: Route every close source through one lifecycle path**

Update the command and titlebar close handlers, native close callback, and final-window callback. Persist status and geometry before GPUI releases the entity; cancel pending undo-close work and fence the detached connection so delayed events cannot affect a reopened instance. Keep the existing final-window quit behavior and leave daemon processes alone.

- [ ] **Step 4: Restore custom title precedence**

Update `window/lifecycle.rs` so a saved custom title overrides the dynamic daemon title; reset removes the override and restores dynamic title behavior. Reopened instances receive the same title.

- [ ] **Step 5: Remove the mirror-only tab tear-out path**

Remove the cross-window `window/tab_tear.rs` behavior and its mirror-specific expectations. Keep ordinary in-window tab ordering and editor-group drag unchanged; do not add cross-window Space dragging.

- [ ] **Step 6: Re-run lifecycle tests**

Run: `cargo test --locked -p sheprd-gpui window::tests::ownership_lifecycle --lib`
Expected: close, reopen, final close, and title assertions pass.

### Task 5: Filter Space views by owner and implement atomic Move to Window

**Files:**
- Modify: `crates/sheprd-gpui/src/sidebar/{workspaces.rs,render.rs}`
- Modify: `crates/sheprd-gpui/src/core_terminals/workspaces.rs`
- Modify: `crates/sheprd-gpui/src/window.rs`, `crates/sheprd-gpui/src/window/commands.rs`
- Modify: `crates/sheprd-gpui/src/menu/{page.rs,workspace.rs}`
- Modify: `crates/sheprd-gpui/src/menu/workspace_tests.rs`
- Create: `crates/sheprd-gpui/src/menu/workspace/move_to_window.rs`
- Create: `crates/sheprd-gpui/src/window/tests/space_ownership.rs`
- Create: `crates/sheprd-gpui/src/menu/workspace_tests/move_to_window.rs`
- Test: the two new topic test files

**Interfaces:**
- Snapshot reconciliation assigns an unseen standalone primary to main and linked children to the unique primary’s owner.
- `WindowDirectory::move_group(&SpaceGroup, LogicalWindowId)` is the sole ownership mutation used by the UI and CLI.
- `destroy_window_record(LogicalWindowId, &mut App) -> Result<()>` returns all auxiliary-owned Spaces to main before removing the record or any Open native instance.
- A Closed destination accepts ownership and stores the moved primary as its selected Space without creating a GPUI instance. An Open destination selects the moved primary. If the source selection moved, it selects its next owned primary or shows the empty state; native focus remains in the source window.
- Main can receive every valid route in the process even when it did not start on that route. Other destinations accept a route only if Sheprd can legally connect to it; a not-yet-connected but connectable route may wait for its snapshot, while explicit-socket isolation rejects out-of-scope routes.
- Before changing ownership, hand off the latest persisted Space-level tab, pane, editor-group, selected-tab, browser, and chat state through the route-qualified shared stores. A target’s older snapshot must not overwrite the source’s newer state; daemon-owned process and pane identities remain unchanged.
- Ownership changes revoke the old instance’s rendering, input, resize, and surface authority. Re-enable only after the destination has the matching route, boot, and projection; delayed callbacks from the old instance cannot restore authority.

- [ ] **Step 1: Add failing projection and move-menu tests**

Test empty new windows; owner-only workspace, agent, status, terminal, chat, and browser projections; Move to Window shown only on a primary; destination lists containing Open and Closed logical windows; no instance creation for a Closed target; route-capability rejection; atomic movement of all linked children including offline members; latest layout/tab-state handoff without stale target overwrite; old-surface input/render rejection; and rejection of linked/multi-primary groups.

- [ ] **Step 2: Run the focused tests**

Run: `cargo test --locked -p sheprd-gpui space_ownership --lib`
Expected: FAIL because windows still project the whole mirrored snapshot and the move action is absent.

- [ ] **Step 3: Apply owner-filtered projections**

Filter every derived Space view—including Herdr and herdr-core workspaces, agents, status, terminals, chats, browser pages, titles, and command targets—through `WindowDirectory` before rendering, selecting, or accepting input. Keep unowned/unknown snapshot rows out of every auxiliary window until reconciliation assigns an owner. Preserve raw protocol snapshots and existing boot/revision fences.

- [ ] **Step 4: Implement the primary context action**

Add a localized Move to Window submenu to primary workspace context menus. Resolve the full group from the complete route-qualified snapshot, validate every member and destination capability, persist the latest shared Space-level state, then commit one directory update. Do not add drag handlers or call daemon workspace-reorder operations.

- [ ] **Step 5: Implement auxiliary destroy ownership return**

Before removing an auxiliary record, return all of its primary and child Space owners to main in one validated update. Refuse main destruction and retain the record if validation fails.

- [ ] **Step 6: Re-run projection and move tests**

Run: `cargo test --locked -p sheprd-gpui space_ownership --lib`
Expected: only the owning window shows moved Spaces; destroy returns the complete group to main.

### Task 6: Separate passive focus following from explicit owner activation

**Files:**
- Modify: `crates/sheprd-gpui/src/endpoint/follow.rs`
- Modify: `crates/sheprd-gpui/src/navigation.rs`, `crates/sheprd-gpui/src/palette/go_to.rs`
- Modify: `crates/sheprd-gpui/src/window/commands.rs`
- Create: `crates/sheprd-gpui/src/window/owner_navigation.rs`
- Create: `crates/sheprd-gpui/src/window/tests/owner_focus.rs`
- Modify: `crates/sheprd-gpui/src/window/tests/follow_focus.rs`
- Test: `crates/sheprd-gpui/src/window/tests/owner_focus.rs`

**Interfaces:**
- Passive focus resolves `SpaceKey -> LogicalWindowId`, updates only the Open owner’s stored selection, and never calls native activate/show/restore.
- Explicit Sheprd navigation resolves the same owner, calls `reopen_window_record` when Closed, selects the requested Space, then requests native activation.
- No observer or connection is retained solely for a Closed owner.

- [X] **Step 1: Add failing passive/explicit focus tests**

Test only a same-route, same-boot change from an already-connected non-navigating projection counts as passive external focus; initial baselines, daemon restarts, local navigation, surface restoration, and ordinary private focus requests do not switch another window. Test an observed tabless Space focus as well as tab-bearing focus. Herdr focus from an Open owner updates that owner only; it does not change another window’s selection or runtime focus. Closed owner observations are ignored. Explicit Go To, `window focus-space`, and `open DIR` when it resolves to an existing Space open the owner and select the requested Space. Minimized Open windows are not restored by passive events. Delayed events from a closed instance must not mutate or paint after the same logical ID is reopened.

- [X] **Step 2: Run the focused focus tests**

Run: `cargo test --locked -p sheprd-gpui owner_focus --lib`
Expected: FAIL because focus routing currently follows per-window workspace snapshots.

- [X] **Step 3: Implement typed owner routing**

Use the existing endpoint focus observer and the shared directory; do not add an app-wide background observer, start a daemon for observation, or use a side-effecting bridge as a read-only observer. Establish passive-focus evidence from an already-connected non-navigating projection, within that route and boot; never compare revisions across clients. Ignore connection baselines, own navigation, daemon restarts, and surface restoration. Preserve connection inbox and stale-boot fences.

- [X] **Step 4: Route Go To and explicit Space navigation**

Resolve a Space to its owner before selecting. Open a Closed owner by logical ID and request activation only for explicit Sheprd Go To, `window focus-space`, and `open DIR` resolving to an existing Space.

- [X] **Step 5: Re-run focus tests**

Run: `cargo test --locked -p sheprd-gpui owner_focus --lib`
Expected: passive and explicit focus semantics match the approved spec.

### Task 7: Add the complete Window menu and rename/destroy UI

**Files:**
- Modify: `crates/sheprd-gpui/src/menus.rs`
- Modify: `crates/sheprd-gpui/src/menus/in_window.rs`
- Modify: `crates/sheprd-gpui/src/menus/in_window/{render.rs,native.rs}`
- Modify: `crates/sheprd-gpui/src/menus/tests.rs`
- Modify: `crates/sheprd-gpui/src/menus/window_directory.rs`
- Modify: `crates/sheprd-gpui/locales/{en-US,zh-Hans}/{menus.ftl,window.ftl}`
- Modify: `crates/sheprd-gpui/src/{actions.rs,app.rs,embed.rs,window.rs,window_state.rs}`
- Modify: `crates/sheprd-gpui/src/menu/{chrome.rs,chrome/keys.rs,dialog_page.rs,page.rs,page_title.rs,state.rs}`
- Modify: `crates/sheprd-gpui/src/window/{ownership.rs,tests.rs}`
- Modify: `crates/sheprd-gpui/src/i18n/tests.rs`
- Create: `crates/sheprd-gpui/src/window/rename.rs`
- Create: `crates/sheprd-gpui/src/menus/tests/window_directory.rs`
- Create: `crates/sheprd-gpui/src/window/tests/window_rename.rs`
- Create: `crates/sheprd-gpui/src/i18n/tests/window_titles.rs`
- Test: `crates/sheprd-gpui/src/menus/tests/window_directory.rs`

**Interfaces:**
- The menu model reads `WindowDirectory` and emits items keyed by `LogicalWindowId`, never runtime `WindowId`.
- Selecting an Open entry activates that instance. Selecting a Closed entry calls `reopen_window_record`.
- Open entries use the dynamic title unless a custom title is set. Closed entries use the custom title or a stable `Window <logical_id>` fallback; duplicate custom titles include the stable ID.
- Rename accepts a trimmed, non-empty Unicode title up to 256 bytes and rejects control characters; reset clears the override. Rename does not open a Closed record.

- [X] **Step 1: Add failing menu-model tests**

Test that the native and in-window menu model includes every logical record exactly once, distinguishes Open/Closed, keeps a stable order by logical ID, and selecting Closed reopens only that record.

- [X] **Step 2: Run the focused menu tests**

Run: `cargo test --locked -p sheprd-gpui menus::tests::window_directory --lib`
Expected: FAIL because current menus contain no logical directory.

- [X] **Step 3: Add a shared dynamic Window menu**

Use the same directory source for GPUI in-window menus, native menus, and Moonframe `HostMenus`. Refresh those menus whenever the directory changes. Selecting an existing window does not create a duplicate instance.

- [X] **Step 4: Add title rename/reset and destroy confirmation**

Use the existing dialog/input patterns. Confirm auxiliary destruction before returning its Spaces to main; never expose Destroy for main. Update the native title immediately for Open instances and persist title for Closed ones.

- [X] **Step 5: Re-run menu tests and localization checks**

Run: `cargo test --locked -p sheprd-gpui menus::tests::window_directory --lib`
Expected: all Open/Closed, title, ordering, and confirmation assertions pass; Fluent checks accept both locales.

### Task 8: Expose logical window operations through the control CLI

**Files:**
- Modify: `crates/sheprd-control-protocol/src/protocol/app.rs`
- Modify: `crates/sheprd-control-protocol/src/protocol/app/tests.rs`
- Modify: `crates/sheprd-gpui/src/cli/control/app.rs`
- Modify: `crates/sheprd-gpui/src/cli/tests/control_commands.rs`
- Modify: `crates/sheprd-gpui/src/control/{client/app.rs,server/app.rs,server.rs}`
- Modify: `crates/sheprd-gpui/src/control/client/help.rs`
- Create: `crates/sheprd-control-protocol/src/protocol/app/tests/window_directory.rs`
- Create: `crates/sheprd-gpui/src/cli/tests/control_commands/window_ownership.rs`
- Modify: `docs/cli.md`, `skills/herdr-gpui-browser/SKILL.md`
- Test: the new protocol and CLI topic tests

**Interfaces:**
- Add `WindowDirectoryEntry { logical_id: u64, runtime_id: Option<u64>, main: bool, open: bool, title: String }`; keep existing `WindowInfo.id` and `--window` runtime-ID semantics.
- Return `Reply::WindowDirectory { entries: Vec<WindowDirectoryEntry> }` for `WindowOp::List`; keep `Status.windows` unchanged.
- Add `WindowOp::Open { logical_id: u64 }`, `MoveSpace { primary: String, destination: u64, host: Option<String> }`, `Close`, `Destroy { logical_id: u64 }`, `Rename { title: String }`, `ResetTitle`, and `FocusSpace { space: String, host: Option<String> }`; `List` returns the logical directory.
- `window destroy` opens the app’s confirmation dialog; no CLI request bypasses it.

- [ ] **Step 1: Add failing wire and CLI tests**

Test JSON list output includes Closed records and stable logical IDs while Open rows may include runtime IDs; parser rejects malformed IDs/options; host disambiguation and ambiguous Space rejection; explicit `--window` conflicts with a Space owner are rejected; Move to Window rejects a child and out-of-scope destinations; focus-space routes to and activates its owner; and destroy requires an interactive app confirmation without opening a Closed record.

- [ ] **Step 2: Run protocol and parser tests**

Run: `cargo test --locked -p sheprd-control-protocol`
Run: `cargo test --locked -p sheprd-gpui cli::control --lib`
Expected: FAIL because the new variants and CLI commands are not present.

- [ ] **Step 3: Implement bounded typed protocol requests and responses**

Keep existing request bounds, response bounds, `--json`, `--window`, and exit-code behavior. Do not change the meaning of existing runtime IDs.

- [ ] **Step 4: Wire the CLI to shared window operations**

Add `window list`, `window open LOGICAL_ID`, `window move-space PRIMARY --to LOGICAL_ID [--host HOST]`, `window close`, `window destroy LOGICAL_ID`, `window rename TITLE`, `window rename --reset`, and `window focus-space SPACE [--host HOST]`. Preserve existing `window focus ID` behavior.

- [ ] **Step 5: Update command help and user/agent docs**

Document destructive confirmation, logical versus runtime IDs, Closed-window activation, existing `open DIR` owner routing, `--host`/`--window` scope behavior, and the Herdr/passive-focus distinction in `docs/cli.md`; add the commands to the managed skill table.

- [ ] **Step 6: Re-run protocol and CLI tests**

Run: `cargo test --locked -p sheprd-control-protocol`
Run: `cargo test --locked -p sheprd-gpui cli::control --lib`
Expected: protocol bounds, parsing, output, and owner routing tests pass.

### Task 9: Verify end-to-end behavior and document lifecycle limits

**Files:**
- Modify: `crates/sheprd-gpui/tests/live_gui.rs`
- Create: `crates/sheprd-gpui/tests/live_gui/space_window_ownership.rs`
- Modify: `crates/sheprd-gpui/README.md`
- Modify: `docs/macos-window-close.md`
- Test: opt-in live GUI coverage and the focused unit suites

**Interfaces:**
- Integration tests use only an explicit `HERDR_TEST_BINARY` and the shared private sandbox.
- The native test path must not discover or stop a user daemon.

- [ ] **Step 1: Add an opt-in multi-window integration scenario**

Wire the topic test into `live_gui.rs` and exercise empty auxiliary creation, primary-plus-child move, latest tab/layout state surviving ownership transfer, Closed destination without eager native creation, menu reopen with the same logical ID, destroy returning online and offline Spaces to main, owner-only input/surface routing, and daemon sessions surviving instance closure.

- [ ] **Step 2: Verify focused Rust test suites**

Run: `cargo test --locked -p sheprd-gpui window_ownership --lib`
Run: `cargo test --locked -p sheprd-gpui window_state --lib`
Run: `cargo test --locked -p sheprd-control-protocol`
Expected: all focused suites pass.

- [ ] **Step 3: Verify repository constraints**

Run: `cargo fmt --all -- --check`
Run: `just check-file-size`
Run: `just check-sorted`
Expected: formatting passes, no file exceeds 1,000 lines, and all marked lists remain sorted.

- [ ] **Step 4: Run opt-in and native lifecycle checks**

Run: `just test-gui /absolute/path/to/herdr` with the explicitly selected pinned binary and an active desktop. On macOS, repeat the AccessKit native open/close/VoiceOver validation from Task 1. Record that WebView JavaScript/history/scroll and IME composition are not preserved across native instance destruction.

- [ ] **Step 5: Update GUI documentation**

Document logical window ownership, Close versus Destroy, restart restoration, the `window-state.json` location, and which transient WebView/IME state is lost. Do not add a changelog file; release notes come from the requested commit subject.
