//! Every threshold lives here. No numeric literal in the pipeline may be a
//! magic constant; if it needs tuning it is a field on `Config`.

use serde::{Deserialize, Serialize};

/// Maximum fraction allowed by the project's apply safety invariant.
pub const MAX_APPLY_FRACTION: f32 = 0.25;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub scan: ScanCfg,
    pub hash: HashCfg,
    pub integrity: IntegrityCfg,
    pub cluster: ClusterCfg,
    pub apply: ApplyCfg,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ScanCfg {
    /// Files smaller than this are recorded but not decoded.
    pub min_image_bytes: u64,
    /// Above this, only the head/tail hash is attempted, never a full decode.
    pub max_decode_bytes: u64,
    /// Hard cap on decoded pixels; protects against decompression bombs.
    pub max_pixels: u64,
    /// Worker threads; 0 = num_cpus - 1.
    pub threads: usize,
    /// Provisional lock wait; measure writer contention before tuning.
    pub db_busy_timeout_ms: u64,
    /// Glob patterns skipped entirely.
    pub exclude: Vec<String>,
    /// Directories whose contents are previews, not originals.
    pub preview_dirs: Vec<String>,
    pub follow_symlinks: bool,
    pub one_filesystem: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct HashCfg {
    pub head_tail_bytes: u64,
    pub bands: u8,
    pub max_hamming: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct IntegrityCfg {
    /// Fraction of the pixel budget a decoder must reach to count as "clean".
    pub min_decode_coverage: f32,
    pub detect_uniform: bool,
    pub uniform_variance_epsilon: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ClusterCfg {
    /// SSIM at 128x128 above this joins a Visual cluster.
    pub ssim_visual: f32,
    /// Above this a pair is reported as Similar only.
    pub ssim_similar: f32,
    pub verify_size: u32,
    /// Cap on cluster size; larger groups are split and flagged for human eyes.
    pub max_cluster_members: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ApplyCfg {
    /// Where grouped results are materialised. Never inside a scan root.
    pub quarantine_root: String,
    pub mode: String,
    /// Refuse to run if the plan would touch more than this fraction of files.
    pub max_fraction_of_tree: f32,
    pub fsync: bool,
}

impl Default for ScanCfg {
    fn default() -> Self {
        Self {
            min_image_bytes: 1024,
            max_decode_bytes: 512 * 1024 * 1024,
            max_pixels: 120_000_000,
            threads: 0,
            db_busy_timeout_ms: 5_000,
            exclude: vec![
                "**/.thumbnails/**".into(),
                "**/Thumbs.db".into(),
                "**/*.lrprev".into(),
                "**/@eaDir/**".into(),
                "**/$RECYCLE.BIN/**".into(),
                "**/System Volume Information/**".into(),
                "**/.git/**".into(),
                "**/node_modules/**".into(),
            ],
            preview_dirs: vec!["**/.thumbnails/**".into(), "**/@eaDir/**".into()],
            follow_symlinks: false,
            one_filesystem: true,
        }
    }
}

impl Default for HashCfg {
    fn default() -> Self {
        Self {
            head_tail_bytes: 65536,
            bands: 4,
            max_hamming: 10,
        }
    }
}

impl Default for IntegrityCfg {
    fn default() -> Self {
        Self {
            min_decode_coverage: 0.995,
            detect_uniform: true,
            uniform_variance_epsilon: 1.0,
        }
    }
}

impl Default for ClusterCfg {
    fn default() -> Self {
        Self {
            ssim_visual: 0.995,
            ssim_similar: 0.90,
            verify_size: 128,
            max_cluster_members: 5000,
        }
    }
}

impl Default for ApplyCfg {
    fn default() -> Self {
        Self {
            quarantine_root: "./quarantine".into(),
            mode: "hardlink".into(),
            max_fraction_of_tree: MAX_APPLY_FRACTION,
            fsync: true,
        }
    }
}

impl Config {
    pub fn validate(&self) -> Result<(), &'static str> {
        if !self.apply.fsync {
            return Err("apply.fsync must be enabled");
        }
        if !self.apply.max_fraction_of_tree.is_finite()
            || !(0.0..=MAX_APPLY_FRACTION).contains(&self.apply.max_fraction_of_tree)
        {
            return Err("apply.max_fraction_of_tree must be between 0 and 0.25");
        }
        Ok(())
    }
}

// NOTE: loading lives in `pd-cli::config`; pd-core stays I/O free.
