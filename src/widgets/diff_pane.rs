use std::{cmp::Ordering, num::NonZeroUsize};

use dix::{
    ChangeKind, DerivationSelectionStatus, DiffStatus, PackageDiff, PackageSizeDelta, PathStats,
    RenderOptions, Size, Version, VersionDiff,
};
use itertools::intersperse;
use ratatui::{
    buffer::Buffer,
    layout::{Constraint, Layout, Rect},
    style::{
        Color::{self},
        Modifier, Style, Stylize,
    },
    symbols::merge::MergeStrategy,
    text::{Line, Span, Text, ToSpan},
    widgets::{
        Block, BorderType, Borders, List, ListState, Scrollbar, ScrollbarOrientation,
        ScrollbarState, StatefulWidget, Widget,
    },
};

use crate::{diff::Diff, profile::Profile};

#[derive(Debug, Clone, Default)]
pub struct DiffPane<'a> {
    diff: Option<&'a Diff>,
    lines: Vec<Line<'a>>,
    hidden: usize,
}

impl<'a> DiffPane<'a> {
    pub fn new(diff: Option<&'a Diff>) -> Self {
        let options = RenderOptions::default();

        // TODO)) Cache this somewhere, to skip re-computing on each frame
        let (lines, hidden) = match diff {
            Some(diff) => diff_lines(diff, options),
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

    if hidden > 0 {
        lines.push(hidden_note(hidden));
    }

    Text::from(lines)
}

fn path_stats(stats: &PathStats) -> Line<'static> {
    Line::from(vec![
        "PATHS".bold(),
        ": ".into(),
        stats.old.red(),
        " -> ".into(),
        stats.new.green(),
        " (".into(),
        format!("+{}", stats.added).green(),
        ", ".into(),
        format!("-{}", stats.removed).red(),
        ")".into(),
    ])
}

fn size_diff(size_old: &Size, size_new: &Size) -> Line<'static> {
    let size_diff = size_new - size_old;
    let size_diff = match size_diff.bytes().cmp(&0) {
        Ordering::Less => size_diff.to_string().red(),
        Ordering::Equal => size_diff.to_string().into(),
        Ordering::Greater => format!("+{}", size_diff).green(),
    };
    Line::from(vec![
        "SIZE".bold(),
        ": ".into(),
        size_old.to_string().red(),
        " -> ".into(),
        size_new.to_string().green(),
        " (".into(),
        size_diff,
        ")".into(),
    ])
}

fn hidden_note(hidden: usize) -> Line<'static> {
    // TODO)) Some way of showing hidden entries (e.g. key `f`)
    Line::from(vec![
        "NOTE".bold(),
        ": ".into(),
        hidden.to_string().yellow(),
        " hidden".into(),
    ])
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
    let list = List::new(diff_lines).highlight_style(Modifier::BOLD);
    StatefulWidget::render(list, content, buf, list_state);

    let scrollbar = Scrollbar::new(ScrollbarOrientation::VerticalRight);
    let mut scrollbar_state =
        ScrollbarState::new(diff_lines_len).position(list_state.selected().unwrap_or(0));
    scrollbar.render(scrollbar_area, buf, &mut scrollbar_state);

    // TODO)) Horizontal scroll for big diffs
    //        This will need some layout adjustments,
    //        Because we handle left/right as changing panes.
}

fn diff_lines(diff: &Diff, options: RenderOptions) -> (Vec<Line<'_>>, usize) {
    let mut diffs = diff.report.diffs.iter().collect::<Vec<_>>();
    diffs.sort_by(|a, b| {
        status_group(a.status())
            .cmp(&status_group(b.status()))
            .then_with(|| a.name.cmp(&b.name))
            .then_with(|| a.status().cmp(&b.status()))
    });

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
            lines.push(diff_line(diff));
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

fn diff_line(diff: &PackageDiff) -> Line<'_> {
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
        // TODO)) Align all lines to the max name width
        " ".into(),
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
    }

    Line::from(parts)
}

/// See `dix::render::status_char`
fn status_char(status: DiffStatus) -> Span<'static> {
    match status {
        DiffStatus::Changed | DiffStatus::Mixed => 'C'.yellow().bold(),
        DiffStatus::Upgraded => 'U'.light_cyan().bold(),
        DiffStatus::Downgraded => 'D'.magenta().bold(),
        DiffStatus::Added => 'A'.green().bold(),
        DiffStatus::Removed => 'R'.red().bold(),
    }
}

/// See `dix::render::selection_char`
fn selection_char(status: DerivationSelectionStatus) -> Span<'static> {
    match status {
        DerivationSelectionStatus::Selected => '*'.bold(),
        DerivationSelectionStatus::NewlySelected => '+'.bold(),
        DerivationSelectionStatus::Unselected => '.'.to_span(),
        DerivationSelectionStatus::NewlyUnselected => '-'.to_span(),
    }
}

