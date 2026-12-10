# Copy Space Path Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add a Space context-menu action that copies that Space’s full reported path to the system clipboard.

**Architecture:** Add `WorkspaceMenuAction::CopyPath`, offer it only when `WorkspaceTarget.folder` is present, and write that path directly with GPUI’s clipboard API. Include both daemon-backed and app-kept Space menus; preserve paths as reported so remote paths are never resolved on the client.

**Tech Stack:** Rust, GPUI, Fluent localization, `sheprd-gpui` visual tests.

**Spec:** Short design approved in the conversation immediately preceding this plan; no separate spec file.

## Global Constraints

- Copy `WorkspaceTarget.folder` verbatim; do not canonicalize or resolve it through the local filesystem.
- Offer the action only when a non-empty path is available.
- Follow the existing `WorkspaceMenuAction`, `Label`, and GPUI clipboard patterns.
- Add English and Simplified Chinese menu text; untranslated locales fall back to English.

## Review Focus

- A local path containing spaces is copied without truncation — test exact clipboard text.
- A remote workspace path is copied as reported, not interpreted on the client — test remote menu action.
- An app-kept Space copies its `cwd` — test app-kept menu action.
- A Space with no path does not offer the action — test omitted menu item.
- Activating the action closes the menu after copying — assert the clipboard and menu state.
- A compact PR card stays visible and keyboard order follows drawing with the copy row present.

---

### Task 1: Add the copy-path menu action

**Files:**
- Modify: `crates/sheprd-gpui/src/menu/page.rs`
- Modify: `crates/sheprd-gpui/src/menu/workspace.rs`
- Modify: `crates/sheprd-gpui/src/menu/workspace/kept.rs`
- Modify: `crates/sheprd-gpui/src/menu/workspace/popover.rs`
- Modify: `crates/sheprd-gpui/src/menu/pr/tests.rs`
- Modify: `crates/sheprd-gpui/locales/en-US/worktree-popover.ftl`
- Modify: `crates/sheprd-gpui/locales/zh-Hans/worktree-popover.ftl`
- Modify: `crates/sheprd-gpui/src/menu/workspace_tests.rs`

**Interfaces:**
- Consumes: `WorkspaceTarget.folder: Option<String>` and `gpui::Context::write_to_clipboard`.
- Produces: `WorkspaceMenuAction::CopyPath`, labeled `Label::COPY_PATH`, dispatched by `SheprdWindow::activate_workspace_menu`.

- [x] **Step 1: Write focused failing tests**

  Add tests for exact local path copying (including spaces), remote path availability, omitted action when the path is empty, and app-kept path copying. Extend the compact PR test to require the copy row after the card and keep the title inside the panel. Assert activation writes the exact text to the clipboard and dismisses the menu.

- [x] **Step 2: Run the focused tests and confirm they fail**

  Run: `cargo test --locked -p sheprd-gpui --lib copy_space_path`
  Expected: FAIL because `WorkspaceMenuAction::CopyPath` and its menu handling do not exist.

- [x] **Step 3: Confirm the compact PR regression test fails**

  Run: `cargo test --locked -p sheprd-gpui --lib menu::pr::tests::compact_pr_is_the_only_metadata_action`
  Expected: FAIL because `CopyPath` precedes the PR action and expands the compact panel before the PR card.

- [x] **Step 4: Add the action and translations**

  Add `CopyPath` to the closed menu-action enum and its icon mapping; add `Label::COPY_PATH` with English “Copy Space Path” and Simplified Chinese “复制 Space 路径”. Offer it for daemon-backed and app-kept targets only when `target.folder` is present. Dispatch it by writing the stored path as a `ClipboardItem::new_string` and dismissing the menu.
  When PR metadata is present, render the copy row after the card and move its keyboard action after `PullRequest` to preserve compact layout and traversal order.

- [x] **Step 5: Run focused tests and checks**

  Run: `cargo test --locked -p sheprd-gpui --lib copy_space_path`
  Expected: PASS, including local, remote, app-kept, and pathless cases.

  Run: `cargo test --locked -p sheprd-gpui --lib menu::pr::tests::compact_pr_is_the_only_metadata_action`
  Expected: PASS; PR title remains inside the 400px menu panel and copy follows the card.

  Run: `just check-i18n`
  Expected: PASS.

  Run: `cargo fmt --all -- --check`
  Expected: PASS.

- [x] **Step 6: Commit the feature**

  Use the session’s `commit` namespace; do not use `git add` or `git commit`.
