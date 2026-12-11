//! Append-only journal. One JSON line per mutation, written and fsynced before
//! the mutation itself. Format is stable; `undo` reads it backwards.

use serde::{Deserialize, Serialize};
use std::io::Write;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op")]
pub enum Entry {
    Link {
        src: String,
        dest: String,
    },
    Copy {
        src: String,
        dest: String,
        bytes: u64,
        sha: String,
    },
    Move {
        src: String,
        dest: String,
    },
    Sidecar {
        path: String,
    },
    /// Emitted after an operation succeeded; a missing `done` means the process
    /// died mid-operation and `undo` must inspect the destination itself.
    Done {
        dest: String,
    },
}

pub struct Journal {
    file: std::fs::File,
}

impl Journal {
    pub fn open(path: &std::path::Path) -> std::io::Result<Self> {
        let f = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)?;
        Ok(Self { file: f })
    }

    pub fn record(&mut self, e: &Entry) -> std::io::Result<()> {
        let line = serde_json::to_vec(e)?;
        self.file.write_all(&line)?;
        self.file.write_all(b"\n")?;
        self.file.sync_data()
    }
}
