//! Global mouse-capture overlay for sidebar drag gestures (workspace
//! reorder / cross-window space move, device reorder, and sidebar split/width
//! resizing).
use super::super::{
    DEVICE_FOOTER_HEIGHT, SidebarDrag, WorkspaceDrag,
    device_drag::DeviceDrop,
    layout,
    reorder::{self, MoveBlock},
    sidebar_width,
};
use crate::SheprdWindow;
use gpui::{prelude::*, *};

/// Transparent full-sidebar overlay that captures mouse move/up events for
/// active sidebar drags so drags continue outside narrow handles or the window.
pub(super) fn sidebar_drag_capture(
    view: WeakEntity<SheprdWindow>,
    device_drop: Option<DeviceDrop>,
    drop_rows: Vec<(usize, usize, Pixels)>,
    drop_requests: Vec<Option<MoveBlock>>,
    drop_dragged: usize,
) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            // Capture globally so dragging continues outside the narrow divider,
            // and terminal handlers never receive the resize gesture's release.
            let moving = view.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture {
                    let source_bounds = window.bounds();
                    let source_id = window.window_handle().window_id();
                    let screen_pos = source_bounds.origin + event.position;
                    let _ = moving.update(cx, |this, cx| {
                        let drop_window = if this
                            .workspace_drag
                            .as_ref()
                            .is_some_and(WorkspaceDrag::floating)
                        {
                            reorder::drop_window_for_drag(source_id, source_bounds, screen_pos, cx)
                        } else {
                            None
                        };
                        let scroll = this.sidebar_scroll[0].clone();
                        if this.move_workspace_drag(
                            event.position,
                            event.pressed_button == Some(MouseButton::Left),
                            |lift| {
                                reorder::resolve(
                                    &drop_rows,
                                    &drop_requests,
                                    drop_dragged,
                                    &scroll,
                                    lift,
                                )
                            },
                            drop_window,
                            cx,
                        ) || this.move_device_drag(
                            event.position,
                            event.pressed_button == Some(MouseButton::Left),
                            device_drop.as_ref(),
                            cx,
                        ) {
                            cx.stop_propagation();
                        } else if let Some(drag) = this.sidebar_drag {
                            match drag {
                                SidebarDrag::Width { start, width } => {
                                    this.sidebar_width = Some(sidebar_width(
                                        // The edge is on the sidebar's end.
                                        Some(
                                            width
                                                + crate::direction::toward_end(
                                                    f32::from(event.position.x) - start,
                                                ),
                                        ),
                                        f32::from(window.viewport_size().width),
                                    ));
                                }
                                SidebarDrag::Split => {
                                    let footer = if this.device_footer_shown() {
                                        DEVICE_FOOTER_HEIGHT
                                    } else {
                                        0.
                                    };
                                    let height =
                                        (f32::from(bounds.size.height) - 6. - footer).max(1.);
                                    this.sidebar_split = Some(
                                        ((f32::from(event.position.y - bounds.origin.y) - 3.)
                                            / height)
                                            .clamp(0.1, 0.9),
                                    );
                                }
                            }
                            cx.stop_propagation();
                            cx.notify();
                        }
                    });
                }
            });
            let released = view.clone();
            window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                    let _ = released.update(cx, |this, cx| {
                        // A lifted row's release is its drop, not a click.
                        if this.release_workspace_drag(cx) || this.release_device_drag(cx) {
                            cx.stop_propagation();
                        } else if this.sidebar_drag.take().is_some() {
                            this.save_chrome();
                            cx.stop_propagation();
                            cx.notify();
                        }
                    });
                }
            });
        },
    )
    .absolute()
    .size_full()
}

pub(super) fn cross_window_drop_preview_row(
    preview: &reorder::CrossWindowDropPreview,
    content_x: f32,
    font_size: f32,
    theme: &crate::config::Theme,
    look: layout::SidebarLook,
) -> impl IntoElement {
    let accent = theme.primary();
    let label = if preview.child_count > 0 {
        format!("{} (+{})", preview.label, preview.child_count)
    } else {
        preview.label.clone()
    };
    div()
        .id("cross-window-drop-preview")
        .debug_selector(|| "cross-window-drop-preview".into())
        .flex()
        .flex_row()
        .items_center()
        .gap(px(look.density.gap()))
        .mx(px(content_x))
        .my(px(2.))
        .px(px(look.density.gap()))
        .py(px(3.))
        .rounded(px(4.))
        .bg(rgba((accent << 8) | 0x22))
        .border_1()
        .border_color(rgba((accent << 8) | 0x80))
        .text_size(px(font_size))
        .text_color(rgb(accent))
        .font_weight(FontWeight::MEDIUM)
        .child(
            div()
                .w(px(6.))
                .h(px(6.))
                .flex_none()
                .rounded_full()
                .bg(rgb(accent)),
        )
        .child(div().flex_1().min_w_0().truncate().child(label))
}
