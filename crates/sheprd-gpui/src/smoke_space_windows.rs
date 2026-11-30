use crate::{
    SheprdWindow,
    window::ownership::resolve_space_group,
    window_ownership::{SessionRoute, SpaceKey},
    window_state::WindowState,
};
#[cfg(not(target_os = "macos"))]
use crate::{
    window::{
        main_window::MainWindow,
        ownership::{close_window_record, reopen_window_record},
    },
    window_ownership::SpaceGroup,
};
use anyhow::{Context as _, Result, anyhow, bail};
use gpui::{AsyncApp, WindowHandle};
use sheprd_session::Keeper;

pub(super) async fn move_primary_to_empty_window(
    source: WindowHandle<SheprdWindow>,
    destination: WindowHandle<SheprdWindow>,
    source_workspace: &str,
    cx: &mut AsyncApp,
) -> Result<(WindowHandle<SheprdWindow>, String)> {
    let (source_id, destination_id) = cx.update(|cx| -> Result<_> {
        let state = cx
            .try_global::<WindowState>()
            .context("window ownership is not installed")?;
        Ok((
            state
                .logical_id_for(source.window_id())
                .context("the source has no logical identity")?,
            state
                .logical_id_for(destination.window_id())
                .context("the new window has no logical identity")?,
        ))
    })?;
    let empty = cx.update(|cx| {
        cx.global::<WindowState>()
            .owned_spaces(destination_id)
            .is_empty()
    });
    if !empty {
        bail!("a newly created window unexpectedly owns Spaces");
    }

    let group = source
        .update(cx, |view, _, cx| -> Result<SpaceGroup> {
            let snapshot = view
                .live
                .snapshot
                .as_ref()
                .context("the source has no workspace snapshot")?;
            let endpoint = view
                .endpoints
                .get(view.selected_endpoint)
                .context("the source has no selected endpoint")?;
            let route = SessionRoute::for_endpoint(endpoint, Keeper::Herdr1)?;
            let state = cx
                .try_global::<WindowState>()
                .context("window ownership is not installed")?;
            for workspace in &snapshot.workspaces {
                if workspace.workspace_id == source_workspace {
                    continue;
                }
                let Ok(key) = SpaceKey::new(
                    route.clone(),
                    Keeper::Herdr1,
                    workspace.workspace_id.clone(),
                ) else {
                    continue;
                };
                let Ok(group) = resolve_space_group(view, &key) else {
                    continue;
                };
                if group.primary().workspace_id != source_workspace
                    && !group
                        .children()
                        .iter()
                        .any(|child| child.workspace_id == source_workspace)
                    && state.owner(group.primary()) == Some(source_id)
                {
                    return Ok(group);
                }
            }
            Err(anyhow!(
                "the source has no other owned primary Space to move"
            ))
        })
        .context("resolving an owned primary Space")??;

    source
        .update(cx, |view, _, view_cx| {
            view.move_space_group(&group, destination_id, view_cx)
        })
        .context("moving the primary Space group")??;

    let moved = cx.update(|cx| {
        cx.global::<WindowState>()
            .owns_group(&group, destination_id)
    });
    if !moved {
        bail!("the destination does not own the complete primary Space group");
    }
    let primary = group.primary().workspace_id.clone();
    eprintln!(
        "GUI space window ownership verified: empty_new_window=true group_owner=true primary={primary} children={}",
        group.children().len()
    );
    #[cfg(not(target_os = "macos"))]
    let destination = close_and_reopen(destination, destination_id, &group, cx)?;
    Ok((destination, primary))
}

#[cfg(not(target_os = "macos"))]
fn close_and_reopen(
    destination: WindowHandle<SheprdWindow>,
    logical_id: crate::window_ownership::LogicalWindowId,
    group: &SpaceGroup,
    cx: &mut AsyncApp,
) -> Result<WindowHandle<SheprdWindow>> {
    let old_runtime_id = destination.window_id();
    cx.update(|cx| close_window_record(logical_id, old_runtime_id, cx))
        .context("closing the owned native instance")?;
    let closed = cx.update(|cx| {
        let state = cx.global::<WindowState>();
        state.record(logical_id).is_some_and(|record| !record.open)
            && state.runtime_id_for(logical_id).is_none()
            && state.owns_group(group, logical_id)
    });
    if !closed {
        bail!("closing the native instance lost its logical Space ownership");
    }

    let runtime_id = cx
        .update(|cx| reopen_window_record(logical_id, cx))
        .context("reopening the owned logical window")?;
    let reopened = cx
        .update(|cx| {
            MainWindow::all(cx)
                .into_iter()
                .find(|window| window.window_id() == runtime_id)
                .and_then(|window| match window {
                    MainWindow::Root(window) => Some(window),
                    _ => None,
                })
        })
        .context("finding the reopened native window")?;
    let identity_matches = cx.update(|cx| {
        cx.global::<WindowState>().logical_id_for(runtime_id) == Some(logical_id)
            && cx.global::<WindowState>().owns_group(group, logical_id)
    });
    if !identity_matches {
        bail!("reopening changed the logical window or Space owner");
    }
    eprintln!(
        "GUI logical window reopen verified: closed_record_preserved=true same_logical_id=true reopened=true"
    );
    Ok(reopened)
}
