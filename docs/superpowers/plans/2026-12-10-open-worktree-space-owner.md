# Existing worktree space ownership Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Make a linked checkout first observed without worktree metadata follow its primary space's window once the snapshot confirms their relationship.

**Architecture:** Reconcile an established parent-child relationship in `WindowDirectory`, transferring only a child whose provisional owner is the main window. Propagate owner-map changes through `WindowState` revisions and transfer selection when the main window had selected the child.

**Tech Stack:** Rust, `sheprd-gpui` unit tests.

**Spec:** `docs/superpowers/specs/2026-12-10-open-worktree-space-owner-design.md`

## Global Constraints

- A linked child inherits the owner of its uniquely identified primary checkout, even if the child was first observed without linked metadata.
- Ownership reassignment refreshes each window's cached ownership and transfers a selected child from the old owner to the new owner.
- Preserve existing behavior for standalone workspaces, ambiguous or missing parents, and explicit whole-group moves.
- No menu, request, or daemon protocol changes.
- Window ownership and selection are persisted, and worktree groups must stay together.
- Reconciliation may transfer a child only after snapshot metadata establishes its unique parent; ambiguous relationships and conflicts with another auxiliary owner must not trigger a speculative move.

## Review Focus

- Parent in an auxiliary window; child first appears without worktree metadata, then as linked: it moves to the parent's owner. Test: `late_linked_child_follows_parent_owner_and_selection`.
- Main window selected the provisional child: main selection clears, destination selects the child, and the ownership revision advances despite unchanged owner count. Test: `late_linked_child_follows_parent_owner_and_selection`.
- Child already owned by a different auxiliary window: reconciliation remains an `OwnershipConflict` and leaves owners unchanged. Test: `linked_child_owned_by_another_auxiliary_remains_a_conflict`.
- Missing or ambiguous parent: no speculative ownership move. Existing test: `missing_or_ambiguous_parent_does_not_change_ownership`.
- Standalone workspace and normal linked-group movement: retain existing behavior. Existing tests: `standalone_workspace_is_a_movable_primary` and `primary_group_contains_linked_children_but_child_cannot_move_alone`.

---

### Task 1: Reconcile late linked-worktree ownership

**Files:**
- Modify: `crates/sheprd-gpui/src/window_ownership/directory.rs`
- Modify: `crates/sheprd-gpui/src/window_state.rs`
- Test: `crates/sheprd-gpui/src/window_state/tests/ownership.rs`

**Interfaces:**
- Consumes: `WindowDirectory::reconcile_snapshot`, `WindowState::reconcile_snapshot_for`, and the existing ownership test fixtures `workspace`, `worktree_workspace`, `route`, `SpaceGroup`, and `SpaceKey`.
- Produces: `WindowDirectory::owners_differ(&self, other: &Self) -> bool`; no change to `reconcile_snapshot`'s return type or external APIs.

- [ ] **Step 1: Write the failing regression tests**

Add `late_linked_child_follows_parent_owner_and_selection` to `window_state/tests/ownership.rs`. Reconcile a primary checkout, move it to an auxiliary window, observe a child with `worktree: None` (initially owned by main), and select that child in main. Reconcile the same child as linked to the primary. Assert reconciliation succeeds, the child owner is the auxiliary window, main selection is cleared, auxiliary selection is the child, and `space_revision()` advances.

Add `linked_child_owned_by_another_auxiliary_remains_a_conflict`. First observe the parent and child as standalone, move them to separate auxiliary windows, then report the child as linked to the parent. Assert `Err(crate::Error::WindowOwnership(OwnershipError::OwnershipConflict))` and that both owners remain unchanged.

- [ ] **Step 2: Run the regression test and verify RED**

Run: `cargo test --locked -p sheprd-gpui --lib window_state::tests::ownership::late_linked_child_follows_parent_owner_and_selection`

Expected: FAIL because reconciliation returns `OwnershipConflict` when the newly linked child is still owned by main.

- [ ] **Step 3: Implement validated ownership and selection transfer**

In `WindowDirectory::reconcile_snapshot`, stage migrations only when the child currently belongs to main and its uniquely identified primary belongs to another window. Preserve `OwnershipConflict` for a child owned by a different auxiliary window. Apply migrations only after all snapshot validation succeeds. If main selected a migrated child, clear that selection and select the child in its new owner.

Add `WindowDirectory::owners_differ(&self, other: &Self) -> bool` to compare owner mappings without allocating. In `WindowState::reconcile_snapshot_for`, use it instead of comparing owner counts when deciding whether to advance `space_revision`.

- [ ] **Step 4: Run focused ownership tests and verify GREEN**

Run:

```bash
cargo test --locked -p sheprd-gpui --lib window_state::tests::ownership::
cargo test --locked -p sheprd-gpui --lib window_ownership::tests::hierarchy::
```

Expected: both test modules pass, including the new late-metadata, selection-transfer, and fail-closed conflict cases.
