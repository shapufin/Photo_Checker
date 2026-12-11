
# photo-dedup-rs

Non-destructive duplicate **and** corruption analysis for very large recovered
photo libraries. Scans millions of files with bounded RAM, groups duplicates,
flags damaged files, and materialises the result into a quarantine tree
**without ever modifying or deleting an original**.

> **This repository is a scaffold, not a product.** The architecture, types,
> schema, config, invariants and tests are in place and compiling-ready. The
> algorithms are stubs marked `not implemented` with a pointer to the exact
> section of `docs/Build Spec.md` that specifies them. Read
> [STATUS.md](STATUS.md) for the file-by-file state.

---

## Read these in this order

| # | File | Why |
|---|------|-----|
| 1 | `AI_PROMPT.md` | The handover prompt. Paste it to the building AI. |
| 2 | `docs/Build Spec.md` | The full engineering contract (1,180 lines). Authoritative. |
| 3 | `docs/MILESTONES.md` | The working checklist. Build in this order. |
| 4 | `docs/ARCHITECTURE.md` | One-page map of the crates and why they split there. |
| 5 | `docs/DECISIONS.md` | Decisions a future AI will otherwise undo. |
| 6 | `docs/OPEN_QUESTIONS.md` | Ask before guessing. |

---

## Quick start

```bash
# 1. Toolchain (rust-toolchain.toml pins it)
rustup show

# 2. Build
cargo build --release            # or: just build

# 3. Generate a synthetic corpus with known ground truth
python3 scripts/gen_fixtures.py --out testdata/fixtures --count 500
#    -> testdata/fixtures/{orig,dup-*,corrupt/*,previews}
#    -> testdata/golden/labels.json

# 4. The intended end-state workflow
pd scan      testdata/fixtures --db work.db
pd fingerprint --db work.db
pd integrity   --db work.db --deep
pd group       --db work.db --mode visual
pd plan        --db work.db --out ./plans
pd apply       ./plans/plan-*.json --dry-run     # always look first
pd apply       ./plans/plan-*.json --yes
pd undo        ./journals/journal-*.jsonl --dry-run

# 5. Invariants (also intended as the pre-commit hook)
./scripts/check_invariants.sh
```

Exit codes are a stable contract: `0` ok, `1` error, `2` usage, `3` guard
refused, `4` partial failure.

---

## What the tool guarantees

1. **Nothing is destroyed.** `pd-apply` is the only crate that mutates user
   data, and only after a plan file exists on disk and every guard passes.
   Enforced by `scripts/check_invariants.sh`.
2. **Originals are never touched** in the default `hardlink` mode: the
   quarantine tree is a *view* over untouched data, so duplicate groups cost
   ~0 extra bytes.
3. **Byte-for-byte undo.** Every mutation is journalled write-ahead with
   fsync; `pd undo` reconstructs the previous state and verifies inode/hash
   before unlinking anything.
4. **Bounded memory.** No stage ever holds the whole tree or a full-resolution
   image. The walker streams; the worker pool decodes one downscaled image at a
   time; the band index is the only structure that scales with corpus size.
5. **Damage is data.** A corrupt file never aborts a run. It becomes a
   `corruption` row. A damaged file with a clean twin is the tool's most
   valuable output, not an error.

---

## Layout

```
Cargo.toml                  workspace (10 crates, one binary + one lib)
rust-toolchain.toml         pinned compiler
justfile                    build / test / fixtures / eval / bench
migrations/0001_init.sql    full SQLite schema, ready to apply
config/default.toml         every threshold, documented, no magic numbers
scripts/gen_fixtures.py     synthetic corpus + golden labels generator
scripts/check_invariants.sh mechanical enforcement of the architecture rules

crates/
  pd-core/        domain types, config, ids. NO I/O.        (has a test enforcing that)
  pd-decode/      the only place bytes become pixels
  pd-hash/        4-hash fingerprint + BLAKE3 content hashes
  pd-integrity/   corruption detection, cheapest check first
  pd-scan/        walker, worker pool, single DB writer
  pd-cluster/     band index, SSIM, hub-verified union-find
  pd-plan/        plan file + safety guards (read-only)
  pd-apply/       journal + the ONLY mutating code path
  pd-cli/         `pd` binary
  pd-server/      JSON-RPC over unix socket for the GUI

docs/             spec, architecture, decisions, milestones, open questions
testdata/         generated, gitignored
```

---

## Non-negotiables for the building AI

- Do **not** add `tokio` to the scanner. It is CPU- and IO-bound with a fixed
  worker count; async here buys nothing and costs latency per file.
- Do **not** collect `Vec<PathBuf>` of the corpus. Stream it.
- Do **not** give each thread its own SQLite connection. One writer thread.
- Do **not** compare non-canonical pairs. Hub verification or the clusters lie.
- Do **not** add a threshold as a literal. It belongs in `config/default.toml`.
- Do **not** touch `pd-core` with `std::fs`. The test will fail; that is the point.
- When a spec detail and this code disagree, **the spec wins** — and update the code.

---

## Performance targets (from Build Spec §8)

| Corpus | Hardware | Target |
|---|---|---|
| 100 k images | 8 cores, SATA SSD | scan < 10 min, peak RSS < 300 MB |
| 1 M images | 8 cores, NVMe | full pipeline overnight, peak RSS < 1 GB |
| 1 M images (fingerprint only) | 8 cores | > 4 000 img/s |
| SSIM verification | 8 cores | > 20 000 pairs/s |

If a milestone misses these by more than 2x, stop and profile before adding
features. The usual culprits, in order: decoding at full resolution, per-file
`fsync`, and per-file prepared-statement churn.

## License

MIT OR Apache-2.0. See `Cargo.toml`.
