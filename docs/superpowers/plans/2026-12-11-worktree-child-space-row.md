# Worktree Child Space Row Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Rename the favorite action to “Add to Favorites” / “添加到收藏夹” and show nested worktree Spaces as directory-plus-agent-badges, branch, and the existing status line.

**Architecture:** Resolve each open child checkout's canonical path from the daemon's `worktree.list` response, mapping only by `open_workspace_id`. Cache it per endpoint/boot and pass it into the existing Herdr tree row; do not derive it from the shell's changing `cwd`.

**Tech Stack:** Rust 2024, GPUI, `sheprd-client` protocol, localized Fluent resources, GPUI layout tests.

**Spec:** `docs/superpowers/specs/2026-12-11-worktree-child-space-row-design.md`

## Global Constraints

- `ClientShellWorkspace.new_workspace_cwd` follows the shell and is not a canonical worktree root.
- Use `worktree.list`'s exact `Entry.path`; map only an exact `open_workspace_id` match.
- Fence cached directories and responses by endpoint and daemon boot; never guess a directory from `cwd` or branch.
- Keep lookup asynchronous and outside render; coalesce per repository and query only visible, expanded Herdr tree groups.
- First line reuses the existing pane-strip renderer and preference; preserve a custom label as secondary text.
- Limit the layout change to built-in Herdr tree children; leave standalone rows, custom token layouts, and other sidebar layouts unchanged.
- The existing status summary remains the third line when present; do not synthesize one when absent.

## Review Focus

- A shell moved into a nested/unrelated directory: the rendered title still comes from the daemon checkout path, never that shell directory. Test in Task 2.
- A POSIX or Windows path, including a trailing separator: only its final directory component is shown. Test in Task 2.
- A listing entry has no `open_workspace_id`, has an invalid path, or names another workspace: no path is assigned by guess. Test in Task 1.
- The daemon boot or visible group membership changes while a listing is in flight: the stale response cannot rename a row. Test in Task 1.
- A modal worktree listing is active, pane-strip is disabled, a child is custom-named, or its status summary is absent: preserve dialog isolation, preference, label, and existing optional status behavior. Tests in Tasks 1 and 2.

---

### Task 1: Resolve and cache canonical worktree paths

**Files:**
- Create: `crates/sheprd-gpui/src/endpoint/worktree_paths.rs`
- Modify: `crates/sheprd-gpui/src/endpoint.rs`
- Modify: `crates/sheprd-gpui/src/endpoint/polling.rs`
- Modify: `crates/sheprd-gpui/src/connection.rs`
- Modify: `crates/sheprd-gpui/src/state.rs`
- Modify: `crates/sheprd-gpui/src/window.rs`
- Modify: `crates/sheprd-gpui/src/menu.rs`
- Modify: `crates/sheprd-gpui/src/menu/worktree_open.rs`
- Test: `crates/sheprd-gpui/src/endpoint/worktree_paths.rs`
- Test: `crates/sheprd-gpui/src/endpoint/tests.rs`
- Test: `crates/sheprd-gpui/src/menu/worktree_open_tests/listing.rs`

**Interfaces:**
- `Endpoint.worktree_paths.directory(workspace_id: &str) -> Option<&str>` supplies an exact cached checkout path to the row renderer.
- `menu::worktree_list_params(snapshot: &ClientShellSnapshot, workspace: &ClientShellWorkspace) -> serde_json::Value` reuses `WorkspaceTarget::list_params`.
- `menu::opened_worktree_paths(response: &serde_json::Value) -> Result<Vec<(String, String)>>` reuses the bounded worktree-list parser and returns `(open_workspace_id, path)` pairs only.
- `Answer::WorktreePaths` is a response slot separate from modal dialogs and other background jobs.

- [ ] **Step 1: Write failing path/cache and response-isolation tests**

Add tests asserting that:
- a response maps `/repo/worktrees/fix-sidebar` only to the entry's exact `open_workspace_id`;
- entries without an open ID, with invalid paths, or with IDs absent from the current snapshot do not populate the cache;
- POSIX and Windows separators are preserved in the cached path for later basename extraction;
- a response from an old boot or changed workspace membership is discarded;
- a WorktreePaths answer does not replace or consume the modal `dialog_response` slot.

- [ ] **Step 2: Run the path tests and confirm failure**

Run: `cargo test --locked -p sheprd-gpui --lib worktree_path`
Expected: FAIL because the background path slot/cache and exact workspace mapping do not exist.

- [ ] **Step 3: Add the isolated background lookup**

Add the `WorktreePaths` response slot to `LiveState`/`Answer` and `ConnectionBridge`, including `take_update`, answer retirement, and `only_surface_changed` handling. Store the cache and one in-flight request plus a deduplicated queue on `Endpoint`; reset it on retarget/boot change. In `SheprdWindow`'s tick reconciliation, derive requests only for visible expanded Herdr tree groups, build params through the exported menu helper, and send one request per endpoint at a time. Reuse `worktree_open::listing` to validate response bounds, then accept only exact IDs still present in the same boot/group. Coalesce by repository and do not retry a failed listing every frame.

