//! Workspace context menu, PR menu, menu anchor, and rename dialog checks.
use super::*;
use gpui::MouseButton;

pub(super) fn check_workspace_menu_rows(
    view: &Entity<SheprdWindow>,
    before: &ClientShellSnapshot,
    cx: &mut gpui::VisualTestContext,
) -> Bounds<Pixels> {
    // Exercise the actual right-click overlay and platform text handler, without a daemon.
    cx.update(|_, cx| {
        view.update(cx, |view, _| {
            view.live.status = crate::state::ConnectionStatus::Connected;
        })
    });
    let parent = cx.debug_bounds("row-agent-launcher").unwrap();
    cx.simulate_mouse_down(parent.center(), MouseButton::Right, Default::default());
    cx.simulate_mouse_up(parent.center(), MouseButton::Right, Default::default());
    cx.update(|window, cx| {
        full_draw(window, cx).clear(cx);
        assert!(view.read(cx).menu.page == Some(crate::menu::Page::Workspace));
        assert_eq!(view.read(cx).live.snapshot.as_deref(), Some(before));
    });
    assert!(cx.debug_bounds("workspace-menu-Close group").is_some());
    assert!(cx.debug_bounds("workspace-menu-New worktree").is_some());
    // Tiles lay out a 14px icon beside a compact label.
    for (label, tile, icon, text) in [
        (
            "Rename",
            "workspace-menu-Rename",
            "workspace-menu-icon-Rename",
            "workspace-menu-label-Rename",
        ),
        (
            "Close group",
            "workspace-menu-Close group",
            "workspace-menu-icon-Close group",
            "workspace-menu-label-Close group",
        ),
        (
            "New worktree",
            "workspace-menu-New worktree",
            "workspace-menu-icon-New worktree",
            "workspace-menu-label-New worktree",
        ),
    ] {
        let tile = cx.debug_bounds(tile).unwrap();
        let icon = cx.debug_bounds(icon).unwrap();
        let text = cx.debug_bounds(text).unwrap();
        assert_eq!(icon.size, size(px(14.), px(14.)), "{label}");
        assert!(
            icon.right() <= text.left(),
            "{label}: icon must sit beside caption"
        );
        assert!(
            (icon.center().y - tile.center().y).abs() <= px(1.),
            "{label}"
        );
        assert!(
            tile.contains(&text.origin) && text.right() <= tile.right(),
            "{label}"
        );
    }
    let tiles_bounds = cx.debug_bounds("workspace-menu-tiles").unwrap();
    assert!(
        tiles_bounds.size.height <= px(90.),
        "compact tile grid should stay under 90px, got {:?}",
        tiles_bounds.size.height
    );
    // Same row: the three tiles share one top edge, in grid order.
    let new = cx.debug_bounds("workspace-menu-New worktree").unwrap();
    let rename = cx.debug_bounds("workspace-menu-Rename").unwrap();
    let close = cx.debug_bounds("workspace-menu-Close group").unwrap();
    assert_eq!(new.top(), rename.top());
    assert!(new.right() <= rename.left());
    assert!(rename.bottom() <= close.top());
    // Rarer actions lead with a 16px icon, in the delete strip's column.
    let label = "workspace-menu-Open worktree...";
    let row = cx.debug_bounds(label).unwrap();
    let icon = cx
        .debug_bounds("workspace-menu-icon-Open worktree...")
        .unwrap();
    let text = cx
        .debug_bounds("workspace-menu-label-Open worktree...")
        .unwrap();
    assert_eq!(icon.size, size(px(16.), px(16.)), "{label}");
    assert_eq!(icon.left() - row.left(), px(10.), "{label}");
    assert!(
        icon.right() <= text.left(),
        "{label}: icon must precede label"
    );
    assert!(
        (icon.center().y - row.center().y).abs() <= px(1.),
        "{label}"
    );
    assert!(close.bottom() <= row.top(), "rows sit below the tiles");
    crate::menu::workspace_tests::check_menu_interactions(view, cx);
    // PR data is fixture-only: no daemon, local Git, or GitHub calls in layout tests.
    crate::menu::workspace_tests::check_pr_fences(view, cx);
    parent
}

