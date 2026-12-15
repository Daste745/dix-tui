use std::num::NonZeroUsize;

use dix::{DerivationSelectionStatus, DiffStatus, PackageSizeDelta, Version, VersionDiff};
use itertools::intersperse;
use ratatui::{
    style::{Color, Style, Stylize},
    text::{Span, ToSpan},
};

/// See `dix::render::status_char`
pub fn status_char(status: DiffStatus) -> Span<'static> {
    match status {
        DiffStatus::Changed | DiffStatus::Mixed => 'C'.yellow().bold(),
        DiffStatus::Upgraded => 'U'.light_cyan().bold(),
        DiffStatus::Downgraded => 'D'.magenta().bold(),
        DiffStatus::Added => 'A'.green().bold(),
        DiffStatus::Removed => 'R'.red().bold(),
    }
}

/// See `dix::render::selection_char`
pub fn selection_char(status: DerivationSelectionStatus) -> Span<'static> {
    match status {
        DerivationSelectionStatus::Selected => '*'.bold(),
        DerivationSelectionStatus::NewlySelected => '+'.bold(),
        DerivationSelectionStatus::Unselected => '.'.to_span(),
        DerivationSelectionStatus::NewlyUnselected => '-'.to_span(),
    }
}

/// See `dix::render::StatusGroup`
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StatusGroup {
    Changed,
    Added,
    Removed,
}

/// See `dix::render::status_group`
pub const fn status_group(status: DiffStatus) -> StatusGroup {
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
pub fn fmt_version_diffs(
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
/// See `dix::render::write_version`
pub fn fmt_version(version: Option<&Version>, style: impl Into<Style>) -> FormattedVersion<'_> {
    let style = style.into();
    match version {
        // TODO)) Use `version.pieces`
        Some(version) => {
            let parts = version
                .name
                // FIXME)) All separators should be uncolored, see `dix::render::write_version_piece`
                .split(".")
                .map(|part| Span::styled(part, style));
            intersperse(parts, ".".into()).collect()
        }
        None => vec!["<none>".into()],
    }
}

/// Format a version with an amount suffix, e.g. `1.2.3 ×3`
///
/// See `dix::render::write_amount_suffix`
pub fn fmt_version_with_amount<'a>(
    version: Option<&'a Version>,
    amount: NonZeroUsize,
    version_style: impl Into<Style>,
    amount_style: impl Into<Style>,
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
pub fn fmt_package_size_delta(size: PackageSizeDelta) -> Option<Span<'static>> {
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
