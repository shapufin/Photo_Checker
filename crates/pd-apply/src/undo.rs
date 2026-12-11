//! Reverses a journal. This crate is the *only* place `remove_file` may appear;
//! `tests/no_delete_elsewhere.rs` greps the workspace and fails the build if
//! that is violated.

use crate::journal::Entry;

/// Undo in reverse order. For each `Link`, unlink the destination only if it is
/// still a hardlink to the source (same inode, link count > 1). For each `Copy`,
/// unlink only if the recorded hash still matches. If neither holds, leave the
/// file alone and print a warning: the user edited it since.
pub fn undo_journal(_path: &std::path::Path, _dry_run: bool) -> anyhow::Result<u64> {
    anyhow::bail!("undo is not implemented yet: milestone M6")
}

#[allow(dead_code)] // Reserved for the journal-verified undo implementation in M6.
fn unlink(_p: &std::path::Path) -> std::io::Result<()> {
    std::fs::remove_file(_p)
}

pub fn replay(_entries: &[Entry]) {}
