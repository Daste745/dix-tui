use std::path::Path;

use dix::DiffReport;
use misstep::Result;

use crate::profile::Profile;

#[derive(Debug)]
pub struct Diff {
    pub old: Profile,
    pub new: Profile,
    pub report: DiffReport,
}

impl Diff {
    pub fn new(old: Profile, new: Profile) -> Result<Self> {
        let report = diff_paths(&old.path, &new.path)?;
        Ok(Self { old, new, report })
    }
}

fn diff_paths(old_path: &Path, new_path: &Path) -> Result<DiffReport> {
    // TODO)) Open the store once, not for each diff call
    let store = dix::Store::open();
    let old_snap = store.query_snapshot_document(old_path)?;
    let new_snap = store.query_snapshot_document(new_path)?;
    Ok(dix::diff_store_snapshots(
        &old_snap.snapshot,
        &new_snap.snapshot,
    ))
}
