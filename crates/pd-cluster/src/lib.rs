//! Stage 3-5: candidate generation, SSIM verification, clustering.
//!
//! Two hard-won rules:
//!  1. Union-find must be **hub-verified**. Naive union-find chains:
//!     A~B, B~C, A!~C merges two different photos into one group. We therefore
//!     only join X to cluster K if X matches K's canonical member.
//!  2. Every member is compared to the canonical with SSIM, not to its
//!     neighbour. Neighbour comparison is what makes tools produce 6-photo
//!     "duplicates" that contain three different pictures.

use pd_core::{Cluster, ClusterId, Config, Fingerprint, ItemId};

pub mod banding;
pub mod ssim;
pub mod union;

/// Multi-index hash table: 4 bands of 16 bits from dHash.
/// Pigeonhole: any pair within distance 3 shares a band, so lookups are exact
/// for radius 3 and a good filter beyond it. See Build Spec §6.6.
pub struct BandIndex {
    pub bands: u8,
    map: Vec<std::collections::HashMap<u16, smallvec::SmallVec<[ItemId; 4]>>>,
}

impl BandIndex {
    pub fn new(bands: u8) -> Self {
        Self {
            bands,
            map: (0..bands).map(|_| Default::default()).collect(),
        }
    }
    pub fn insert(&mut self, id: ItemId, fp: &Fingerprint) {
        for b in 0..self.bands {
            self.map[b as usize].entry(fp.band(b)).or_default().push(id);
        }
    }
    /// Candidate neighbours, deduplicated. Deliberately over-generates: the
    /// SSIM pass is the filter, not this.
    pub fn candidates(&self, fp: &Fingerprint) -> Vec<ItemId> {
        let mut out = Vec::new();
        for b in 0..self.bands {
            if let Some(v) = self.map[b as usize].get(&fp.band(b)) {
                out.extend_from_slice(v);
            }
        }
        out.sort_unstable();
        out.dedup();
        out
    }
}

/// Cluster stages.
pub fn exact_clusters(_cfg: &Config) -> anyhow::Result<Vec<Cluster>> {
    anyhow::bail!("not implemented: Build Spec M4")
}

pub fn visual_clusters(_cfg: &Config) -> anyhow::Result<Vec<Cluster>> {
    anyhow::bail!("not implemented: Build Spec M5")
}

/// Canonical selection order, applied lexicographically. First criterion that
/// separates two candidates wins. Never "newest file" alone: recovery tools
/// rewrite mtimes, so that picks a random file.
pub fn better_canonical(a: &CanonicalFacts, b: &CanonicalFacts) -> std::cmp::Ordering {
    b.clean
        .cmp(&a.clean) // clean beats damaged
        .then(b.pixels.cmp(&a.pixels)) // more pixels
        .then(b.exact_bytes.cmp(&a.exact_bytes)) // lossless container
        .then(a.path_depth.cmp(&b.path_depth)) // shallower path
        .then(b.size.cmp(&a.size)) // bigger file (less recompression)
        .then(a.path.cmp(&b.path)) // deterministic tie-break
}

#[derive(Debug, Clone)]
pub struct CanonicalFacts {
    pub id: ItemId,
    pub path: String,
    pub clean: bool,
    pub pixels: u64,
    pub exact_bytes: bool,
    pub path_depth: u16,
    pub size: u64,
}

pub fn cluster_id_for(items: &[ItemId]) -> ClusterId {
    let mut v: Vec<u64> = items.iter().map(|i| i.0).collect();
    v.sort_unstable();
    let h = blake3::hash(&v.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<_>>());
    let mut b = [0u8; 8];
    b.copy_from_slice(&h.as_bytes()[..8]);
    ClusterId(u64::from_le_bytes(b))
}
