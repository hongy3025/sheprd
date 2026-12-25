//! Native Settings layout checks inside the isolated sidebar fixture.
use super::*;
use anyhow::{Context as _, Result, ensure};
use std::time::{Duration, Instant};

pub(crate) async fn verify(source: WindowHandle<SheprdWindow>, cx: &mut AsyncApp) -> Result<()> {
    let source = source.update(cx, |_, _, cx| cx.weak_entity())?;
    let settings = cx
        .update(|cx| {
            open_with(source, cx, |view, _, cx| {
                view.section = Section::Sidebar;
                view.initialize_controls(cx);
                cx.notify();
            });
            cx.default_global::<SettingsWindowHandle>().window
        })
        .context("activity icon Settings window did not open")?;
    let entries: Vec<_> = catalog::CATALOG
        .iter()
        .filter(|entry| entry.activity_icon.is_some())
        .collect();
    for expected in [size(px(680.), px(560.)), size(px(960.), px(780.))] {
        settings.update(cx, |_, window, _| window.resize(expected))?;
        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            let (actual, scale) = settings.update(cx, |_, window, _| {
                (window.viewport_size(), window.scale_factor())
            })?;
            if crate::sidebar::layout_tests::native_size_settled(actual, expected, scale) {
                break;
            }
            ensure!(
                Instant::now() < deadline,
                "Settings resize to {expected:?} timed out: got {actual:?} at scale {scale}"
            );
            cx.background_executor()
                .timer(Duration::from_millis(10))
                .await;
        }
        settings.update(cx, |view, _, cx| {
            view.body_scroll.set_offset(Point::default());
            cx.notify();
        })?;
        for entry in &entries {
            AnyWindowHandle::from(settings).update(cx, |_, window, cx| {
                window.draw(cx).clear(cx);
            })?;
            settings.update(cx, |view, _, cx| view.scroll_to_row(entry.id, cx))?;
            AnyWindowHandle::from(settings).update(cx, |root, window, cx| -> Result<()> {
                let view = root
                    .downcast::<SettingsWindow>()
                    .map_err(|_| anyhow::anyhow!("unexpected Settings root"))?;
                cx.default_global::<search::RowBounds>().0.clear();
                window.draw(cx).clear(cx);
                let body = view.read(cx).body_scroll.bounds();
                let bounds = &cx.global::<search::RowBounds>().0;
                let toggle = format!("{}-toggle", entry.id);
                let row = bounds.get(entry.id).context("activity icon row not laid out")?;
                let switch = bounds
                    .get(toggle.as_str())
                    .context("activity icon switch not laid out")?;
                ensure!(
                    row.top() >= body.top()
                        && row.bottom() <= body.bottom()
                        && switch.size.width > px(0.)
                        && switch.size.height > px(0.)
                        && switch.left() >= row.left()
                        && switch.right() <= row.right()
                        && switch.top() >= row.top()
                        && switch.bottom() <= row.bottom(),
                    "activity icon switch {} is outside its visible row at {expected:?}: {switch:?} in {row:?}, body {body:?}",
                    entry.id
                );
                Ok(())
            })??;
        }
    }
    settings.update(cx, |_, window, _| window.remove_window())?;
    eprintln!("SIDEBAR native activity icon settings PASS: narrow and normal widths");
    Ok(())
}