pub(super) fn check_pr_menu(view: &Entity<SheprdWindow>, cx: &mut gpui::VisualTestContext) {
    for width in [320., 800.] {
        for height in [600., 400.] {
            cx.simulate_resize(size(px(width), px(height)));
            let mut loading_height = px(0.);
            for state in 0..5 {
                cx.update(|window, cx| {
                    view.update(cx, |view, cx| {
                        view.menu.pr.clear();
                        view.menu.github = if state == 4 {
                            Default::default()
                        } else {
                            crate::github::Auth::connected_fixture()
                        };
                        view.menu.pr.loading = state == 0;
                        if state == 2 || state == 3 {
                            view.menu.pr.value = Some(crate::pull_request::fixture().unwrap());
                        }
                        if state == 3 {
                            view.menu.pr.message = Some("Authentication unavailable".into());
                        }
                        cx.notify();
                    });
                    full_draw(window, cx).clear(cx);
                });
                let panel = cx.debug_bounds("menu-panel").unwrap();
                assert!(panel.left() >= px(0.) && panel.right() <= px(width));
                assert!(panel.bottom() <= px(height));
                assert!(panel.size.height <= px(height - 24.));
                if height == 400. && state == 3 {
                    assert_eq!(panel.size.height, px(height - 24.));
                }
                let open_row = cx.debug_bounds("workspace-menu-Open worktree...").unwrap();
                let row_height = cx.update(|_, cx| px(view.read(cx).config.ui.line_height() + 12.));
                assert!((open_row.size.height - row_height).abs() <= px(1.));

                if state != 4 {
                    let section = cx.debug_bounds("workspace-pr").unwrap();
                    // One heading; either the empty/loading line or a four-row
                    // card with up to three wrapped metadata lines; stale data
                    // also has a two-line status. Padding covers the section,
                    // heading, card border and its row gaps, and status inset.
                    let lines = match state {
                        0 | 1 => 2.,
                        2 => 7.,
                        _ => 9.,
                    };
                    let line_height = row_height - px(12.);
                    let section_insets = px(4. + 2. + 1. + 8. + 18. + 2. + 8. + 6. + 6.);
                    assert!(
                        section.size.height <= line_height * lines + section_insets,
                        "PR content exceeds its line budget: {section:?}, state {state}"
                    );
                }
                if state == 2 || state == 3 {
                    let title = cx.debug_bounds("workspace-pr-title").unwrap();
                    assert!(title.left() >= panel.left() && title.right() <= panel.right());
                }

                if height == 600. {
                    // The fixture also shows Favorite, Checkpoints, Note and
                    // other actions; measure through its last row instead of
                    // assuming only two rows follow the grid.
                    let last = cx
                        .debug_bounds(if state == 4 {
                            "workspace-menu-Collapse group"
                        } else {
                            "workspace-menu-Copy Space Path"
                        })
                        .unwrap();
                    let bottom_inset = px(6. + 1.); // panel padding and border
                    assert!(
                        (panel.bottom() - last.bottom() - bottom_inset).abs() <= px(1.),
                        "menu should end at its content: {panel:?}, last row {last:?}, state {state}"
                    );
                    if state == 0 {
                        loading_height = panel.size.height;
                    } else if state == 4 {
                        assert!(
                            panel.size.height < loading_height,
                            "signing out removes the PR section"
                        );
                    }
                }
            }
        }
    }
    cx.simulate_resize(size(px(800.), px(600.)));
    cx.update(|_, cx| {
        view.update(cx, |view, _| {
            view.menu.pr.clear();
            view.menu.github = crate::github::Auth::connected_fixture();
        });
    });
}

