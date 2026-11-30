# Space Context Menu Custom Commands & Compact Tiles Design

## Intent & Why

1. **Custom Commands in Space Context Menu**: Users want to launch local external programs (such as Windows Terminal, VS Code, Explorer, Beyond Compare, etc.) directly on a project/workspace from the Space sidebar's right-click context menu, configured freely in Settings (similar to Fork's Integration / Custom Commands).
2. **Compact Action Tiles**: The 3×2 action tile grid (`New worktree`, `Fan out`, `Rename`, `Teleport`, `Teleport back`, `Close`) in `crates/sheprd-gpui/src/menu/workspace/popover.rs` currently uses 64px-tall stacked tiles with a prominent accent-colored `New worktree` button, taking too much vertical space and drawing excessive visual attention.

## Goals & Non-Goals

- **Goals**:
  - Define `CustomCommand` (`name`, `path`, `arguments`) in `sheprd-gpui`'s local `Config` (`[[custom_commands]]` in `config.toml`), with load/save support.
  - Add a Settings UI for adding, editing, reordering, and deleting custom commands, including a file picker button (or path input) and placeholder hint (`$PATH`, `$BRANCH`, `$NAME`).
  - Render configured custom commands in the Space right-click popover for local checkouts, and spawn the external process directly with the workspace folder as the working directory.
  - Compact the 3×2 action tile grid in `popover.rs` into horizontal icon+label buttons (~34px height) and tone down `New worktree` to use the standard subtle surface background.
- **Non-Goals**:
  - Cross-device syncing of custom commands (executable paths are OS- and machine-specific).
  - Running custom commands on remote SSH/cloud hosts or inside Sheprd terminal tabs (covered by `.herdr/worktree.toml` scripts).
  - Adding a `sheprd` CLI command (this is a local GUI menu launcher).

## Approaches Considered

1. **Custom Commands Storage & Settings**:
   - *Chosen (Approach A)*: Store `[[custom_commands]]` in local `Config` (`config.toml`) and manage them in a dedicated Settings page (`CustomCommands`, under `Group::Behaviour` or `Group::Connect`).
   - *Rejected (Approach B)*: Sync via `sheprd-remote-control` like `TextShortcuts`. Rejected because executable paths differ across machines and operating systems.
2. **Tile Grid Optimization**:
   - *Chosen (Approach 1)*: Keep the 3×2 grid structure (`SLOTS` / `workspace-menu-tiles`), switch each tile from vertical 64px to compact horizontal layout (~34px tall, 14px icon + truncated label), and remove the accent background on `New worktree`.
   - *Rejected (Approach 2)*: Flatten all 6 tiles into vertical full-width rows. Rejected because it lengthens the menu vertically.

## Design Summary

### 1. Configuration (`crates/sheprd-gpui/src/config`)
- Add `CustomCommand { pub name: String, pub path: String, pub arguments: String }` and `pub custom_commands: Vec<CustomCommand>` (sorted in `Config`) serialized as `[[custom_commands]]` in `config.toml`.
- Add a TOML writer helper in `settings_window` / `config` (matching existing local config edit helpers) so Settings changes persist immediately to `Config::local_path()` and notify open windows.

### 2. Settings Page (`crates/sheprd-gpui/src/settings_window`)
- Add `Section::CustomCommands` (with Fluent strings in `locales/en-US/settings.ftl` and catalog entries in `settings_window/catalog.rs`).
- Page UI (modeled after `pages/text_shortcuts.rs`):
  - List of configured commands with Edit, Move Up/Down, and Delete controls.
  - Add / Edit form with `Name`, `Path` (executable path or command name), and `Arguments` (optional argument string, documenting `$PATH`, `$BRANCH`, `$NAME` placeholders).

### 3. Space Context Menu & Execution (`crates/sheprd-gpui/src/menu/workspace`)
- **Compact Tiles (`popover.rs`)**:
  - Change `render_workspace_tile` from `min_h(px(64.))`, `flex_col()`, `py(px(10.))`, `size(px(20.))` icon to `min_h(px(34.))`, `flex_row()`, `px(px(8.))`, `py(px(6.))`, `size(px(14.))` icon + label.
  - Remove the bright `accent` fill/text override on `NewWorktree` so it uses the same `resting` surface style as the other tiles.
- **Custom Command Rows & Launch**:
  - Add `WorkspaceMenuAction::CustomCommand(usize)` (index into `self.config.custom_commands`).
  - Only include custom commands in `workspace_items()` when the target is on the local host (not remote/cloud) and has a resolved local folder path (`workspace_folder`).
  - Render them as standard `render_workspace_row` items (or with a subtle terminal/external icon) before the destructive `DeleteWorktree` row.
  - On activation: expand placeholders (`$PATH`, `$BRANCH`, `$NAME`) in `arguments`, split arguments (respecting quotes), and spawn the process via `sheprd_client::new_command(&cmd.path)` with `.current_dir(folder)` on a background thread (or non-blocking spawn), flashing an error in the window if spawning fails.

## Open / Builder Details
- On Windows, `sheprd_client::new_command` sets `CREATE_NO_WINDOW` by default; for GUI apps like `wt.exe`, `code`, `BCompare.exe`, or `explorer.exe`, spawning without waiting on the UI thread is safe and avoids console flash. If a user configures a console-only command, `CREATE_NO_WINDOW` prevents a stray console window.
- Existing `workspace_tests` / `sidebar/layout_tests` that inspect `workspace-menu-tiles` bounds will be checked and updated if any assertion depends on the old 64px height.
