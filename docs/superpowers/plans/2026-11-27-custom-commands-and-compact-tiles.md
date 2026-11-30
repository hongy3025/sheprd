# Space Custom Commands & Compact Tiles Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add user-configurable local external custom commands in Settings and the Space context menu, and compact the 3×2 action tiles (`New worktree`, etc.) in the Space context menu.

**Architecture:** `CustomCommand` (`name`, `path`, `arguments`) is stored as `[[custom_commands]]` in `sheprd-gpui`'s local `Config` (`config.toml`) and persisted with `toml_edit`. A new `Section::CustomCommands` page in `settings_window` (modeled after `pages/text_shortcuts.rs`) manages the list, while `menu/workspace` renders enabled custom commands for local workspaces, expands `$PATH`/`$BRANCH`/`$NAME`, and spawns them off the UI thread via `sheprd_client::new_command`. `menu/workspace/popover.rs` shrinks `render_workspace_tile` into a compact horizontal button (~34px height) and removes the accent highlight from `NewWorktree`.

**Tech Stack:** Rust, GPUI, `serde`, `toml_edit`, `fluent` (`.ftl` localization), `sheprd_client::new_command`.

**Spec:** [2026-11-27-custom-commands-and-compact-tiles-design.md](file:///D:/AI/herdr/sheprd/docs/superpowers/specs/2026-11-27-custom-commands-and-compact-tiles-design.md)

## Global Constraints

- File size limit: 1,000 lines per Rust file (`just check-file-size`).
- Keep `// keep-sorted start` / `// keep-sorted end` blocks sorted (`just check-sorted`), as well as `Config` struct fields.
- No `unwrap()` or `expect()` in production code; never use `std::process::Command::new` outside tests (always `sheprd_client::new_command`).
- No blocking disk/process I/O on the UI thread.
- All user-visible UI strings must go through `fl!` / `i18n::message` in `locales/en-US/` (and `locales/zh-Hans/`).
- Do not assert hard-coded totals for growing lists like `Section::ALL` or `CATALOG`.

## Review Focus

1. Quoted arguments with spaces (e.g. `-d "$PATH" --title 'My App'`) split accurately without panicking on unclosed quotes.
2. Empty or whitespace-only `name` or `path` is refused on save in Settings and skipped if present in `config.toml`.
3. Remote/cloud workspaces (or targets without a resolved local folder) never show or launch local custom commands.
4. Spawning a missing/invalid executable fails off the UI thread and displays a window flash error instead of blocking or panicking.
5. Saving `[[custom_commands]]` via `toml_edit` preserves unrelated `config.toml` keys/comments and cleanly handles clearing the last command.

---

### Task 1: `CustomCommand` config model, TOML persistence, and argument expansion

**Files:**
- Create: `crates/sheprd-gpui/src/config/custom_commands.rs`
- Modify: `crates/sheprd-gpui/src/config.rs` (add `mod custom_commands; pub use custom_commands::CustomCommand;`, `custom_commands: Vec<CustomCommand>` field in `Config` and `Default`/deserialization)
- Modify: `crates/sheprd-gpui/src/config/files.rs` (or `custom_commands.rs` helper called by `Config::set_custom_commands`)

**Interfaces:**
- Produces:
  - `pub struct CustomCommand { pub name: String, pub path: String, pub arguments: String }` (`Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize`)
  - `pub(crate) fn Config::set_custom_commands(commands: &[CustomCommand]) -> crate::Result<()>`
  - `pub(crate) fn expand_arguments(template: &str, path: &str, branch: Option<&str>, name: &str) -> Vec<String>`

- [ ] **Step 1: Write failing unit tests in `crates/sheprd-gpui/src/config/custom_commands.rs`**
  - `parse_custom_commands_from_toml`: deserializes `[[custom_commands]]` with `name`, `path`, `arguments` (defaulting `arguments` to `""` when omitted).
  - `round_trip_custom_commands_toml_preserves_other_keys`: edits a TOML document with existing `[ui]` keys, writes 2 commands, reloads, then writes empty `[]` and verifies `custom_commands` is removed while `[ui]` remains intact.
  - `expand_arguments_substitutes_placeholders_and_respects_quotes`: tests `-d "$PATH" --branch $BRANCH --name '$NAME'` with spaces in `path`, plus unclosed quote fallback.

- [ ] **Step 2: Run tests to verify they fail**
  - Run: `cargo test -p sheprd-gpui config::custom_commands`
  - Expected: FAIL (module/types not defined).

- [ ] **Step 3: Implement `CustomCommand`, TOML persistence, and `expand_arguments`**
  - Create `crates/sheprd-gpui/src/config/custom_commands.rs` with `CustomCommand`, `edit_custom_commands_toml(&str, &[CustomCommand]) -> crate::Result<String>`, `Config::set_custom_commands(&[CustomCommand]) -> crate::Result<()>`, and `expand_arguments(...)`.
  - Wire `pub mod custom_commands; pub use custom_commands::CustomCommand;` and `pub custom_commands: Vec<CustomCommand>` (in sorted position) into `crates/sheprd-gpui/src/config.rs` and its TOML `FileConfig` struct.

- [ ] **Step 4: Run tests to verify they pass**
  - Run: `cargo test -p sheprd-gpui config::custom_commands`
  - Expected: PASS.

- [ ] **Step 5: Commit**
  - `git add crates/sheprd-gpui/src/config.rs crates/sheprd-gpui/src/config/custom_commands.rs`
  - `git commit -m "feat(config): add custom_commands config and argument expansion"`

---

### Task 2: Compact Space action tiles & weaken `New worktree` prominence

**Files:**
- Modify: `crates/sheprd-gpui/src/menu/workspace/popover.rs` (`render_workspace_tile`, `workspace_popover_width` if needed)
- Check/Update if needed: `crates/sheprd-gpui/src/sidebar/layout_tests/text_width/menus.rs`, `crates/sheprd-gpui/src/menu/pr/tests.rs`

**Interfaces:**
- Modifies `SheprdWindow::render_workspace_tile` in `crates/sheprd-gpui/src/menu/workspace/popover.rs` while keeping all `debug_selector`s (`workspace-menu-tiles`, `workspace-menu-<label>`, `workspace-menu-icon-<label>`, `workspace-menu-label-<label>`) intact.

- [ ] **Step 1: Write/update layout test asserting compact tile height and non-accent `New worktree` styling**
  - In `crates/sheprd-gpui/src/sidebar/layout_tests/text_width/menus.rs` (or a new test in `crates/sheprd-gpui/src/menu/workspace_tests/tiles.rs`), assert that `workspace-menu-tiles` height is compact (e.g. `<= px(90.)` for the 2 rows of tiles instead of `> 130px`) and `workspace-menu-New worktree` fits horizontally.

- [ ] **Step 2: Run test to verify it fails on current 64px tiles**
  - Run: `cargo test -p sheprd-gpui workspace_menu`
  - Expected: FAIL (current 2 rows of 64px tiles exceed 90px).

- [ ] **Step 3: Update `render_workspace_tile` in `crates/sheprd-gpui/src/menu/workspace/popover.rs`**
  - Switch tile container from `flex_col()`, `min_h(px(64.))`, `py(px(10.))`, `gap(px(6.))` to horizontal `flex_row()`, `min_h(px(32.))`, `px(px(8.))`, `py(px(6.))`, `gap(px(6.))`.
  - Change tile icon size from `px(20.)` to `px(14.)`.
  - Remove the `primary` accent fill and accent ink override on `WorkspaceAction::NewWorktree` so all enabled tiles share the same subtle `resting` surface background and `rgb(theme.foreground)` ink.
  - Update `workspace_popover_width` calculation to account for horizontal icon + gap + label width (`ICON_SLOT` / `14px` + `6px` gap).

- [ ] **Step 4: Run all workspace menu & sidebar layout tests**
  - Run: `cargo test -p sheprd-gpui menu::workspace` and `cargo test -p sheprd-gpui sidebar::layout_tests::text_width::menus`
  - Expected: PASS.

- [ ] **Step 5: Commit**
  - `git add crates/sheprd-gpui/src/menu/workspace/popover.rs crates/sheprd-gpui/src/sidebar/layout_tests/text_width/menus.rs`
  - `git commit -m "ui(menu): compact workspace action tiles and tone down New worktree"`

---

### Task 3: Space context menu custom command items and external process launch

**Files:**
- Modify: `crates/sheprd-gpui/src/menu/page.rs` (add `WorkspaceMenuAction::CustomCommand(usize)`)
- Modify: `crates/sheprd-gpui/src/menu/workspace.rs` (add custom command items in `workspace_items()` for local checkouts, handle `WorkspaceMenuAction::CustomCommand(idx)` in `activate_workspace_menu`)
- Modify: `crates/sheprd-gpui/src/menu/workspace/popover.rs` (render custom command rows with a clean icon and dynamic label, plus `debug_selector`)
- Create: `crates/sheprd-gpui/src/menu/workspace/custom_commands.rs` (background process spawn via `sheprd_client::new_command`, error flash on failure)

**Interfaces:**
- Consumes: `Config::custom_commands`, `expand_arguments` from Task 1.
- Produces:
  - `WorkspaceMenuAction::CustomCommand(usize)`
  - `SheprdWindow::run_custom_command(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>)`

- [ ] **Step 1: Write failing tests in `crates/sheprd-gpui/src/menu/workspace_tests/custom_commands.rs`**
  - `local_workspace_menu_lists_configured_custom_commands`: configures 2 custom commands, opens workspace menu on a local workspace, verifies both appear in `workspace_items()` and in rendered popover.
  - `remote_workspace_menu_omits_custom_commands`: verifies a remote/cloud workspace does not include `WorkspaceMenuAction::CustomCommand(_)`.
  - `invalid_executable_reports_flash_without_blocking`: triggers a custom command with a nonexistent binary path and verifies a flash error is set without panicking.

- [ ] **Step 2: Run tests to verify they fail**
  - Run: `cargo test -p sheprd-gpui menu::workspace_tests::custom_commands`
  - Expected: FAIL (`CustomCommand` variant not defined).

- [ ] **Step 3: Implement `WorkspaceMenuAction::CustomCommand(usize)`, menu items, rendering, and `run_custom_command`**
  - Add `CustomCommand(usize)` to `WorkspaceMenuAction` in `crates/sheprd-gpui/src/menu/page.rs` (returning a terminal/external icon in `icon()`).
  - In `crates/sheprd-gpui/src/menu/workspace.rs`, include `(WorkspaceMenuAction::CustomCommand(i), ...)` in `workspace_items()` when `!self.selected_is_remote()` and `self.workspace_folder(&target.id).is_some()` and command `name`/`path` are non-empty.
  - In `crates/sheprd-gpui/src/menu/workspace/popover.rs`, support dynamic label rendering for `CustomCommand(i)` (reading `self.config.custom_commands.get(i)`).
  - In `crates/sheprd-gpui/src/menu/workspace/custom_commands.rs`, expand arguments with `expand_arguments`, dismiss the menu, and spawn via `sheprd_client::new_command(&cmd.path)` with `.current_dir(folder)` on `cx.background_executor().spawn(...)`, reporting spawn errors via `Flash`.

- [ ] **Step 4: Run tests to verify they pass**
  - Run: `cargo test -p sheprd-gpui menu::workspace_tests`
  - Expected: PASS.

- [ ] **Step 5: Commit**
  - `git add crates/sheprd-gpui/src/menu/`
  - `git commit -m "feat(menu): show and launch custom commands from space context menu"`

---

### Task 4: Settings > Custom Commands page (UI, persistence, i18n, and tests)

**Files:**
- Create: `crates/sheprd-gpui/src/settings_window/pages/custom_commands.rs`
- Create: `crates/sheprd-gpui/locales/en-US/settings-custom-commands.ftl`
- Create: `crates/sheprd-gpui/locales/zh-Hans/settings-custom-commands.ftl`
- Create: `crates/sheprd-gpui/src/settings_window/tests/custom_commands.rs`
- Modify: `crates/sheprd-gpui/src/settings_window/section.rs` (add `Section::CustomCommands`)
- Modify: `crates/sheprd-gpui/src/settings_window/catalog.rs` (add search entry for Custom Commands)
- Modify: `crates/sheprd-gpui/src/settings_window/controls.rs` (wire `CustomCommandsPage` state and `Section::CustomCommands` rendering)
- Modify: `crates/sheprd-gpui/src/settings_window/pages.rs` (add `pub(in crate::settings_window) mod custom_commands;`)
- Modify: `crates/sheprd-gpui/src/settings_window/tests/search.rs` (if it maps every `Section` variant)

**Interfaces:**
- Consumes: `CustomCommand`, `Config::set_custom_commands` from Task 1.
- Produces: `Section::CustomCommands`, `CustomCommandsPage` in `settings_window`.

- [ ] **Step 1: Write failing tests in `crates/sheprd-gpui/src/settings_window/tests/custom_commands.rs`**
  - `the_page_lists_commands_in_order`: verifies `custom-command-0`, `custom-command-1`, and `custom-commands-add-button`.
  - `adding_reordering_and_deleting_updates_config`: opens add form, refuses empty name/path, enters `Name`, `Path`, `Arguments`, saves, moves down, deletes, and verifies `config.custom_commands` updates accordingly.
  - Run existing `settings_window::tests::search` and `settings_window::tests::en_xa` to ensure `Section::CustomCommands` and all `.ftl` keys are covered.

- [ ] **Step 2: Run tests to verify they fail**
  - Run: `cargo test -p sheprd-gpui settings_window::tests::custom_commands`
  - Expected: FAIL (`Section::CustomCommands` not defined).

- [ ] **Step 3: Implement `Section::CustomCommands`, `pages/custom_commands.rs`, and `.ftl` files**
  - Add Fluent strings in `locales/en-US/settings-custom-commands.ftl` and `locales/zh-Hans/settings-custom-commands.ftl` (section title, lead description, Add/Edit/Save/Cancel/Up/Down/Delete labels, Name/Path/Arguments placeholders, placeholder hint for `$PATH`, `$BRANCH`, `$NAME`).
  - Add `Section::CustomCommands` to `section.rs` (under `Group::Connect` or `Group::Behaviour`), `catalog.rs`, and `controls.rs`.
  - Implement `pages/custom_commands.rs` modeled on `pages/text_shortcuts.rs` with 3 `SearchInput` fields (`name`, `path`, `arguments`), validation requiring non-empty trimmed `name` and `path`, and background save via `Config::set_custom_commands` + config reload/notify.

- [ ] **Step 4: Run Settings tests and full workspace checks**
  - Run: `cargo test -p sheprd-gpui settings_window`
  - Run: `just check-file-size` and `just check-sorted` (or `cargo clippy -p sheprd-gpui --tests`)
  - Expected: PASS with 0 warnings/errors.

- [ ] **Step 5: Commit**
  - `git add crates/sheprd-gpui/src/settings_window/ crates/sheprd-gpui/locales/`
  - `git commit -m "feat(settings): add Custom Commands management page"`
