//! Filesystem traversal. One thread, depth-first, streaming. Never collects a
//! `Vec<PathBuf>` of the whole tree: at 10M files that is 1-2 GB of paths and
//! it is the single most common way these tools run out of RAM.

use pd_core::Config;
use std::path::Path;

pub struct WalkItem {
    pub path: std::path::PathBuf,
    /// Depth relative to the root; used for quarantine path mirroring.
    pub depth: u16,
    /// False when the directory could not be read (permissions, bad sector).
    pub readable: bool,
}

/// Calls `f` for every regular file under `root`. Honours exclude patterns,
/// `one_filesystem`, and skips symlinks unless configured otherwise.
///
/// Implementation notes for the building AI:
///  * use `walkdir` with `follow_links(cfg.follow_symlinks)`
///  * `same_file_system(true)` when `cfg.one_filesystem`
///  * an error on a directory is a warning, not a failure: recovered
///    filesystems have unreadable directories everywhere
pub fn walk<F>(_root: &Path, _cfg: &Config, _f: F) -> anyhow::Result<()>
where
    F: FnMut(WalkItem),
{
    anyhow::bail!("walk is not implemented yet: milestone M1")
}
