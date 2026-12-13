use std::path::Path;

use dix::{DiffReport, Store};
use misstep::Result;

use crate::profile::Profile;

#[derive(Debug)]
pub struct Diff {
    pub old: Profile,
    pub new: Profile,
    pub report: DiffReport,
}

impl Diff {
    pub fn new(old: Profile, new: Profile, store: &Store) -> Result<Self> {
        let report = diff_paths(&old.path, &new.path, store)?;
        Ok(Self { old, new, report })
    }
}

fn diff_paths(old_path: &Path, new_path: &Path, store: &Store) -> Result<DiffReport> {
    let old_snap = store.query_snapshot_document(old_path)?;
    let new_snap = store.query_snapshot_document(new_path)?;
    Ok(dix::diff_store_snapshots(
        &old_snap.snapshot,
        &new_snap.snapshot,
    ))
}
