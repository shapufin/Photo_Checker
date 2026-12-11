//! Stage 6b: execute a plan. The only crate in the workspace allowed to move,
//! link, or delete anything. There is exactly one call site per operation, and
//! every one of them appends to the journal *before* the mutation is visible
//! (write-ahead), so `undo` can always reconstruct the previous state.

use pd_core::PlannedAction;
use std::path::Path;

pub mod journal;
pub mod undo;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApplyOutcome {
    Created,
    SkippedExists,
    Failed,
}

/// Execute one action. Rules:
///  * never overwrite: if `dest` exists, compare content; identical -> skip,
///    different -> write `dest.1`, `dest.2`, ... and record it
///  * cross-device hardlink (EXDEV) falls back to copy, and the fallback is
///    recorded so `undo` knows it must unlink a real file
///  * fsync the destination when `cfg.apply.fsync`, and fsync the parent dir
pub fn apply_one(_a: &PlannedAction, _dry_run: bool) -> anyhow::Result<ApplyOutcome> {
    anyhow::bail!("apply is not implemented yet: milestone M6")
}

pub struct ApplyReport {
    pub created: u64,
    pub skipped: u64,
    pub failed: u64,
    pub bytes_copied: u64,
}

pub fn apply_plan(_plan_path: &Path, _dry_run: bool) -> anyhow::Result<ApplyReport> {
    anyhow::bail!("apply is not implemented yet: milestone M6")
}