pub(super) fn check_menu_anchor(view: &Entity<SheprdWindow>, cx: &mut gpui::VisualTestContext) {
    for dialog in [false, true] {
        if dialog {
            // Rename opens a plain, form-sized dialog; hovering selects it.
            let rename = cx.debug_bounds("workspace-menu-Rename").unwrap().center();
            cx.simulate_mouse_move(rename, None, Default::default());
            cx.simulate_keystrokes("enter");
        }
        for anchor in [
            point(px(200.), px(400.)),
            point(px(795.), px(595.)),
            point(px(-10.), px(-20.)),
        ] {
            cx.update(|window, cx| {
                view.update(cx, |view, cx| {
                    view.menu.anchor = anchor;
                    cx.notify();
                });
                full_draw(window, cx).clear(cx);
            });
            let panel = cx.debug_bounds("menu-panel").unwrap();
            if dialog {
                assert_eq!(panel.size.width, px(420.));
            } else {
                assert!(
                    panel.size.width >= px(340.) && panel.size.width <= px(420.),
                    "unexpected popover width: {:?}",
                    panel.size.width
                );
            }
            if dialog {
                // A dialog is a modal decision, so it centres on the window and
                // ignores the anchor the row menu was opened from.
                let offset = panel.center() - point(px(400.), px(300.));
                assert!(
                    offset.x.abs() <= px(1.) && offset.y.abs() <= px(1.),
                    "{anchor:?}: {panel:?}"
                );
            } else {
                let expected = |position: Pixels, extent: Pixels, viewport: Pixels| {
                    if position + extent > viewport {
                        (viewport - extent - px(12.)).round()
                    } else if position < px(0.) {
                        px(12.)
                    } else {
                        position.round()
                    }
                };
                assert_eq!(panel.left(), expected(anchor.x, panel.size.width, px(800.)));
                assert_eq!(panel.top(), expected(anchor.y, panel.size.height, px(600.)));
            }
            assert!(panel.right() <= px(800.) && panel.bottom() <= px(600.));
        }
    }
}

pub(super) fn check_rename_dialog(
    view: &Entity<SheprdWindow>,
    parent: Bounds<Pixels>,
    cx: &mut gpui::VisualTestContext,
) {
    cx.update(|window, cx| {
        view.update(cx, |view, cx| {
            view.menu.anchor = parent.center();
            cx.notify();
        });
        full_draw(window, cx).clear(cx);
    });
    cx.simulate_input("\u{65e5}\u{672c}\u{1f600}");
    cx.update(|window, cx| {
        use gpui::EntityInputHandler;
        view.update(cx, |view, cx| {
            assert_eq!(
                view.menu.input.as_ref().unwrap().text,
                "\u{65e5}\u{672c}\u{1f600}"
            );
            view.replace_and_mark_text_in_range(Some(2..4), "\u{304b}", Some(1..1), window, cx);
            assert_eq!(view.marked_text_range(window, cx), Some(2..3));
            assert_eq!(
                view.selected_text_range(false, window, cx).unwrap().range,
                3..3
            );
            view.replace_text_in_range(None, "\u{6f22}", window, cx);
            assert_eq!(
                view.menu.input.as_ref().unwrap().text,
                "\u{65e5}\u{672c}\u{6f22}"
            );
            assert!(view.marked.is_empty());
            view.command(crate::controls::Command::Workspace, window, cx);
            assert!(view.local_error.is_none());
        });
        full_draw(window, cx).clear(cx);
        view.update(cx, |view, cx| {
            let bounds = view
                .bounds_for_range(3..3, Bounds::default(), window, cx)
                .unwrap();
            assert!(
                view.menu
                    .input
                    .as_ref()
                    .unwrap()
                    .bounds
                    .contains(&bounds.origin)
            );
        });
    });
    cx.simulate_keystrokes("enter");
    cx.update(|_, cx| {
        // No handle: a queue failure must preserve the draft, not claim success.
        assert!(
            view.read(cx).menu.page
                == Some(crate::menu::Page::Dialog(
                    crate::menu::WorkspaceAction::Rename
                ))
        );
    });
    cx.simulate_keystrokes("cmd-a");
    cx.simulate_input("   ");
    cx.simulate_keystrokes("enter");
    cx.update(|window, cx| {
        full_draw(window, cx).clear(cx);
        assert_eq!(view.read(cx).menu.input.as_ref().unwrap().text, "   ");
        assert!(
            view.read(cx).menu.page
                == Some(crate::menu::Page::Dialog(
                    crate::menu::WorkspaceAction::Rename
                ))
        );
    });
    assert!(cx.debug_bounds("dialog-error").is_some());
    cx.simulate_keystrokes("escape");
    cx.update(|window, cx| {
        assert!(view.read(cx).menu.page.is_none());
        assert!(view.read(cx).menu.input.is_none());
        assert!(view.read(cx).focus.is_focused(window));
    });
}
