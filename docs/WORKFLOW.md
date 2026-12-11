# Terra handoff

**Current milestone:** M0 in progress. Follow [the implementation plan](../plan.md). After M1, deliver the measured inventory report and stop before M2.

| Resume field | Current value |
|---|---|
| Working directory | `photo-dedup-rs/`, the directory containing Cargo.toml |
| First action | Read the latest M0 entry in EVIDENCE.md, run remaining checks on the current tree, and resolve the CI gate before M1. |
| Last completed work | Local Rust and GNU toolchain setup, database initialization, config guards, invariant corrections and fixture generation. M0 is not yet signed off. |
| Known environment gaps | Cross-platform hosted CI has not run. Rust 1.82 GNU, just and MSYS2 GCC are installed in the user profile and need to be added to PATH for new shells. |
| Owner decisions | Windows 10/11, Ryzen 7 260, up to 16 GB RAM, HDD sources, NVMe work storage, about 20M files, dynamic space estimates, phased HEIC/RAW visual and damage analysis, resumable jobs. Desktop stack delegated. |
| Open inputs | Library byte size, actual codec mix, free space and upper growth limit are unknown. Measure what can be discovered at inventory. No request to enable source moves. |
| Automatic configuration | Required on every PC. M1 delivers hardware discovery, bounded adaptive inventory concurrency, live estimates and recalibration on resume. See the automatic configuration section of the plan for acceptance tests. |
| Next acceptance evidence | Fresh M0 checks, release build, and actual Linux/macOS/Windows CI results in [EVIDENCE.md](EVIDENCE.md). |

## Updating this handoff

At a session boundary, replace the current milestone, last completed work, next action, affected paths and remaining blocker. Link the exact evidence entry and code revision. Keep raw console logs in the work output, outside source trees. Record a failed or interrupted attempt with its cause and the next safe restart command. Mark a milestone complete only after its tests, invariant checks and performance gates pass. Append durable decisions to DECISIONS.md and reconcile STATUS.md and MILESTONES.md at that point.
