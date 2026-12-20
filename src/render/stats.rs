use std::cmp::Ordering;

use dix::{PathStats, Size};
use ratatui::{style::Stylize, text::Line};

/// Format path stats of a report as `PATHS: 1000 -> 1002 (+83, -81)`
///
/// See `dix::render::write_path_stats`
pub fn path_stats(stats: &PathStats) -> Line<'static> {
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

/// Format size diff of a report as `SIZE: 3.37 GiB -> 3.41 GiB (+41.1 MiB)`
///
/// See `dix::render::write_size_diff`
pub fn size_diff(size_old: &Size, size_new: &Size) -> Line<'static> {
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

/// Format a "<n> hidden diff(s)" note with a keyboard shortcut hint
///
/// See `dix::render::write_hidden_note`
pub fn hidden_note(hidden: usize) -> Line<'static> {
    Line::from(vec![
        "NOTE".bold(),
        ": ".into(),
        hidden.to_string().yellow(),
        format!(" {} hidden ", pluralize_diff(hidden)).into(),
        "(press f to show)".dim(),
    ])
}

pub fn pluralize_diff(hidden: usize) -> &'static str {
    if hidden == 1 { "diff" } else { "diffs" }
}
