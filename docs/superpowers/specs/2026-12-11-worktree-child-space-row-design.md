# Worktree child Space rows

## Intent and why

Nested worktree child Spaces currently use their branch as the row title, hiding the checkout directory name. Show the actual worktree directory name while retaining the branch, agent badges, and the existing agent status line.

## Goals and non-goals

- In the built-in Herdr and Orca tree layouts, show a nested linked-worktree row as: directory basename plus the existing agent/pane badge strip; Git branch; existing status summary.
- Preserve custom workspace labels as secondary text beside the directory name.
- Keep the pane-strip preference, Superset, Minimal and Devices layouts, custom token layouts, standalone worktrees, and the status-summary content unchanged.
- Do not infer the worktree directory from the branch or shell's current directory.

## Constraints

`ClientShellWorkspace.new_workspace_cwd` maps to `Workspace.cwd`, but `WorkspaceTarget::Source::Directory` follows the shell and may change when it moves. It is not an authoritative checkout root. The protocol's `ClientShellWorktree` has no path. The existing `worktree.list` response does contain the canonical `Entry.path` and optional `open_workspace_id`; its current UI request is modal-only, so sidebar lookup needs a separate correlated background response path. Match paths only by an exact open workspace ID, and fence cached results by endpoint and daemon boot so stale responses cannot rename a row.

## Approaches

1. **Use `Workspace.cwd` (not selected).** Lowest cost, but can name a directory the shell moved into rather than the worktree checkout.
2. **Resolve through `worktree.list` (selected).** The daemon already returns exact checkout paths and open workspace IDs. Query visible expanded worktree groups, cache exact ID-to-path matches, and render the basename. This stays within the current repository and does not guess.
3. **Add a path to the snapshot protocol.** A direct field would avoid an extra lookup, but the snapshot producer is not present in this checkout, so this repository cannot deliver that path end-to-end.

## Design

For each visible expanded worktree group, request one `worktree.list` from the owning endpoint and cache each returned path by endpoint, boot ID, and `open_workspace_id`. Coalesce in-flight requests per repository; discard responses whose endpoint boot or workspace membership has changed. Until an exact path arrives, retain the current title rather than substituting `cwd` or guessing from the branch.

An inactive client surface cannot issue this request. For such endpoints, use
the daemon's independent read-only API on a bounded background worker, and
accept its answer only when its repository key and the endpoint's boot and
workspace membership still match. Never activate a surface or focus another
host for the lookup. If the API socket cannot be identified or reached, retain
the current label and try the existing client request when the user next
activates that endpoint.

For a resolved child row, show the path basename on line one and reuse the existing pane-strip badge renderer and preference. If the workspace has a custom label, keep it as a muted secondary segment on that line. Line two is `Workspace.branch`; line three is the existing `WorkspaceStatus` summary when present. No placeholder content is added when the existing summary is absent.

## Builder decisions

Keep the change scoped to the built-in Herdr and Orca tree child rows and the existing worktree-list endpoint. Do not modify the daemon protocol without its producer source. Treat slash and backslash as path separators when extracting the basename.