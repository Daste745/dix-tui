use dix::{ChangeKind, DerivationSelectionStatus, PackageDiff, RenderOptions};
use itertools::intersperse;
use ratatui::{
    buffer::Buffer,
    layout::{Constraint, Layout, Rect},
    style::{
        Color::{self},
        Modifier, Stylize,
    },
    symbols::merge::MergeStrategy,
    text::{Line, Span, Text, ToLine, ToSpan},
    widgets::{
        Block, BorderType, Borders, List, ListState, Scrollbar, ScrollbarOrientation,
        ScrollbarState, StatefulWidget, Widget,
    },
};

use crate::{diff::Diff, profile::Profile};

use dix_tui::render::{
    diff::{
        StatusGroup, fmt_package_size_delta, fmt_version_diffs, selection_char, status_char,
        status_group,
    },
    stats::{hidden_note, path_stats, pluralize_diff, size_diff},
};

#[derive(Debug, Clone, Default)]
pub struct DiffPane<'a> {
    diff: Option<&'a Diff>,
    lines: Vec<Line<'a>>,
    hidden: usize,
}

impl<'a> DiffPane<'a> {
    pub fn new(diff: Option<&'a Diff>, render_options: &'a RenderOptions) -> Self {
        // TODO)) Cache this somewhere, to skip re-computing on each frame
        let (lines, hidden) = match diff {
            Some(diff) => diff_lines(diff, render_options),
            None => (Vec::new(), 0),
        };
        Self {
            diff,
            lines,
            hidden,
        }
    }
}

impl StatefulWidget for DiffPane<'_> {
    type State = DiffPaneState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut Self::State) {
        let Some(diff) = self.diff else { return };

        let header = header_text(diff);
        let stats = stats_text(diff, self.hidden);

        let [top, main, bottom] = area.layout(&Layout::vertical([
            Constraint::Length(header.height() as u16 + 1), // +1 for border
            Constraint::Fill(1),
            Constraint::Length(stats.height() as u16 + 1), // +1 for border
        ]));

        render_header(top, buf, header);
        render_report(main, buf, self.lines, &mut state.list_state);
        render_stats(bottom, buf, stats);
    }
}

fn header_text(diff: &Diff) -> Text<'_> {
    Text::from(vec![
        profile_line("<<<".bold().red(), &diff.old),
        profile_line(">>>".bold().green(), &diff.new),
    ])
}

fn profile_line<'a>(marker: Span<'a>, profile: &'a Profile) -> Line<'a> {
    Line::from(vec![
        marker,
        " ".into(),
        profile.canonical_path.to_string_lossy().into(),
        " ".into(),
        format!("({})", profile.generation).dim(),
    ])
}

fn stats_text(diff: &Diff, hidden: usize) -> Text<'static> {
    let mut lines = vec![
        path_stats(&diff.report.path_stats),
        size_diff(&diff.report.size_old, &diff.report.size_new),
    ];

    // TODO)) Don't hide this completely when "full" view is enabled,
    //        so it's clear that it's on and showing normally hidden entries.
    if hidden > 0 {
        lines.push(hidden_note(hidden));
    }

    Text::from(lines)
}

fn render_header(area: Rect, buf: &mut Buffer, content: Text) {
    let block = Block::new()
        .borders(Borders::BOTTOM)
        .merge_borders(MergeStrategy::Exact)
        .border_type(BorderType::Plain)
        .border_style(Color::DarkGray);
    let inner_area = block.inner(area);

    block.render(area, buf);
    content.render(inner_area, buf);
}

fn render_report(area: Rect, buf: &mut Buffer, diff_lines: Vec<Line>, list_state: &mut ListState) {
    let [content, scrollbar_area] = area.layout(&Layout::horizontal([
        Constraint::Fill(1),
        Constraint::Length(1),
    ]));

    let diff_lines_len = diff_lines.len();
    if diff_lines_len == 0 {
        let text = Text::from(vec![
            "NO PACKAGE DIFFS".to_line(),
            "profiles are identical".to_line(),
        ])
        .dim()
        .centered();
        let area = content.centered_vertically(Constraint::Length(text.height() as u16));
        text.render(area, buf);
    } else {
        let list = List::new(diff_lines).highlight_style(Modifier::BOLD);
        StatefulWidget::render(list, content, buf, list_state);
    }

    let scrollbar = Scrollbar::new(ScrollbarOrientation::VerticalRight);
    let mut scrollbar_state =
        ScrollbarState::new(diff_lines_len).position(list_state.selected().unwrap_or(0));
    scrollbar.render(scrollbar_area, buf, &mut scrollbar_state);

    // TODO)) Horizontal scroll for big diffs
    //        This will need some layout adjustments,
    //        Because we handle left/right as changing panes.
}

