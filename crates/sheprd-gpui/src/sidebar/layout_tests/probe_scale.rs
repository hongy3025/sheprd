use super::*;

/// At 150% display scale the row's edges snap to device pixels, so the label
/// lands a third of a logical pixel short of its unsnapped width. Windows
/// desktops default to fractional scales; a whole pixel is still a failure.
#[test]
fn child_probe_allows_less_than_one_device_pixel_of_snapping() {
    use crate::config::{Density, LayoutMode};
    let mode = LayoutMode::from(Density::Normal);
    let bounds = Bounds::new(point(px(44.), px(100.)), size(px(179.), px(16.)));
    let mut probe = PaintedText {
        bounds,
        mask: bounds,
        cached: "sidebar-child".into(),
        glyph_text: "sidebar-child".into(),
        width: px(94.),
        clipped: false,
    };
    probe.bounds.size.width = px(268. / 1.5);
    probe.mask = probe.bounds;
    probe.verify_child("sidebar-child", mode, 0., 1.5).unwrap();
    probe.bounds.size.width = px(178.);
    probe.mask = probe.bounds;
    assert!(
        probe
            .verify_child("sidebar-child", mode, 0., 1.5)
            .unwrap_err()
            .to_string()
            .contains("child label width: actual")
    );
}

#[test]
fn child_mask_allows_floating_roundoff_but_not_clipping() {
    use crate::config::{Density, LayoutMode};
    let mode = LayoutMode::from(Density::Normal);
    let bounds = Bounds::new(point(px(44.), px(100.)), size(px(179.), px(16.)));
    let mut probe = PaintedText {
        bounds,
        mask: bounds,
        cached: "sidebar-child".into(),
        glyph_text: "sidebar-child".into(),
        width: px(94.),
        clipped: false,
    };
    probe.mask.size.width = px(179.000_02);
    probe.verify_child("sidebar-child", mode, 0., 1.).unwrap();
    probe.mask.size.width = px(178.99);
    assert!(
        probe
            .verify_child("sidebar-child", mode, 0., 1.)
            .unwrap_err()
            .to_string()
            .contains("child mask width: actual")
    );
}

#[test]
fn native_resize_tolerates_device_rounding_but_not_a_different_size() {
    let expected = size(px(1200.), px(852.));
    assert!(native_size_settled(
        size(px(1200.), px(851.7818)),
        expected,
        1.75,
    ));
    assert!(!native_size_settled(
        size(px(1199.), px(851.7818)),
        expected,
        1.75,
    ));
}
