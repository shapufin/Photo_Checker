//! Stage 0-2: walk, exact-hash, decode, fingerprint. The only crate that
//! writes to the database during scanning.
//!
//! Concurrency model (deliberate, see Build Spec §6.2):
//!   * ONE walker thread produces paths into a bounded channel.
//!   * N worker threads pull paths, do the work, and send results back.
//!   * ONE writer thread owns the SQLite connection and batches inserts.
//!
//! Do not give each thread its own connection and hope WAL saves you. The
//! writer thread exists so that a busy database never blocks a decoder and a
//! slow disk never serialises the walk.

use pd_core::Config;
use std::path::Path;

pub mod db;
pub mod walk;

#[derive(Debug, Clone)]
pub struct ScanProgress {
    pub seen: u64,
    pub hashed: u64,
    pub decoded: u64,
    pub failed: u64,
    pub bytes_read: u64,
    pub elapsed_ms: u64,
    pub current_dir: String,
}

pub trait ProgressSink: Send {
    fn update(&mut self, p: &ScanProgress);
    fn warning(&mut self, msg: &str);
}

pub struct NullSink;
impl ProgressSink for NullSink {
    fn update(&mut self, _p: &ScanProgress) {}
    fn warning(&mut self, _m: &str) {}
}

/// Full pass. Idempotent: running it twice on the same database only fills in
/// what is missing, because every stage is keyed by `ItemId`.
pub fn run(
    root: &Path,
    cfg: &Config,
    db: &Path,
    sink: &mut dyn ProgressSink,
) -> anyhow::Result<()> {
    let _ = (root, cfg, db, sink);
    anyhow::bail!("not implemented yet: see Build Spec Section 12, milestones M1-M3")
}