/// See `dix::render::StatusGroup`
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum StatusGroup {
    Changed,
    Added,
    Removed,
}

/// See `dix::render::status_group`
const fn status_group(status: DiffStatus) -> StatusGroup {
    match status {
        DiffStatus::Changed | DiffStatus::Mixed | DiffStatus::Upgraded | DiffStatus::Downgraded => {
            StatusGroup::Changed
        }
        DiffStatus::Added => StatusGroup::Added,
        DiffStatus::Removed => StatusGroup::Removed,
    }
}

type FormattedVersion<'a> = Vec<Span<'a>>;

/// Build a vec of formatted spans for old and new versions
///
/// See `dix::render::fmt_version_diffs`
fn fmt_version_diffs(
    diffs: &[VersionDiff],
    has_omitted_versions: bool,
) -> (Vec<FormattedVersion<'_>>, Vec<FormattedVersion<'_>>) {
    let mut old_parts: Vec<FormattedVersion> = Vec::new();
    let mut new_parts: Vec<FormattedVersion> = Vec::new();

    for diff in diffs {
        match diff {
            VersionDiff::Removed(old) => new_parts.push(fmt_version_with_amount(
                old.version.as_ref(),
                old.amount,
                Color::Red,
                Color::Red,
            )),
            VersionDiff::Added(new) => new_parts.push(fmt_version_with_amount(
                new.version.as_ref(),
                new.amount,
                Color::Green,
                Color::Green,
            )),
            VersionDiff::Changed { old, new } => {
                if old == new {
                    continue;
                }

                let (old_amount_color, new_amount_color) = if old.amount == new.amount {
                    (Color::Yellow, Color::Yellow)
                } else {
                    (Color::Red, Color::Green)
                };
                let (old_version, new_version) = match (&old.version, &new.version) {
                    (Some(old), Some(new)) => (Some(old), Some(new)),
                    _ => (old.version.as_ref(), new.version.as_ref()),
                };

                // TODO)) Color changed version segment pairs, not the whole version,
                //        like `dix::render::fmt_single_version_diff`
                old_parts.push(fmt_version_with_amount(
                    old_version,
                    old.amount,
                    Color::Red,
                    old_amount_color,
                ));
                new_parts.push(fmt_version_with_amount(
                    new_version,
                    new.amount,
                    Color::Green,
                    new_amount_color,
                ));
            }
            VersionDiff::AmountChanged {
                version,
                old_amount,
                new_amount,
            } => {
                old_parts.push(fmt_version_with_amount(
                    version.as_ref(),
                    *old_amount,
                    Color::Yellow,
                    Color::Red,
                ));
                new_parts.push(fmt_version_with_amount(
                    version.as_ref(),
                    *new_amount,
                    Color::Yellow,
                    Color::Green,
                ));
            }
        }
    }

    if has_omitted_versions {
        let unchanged = "<unchanged>".blue().italic();
        old_parts.push(vec![unchanged.clone()]);
        new_parts.push(vec![unchanged]);
    }

    (old_parts, new_parts)
}

/// Format a version number, e.g. `1.2.3`, or `<none>` if the version is none
///
/// See `dix::render::write_version``
fn fmt_version<S: Into<Style>>(version: Option<&Version>, style: S) -> FormattedVersion<'_> {
    // TODO)) Don't color dots, only version parts
    match version {
        Some(version) => vec![version.name.to_span().style(style)],
        None => vec!["<none>".into()],
    }
}

/// Format a version with an amount suffix, e.g. `1.2.3 ×3`
///
/// See `dix::render::write_amount_suffix`
fn fmt_version_with_amount<'a, S: Into<Style>>(
    version: Option<&'a Version>,
    amount: NonZeroUsize,
    version_style: S,
    amount_style: S,
) -> FormattedVersion<'a> {
    let mut parts = fmt_version(version, version_style);
    if amount.get() > 1 {
        let amount = amount.get().to_string();
        parts.push(" ×".into());
        parts.push(Span::styled(amount, amount_style));
    }
    parts
}

/// Format a package size delta, e.g. `+1.2 MiB` or `-12.5 KiB`
///
/// See `dix::render::fmt_package_size_delta`
fn fmt_package_size_delta(size: PackageSizeDelta) -> Option<Span<'static>> {
    if size.delta().bytes().abs() <= 8 * 1024 {
        return None;
    }

    let delta = size.delta();
    if delta.bytes() > 0 {
        Some(format!("+{delta}").light_cyan())
    } else {
        Some(delta.to_string().magenta())
    }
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