fn diff_lines<'a>(diff: &'a Diff, options: &'a RenderOptions) -> (Vec<Line<'a>>, usize) {
    let mut diffs = diff.report.diffs.iter().collect::<Vec<_>>();
    diffs.sort_by(|a, b| {
        status_group(a.status())
            .cmp(&status_group(b.status()))
            .then_with(|| a.name.cmp(&b.name))
            .then_with(|| a.status().cmp(&b.status()))
    });
    let max_name_len = diffs
        .iter()
        .filter(|diff| diff_visible(diff, &options))
        .map(|diff| diff.name.len())
        .max()
        .unwrap_or(0);

    let grouped = diffs.chunk_by(|a, b| status_group(a.status()) == status_group(b.status()));
    let mut lines = Vec::new();
    let mut hidden = 0;

    for chunk in grouped {
        let group = status_group(chunk[0].status());
        let (shown, group_hidden): (Vec<&PackageDiff>, Vec<_>) =
            chunk.iter().partition(|diff| diff_visible(diff, &options));
        hidden += group_hidden.len();

        if shown.is_empty() {
            continue;
        }

        if !lines.is_empty() {
            lines.push(Line::default());
        }

        let header = match group {
            StatusGroup::Changed => "CHANGED",
            StatusGroup::Added => "ADDED",
            StatusGroup::Removed => "REMOVED",
        }
        .bold();
        let count = format!("({})", shown.len());

        lines.push(Line::from(vec![header, " ".into(), count.dim()]).bold());

        for diff in shown {
            lines.push(diff_line(diff, max_name_len));
        }

        if group_hidden.len() > 0 {
            lines.push(Line::from(
                format!(
                    "     {} {} hidden",
                    group_hidden.len(),
                    pluralize_diff(group_hidden.len())
                )
                .italic()
                .dim(),
            ));
        }
    }

    (lines, hidden)
}

// TODO)) Remove once exposed by `dix` and use `options.shows` directly
// See `dix::render::RenderOptions::shows`
fn diff_visible(diff: &PackageDiff, options: &RenderOptions) -> bool {
    options.full
        || diff.kind() == ChangeKind::Version
        || diff.size.delta().bytes().abs() >= options.min_size_delta.bytes()
}

fn diff_line(diff: &PackageDiff, max_line_len: usize) -> Line<'_> {
    let name = match diff.selection {
        DerivationSelectionStatus::Selected | DerivationSelectionStatus::NewlySelected => {
            diff.name.to_span()
        }
        DerivationSelectionStatus::Unselected | DerivationSelectionStatus::NewlyUnselected => {
            diff.name.to_span().dim()
        }
    };

    let mut parts = vec![
        "[".into(),
        status_char(diff.status()),
        selection_char(diff.selection),
        "] ".into(),
        name,
        // Pad by max_line_len - name_len, with always at least 1 space
        " ".repeat(max_line_len.saturating_sub(diff.name.len()) + 1)
            .into(),
    ];

    let mut wrote_version_diffs = false;
    if let Some(change) = &diff.change {
        let (old_versions, new_versions) =
            fmt_version_diffs(&change.versions, change.has_omitted_versions);

        let sep = if !old_versions.is_empty() && !new_versions.is_empty() {
            Some(" -> ".to_span())
        } else {
            None
        };

        parts.extend(intersperse(old_versions, vec![", ".into()]).flatten());
        if let Some(sep) = sep {
            parts.push(sep);
        }
        parts.extend(intersperse(new_versions, vec![", ".into()]).flatten());

        wrote_version_diffs = true;
    }

    if let Some(size_delta) = fmt_package_size_delta(diff.size) {
        if wrote_version_diffs {
            parts.push(", ".into())
        }
        parts.push(size_delta);
        // Added/removed already show the size delta,
        // so only show the new size for changed packages
        if status_group(diff.status()) == StatusGroup::Changed {
            parts.push(format!(" ({})", diff.size.new).into());
        }
    }

    Line::from(parts)
}

fn render_stats(area: Rect, buf: &mut Buffer, stats: Text) {
    let block = Block::new()
        .borders(Borders::TOP)
        .merge_borders(MergeStrategy::Exact)
        .border_type(BorderType::Plain)
        .border_style(Color::DarkGray);
    let inner_area = block.inner(area);

    block.render(area, buf);
    stats.render(inner_area, buf);
}

#[derive(Debug, Clone)]
pub struct DiffPaneState {
    pub list_state: ListState,
}

impl DiffPaneState {
    pub fn new() -> Self {
        DiffPaneState {
            list_state: ListState::default().with_selected(Some(0)),
        }
    }

    /// Select the next line.
    pub fn next(&mut self) {
        self.list_state.select_next();
    }

    /// Select the previous line.
    pub fn prev(&mut self) {
        self.list_state.select_previous();
    }

    /// Select the first line.
    pub fn first(&mut self) {
        self.list_state.select_first();
    }

    /// Select the last line.
    pub fn last(&mut self) {
        self.list_state.select_last();
    }
}
