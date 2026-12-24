//! Herdr's own rows, after its terminal client: a status dot, the name over
//! its branch or agent, tree guides for worktrees, and the pull request on
//! the right edge. Density and style decide spacing and which lines show.

use super::super::{
    ARROW_RESERVE,
    agents::agent_labels,
    cell::{AgentRow, RowContext, RowLayout, RowState, WorkspaceRow},
    line_height,
    row::{RowExtras, RowIcon, RowKind, RowTree},
    scaled,
};
use crate::window::SheprdWindow;
use gpui::{prelude::*, *};

pub(in super::super) struct Herdr;

impl RowLayout for Herdr {
    fn workspace(&self, row: WorkspaceRow<'_>, state: RowState, cx: &RowContext<'_>) -> Div {
        let density = cx.look.density;
        let badge_lines = row.badge.as_ref().map_or(0, |badge| badge.lines(&density));
        let branch = row.branch().unwrap_or("");
        let directory = row
            .lines
            .is_empty()
            .then_some(row.worktree_path)
            .flatten()
            .and_then(crate::sidebar::worktree_directory_name);
        let show_worktree_branch = directory.is_some() && !branch.is_empty();
        let text_lines = if row.lines.is_empty() {
            if density.workspace_details() || show_worktree_branch {
                2
            } else {
                1
            }
        } else {
            row.lines.len().max(badge_lines).max(1)
        };
        let (status, upstream) = (row.status(), row.upstream());
        let workspace_id = row.workspace.id.as_str();
        let custom_label = row.workspace.custom_label;
        let WorkspaceRow {
            label,
            tree,
            icon,
            fold,
            grouped,
            badge,
            removing,
            lines,
            summary,
            pane_strip,
            summary_status,
            ..
        } = row;
        let plain_name = [(label, true)];
        let directory_name = [(directory.unwrap_or(label), true)];
        let custom_name = [(directory.unwrap_or(label), true), (label, false)];
        let name = match directory {
            Some(_) if custom_label => &custom_name[..],
            Some(_) => &directory_name[..],
            None => &plain_name[..],
        };
        let arrow = fold.map(|fold| {
            fold.element(cx.theme)
                .w(px(scaled(cx.font, ARROW_RESERVE) - density.gap()))
                .h(px(line_height(cx.font) * text_lines as f32))
                .text_size(px(scaled(cx.font, 16.)))
        });
        super::super::row::row(
            label,
            name,
            branch,
            RowKind::Workspace,
            status,
            cx.indicators,
            removing,
            state,
            tree,
            grouped,
            icon,
            arrow,
            badge,
            upstream,
            None,
            &lines,
            RowExtras {
                workspace_id: Some(workspace_id),
                summary,
                pane_strip,
                workspace_status: summary_status.as_ref(),
                force_child_detail: show_worktree_branch,
                agent: None,
            },
            cx,
            None,
        )
    }

    fn trunk_below(&self, key: &str, tree: RowTree, cx: &RowContext<'_>) -> Option<Div> {
        let gutter = super::super::row::tree_gutter(cx);
        super::super::row::trunk_below(key, tree, gutter, cx)
    }

    fn agent(
        &self,
        agent: AgentRow<'_>,
        state: RowState,
        cx: &RowContext<'_>,
        window_cx: Option<&mut Context<SheprdWindow>>,
    ) -> Div {
        let (name, detail) = agent_labels(agent.name, agent.place, cx.host, agent.pane.as_deref());
        super::super::row::row(
            &agent.key,
            &name,
            detail,
            RowKind::Agent(agent.icon),
            agent.status,
            cx.indicators,
            false,
            state,
            RowTree::None,
            false,
            RowIcon::None,
            None,
            None,
            None,
            agent.status_text.as_deref(),
            &agent.lines,
            RowExtras {
                agent: Some(&agent),
                ..RowExtras::default()
            },
            cx,
            window_cx,
        )
    }
}
