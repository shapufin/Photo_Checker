# Milestone evidence

## Planning baseline

Read the seven required documents and inspected the scanner API, CLI, schema, defaults, invariant script, justfile and fixture generator. The workspace and parent Build Spec copies had identical SHA-256 hashes. The scanner currently has a no-op walker, a run function that returns an error and a discarded CLI resume flag. The migration uses second-resolution mtimes and run-scoped path uniqueness. The generator labels related images together and needs separate copy/variant and hard-negative ground truth before tuning automatic visual merges.

**NOT RUN:** Cargo builds, tests, CI, invariant script, fixture generation, eval, throughput, memory and accuracy benchmarks. This is a planning baseline. No recovered library was accessed.

## M0 implementation attempt — 2026-12-11

Windows local setup uses Rust 1.82.0 GNU, just 1.59.0, MSYS2 MinGW GCC, Git Bash and Python 3.11 with Pillow 12.3.0. An empty local Git repository was initialized; the scaffold is uncommitted and no remote is configured. New shells need `C:/Users/EDEMNUSHIW/.cargo/bin`, `C:/Users/EDEMNUSHIW/AppData/Local/photo-msys64/mingw64/bin` and Git's `bin` on PATH.

Implemented `pd init` and SQLite schema initialization with WAL, version checks and transaction rollback. The CLI rejects explicitly missing configs and unsafe fsync/fraction settings. Config file and Rust defaults agree. Unfinished apply, undo and walk return errors. The invariant shell check now checks nested core source and uses extended patterns for exemptions. A Python harness exercises three isolated invariant cases. Workspace files were formatted because the untouched scaffold failed `cargo fmt --check`. The lockfile uses dependencies that resolve under Rust 1.82; `globset` and `blake3` required explicit downgrades because newer manifests require edition 2024.

The CLI initialization test was observed failing on the missing subcommand before implementation, then passed. Tests also cover reopen, newer schema refusal, failed migration rollback, config agreement, unsafe settings, a missing config, and unfinished apply/undo. The invariant negative control initially passed incorrectly for a nested `std::fs` use and failed after the correction. `just fixtures` generated 500 groups and 132 corrupt labels, and the JSON parsed successfully.

Fresh local results after the implementation changes: `just check` passed (rustfmt emitted warnings about two nightly-only configuration options); `just test` passed; `scripts/check_invariants.sh` passed; `python scripts/test_invariants.py` passed 3 tests; `just build` passed; release `pd --help` and `pd --version` worked. The M0 CI workflow is present but has not run on hosted Linux, macOS or Windows. **NOT RUN:** hosted CI, M1 scan/resume, throughput and RSS, accuracy evaluation. The performance and false-merge numbers do not apply to M0. Do not start M1 or mark M0 complete until its gate is met.

## Entry format for each milestone

Append one entry per attempted gate. Preserve failures and link a later rerun that supersedes them.

| Field | Record |
|---|---|
| Revision and environment | Commit, dirty status, OS/build, CPU, physical RAM, filesystem and source/work volumes, toolchain, build profile |
| Corpus | Generator version and seed or labelled sample ID, eligible paths, physical files, bytes, format/size mix, cache state |
| Change and checks | Modified files, behaviour changed, tests added, exact commands, exit codes, pass/fail counts, CI URL if available |
| Throughput and memory | Stage, elapsed seconds, files/s or MB/s, worker count, peak RSS/working set including child processes, measurement method and paging |
| Storage and resume | Initial/free bytes by volume, peak DB/WAL/temp/thumb bytes, durable checkpoint at kill, reused/recomputed counts, final manifest comparison |
| Accuracy | Label definition, denominator, false merges/splits, precision/recall, coverage and confidence interval. Use N/A for inventory. |
| Handoff | Acceptance criterion and actual result, outstanding checks marked NOT RUN, spec discrepancies, milestone commit and next action |

For performance entries, attach the hardware profile, dataset manifest ID and one row per trial. Include stage, storage layout, OS/app cache state, worker counts, logical and device read bytes, completed/reused/failed units, wall time, peak memory and paging. Record first durable inventory, first exact group and final coverage times when the milestone supports them. Report HDD pilot and NVMe control separately; link the baseline, comparison and raw measurements. Follow the qualification procedure in [the implementation plan](../plan.md).
