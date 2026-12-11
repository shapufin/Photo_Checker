//! Domain types shared by every crate. No I/O, no decoding, no threads.
//!
//! Nothing in this crate may depend on `std::fs`. That is enforced by the
//! architecture test in `tests/no_io.rs` (see Build Spec §9, invariant I7).

pub mod config;
pub mod ids;

pub use config::Config;
pub use ids::{ClusterId, ItemId, RunId};

use serde::{Deserialize, Serialize};

pub const SCHEMA_VERSION: u32 = 1;

/// Bumped whenever the fingerprint algorithm changes; invalidates cached hashes.
pub const FINGERPRINT_VERSION: u8 = 1;

/// A file discovered by the walker. Identity = (root, path), never the basename.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Item {
    pub id: ItemId,
    pub path: String,
    pub root: String,
    pub size: u64,
    pub mtime_unix: i64,
    pub ext: String,
    /// Detected container by magic bytes, independent of the extension.
    pub sniffed_format: Option<Format>,
    pub kind: MediaKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Format {
    Jpeg,
    Png,
    Webp,
    Gif,
    Tiff,
    Bmp,
    Heif,
    Raw,
    Other,
}

/// Non-images are recorded but never fingerprinted. This is what keeps
/// `Thumbs.db` and `*.lrprev` out of the duplicate graph.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MediaKind {
    Image,
    /// Decodable preview of an image (embedded EXIF thumb, sidecar preview).
    Preview,
    Video,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HashAlgo {
    Blake3Full,
    Blake3HeadTail,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContentHash {
    pub item: ItemId,
    pub algo: HashAlgo,
    pub hex: String,
    /// How much of the file was read, in bytes. Used to prove a head/tail
    /// match was not a truncation artefact.
    pub bytes_hashed: u64,
}

/// The perceptual fingerprint. All four hashes are always computed.
/// See Build Spec §6.5 for why four and not one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Fingerprint {
    pub dhash: u64,
    pub phash: u64,
    pub whash: u64,
    /// Dominant colour, 3 bits per channel.
    pub colour: u16,
    /// Quantised to 1/64 steps to survive rounding in re-encodes.
    pub aspect_q: u16,
    /// Decoded pixel dimensions of the (possibly downscaled) source.
    pub width: u32,
    pub height: u32,
}

impl Fingerprint {
    /// Hamming distance over the gradient hash — the cheapest pre-filter.
    pub fn d(&self, other: &Fingerprint) -> u32 {
        (self.dhash ^ other.dhash).count_ones()
    }
    pub fn all_distances(&self, other: &Fingerprint) -> (u32, u32, u32) {
        (
            (self.dhash ^ other.dhash).count_ones(),
            (self.phash ^ other.phash).count_ones(),
            (self.whash ^ other.whash).count_ones(),
        )
    }
    /// 16-bit band for multi-index hashing (Build Spec §6.6).
    pub fn band(&self, n: u8) -> u16 {
        ((self.dhash >> (u32::from(n) * 16)) & 0xFFFF) as u16
    }
}

/// One bit per defect class. Stored as an integer so new classes are additive
/// and old databases keep working (Build Spec §7.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DefectFlags(pub u32);

impl DefectFlags {
    pub const NONE: DefectFlags = DefectFlags(0);
    pub const TRUNCATED: u32 = 1 << 0;
    pub const DECODE_FAIL: u32 = 1 << 1;
    pub const PARTIAL_SCAN: u32 = 1 << 2;
    pub const HEADER_BAD: u32 = 1 << 3;
    pub const EXT_MISMATCH: u32 = 1 << 4;
    pub const ZERO_BYTES: u32 = 1 << 5;
    pub const SUSPICIOUS_SIZE: u32 = 1 << 6;
    pub const UNIFORM_GREY: u32 = 1 << 7;
    pub const UNIFORM_BLACK: u32 = 1 << 8;
    pub const BAND_CORRUPTION: u32 = 1 << 9;
    pub const EMPTY_METADATA: u32 = 1 << 10;
    pub const IO_ERROR: u32 = 1 << 11;

    pub fn has(self, flag: u32) -> bool {
        self.0 & flag != 0
    }
    pub fn with(self, flag: u32) -> Self {
        DefectFlags(self.0 | flag)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CorruptionVerdict {
    pub item: ItemId,
    /// 0.0 = certainly fine, 1.0 = certainly damaged.
    pub severity: f32,
    pub flags: DefectFlags,
    /// Human sentence shown in the GUI. Never used for logic.
    pub reason: String,
    /// Set when truncation is detected: estimated original byte length.
    pub estimated_original_bytes: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Cluster {
    pub id: ClusterId,
    pub kind: ClusterKind,
    pub canonical: ItemId,
    pub members: Vec<ItemId>,
    /// Lowest pairwise similarity that still joined this cluster.
    pub weakest_score: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClusterKind {
    /// Byte-identical.
    Exact,
    /// Same picture, re-encoded / resized / lightly edited.
    Visual,
    /// Same shot, heavier edit. Reported separately, never auto-applied.
    Similar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ActionKind {
    /// Create a hard link in the quarantine tree.
    Hardlink,
    /// Copy bytes into the quarantine tree.
    Copy,
    /// Move into the quarantine tree (opt-in, reversible via journal).
    Move,
    /// Write a sidecar JSON next to the original; touch nothing else.
    SidecarOnly,
    /// Leave in place, record in database and report.
    Report,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlannedAction {
    pub item: ItemId,
    pub kind: ActionKind,
    /// Relative destination under the quarantine root. Built from the
    /// cluster id, never from the source basename (Build Spec §10.3).
    pub dest_rel: String,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("config: {0}")]
    Config(String),
    #[error("database: {0}")]
    Db(String),
    #[error("decode: {0}")]
    Decode(String),
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("refused: {0}")]
    Refused(String),
}

pub type Result<T> = std::result::Result<T, Error>;