- [ ] **Step 4: Run the path/correlation tests and confirm they pass**

Run: `cargo test --locked -p sheprd-gpui --lib worktree_path`
Expected: PASS, including no stale or cross-slot response delivery.

---

### Task 2: Render nested children in three lines

**Files:**
- Modify: `crates/sheprd-gpui/src/sidebar/render.rs`
- Modify: `crates/sheprd-gpui/src/sidebar/cell.rs`
- Modify: `crates/sheprd-gpui/src/sidebar/row.rs`
- Modify: `crates/sheprd-gpui/src/sidebar/layouts/herdr.rs`
- Modify: `crates/sheprd-gpui/src/sidebar/workspaces.rs`
- Modify: `crates/sheprd-gpui/src/sidebar/tests/row_text.rs`
- Test: `crates/sheprd-gpui/src/sidebar/tests/hierarchy.rs`
- Test: `crates/sheprd-gpui/src/sidebar/layout_tests/worktree_rows.rs`

**Interfaces:**
- `WorkspaceRow.worktree_path: Option<&str>` carries the cached canonical path; standalone/non-child rows leave it `None`.
- A basename helper in `sidebar::workspaces` returns the last non-empty component across both `/` and `\\`, or `None` for a root-only path.

- [ ] **Step 1: Write failing basename and GPUI row tests**

Add basename assertions for `/repo/wt/fix-sidebar/`, `C:\\repo\\wt\\fix-sidebar\\`, and a root-only path. Add `worktree_child_row_shows_directory_branch_and_existing_status` using a canonical path that differs from `new_workspace_cwd`; assert the first line contains the basename and configured custom label, the pane strip remains on that line, the second line is `Workspace.branch`, and the existing status is below both. Also assert that disabling `pane_strip` hides its badges without hiding the directory, and a missing status summary adds no invented content.

- [ ] **Step 2: Run the new layout tests and confirm failure**

Run: `cargo test --locked -p sheprd-gpui --lib worktree_directory_basename`
Run: `cargo test --locked -p sheprd-gpui --lib worktree_child_row_shows_directory_branch_and_existing_status`
Expected: FAIL because the basename helper is absent and child rows still title themselves from the branch or suppress the branch detail line.

- [ ] **Step 3: Pass the canonical path to the Herdr child row**

Populate `WorkspaceRow.worktree_path` from `Endpoint.worktree_paths`. For a resolved nested child, render its basename as the primary first-line segment, retain a custom label as a secondary segment, reuse the existing pane strip, pass `Workspace.branch` as detail, and make that detail visible for child rows regardless of the compact density's `child_details` flag. Keep `WorkspaceStatus` as the existing bottom line. Do not change other row-layout implementations.

- [ ] **Step 4: Run the new and existing worktree-row tests**

Run: `cargo test --locked -p sheprd-gpui --lib worktree_directory_basename`
Run: `cargo test --locked -p sheprd-gpui --lib worktree_child_row_shows_directory_branch_and_existing_status`
Run: `cargo test --locked -p sheprd-gpui --lib sidebar::layout_tests::worktree_rows`
Expected: PASS; row geometry keeps directory, branch, status, tree guides, and badges within the row.

---

### Task 3: Verify requested copy, UI, and delivery

**Files:**
- Test: `crates/sheprd-gpui/src/menu/workspace_tests/favorite.rs`
- Modify already present: `crates/sheprd-gpui/locales/en-US/worktree-popover.ftl`
- Modify already present: `crates/sheprd-gpui/locales/zh-Hans/worktree-popover.ftl`

- [ ] **Step 1: Run the exact favorite-label assertion**

Run: `cargo test --locked -p sheprd-gpui --lib workspace_tests::favorite::favorite_is_offered_and_grayed_once_the_folder_is_listed`
Expected: PASS with the English label `Add to Favorites`; the Chinese resource reads `添加到收藏夹`.

- [ ] **Step 2: Run the path and sidebar regression tests after the final code edit**

Run: `cargo test --locked -p sheprd-gpui --lib worktree_path`
Run: `cargo test --locked -p sheprd-gpui --lib sidebar::layout_tests::worktree_rows`
Run: `cargo test --locked -p sheprd-gpui --lib workspace_tests::favorite::favorite_is_offered_and_grayed_once_the_folder_is_listed`
Expected: PASS. The GPUI test draws and measures the actual sidebar row; no full workspace suite.

- [ ] **Step 3: Build the requested portable artifact**

Run: `build-portable.cmd --build`
Expected: success with the updated app in `dist/sheprd-portable`.

- [ ] **Step 4: Commit only this work and push**

Use the eval `commit` namespace to draft and commit only the spec, plan, localization/test changes, path lookup, and row layout; do not use `git add`/`git commit`. Push the resulting commit to `origin/hongy-main`.
