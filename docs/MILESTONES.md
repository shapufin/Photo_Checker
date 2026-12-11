
# Working checklist

Tick these in order. Each must be green (build + tests + `scripts/check_invariants.sh`)
before the next starts. Full detail in Build Spec §12.

- [ ] **M0 Skeleton** - workspace builds, `pd --help`, CI runs fmt/clippy/invariants.
- [ ] **M1 Walker + inventory** - `pd scan` fills `items`; interrupt and resume.
      DoD: 100k-file synthetic tree, RSS < 200 MB, no path `Vec` of the whole tree.
- [ ] **M2 Exact dedupe + fingerprints** - size → head/tail → BLAKE3 → decode → 4 hashes.
      DoD: fixture corpus gives 100 % recall on `dup-exact`, 0 false positives.
- [ ] **M3 Integrity** - `corruption` populated, severity calibrated on fixtures.
      DoD: catches 100 % of truncated/zero-byte/renamed; < 2 % false positives.
- [ ] **M4 Banding + exact clusters** - clusters table filled, canonical chosen.
      DoD: cluster count matches golden groups exactly.
- [ ] **M5 SSIM + visual clusters** - hub-verified union-find.
      DoD: false-merge rate < 0.1 % on the labelled sample; `rejects_transitive_chain` passes.
- [ ] **M6 Plan + apply + undo** - plan JSON, guards, hardlink tree, journal, undo.
      DoD: apply then undo restores byte-identical tree (hash the whole tree before/after).
- [ ] **M7 Server + GUI shell** - JSON-RPC socket, Tauri app with the 7 screens.
      DoD: a scan can be started, watched and cancelled from the GUI.
- [ ] **M8 Reports** - HTML/CSV/JSON with thumbnails and per-cluster manifests.
- [ ] **M9 Eval harness + tuning** - `pd eval` prints precision/recall/false-merge;
      defaults in `config/default.toml` justified by numbers in the README.

## Definition of done for the whole project

1. `just check && just test && just eval` all pass on a clean machine.
2. No command other than `pd apply` can modify a file under a scan root;
   proven by `scripts/check_invariants.sh` plus a strace-based test.
3. A 1M-file corpus scans overnight on 8 GB of RAM without swapping.
4. `pd undo` on the resulting journal restores the tree exactly.
