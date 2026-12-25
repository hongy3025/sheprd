use super::*;

async fn resize(
    handle: WindowHandle<SheprdWindow>,
    expected: Size<Pixels>,
    cx: &mut AsyncApp,
) -> Result<()> {
    handle.update(cx, |_, window, _| window.resize(expected))?;
    // Windows delivers a resize asynchronously; drawing immediately uses the old viewport.
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        let (actual, scale) = handle.update(cx, |_, window, _| {
            (window.viewport_size(), window.scale_factor())
        })?;
        if sidebar::layout_tests::native_size_settled(actual, expected, scale) {
            return Ok(());
        }
        if Instant::now() >= deadline {
            bail!(
                "worktree fixture resize to {expected:?} timed out: got {actual:?} at scale {scale}"
            );
        }
        cx.background_executor()
            .timer(Duration::from_millis(10))
            .await;
    }
}

pub(super) async fn run_after_short_window(
    handle: WindowHandle<SheprdWindow>,
    cx: &mut AsyncApp,
) -> Result<()> {
    // Reproduce the smaller viewport left by the preceding native fixture.
    resize(handle, fixture_size(640., 500.), cx).await?;
    run(handle, cx).await
}

pub(super) async fn run(handle: WindowHandle<SheprdWindow>, cx: &mut AsyncApp) -> Result<()> {
    use crate::config::{Density, LayoutMode, Style};
    use sidebar::layout_tests::PaintedProbes;

    resize(handle, fixture_size(900., 600.), cx).await?;
    const DIRECTORY: &str = "native-checkout";
    const BRANCH: &str = "feature/native-worktree-branch";
    const ALIAS: &str = "native-alias";
    for (width, mode, custom_label) in [
        (180., LayoutMode::new(Density::Compact, Style::Flat), false),
        (360., LayoutMode::new(Density::Normal, Style::Flat), false),
        (180., LayoutMode::Orca, false),
        (360., LayoutMode::Orca, true),
    ] {
        AnyWindowHandle::from(handle).update(cx, |root, window, cx| -> Result<()> {
            let view = root
                .downcast::<SheprdWindow>()
                .map_err(|_| anyhow!("unexpected root"))?;
            view.update(cx, |view, cx| {
                let mut snapshot = sidebar::layout_tests::snapshot(7);
                snapshot.workspaces[4].branch = Some(BRANCH.into());
                if custom_label {
                    snapshot.workspaces[4].label = ALIAS.into();
                    snapshot.workspaces[4].custom_label = true;
                }
                snapshot.workspaces[4].new_workspace_cwd = "/shell/elsewhere".into();
                view.live.snapshot = Some(Arc::new(snapshot));
                view.endpoints.truncate(1);
                view.selected_endpoint = 0;
                view.endpoints[0].live = view.live.clone();
                view.endpoints[0]
                    .seed_worktree_path_for_test("w4", "/repo/worktrees/native-checkout");
                view.collapsed_repos.clear();
                view.activity = Default::default();
                view.sidebar_visible = true;
                view.sidebar_split = Some(0.7);
                view.sidebar_scroll[0].set_offset(Point::default());
                view.sidebar_width = Some(width);
                view.config.usage.inline = false;
                view.config.layout.mode = mode;
                cx.notify();
            });
            cx.default_global::<PaintedProbes>().0.clear();
            window.refresh();
            window.draw(cx).clear(cx);
            cx.default_global::<PaintedProbes>().check()?;
            let probes = &cx.global::<PaintedProbes>().0;
            let directory = probes
                .get(DIRECTORY)
                .context("worktree directory not painted")?;
            let branch = probes.get(BRANCH).context("worktree branch not painted")?;
            if custom_label && !probes.contains_key(ALIAS) {
                bail!("custom worktree label not painted");
            }
            if directory.clipped
                || branch.clipped
                || directory.glyph_text.is_empty()
                || branch.glyph_text.is_empty()
                || directory.bounds.top() >= branch.bounds.top()
            {
                bail!(
                    "worktree row failed at width {width}, mode {mode:?}, custom {custom_label}: directory={directory:?}, branch={branch:?}"
                );
            }
            Ok(())
        })??;
    }
    eprintln!("SIDEBAR verified native Classic and Orca worktree rows at narrow and normal widths");
    Ok(())
}
