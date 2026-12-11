
# Scaffold status

What is real, what is a stub. The rule: **a stub is a compile-time-visible
reminder, never a silent no-op.** Every stub either returns an error naming the
milestone or is annotated with its Build Spec section.

| Area | State |
|---|---|
| Workspace, toolchain, justfile | **complete** |
| `pd-core`: `Item`, `Fingerprint`, `DefectFlags`, `Cluster`, `ActionKind`, `Config` | **complete** |
| `migrations/0001_init.sql` | **complete**, apply with `rusqlite` at startup |
| `pd-scan::db::Db::open` and `pd init` | implemented; local schema creation, reopen, rollback and newer-version tests pass; scanner integration remains M1 |
| `config/default.toml` | **complete** |
| `scripts/gen_fixtures.py` | **complete** (needs Pillow) |
| `scripts/check_invariants.sh` | **complete** |
| `pd-decode::sniff` | **complete** |
| `pd-decode::decode_file` | stub -> `Unsupported`. Implement per §6.4 (M2). |
| `pd-hash::blake3_*` | **complete** |
| `pd-hash::resize_*`, `dhash`, `colour_key` | **complete** (simple, correct, not SIMD) |
| `pd-hash::dct64`, `haar64` | stub returning 0 (M2). Replace with real DCT/Haar. |
| `pd-integrity::quick`, `deep`, `luma_stats` | **complete** |
| `pd-integrity::estimate_jpeg_original_len` | stub (M3) |
| `pd-scan::walk` | explicit error stub (M1). |
| `pd-scan::run` | stub (M1-M3). Wire walker -> workers -> writer. |
| `pd-cluster::BandIndex` | **complete** |
| `pd-cluster::HubFind` | **complete** + unit test |
| `pd-cluster::better_canonical` | **complete** |
| `pd-cluster::ssim` | stub returning 0.0 (M5). |
| `pd-cluster::exact_clusters`, `visual_clusters` | stub (M4/M5) |
| `pd-plan` (builders, guards, `dest_for`, `write`/`read`) | **complete except** `build_plan` from DB (M6) |
| `pd-apply::journal` | **complete** |
| `pd-apply::apply_one`, `apply_plan` | explicit error stubs (M6) |
| `pd-apply::undo_journal` | explicit error stub (M6) |
| `pd-cli` | all subcommands wired; data-bearing ones error until their milestone |
| `pd-server` | types + documented RPC surface, `serve` stub (M7) |
| GUI (Tauri) | **not scaffolded on purpose** - see `docs/OPEN_QUESTIONS.md` #5 |

## First three commits the building AI should make

1. `db: apply migrations on startup, add Db::open() with WAL + busy_timeout`
2. `scan: implement walk() with walkdir + exclude globset; add streaming test`
3. `hash: real DCT and Haar for pHash/wHash; validate against img_hash in a test`

## How to verify the scaffold is sane

```bash
cargo metadata --no-deps >/dev/null && echo "workspace parses"
python3 -c "import tomllib,pathlib;[tomllib.loads(p.read_text()) for p in pathlib.Path('.').rglob('*.toml')]" && echo "all TOML valid"
bash -n scripts/check_invariants.sh && echo "shell ok"
python3 scripts/gen_fixtures.py --out /tmp/fx --count 5 && echo "fixtures ok"
```
