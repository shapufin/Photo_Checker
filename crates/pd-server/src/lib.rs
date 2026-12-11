//! JSON-RPC 2.0 over a unix socket (Windows: named pipe). The GUI speaks only
//! this; it never shells out to the CLI and never touches the database.
//!
//! Transport: length-prefixed frames (u32 LE length + UTF-8 JSON). One request
//! per frame, `id` echoes back. Server-initiated notifications carry
//! `"method":"event"` and no `id`.
//!
//! Requests the GUI needs in v1:
//!   scan.start  {roots[], cfg_overrides{}}      -> {run_id}
//!   scan.cancel {run_id}
//!   scan.status {run_id}                        -> {progress}
//!   clusters.list {filter{kind,min_size,verdict}}-> {page, total, items[]}
//!   clusters.get {id}                           -> {cluster, members[], thumbs[]}
//!   issues.list  {flag,min_severity}            -> {items[]}
//!   plan.preview {selection}                    -> {plan, guards[]}
//!   plan.apply   {plan_id, confirm:"APPLY"}     -> {report}
//!   journal.undo {journal}                      -> {count}
//!
//! Events pushed to the GUI: progress, stage_changed, cluster_found, warning,
//! guard_failed, apply_progress, done.

use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
pub struct Request {
    pub id: Option<u64>,
    pub method: String,
    #[serde(default)]
    pub params: serde_json::Value,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Response {
    pub id: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<RpcError>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct RpcError {
    pub code: i32,
    pub message: String,
}

pub fn serve(_socket_path: &std::path::Path) -> anyhow::Result<()> {
    anyhow::bail!("not implemented: milestone M7")
}
