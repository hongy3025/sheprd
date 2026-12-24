use super::*;

pub(super) fn run(handle: WindowHandle<SheprdWindow>, cx: &mut AsyncApp) -> Result<()> {
    use crate::config::{Density, LayoutMode, Style};
    use sidebar::layout_tests::PaintedProbes;

    const DIRECTORY: &str = "native-checkout";
    const BRANCH: &str = "feature/native-worktree-branch";
    for (width, density) in [(180., Density::Compact), (360., Density::Normal)] {
        AnyWindowHandle::from(handle).update(cx, |root, window, cx| -> Result<()> {
            let view = root
                .downcast::<SheprdWindow>()
                .map_err(|_| anyhow!("unexpected root"))?;
            view.update(cx, |view, cx| {
                let mut snapshot = sidebar::layout_tests::snapshot(7);
                snapshot.workspaces[4].branch = Some(BRANCH.into());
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
                view.config.layout.mode = LayoutMode::new(density, Style::Flat);
                cx.notify();
            });
            window.resize(fixture_size(900., 600.));
            cx.default_global::<PaintedProbes>().0.clear();
            window.refresh();
            window.draw(cx).clear(cx);
            cx.default_global::<PaintedProbes>().check()?;
            let probes = &cx.global::<PaintedProbes>().0;
            let directory = probes
                .get(DIRECTORY)
                .context("worktree directory not painted")?;
            let branch = probes.get(BRANCH).context("worktree branch not painted")?;
            if directory.clipped
                || branch.clipped
                || directory.glyph_text.is_empty()
                || branch.glyph_text.is_empty()
                || directory.bounds.top() >= branch.bounds.top()
            {
                bail!("worktree directory or branch is clipped or out of order");
            }
            Ok(())
        })??;
    }
    eprintln!("SIDEBAR verified native worktree directory and branch at narrow and normal widths");
    Ok(())
}
