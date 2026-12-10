# Existing worktree space ownership

## Intent and why

When `Open worktree...` opens a linked checkout from a space in an auxiliary window, the new space must end up in the window that owns the checkout's parent. A workspace may be observed before its linked-worktree metadata; treating that first observation as permanent main-window ownership leaves it in the wrong window after the parent relationship becomes known.

## Goals and non-goals

- A linked child inherits the owner of its uniquely identified primary checkout, even if the child was first observed without linked metadata.
- Ownership reassignment refreshes each window's cached ownership and transfers a selected child from the old owner to the new owner.
- Preserve existing behavior for standalone workspaces, ambiguous or missing parents, and explicit whole-group moves.
- No menu, request, or daemon protocol changes.

## Constraints

Window ownership and selection are persisted, and worktree groups must stay together. Reconciliation may transfer a child only after snapshot metadata establishes its unique parent; ambiguous relationships and conflicts with another auxiliary owner must not trigger a speculative move. A changed owner mapping must advance the space-ownership revision so every window refreshes its cached ownership.

## Approaches

1. **Reconcile from authoritative parent metadata (selected).** When a previously main-owned workspace is subsequently identified as a linked child, reconcile its owner to the unique primary's owner. This follows the existing ownership model and covers delayed snapshots regardless of how the checkout was opened.
2. **Carry the source window in `worktree.open` state.** Claim the returned workspace for that window. This is narrower, but introduces request/response ownership state and races with snapshot discovery, while the authoritative parent relation already identifies the correct owner.

## Design

Change window-directory snapshot reconciliation so a workspace previously discovered as standalone can follow its primary checkout once valid linked-worktree metadata arrives. Stage the reassignment until snapshot validation succeeds; only a provisional main-window owner may be transferred, while other ownership conflicts remain errors. If the main window selected that child, clear its stale selection and select the child in its new owner. Detect owner-map changes independently of owner count so `WindowState` advances the space-ownership revision and all windows refresh. Add regression coverage for the delayed metadata sequence, selection transfer, and fail-closed conflicts.

## Builder decisions

Keep the change in `WindowDirectory::reconcile_snapshot`, `WindowState::reconcile_snapshot_for`, and focused ownership tests. Do not change `worktree.open` request parameters or daemon protocol.
