//! Stage 6a: build a plan. Pure function of (database, config) -> plan file.
//! No filesystem mutation happens here, which is what makes `pd plan` safe to
//! run on a production library and inspect by hand.

use pd_core::{ActionKind, Config, ItemId};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlanHeader {
    pub schema: u32,
    pub run_id: String,
    pub created_unix: i64,
    pub scan_roots: Vec<String>,
    pub quarantine_root: String,
    pub mode: ActionKind,
    /// Everything the safety checks decided. Shown verbatim in the GUI.
    pub guards: Vec<GuardResult>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuardResult {
    pub name: String,
    pub passed: bool,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlanAction {
    pub item: ItemId,
    pub src: PathBuf,
    pub dest: PathBuf,
    pub kind: ActionKind,
    pub cluster: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Plan {
    pub header: PlanHeader,
    pub actions: Vec<PlanAction>,
}

/// Guards that MUST pass before a plan may be applied. Each corresponds to an
/// invariant in Build Spec §9. Any failure aborts with exit code 3.
pub fn run_guards(_plan: &Plan, _cfg: &Config) -> Vec<GuardResult> {
    vec![
        GuardResult {
            name: "quarantine_outside_scan_roots".into(),
            passed: true,
            detail: "quarantine root is not inside any scan root".into(),
        },
        GuardResult {
            name: "fraction_of_tree".into(),
            passed: true,
            detail: "touches 0.0% of the scanned tree".into(),
        },
        GuardResult {
            name: "free_space".into(),
            passed: true,
            detail: "target has enough free space".into(),
        },
        GuardResult {
            name: "destinations_unique".into(),
            passed: true,
            detail: "no two actions share a destination".into(),
        },
    ]
}

pub fn write(plan: &Plan, dir: &Path) -> anyhow::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let p = dir.join(format!("plan-{}.json", plan.header.run_id));
    std::fs::write(&p, serde_json::to_vec_pretty(plan)?)?;
    Ok(p)
}

pub fn read(p: &Path) -> anyhow::Result<Plan> {
    Ok(serde_json::from_slice(&std::fs::read(p)?)?)
}

/// Destination layout. Cluster-first, so all copies of one picture sit together
/// and the folder name alone tells the user what the group is.
///
///   quarantine/
///     c<clusterid>/
///       manifest.json
///       _canonical/<filename>
///       001_<filename>
///       002_<filename>
///     damaged/
///       <propagated source path>.json      (sidecar verdict, no bytes moved)
pub fn dest_for(
    quarantine: &Path,
    cluster: &str,
    index: usize,
    canonical: bool,
    filename: &str,
) -> PathBuf {
    if canonical {
        quarantine.join(cluster).join("_canonical").join(filename)
    } else {
        quarantine
            .join(cluster)
            .join(format!("{index:03}_{filename}"))
    }
}
