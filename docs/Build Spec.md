# Photo Dedup & Repair Engine — Build Specification

**Version:** 1.0
**Date:** 2026-12-09
**Audience:** an AI coding agent (or a small human team) implementing this from scratch.
**Status:** ready to build.

---

## 0. How to use this document

This is an implementation contract, not a pitch. Read it top to bottom once before writing code, then work through **Section 12 (Milestones)** in order. Every milestone has a *Definition of Done*. Do not start milestone N+1 until N's DoD is met and its tests are green.

Rules for the implementing agent:

1. **Never** violate the invariants in Section 9. If a shortcut requires touching a source file without `--apply`, the shortcut is wrong.
2. **Never** load a full-resolution image into memory in the scanning path. Section 7.3 is not advisory.
3. Build the **CLI engine first**, the GUI last. The GUI is a client of the engine; it must never contain dedupe logic.
4. Every numeric threshold in this document is a **default**, and must live in the config file, not in code.
5. When this document and your intuition disagree about a *safety* rule, the document wins. When they disagree about a *performance tuning* constant, benchmark and change the config default.

Terms used throughout:

| Term | Meaning |
|---|---|
| **item** | one file on disk, identified by its path |
| **asset** | a decodable image (a non-image file is an item but never an asset) |
| **fingerprint** | the tuple of hashes/metadata computed for an asset in Stage 2 |
| **cluster** | a set of assets judged to be copies of one another |
| **canonical** | the single member of a cluster chosen as "the one to keep" |
| **plan** | an immutable, reviewable list of proposed actions |
| **apply** | the only operation permitted to write to user file space |

---

## 1. Product definition

### 1.1 What it is

A local, offline, non-destructive tool that takes a directory tree containing **millions of recovered image files** (from disk recovery, phone dumps, camera card recovery, cloud exports) and produces:

1. A **duplicate report**: which files are the same picture, grouped, with one canonical copy per group.
2. A **corruption report**: which files are damaged, how they are damaged, and whether a usable copy exists in the duplicate set.
3. A **reorganised output tree**: duplicates copied/hardlinked into per-cluster folders in a destination the user chooses, with originals left exactly as they were.
4. A **verifiable plan + undo journal** for every action taken.

### 1.2 Non-goals (v1)

- No cloud upload, no sync, no accounts, no telemetry.
- No semantic search ("show me beach photos") in v1. That is the optional semantic tier (Section 8.5) and is explicitly out of scope for the first release.
- No photo editing, no metadata writing back to originals (read-only on sources, always).
- No video dedupe (design leaves a seam for it, but do not build it).
- No face recognition, no object detection.

### 1.3 Users and the one scenario that matters

A user has a 4 TB drive of `IMG_0001.jpg` … `IMG_999999.jpg` plus `_RECOVERED_/` junk. They cannot browse it. They want to end up with a clean, deduplicated, defect-free folder they can then import into Photos/Digikam, **without risking the originals**, and they want it to finish overnight on one machine, not over a week.

Every design decision below is optimised for that scenario.

---

## 2. Hard requirements

| # | Requirement | Verification |
|---|---|---|
| R1 | Read-only on source paths unless `--apply` is passed | integration test asserts source mtimes+hashes unchanged after full scan |
| R2 | Crash-safe: kill -9 mid-scan resumes without recomputation | integration test kills the process at random points, resumes, asserts hash cache hit rate |
| R3 | ≤ 600 MB RSS with 10M indexed files | soak test, RSS sampled every 5 s |
| R4 | ≥ 30 images/s/core hashed on 12 MP JPEGs (SSD, warm OS cache) | `bench` subcommand, criterion |
| R5 | Exact-duplicate detection is perfect (no false positives, no false negatives) | property test on generated fixtures |
| R6 | Near-duplicate false-merge rate < 0.1 % on a labelled sample | eval harness, Section 11.4 |
| R7 | Detects truncated, block-corrupted, wrong-container, and zero-region files | fixture suite, Section 11.2 |
| R8 | Every applied action is reversible | `undo` test restores byte-identical tree |
| R9 | Works on Linux, macOS, Windows | CI matrix |
| R10 | Single static binary, no runtime dependency except optional libvips | `ldd` check in CI |

---

## 3. Prior art — what to read, what to fork, what to steal

**Do not** write the perceptual hashing, the traversal, or the broken-file detection from scratch before reading these. Ranked by value to this project.

### 3.1 `qarmin/czkawka` — Rust, MIT — **primary base**

https://github.com/qarmin/czkawka

What it already has and you should reuse or port:

- `czkawka_core/src/tools/similar_images.rs` — the similar-image engine: hash selection, similarity thresholds, per-algorithm comparison mode, and the **BK-tree / hash-band** candidate search. Study how it avoids O(n²).
- `czkawka_core/src/tools/broken_files.rs` — its broken-file detection: magic-byte sniffing, extension mismatch, decoder probe. This is more than most tools do, but weaker than Section 7.2 requires.
- `czkawka_core/src/tools/duplicate.rs` — the exact-duplicate pipeline: size grouping → prefix/suffix partial hash → full hash. Copy this staged structure verbatim.
- Its **cache** files (`cache_similar_image_*.bin`, `cache_duplicates_*.bin`) — a working precedent for "second run is seconds".
- The `image_hasher`/`img_hash` usage patterns and the concrete hash algorithm enum: `Mean`, `Gradient`, `VertGradient`, `DoubleGradient`, `Median`, `Blockhash`, `PHash`.
- The **Krokiet** frontend (Slint) if you want a compiled, low-memory GUI instead of Tauri.

Decision: **fork the workspace, gut the GUI, keep `czkawka_core`'s hashing + traversal + duplicate staging, replace the reporting and action layers.** Licence: MIT — keep the notice.

### 3.2 `ermig1979/AntiDupl` — C++ — **defect heuristics reference**

https://github.com/ermig1979/AntiDupl

"Search similar **and defect** pictures on the disk." Its defect classifier is the reference implementation for "is this image damaged", including:
- blockiness / DCT-domain artefact estimation,
- blur/sharpness estimation,
- "defect" categories (bad-quality, blurred, corrupted).

Windows-only and dated UI, but the **maths and thresholds** are directly portable to Rust. Read `src/` and `docs/` and port the heuristics; do not port the architecture.

### 3.3 `idealo/imagededup` — Python — **threshold calibration**

https://github.com/idealo/imagededup

Clean reference implementations of PHash, DHash, WHash, AHash plus CNN methods, and it ships **accuracy benchmarks** on standard datasets. Use it offline in a notebook to calibrate your Hamming thresholds against a labelled set. Do **not** ship it — Python, Pillow, whole-image-in-RAM.

### 3.4 `knjcode/imgdupes` — Go — **readable minimal reference**

https://github.com/knjcode/imgdupes

~500 lines, single-purpose, pHash + Hamming threshold. Good for a second opinion when a Rust port misbehaves.

### 3.5 `pkolaczk/fclones` — Rust — **exact-dedupe stage reference**

https://github.com/pkolaczk/fclones

Best-in-class parallel exact dedupe. Steal: the prehash strategy, the parallel walk with bounded memory, the hardlink-aware file identity (device+inode) handling. That last one matters enormously on recovered trees where the same inode appears under many paths.

### 3.6 `sahib/rmlint` — C — **traversal + "bad files"**

https://github.com/sahib/rmlint

Very fast traversal, `--write-unfinished`, and a `badfiles` module. Read its parallel directory walker design (work-stealing over a shared frontier, not recursive threads).

### 3.7 `libvips` — **the decode layer**

https://github.com/libvips/libvips

Non-negotiable. See Section 6.2. Read the "Speed and memory use" wiki page before writing a single decode call.

### 3.8 Supporting references

- **`image_hasher`** crate (Rust) — pHash/dHash/aHash/wHash on `image::DynamicImage`.
- **`bk-tree`** crate — if you want BK-tree candidates instead of banding.
- **PhotoPrism** (Go) — not a deduper, but the reference for a **thumbnail cache + virtualised grid** pipeline if the GUI grows a library view.
- **`jpeginfo`**, **`pngcheck`**, **`exiftool -validate -warning`** — external oracles for your corruption tests. Use them in tests, not in the hot path.

### 3.9 Explicit "do not use"

- **Pillow** in any scanning path. Whole-image decode, GIL-bound, RAM spikes.
- **Electron** for the GUI. The product's selling point is not bloating RAM.
- **A graph database.** SQLite has everything you need; a second process is a second failure mode.

---

## 4. Architecture

### 4.1 Shape

```
┌──────────────────────────────────────────────────────────────┐
│  GUI (Tauri v2 + React)         CLI (clap)                   │
│  thin client: reads plan.jsonl / report.sqlite, calls engine  │
└───────────────┬──────────────────────────┬───────────────────┘
                │ JSON-RPC over stdio/unix socket / direct lib
┌───────────────▼──────────────────────────▼───────────────────┐
│                        engine (Rust library)                 │
│                                                              │
│  walk ─▶ exact ─▶ decode+fingerprint ─▶ candidate search     │
│                    │                         │               │
│                    ▼                         ▼               │
│              corrupt classify          verify (SSIM)         │
│                                             │                │
│                                             ▼                │
│                                     cluster + canonical      │
│                                             │                │
│                                             ▼                │
│                                     plan.jsonl ─▶ apply      │
└───────────────┬──────────────────────────────────────────────┘
                │
        ┌───────▼────────┐   ┌──────────────────┐
        │ index.sqlite   │   │ thumbs/ (WebP)   │
        │ (WAL)          │   │ 256px cache      │
        └────────────────┘   └──────────────────┘
```

### 4.2 Design principles

1. **One process, one index.** The index is a SQLite database in the *output* directory (never in the source tree). WAL mode. Everything else is derived from it and can be deleted and rebuilt.
2. **Stages are separable and resumable.** `scan --stage exact` and `scan --stage fingerprint` are independent commands that read/write the same index. A user can run Stage 2 three nights in a row.
3. **Fixed-width in memory, rows on disk.** Hashes live in an mmap'd flat array for the hot loop; per-file details live in SQLite.
4. **Plan then apply.** No code path writes to a source tree during scanning. The plan is a plain-text artefact a human can read, `diff`, and archive.
5. **The GUI never computes.** It reads the plan and the index and issues commands. This keeps the engine headless-testable and the GUI swappable.

### 4.3 Crate / module layout

```
photoscan/
├─ Cargo.toml                  # workspace
├─ crates/
│  ├─ engine/                  # the library, no CLI, no GUI
│  │  ├─ src/walk.rs           # Stage 0
│  │  ├─ src/exact.rs          # Stage 1
│  │  ├─ src/decode.rs         # vips wrapper, shrink-on-load, orientation
│  │  ├─ src/fingerprint.rs    # hash computation (Stage 2)
│  │  ├─ src/corrupt.rs        # Stage 2b: corruption classification
│  │  ├─ src/index.rs          # SQLite schema, migrations, batch writers
│  │  ├─ src/candidates.rs     # Stage 3: multi-index hashing
│  │  ├─ src/verify.rs         # Stage 4: SSIM / NCC
│  │  ├─ src/cluster.rs        # Stage 5: union-find, canonical pick
│  │  ├─ src/plan.rs           # Stage 6a: plan model + JSONL
│  │  ├─ src/apply.rs          # Stage 6b: copy/hardlink/xattr, undo journal
│  │  ├─ src/thumbs.rs         # thumbnail cache
│  │  ├─ src/progress.rs       # atomic counters, ETA, cancellation token
│  │  └─ src/config.rs         # TOML config, all thresholds
│  ├─ cli/                     # `photoscan` binary
│  ├─ server/                  # JSON-RPC server for the GUI
│  └─ gui/                     # Tauri app (starts as a stub)
└─ xtask/                      # fixture generator, eval harness
```

### 4.4 Threading model

- **Stages 0–2:** `rayon` work-stealing pool over the file list. N = physical cores (not logical — decode is memory-bandwidth-bound). Bounded channel of `decode_workers × 2` between reader and hasher.
- **Stage 3:** single-threaded over the mmap'd hash array; it is a dictionary lookup, it is memory-bound, parallelising it makes it slower.
- **Stage 4:** `rayon` over the candidate pair list, each pair independent.
- **Stage 6:** IO-bound; use a small thread pool (4–8) doing copy/hardlink, because random writes on spinning disks thrash under high concurrency.

### 4.5 Cancellation

One `AtomicBool` checked at every item boundary, plus a `CancellationToken` for the blocking decode calls. Ctrl-C sets it; within 2 s the pipeline drains its channel, commits the current SQLite transaction, and exits 0. **Never** leave a half-written transaction.

---

## 5. Data model

### 5.1 SQLite schema (complete DDL — implement exactly this)

```sql
PRAGMA journal_mode = WAL;
PRAGMA synchronous  = NORMAL;      -- FULL is 3-5x slower; WAL+NORMAL survives kill -9
PRAGMA foreign_keys = ON;
PRAGMA cache_size   = -65536;      -- 64 MB page cache
PRAGMA mmap_size    = 268435456;   -- 256 MB
PRAGMA busy_timeout = 5000;

-- ---------------------------------------------------------------- sources
CREATE TABLE source (
  id            INTEGER PRIMARY KEY,
  root_path     TEXT NOT NULL UNIQUE,
  added_at      TEXT NOT NULL,
  last_scanned  TEXT,
  note          TEXT
);

-- ---------------------------------------------------------------- items
-- One row per file seen. Survives everything; never deleted.
CREATE TABLE item (
  id            INTEGER PRIMARY KEY,
  source_id     INTEGER NOT NULL REFERENCES source(id),
  path          TEXT NOT NULL,              -- absolute, normalized, forward slashes
  path_hash     BLOB NOT NULL,              -- blake3(path) first 16 bytes, for lookups
  size          INTEGER NOT NULL,
  mtime_ns      INTEGER NOT NULL,
  dev           INTEGER,                    -- st_dev  (unix)
  ino           INTEGER,                    -- st_ino  (unix)
  ext           TEXT,                        -- lowercased, no dot
  magic         TEXT,                        -- sniffed container: jpeg|png|heic|tiff|webp|gif|raw|other
  kind          TEXT NOT NULL DEFAULT 'unknown',  -- image|video|sidecar|junk|unknown
  is_symlink    INTEGER NOT NULL DEFAULT 0,
  discovered_at TEXT NOT NULL,
  UNIQUE(source_id, path)
);
CREATE INDEX item_size     ON item(size);
CREATE INDEX item_magic    ON item(magic);
CREATE INDEX item_pathhash ON item(path_hash);
CREATE INDEX item_kind     ON item(kind);

-- ---------------------------------------------------------------- content hash
-- Stage 1 output. Rows exist only for files that were hashed.
CREATE TABLE content_hash (
  item_id       INTEGER PRIMARY KEY REFERENCES item(id) ON DELETE CASCADE,
  algo          TEXT NOT NULL DEFAULT 'blake3-256',
  digest        BLOB NOT NULL,             -- 32 bytes
  hashed_at     TEXT NOT NULL,
  bytes_read    INTEGER NOT NULL
);
CREATE INDEX content_digest ON content_hash(digest);

-- ---------------------------------------------------------------- fingerprint
-- Stage 2 output: one row per successfully decoded asset.
CREATE TABLE fingerprint (
  item_id       INTEGER PRIMARY KEY REFERENCES item(id) ON DELETE CASCADE,
  hashed_at     TEXT NOT NULL,
  algorithm_set TEXT NOT NULL,              -- e.g. 'v1:dhash64,phash64,whash64,color,aspect'
  dhash         INTEGER NOT NULL,           -- stored as int64 (bit pattern of u64)
  phash         INTEGER NOT NULL,
  whash         INTEGER NOT NULL,
  ahash         INTEGER NOT NULL,
  aspect_q      INTEGER NOT NULL,           -- round(aspect*1000) ; aspect = w/h
  -- dominant colour: quantised to 4 bits per channel
  color_r4      INTEGER NOT NULL,
  color_g4      INTEGER NOT NULL,
  color_b4      INTEGER NOT NULL,
  -- cheap quality signals computed at decode time
  width         INTEGER NOT NULL,
  height        INTEGER NOT NULL,
  megapixels_x10 INTEGER NOT NULL,
  sharpness_x1000 INTEGER NOT NULL,         -- Laplacian variance on 512px luma, scaled
  decode_ms     INTEGER NOT NULL,
  -- thumbnails
  thumb_256     TEXT,                        -- relative path under outdir/thumbs/
  thumb_512     TEXT
);
CREATE INDEX fp_phash ON fingerprint(phash);
CREATE INDEX fp_aspect ON fingerprint(aspect_q);

-- ---------------------------------------------------------------- corruption
CREATE TABLE corruption (
  item_id       INTEGER PRIMARY KEY REFERENCES item(id) ON DELETE CASCADE,
  verdict       TEXT NOT NULL,              -- ok | suspect | corrupt | wrong_container | unreadable
  severity      INTEGER NOT NULL DEFAULT 0, -- 0..100
  flags         TEXT NOT NULL DEFAULT '',   -- comma-joined codes, see 7.5.1
  truncated_pct REAL,                       -- estimated missing portion, 0..100
  detail        TEXT,                       -- human string, never parsed
  checked_at    TEXT NOT NULL
);
CREATE INDEX corrupt_verdict ON corruption(verdict, severity);

-- ---------------------------------------------------------------- clusters
CREATE TABLE cluster (
  id            INTEGER PRIMARY KEY,
  method        TEXT NOT NULL,              -- exact | near | manual
  member_count  INTEGER NOT NULL,
  canonical_id  INTEGER REFERENCES item(id),
  total_bytes   INTEGER NOT NULL,           -- sum of all members
  wasted_bytes  INTEGER NOT NULL,           -- total minus canonical
  created_at    TEXT NOT NULL
);

CREATE TABLE cluster_member (
  cluster_id    INTEGER NOT NULL REFERENCES cluster(id) ON DELETE CASCADE,
  item_id       INTEGER NOT NULL REFERENCES item(id) ON DELETE CASCADE,
  distance      INTEGER,                    -- Hamming distance to canonical (near) or 0 (exact)
  ssim          REAL,                       -- verified SSIM to canonical, NULL if unverified
  role          TEXT NOT NULL DEFAULT 'copy', -- canonical|copy|variant|suspect
  PRIMARY KEY (cluster_id, item_id)
);
CREATE INDEX cm_item ON cluster_member(item_id);

-- ---------------------------------------------------------------- plan
CREATE TABLE action (
  id            INTEGER PRIMARY KEY,
  plan_run      TEXT NOT NULL,              -- uuid of the plan generation
  seq           INTEGER NOT NULL,
  kind          TEXT NOT NULL,              -- copy|hardlink|symlink|xattr|skip|quarantine
  item_id       INTEGER REFERENCES item(id),
  cluster_id    INTEGER REFERENCES cluster(id),
  src_path      TEXT NOT NULL,
  dst_path      TEXT,
  reason        TEXT NOT NULL,
  confidence    REAL NOT NULL DEFAULT 1.0,
  status        TEXT NOT NULL DEFAULT 'proposed', -- proposed|applied|failed|undone|skipped
  applied_at    TEXT,
  error         TEXT,
  UNIQUE(plan_run, seq)
);
CREATE INDEX action_status ON action(status);

-- ---------------------------------------------------------------- undo journal
CREATE TABLE journal (
  id            INTEGER PRIMARY KEY,
  action_id     INTEGER NOT NULL REFERENCES action(id),
  op            TEXT NOT NULL,              -- mkdir|copy|hardlink|xattr_set|xattr_del|rename
  path          TEXT,
  aux           TEXT,                       -- prior xattr value, original inode, etc.
  created_bytes INTEGER NOT NULL DEFAULT 0,
  at            TEXT NOT NULL
);
CREATE INDEX journal_action ON journal(action_id);

-- ---------------------------------------------------------------- runs / progress
CREATE TABLE run (
  id            INTEGER PRIMARY KEY,
  kind          TEXT NOT NULL,              -- walk|exact|fingerprint|candidates|verify|cluster|plan|apply
  started_at    TEXT NOT NULL,
  finished_at   TEXT,
  status        TEXT NOT NULL DEFAULT 'running',
  items_in      INTEGER NOT NULL DEFAULT 0,
  items_out     INTEGER NOT NULL DEFAULT 0,
  items_failed  INTEGER NOT NULL DEFAULT 0,
  bytes_read    INTEGER NOT NULL DEFAULT 0,
  config_json   TEXT NOT NULL,              -- frozen config for reproducibility
  note          TEXT
);
```

**Migration policy:** every schema change is a numbered migration in `index.rs`; `PRAGMA user_version` tracks it. Never mutate the schema in place.

### 5.2 On-disk artefacts in the output directory

```
<outdir>/
├─ index.sqlite          # everything above
├─ index.sqlite-wal
├─ thumbs/
│  └─ ab/cd/abcdef…-256.webp     # content-addressed by blake3 of the thumb bytes
├─ plans/
│  └─ 2026-12-09T22-14-03Z.jsonl  # immutable plan snapshots
├─ clusters/              # populated only by `apply`
│  └─ 000042/
│     ├─ manifest.json
│     ├─ 0001.jpg     # canonical copy
│     ├─ 0002.jpg     # duplicate copy
│     └─ 0002.orig_path.txt
├─ quarantine/            # populated only by `apply --quarantine-corrupt`
│  └─ truncated/ …
├─ corrupt_report.csv
└─ duplicates_report.csv
```

**The output directory must never be inside a source directory.** Refuse to start if it is (resolve symlinks and canonicalise before checking).

---

## 6. Stage reference (the pipeline in detail)

Every stage is a CLI subcommand reading and writing the same index. Order matters; each stage assumes the previous ran.

```
photoscan walk      <root...>   → item rows
photoscan index     --exact     → content_hash rows
photoscan index     --fingerprint → fingerprint + corruption + thumbs
photoscan find      --candidates  → candidate pair table (in-memory → disk spill)
photoscan find      --verify      → ssim for pairs, refines candidates
photoscan cluster                 → cluster, cluster_member
photoscan plan                    → action rows + plans/*.jsonl
photoscan apply     [--dry-run]   → performs actions, writes journal
photoscan undo      --plan <id>   → reverses journal
photoscan report                  → CSV/markdown
photoscan bench / eval            → dev tools
```

---

## 6.1 Stage 0 — Walk (inventory)

**Goal:** enumerate every file once, cheaply, without decoding. ~1–5 µs/file.

Algorithm:

1. Seed a **work queue** with each `--root`. Canonicalise. Reject roots inside `outdir` or `outdir` inside a root.
2. Parallel walker: **N worker threads pulling directories from one shared MPMC queue** (never recursive thread spawning — millions of dirs will exhaust the stack/thread limit). Each worker: `readdir` → for each entry, `lstat` (not `stat`) → push subdirectory to the queue → emit file record.
3. Skip symlinks by default (`--follow-symlinks` opt-in). Record them with `is_symlink=1`.
4. Skip by default, with an allow-list override in config:
   - leading `._` (macOS resource forks), `.DS_Store`, `Thumbs.db`, `desktop.ini`
   - `*.lrprev`, `*.lrcat*`, `*.aae`, `*.xmp` (mark sidecars with `kind='sidecar'`, don't discard — they matter for canonical selection)
   - anything under a directory named `.thumbnails`, `__MACOSX`, `.trashes`, `#recycle`
5. **Magic sniff** the first 16 bytes of every file with a `size > 0`: JPEG `FF D8 FF`, PNG `89 50 4E 47`, HEIC/MP4-family `....ftyp` with brand `heic/heix/mif1/msf1`, TIFF `49 49 2A 00` or `4D 4D 00 2A`, WebP `RIFF....WEBP`, GIF `GIF8`, CR2 `II*\0..CR`, NEF `MM\0*`, ARW `II*\0`, DNG `II*\0....DNG`. Set `magic`. Mark `kind='image'` only if magic∈{jpeg,png,heic,tiff,webp,gif,raw} **or** the extension is a known image ext with undetectable magic. Set `wrong_container` later if `magic` disagrees with `ext`.
6. **Cheap structural pre-check** for images (no decode): file size < 128 bytes → definitely corrupt; for JPEG, check the last two bytes are `FF D9` (SOI/EOI). Store as a suspicion flag, do not decide here.
7. Insert in **transactions of 2 000 rows** with a prepared statement. Never one transaction per file, never one for the whole run.

Resumability: `item` has `UNIQUE(source_id, path)`. On re-walk, `INSERT … ON CONFLICT DO UPDATE SET size, mtime_ns, dev, ino` — and if `(size, mtime_ns)` changed, **invalidate** the downstream `content_hash`, `fingerprint`, `corruption`, `thumb_*` rows for that item so Stage 1/2 recompute it.

**Hardlink detection:** if `(dev, ino)` repeats, the files are one physical object. Record it; Stage 5 must treat danglers as the same asset, and Stage 6 must never propose a hardlink that already exists.

DoD for 6.1: walks a 1M-file tree in < 90 s warm on NVMe; kill -9 and rerun resumes with no duplicate rows; RSS < 120 MB.

---

## 6.2 Stage 1 — Exact duplicates

**Goal:** perfect grouping of byte-identical files, cheaply, on ~100 % of the set.

Three tiers, each only on survivors of the previous:

1. **Group by `size`.** A size that occurs once cannot have a duplicate. This alone eliminates 60–90 % of comparisons on photo sets.
2. **Cheap prehash** for groups with ≥ 2 members: read the **first 64 KiB and the last 64 KiB** (via `seek` + `read`; if `size ≤ 128 KiB`, read the whole file) and hash with BLAKE3. Files whose prehash differs cannot be identical.
3. **Full BLAKE3** only for survivors of tier 2. Stream in 1 MiB buffers, reuse one buffer per thread, use `blake3::Hasher::update_rayon` or `update_mmap` for large files.

Cost: full read of only ~5–15 % of the corpus. Use `rayon` over files; open with `O_RDONLY | O_NOATIME` where available (Linux) to avoid touching atime, which users notice.

**Hardlink pre-pass:** before hashing, collapse `(dev, ino)` duplicates — one read serves all paths. This is a huge win on recovered trees where the same file was copied within one filesystem.

Emit `content_hash` rows. Group by `digest` in SQL (`GROUP BY digest HAVING COUNT(*) > 1`) — the SQLite index on `digest` makes this a scan.

DoD: byte-identical files are always grouped, never falsely grouped; 1 TB corpus fully hashed in < 40 min on NVMe.

---

## 6.3 Stage 2 — Decode + fingerprint

This is the hot loop. Get it right or nothing else matters.

### 6.3.1 Decoder choice

**Use libvips via the `libvips` crate (or `vips` FFI). Never Pillow, never `image` crate for large JPEGs in the scan path.**

Why: libvips is demand-driven and *streaming*. It holds roughly one "line of blocks" per thread, not the whole image. Decoding a 12 MP JPEG with a 256 px thumbnail request keeps resident memory near a constant ~5–20 MB per worker regardless of source size. `image`/Pillow allocate `w × h × channels` bytes up front (36 MB+ for 12 MP, and 100 MB+ for RAW).

Concrete calls:

- **Thumbnail with shrink-on-load:**
  `thumbnail_source(path, target_w, size: ThumbnailSize::Down, fail_on: FailOn::Error)`.
  Request 512 px on the long edge for verification, 256 px for the GUI cache, and **compute hashes from the 512 px version** (better hash stability than 256). libjpeg-turbo uses DCT scaling (1/2, 1/4, 1/8) so a 1/8 request decodes ~8× fewer coefficients.
- **Orientation:** pass `autorotate: true`. **This is mandatory** — a rotated copy of the same photo is the same photo. Hashing without autorotate produces silently-wrong duplicate sets.
- **Colour:** convert to sRGB with `colourspace(Interpretation::Srgb)` before hashing. Without it, the same image saved in AdobeRGB vs sRGB hashes differently at the edges. Do not embed an ICC profile in the hash path.
- **Alpha:** flatten onto 50 % grey (`flatten(background: [128])`) before hashing. Do not hash the alpha channel.
- **16-bit / HDR:** convert to 8-bit for hashing; keep the original for the canonical copy.
- **RAW:** decode the *embedded preview* (fast, ~30 ms) for hashing, not the full demosaic (~2–5 s). Record `raw_preview=true` so Stage 5 can prefer the JPEG sibling as canonical.

### 6.3.2 Hash set (all 64-bit unless noted)

| Hash | Catches | Notes |
|---|---|---|
| `dhash` | resize, mild recompression, brightness | gradient sign; most robust all-rounder |
| `phash` | contrast/brightness/gamma shifts | DCT low-frequency; slowest (~1 extra ms) |
| `whash` | crops, overlays, watermarks | Haar wavelet |
| `ahash` | gross similarity only | cheap tie-breaker, never used alone |
| `aspect_q` | excluded-rotation, letterboxing | `round(w/h × 1000)` |
| `color_r4/g4/b4` | false-positive killer | mean colour in 16 levels/channel |

Rationale for the set: no single perceptual hash is reliable across *all* of {resize, recompress, brightness, crop}. Czkawka's `Similar Images` exposes exactly this trade-off as a user-selectable algorithm; we instead **compute all four and combine**, which costs ~1 extra ms and removes a whole class of user-facing "why did it miss this one" bug reports. This is the core accuracy decision of the product.

Implementation: `image_hasher::HasherConfig::new().hash_size(8,8).hash_alg(HashAlg::DoubleGradient|Median|Blockhash)`, or port from czkawka's `image_hasher` fork which handles `vips` buffers directly (avoids a copy).

### 6.3.3 Per-item record

Compute and store: all hashes, aspect, mean colour, width/height (from `vips_image_get_width`, **after** autorotate), megapixels, sharpness (Laplacian variance on the 512 px luma: `vips::laplacian()` then `vips::stats()`, take `variance` — normalize as `var/(255²)` ×1000), `decode_ms`, plus two WebP thumbs.

**Thumbnail cache:** encode 256 px (GUI grid) and 512 px (verify view) to WebP q=75, `strip=true`, write to `thumbs/xx/yy/<blake3(thumbbytes)>.webp` — content-addressed so identical thumbs dedupe for free. Write to `.tmp` then `rename` for atomicity.

### 6.3.4 Failure handling

A decode error is **data**, not an exception. Catch it, write `corruption.verdict` accordingly (Section 7.4), and **continue**. A single unreadable file must never abort a 10M-file run. Count failures in `run.items_failed`; if the failure rate exceeds 20 % of a directory, emit a loud warning (that usually means a wrong root or a broken mount).

### 6.3.5 Throughput budget

Per 12 MP JPEG on a modern core, warm cache, 512 px request:

| Step | ms |
|---|---|
| open + DCT-scaled decode | 6–9 |
| autorotate + colourspace + flatten | 1–2 |
| 4 hashes | 3–4 |
| sharpness stats | 1 |
| 2 WebP encodes | 4–7 (**the surprise cost**) |
| SQLite insert (batched) | 0.02 |
| **total** | **~16–23 ms → 45–60 img/s/core** |

If you miss R4, the culprit is almost always WebP encoding, not decoding. Mitigation, in order: encode thumbs at 256 only by default (`--thumb-512 off`), use `webp` `method=2` (fast) not `method=6`, and encode on a **separate thread pool** from the hashing pool so it overlaps rather than serialises.

---

## 6.4 Stage 3 — Candidate generation (multi-index hashing)

**Goal:** turn 10M hashes into a few million plausible pairs without O(n²) (= 5 × 10¹³ comparisons).

### 6.4.1 The maths you must get right

Take a 64-bit hash. Split it into **B equal bands of b bits**, `B × b = 64`. **Pigeonhole principle:** if two hashes differ in at most `r` bits and you split into `r + 1` bands, at least one band must be *bit-identical*.

- `r = 3` → `4 × 16` bands. **Exact recall** for every pair within Hamming distance 3.
- `r = 8` → split into 9 bands is impossible cleanly with 64 bits; use `8 × 8` and accept ~1 in 8 recall per band, so use **two independent random permutations** of the bit positions, giving ~1 − (7/8)² ≈ 23 % recall per band pair, and union across 16 lookups → high overall recall. Verify empirically on your eval set.
- **Practical recommendation:** primary pass `4 × 16` (exact to r=3, which covers "same file re-saved"), secondary pass `8 × 8` with 2 permutations (covers r≤10, "same photo, edited/resized"). Both are dictionary lookups.

Also index `aspect_q` (5-bit band) and the 12-bit colour key as **pre-filters**: two genuine copies always agree on aspect to within a few units, so you can restrict comparisons hugely before Hamming even starts. Make the aspect tolerance a config value (`aspect_tolerance = 8`, i.e. 0.8 %).

### 6.4.2 Implementation

```
1. Load all hashes into a flat Vec<u64> mmap'd from a scratch file
   (10M × 8 B × 4 hashes = 320 MB, mmap'd, never fully resident).
2. For each band k in 0..B:
     build a hash-map u16/u32 → smallvec<[u32; 4]> of item indices
     (a sorted array + binary search is faster and smaller than a HashMap
      for this shape; build it with a single counting sort)
3. For each item i, for each band k:
     look up its band value; for each candidate j != i with j > i:
        if aspect compatible and colour compatible:
            d = popcount(hash_i ^ hash_j)   // hardware POPCNT on x86/ARM
            if d <= distance_threshold: record (i, j, d)
4. Deduplicate the pair set (sort + dedup on (min,max)) and spill to a
   temporary table `candidate(a, b, dist, hash_kind)`.
```

Pair table notes: on 10M images with heavy duplication, the *raw* pair count can explode (a cluster of 500 copies yields 125 000 pairs). Before writing pairs, **cap cluster growth**: if one item already has > 512 candidates at distance ≤ threshold, it is almost certainly a JPEG-quality ladder of one photo — emit a `dense` marker and let Stage 5 handle that group with a star topology (compare each member to the densest hub, not pairwise).

Alternative if you prefer a library: BK-tree (`bk-tree` crate) or the `vp-tree` crate over Hamming with threshold 10. Banding is faster at this scale and is what czkawka does; BK-trees degrade with high-dimensional discrete metrics.

DoD: 10M fingerprints → candidate set in < 3 min, < 400 MB extra RSS, recall ≥ 98 % vs brute force on a 200k sample.

---

## 6.5 Stage 4 — Pixel verification (SSIM)

**Goal:** kill false merges and grade "how identical".

For each candidate pair, decode both to **128 × 128 linear-light grayscale** (`resize(128,128, kernel: Lanczos3)`, `colourspace(b-w)`), then:

- **SSIM** (global, not windowed — windowed is overkill at this size) or **NCC** (normalised cross-correlation). SSIM is more sensitive to structural change; NCC is cheaper and more tolerant of brightness. Compute both, use SSIM as the verdict and NCC as a sanity cross-check.
- Thresholds (defaults, configurable):

| SSIM | Meaning | Action |
|---|---|---|
| ≥ 0.995 | pixel-identical after decode | `role=copy`, cluster confidently |
| 0.98–0.995 | re-encoded / trivially touched | `role=copy` |
| 0.90–0.98 | same shot, edited (crop/brightness/watermark) | `role=variant` — **separate cluster**, never auto-merged |
| 0.75–0.90 | similar scene | not a duplicate; optional "similar" listing |
| < 0.75 | different picture | discard |

Two refinements that measurably improve accuracy:

1. **Pad-and-align before SSIM.** A 2-pixel crop changes SSIM at 128 px a lot. Try 9 fractional offsets (±2 px in x/y at 1/4-px steps) and take the max SSIM. Costs ~9× but only on surviving pairs (~0.1 % of corpus).
2. **Colour check.** Two images can have identical luma structure and different colours (channel swap, heavy tint). Require `ΔE(mean colour) < 12` in Lab space for a `copy` verdict.

Implementation note: decode at 128 px directly from the file (`thumbnail_source(.., 128, Down)`) rather than from the 512 px thumb — it reuses libjpeg's 1/8 DCT scaling and is faster than decode-512-then-resize.

DoD: on the labelled eval set (11.4), false merges < 0.1 %, false splits < 2 %, verification pass < 5 ms/pair.

---

## 6.6 Stage 5 — Clustering and canonical selection

### 6.6.1 Clustering

Union-find over verified pairs, **with the transitivity fix**:

- Naive union-find chains: A≈B (d=9), B≈C (d=9), A≉C (d=18) → one cluster holding two distinct photos. This is the single most common bug in duplicate tools.
- Fix: build the graph, compute connected components, then **for each component pick a medoid/hub** (the item with the smallest sum of distances to the rest), and **re-verify every member against the hub**. Members that fail the hub test are split off into their own component and the process repeats. Depth-limited to 3 iterations.
- This yields **star-shaped clusters**: every member has a verified SSIM against the canonical. The canonical *is* the hub. That is both an accuracy fix and a product feature ("each folder's 0001.jpg is the reference the others were checked against").

### 6.6.2 Canonical selection — a strict lexicographic order

Implement as an ordered list of comparators in config so users can reorder. Default:

1. **Not corrupt** (corruption verdict `ok` beats everything; `unreadable` never canonical).
2. **Highest resolution** (`width × height`).
3. **Highest quality score**, defined as
   `q = 0.5·norm(sharpness) + 0.3·norm(megapixels) + 0.2·norm(bytes_per_pixel)`
   where `bytes_per_pixel` is a crude JPEG-quality proxy (a 12 MP JPEG at 6 MB is higher quality than the same at 400 KB) and `norm` is a min–max over the cluster. Document that this is a heuristic, not a measurement.
4. **Has intact EXIF with a sane capture date** (a real `DateTimeOriginal` in 1990…now).
5. **No watermarks / no letterbox** — cheap proxy: aspect ratio closest to the cluster mode, and border-row variance not near zero.
6. **Shorter path, fewer path segments** (recovered files often have `_RECOVERED_/_RECOVERED_/…` prefixes).
7. **Alphabetically last** as a deterministic tie-break (so results are reproducible).

**Never** use mtime as "original" — on recovered data mtime is the restore time, identical across thousands of files.

### 6.6.3 Byte accounting

`cluster.total_bytes` = sum of `item.size`; `wasted_bytes` = total − canonical's size. `wasted_bytes` is the headline number in the UI ("you can free 2.3 TB"). Note: hardlinked danglers must not be double-counted; use `(dev,ino)`-deduplicated sizes.

DoD: clustering 10M items < 20 s; no cluster contains two SSIM-failing members; `wasted_bytes` matches a `du`-based spot check within 1 %.

---

## 6.7 Stage 6 — Plan and apply

### 6.7.1 The plan

`photoscan plan` materialises `action` rows and writes `plans/<timestamp>.jsonl`. **One JSON object per line, append-only, never edited.** Format:

```json
{"seq":1,"kind":"mkdir","dst_path":"/out/clusters/000042","reason":"cluster folder"}
{"seq":2,"kind":"copy","item_id":81234,"cluster_id":42,"src_path":"/src/dcim/IMG_0001.JPG","dst_path":"/out/clusters/000042/0001.jpg","reason":"canonical: highest_resolution+quality","confidence":0.99}
{"seq":3,"kind":"hardlink","item_id":99173,"cluster_id":42,"src_path":"/src/rec/IMG_4471.JPG","dst_path":"/out/clusters/000042/0002.jpg","reason":"duplicate ssim=0.998","confidence":0.998}
{"seq":4,"kind":"skip","item_id":99173,"src_path":"/src/rec/IMG_4471.JPG","reason":"source untouched by design"}
```

Include for every action: `src_path`, `dst_path`, `cluster_id`, `reason` (machine-written but human-readable), and `confidence`. Also emit `plans/<timestamp>.summary.json` with counts and total bytes per action kind.

**`plan` must be deterministic:** same index + same config → byte-identical plan. Sort all iteration.

### 6.7.2 Apply modes

| Mode | Disk cost | Risk | When |
|---|---|---|---|
| `xattr` (default for "audit only") | 0 | lowest — no file created | user just wants tagging |
| `hardlink` (default for "organise") | ~0 | low — same FS only; deleting a link is safe | source and output on same filesystem |
| `copy` | full duplicate size | none | across filesystems, or user wants isolation |
| `symlink` | ~0 | medium — breaks if source moves | never default |

`apply` must:
1. Re-stat every `src_path` and abort the whole plan if any source's `(size, mtime_ns)` differs from the index (the tree changed under us — re-plan).
2. Create directories with `create_dir_all`, then `fsync` the parent directory entry after each batch (so a power cut doesn't leave a phantom cluster dir).
3. For `hardlink`: `std::fs::hard_link`, and **detect EXDEV** — fall back to copy with a warning (config `on_exdev = copy|abort`).
4. For `copy`: streaming copy (`io::copy` with a 1 MiB buffer, or `copy_file_range` on Linux) then `fsync`, then set mtime to the source's mtime via `filetime`.
5. Write `manifest.json` per cluster: canonical path, each member's original path, hashes, SSIM, corruption verdict. This is the artefact that makes the whole thing auditable.
6. Execute with **4–8 workers** for copy, **1** for hardlink (it is metadata-only and a single thread is already saturating).

### 6.7.3 Journal and undo

Before each action, insert the journal row **in the same transaction boundary** as the action's status update. Journal ops: `mkdir`, `copy` (records bytes written), `hardlink` (records the created path), `xattr_set` (records the *prior* value, or its absence), `rename`.

`photoscan undo --plan <run>` walks the journal in **reverse `id` order** and reverses each op: `remove_file` for created paths, `setxattr` back to prior value or `removexattr`, `remove_dir` (only if empty). Undo is idempotent: missing files are warnings, not errors.

**Never** journal a source-side change because there are none. If a future feature needs one, it must go through the same journal.

### 6.7.4 Quarantine (corrupt files)

`apply --quarantine-corrupt` moves (`copy` + mark, never `rm`) corrupted files into `quarantine/<flag>/<original-name>-<8hex>.ext`, with a `quarantine/index.csv` mapping back to the original path. Default is **off**; the product never deletes.

DoD: `apply` on a 100k-file plan is interruptible, and `undo` restores the tree byte-identically (verified by hashing every source before/after in the test).

---

## 7. Corruption detection

Corruption is a **separate verdict**, computed in the same decode pass as the fingerprint (one decode, two outputs). Do not re-decode.

### 7.1 Taxonomy — the failure modes you must detect

| Code | Failure | Typical cause in recovered data | Detectable without full decode? |
|---|---|---|---|
| `TRUNC` | file ends mid-stream; bottom of image is grey/absent | recovery cut off; incomplete copy | yes (decoder warns) |
| `EOI` | missing `FF D9` terminator (JPEG) | truncated write | yes (2-byte check) |
| `SOI` | missing/invalid start marker, header unparseable | overwritten first sector | yes |
| `BLOCK` | sustained runs of zeros/garbage in the scan data | bad sectors, partial overwrite | yes (decode + tile scan) |
| `GREY` | large zero-variance regions (solid grey/black/white bands) | truncation, partial decode | yes (tile analysis) |
| `WRONGEXT` | magic bytes contradict extension | recovery renamed files | yes (magic sniff) |
| `CHUNK` | PNG chunk CRC failure, broken HEIC box tree, bad TIFF IFD | bit rot | yes (decoder error) |
| `PARTIAL` | decodes, but only after decoder substituted error concealment | libjpeg warning only | yes if you capture warnings |
| `TINY` | < 1 KB, or < 32 × 32 px | thumbnails, junk, fragments | yes |
| `DUPLICATE_PREVIEW` | exact copy of an EXIF-embedded thumbnail | not corruption — **classification error to avoid** | via Stage 2 rule |
| `UNREAD` | decoder refuses entirely | severe damage | yes |

### 7.2 Checks, in the order they run (cheapest first)

```
1. size < 1024                     → verdict=corrupt,  flags=TINY
2. magic sniff != extension        → flags |= WRONGEXT   (verdict=wrong_container; not corrupt!)
3. JPEG: first 2 bytes != FFD8     → verdict=corrupt,  flags=SOI
   JPEG: last  2 bytes != FFD9     → flags |= EOI       (suspicion only — many valid files omit it)
4. decode at scale 1/8 with libvips, capture warnings
   ├─ decoder error                → flags |= TRUNC|CHUNK depending on message
   └─ decoder warning              → flags |= PARTIAL
5. on the decoded 1/8 luma image:
   ├─ split into 64×64-px tiles
   ├─ per-tile mean µ and variance σ²
   ├─ trailing rows where σ² < 4 and 40 ≤ µ ≤ 215  → flags |= GREY, estimate truncated_pct
   ├─ any interior tile with σ² ≈ 0 AND µ ∈ {0, 255} → flags |= BLOCK
   └─ fraction of zero-variance tiles > 0.35        → severity += 40
6. dimensions: w<32 or h<32        → flags |= TINY
7. verdict = ok | suspect | corrupt | wrong_container | unreadable
```

**Bash oracles for validation only** (never in the hot path): `jpeginfo -c file.jpg` (exit 0 = OK, 1 = warning, 2 = error), `pngcheck -q file.png`, `exiftool -validate -warning -error`. Use these in the test suite to confirm your Rust checks agree.

**Truncation estimate** (for `truncated_pct`): for JPEG, the compressed stream is roughly uniform in entropy terms, so `truncated_pct ≈ 100 × (1 − bytes_present / expected_bytes)` where `expected_bytes` comes from decoding the header (dimensions × estimated bits-per-pixel for that quality). Calibrate the bits-per-pixel constant per quality bucket on a 100-image sample once; store the table in config. This number only drives severity and sort order — it is not load-bearing.

### 7.3 Resource discipline (the rule that makes 10M files possible)

**Never decode a recovered file at full resolution during scanning.** Recovered files are the ones the decoder is most likely to explode on — a corrupted JPEG can make libjpeg allocate a 200 MP canvas from a bogus header. Use `fail_on: FailOn::Error` and a hard **pixel limit**: read width/height from the header first (`vips_image_get_width` without full load), and if `w × h > 300 MP`, refuse with `flags=GIANT_HEADER` — that is itself a corruption signature (bit rot in the SOF segment).

Runtime guards to enforce in code:

- `vips_cache_set_max(0)` at startup — libvips' operation cache is unbounded by default and will eat your RAM budget.
- Cap `VIPS_CONCURRENCY` to the worker count, not the core count × 2.
- Set a per-decode timeout (watchdog thread, 10 s) — a malformed file can make a decompressor spin. On timeout: kill the vips operation, mark `unreadable`.

### 7.4 Verdicts and severity

- `ok` — decodes cleanly, no flags.
- `suspect` — decodes but has `EOI`, `PARTIAL`, or one suspicious tile. Still eligible as canonical, with a warning.
- `corrupt` — `TRUNC`, `BLOCK`, `GREY`, `SOI`, `CHUNK`, `TINY`, or decode error.
- `wrong_container` — decodes fine under its real type. **Not** corrupt. Stage 6 may propose a rename (`WRONGEXT` fix) as a separate, opt-in action.
- `unreadable` — decoder refuses or times out.

`severity` 0–100, used only for sorting the report. Compose as a weighted sum of flags, capped; document the weights in config.

**Crucial interaction with clustering:** corruption must **never** exclude a file from duplicate grouping. A truncated copy is often the *only* copy of an otherwise-lost photo, and its undamaged twin elsewhere in the corpus is exactly what the user is hunting for. In fact: **flag every cluster that contains both a `corrupt` and an `ok` member as a "recoverable" finding** — that is the single highest-value output of the whole tool. Sort the corruption report by "has clean twin = yes" first.

### 7.5 Flag code reference

`TRUNC`, `EOI`, `SOI`, `BLOCK`, `GREY`, `WRONGEXT`, `CHUNK`, `PARTIAL`, `TINY`, `GIANT_HEADER`, `UNREAD`, `CMYK_ANOMALY`, `ZERO_BYTES`.
Store as comma-joined in `corruption.flags`; keep the enum in code so a typo cannot create an unknown flag.

### 7.6 What "repair" means here

Be honest with users: you do **not** repair. You **recover by substitution** — if a cluster has a clean member, the canonical copy replaces the corrupt one in the output tree, and the corrupt one is listed in the report with a pointer to the clean copy. Anything more (JPEG re-synthesis, inpainting) is out of scope and would be dishonest about the result.

---

## 8. Performance, memory and the GPU question

### 8.1 Budgets (write these into the README and enforce in CI)

| Metric | Target | Hard ceiling |
|---|---|---|
| RSS, 10M indexed, idle | 180 MB | 400 MB |
| RSS, 10M indexed, fingerprinting | 380 MB | 600 MB |
| Hashes, 10M images (4 × 64-bit) | 320 MB mmap'd | — |
| Fingerprint throughput, 12 MP JPEG, per core | 45 img/s | min 30 |
| Exact-hash throughput, NVMe | 900 MB/s | min 500 |
| Candidate gen, 10M | 90 s | 300 s |
| Verify, per pair | 3 ms | 8 ms |
| SQLite file, 10M items + fingerprints | ~9 GB | — |

### 8.2 Why the GPU does not help (and where it would)

- **Perceptual hashing:** the entire hash is a downscale + DCT/wavelet on a 512 px image. That is ~1 ms of SIMD. Moving 512×512×3 bytes to VRAM and back costs more than the work. **Do not GPU-accelerate hashing.** Any AI that proposes this is optimising the wrong 3 %.
- **JPEG decode:** nvJPEG / NVIDIA DALI can do 3–8× on large batches (hundreds of images in flight per GPU). But: (a) you are IO-bound on a single NVMe at ~2–5 GB/s, so 10M × 3 MB = 30 TB dominates; (b) achieving the speedup requires batching ≥ 32 images and pre-staging compressed bytes into pinned host memory, i.e. re-architecting the pipeline around the GPU; (c) libjpeg-turbo at 1/8 DCT scale is already cheap. **Verdict: CPU-first. Keep the decode call behind a trait (`Decoder`) so a GPU backend can be swapped in later without touching the pipeline.** Do not build it in v1.
- **SSIM on 128 × 128:** 16 k pixels. Nothing.
- **Embeddings (Section 8.5):** yes, GPU, obviously — that is the only place it earns its keep.

If a user insists on GPU: expose `--decoder nvjpeg` as a feature flag, measure, and let the benchmark decide. Ship the CPU path as the default and the only tested path.

### 8.3 The three optimisations that actually move the needle

1. **Shrink-on-load.** Request exactly the size you need. Decoding 12 MP to compute a 64-bit hash is ~8× wasted work. This alone is the difference between 6 and 45 img/s.
2. **Cache by `(path, size, mtime_ns)`.** Second runs must be near-instant. Never recompute a hash whose file has not changed.
3. **Bounded memory, always.** Fixed-size channel (`bounded(workers * 2)`), fixed-size buffers reused per thread, mmap for the hash array, SQLite batches of 2 000. If you ever see RSS grow monotonically during a scan, you have an unbounded queue — find it.

### 8.4 Storage layout advice to give users

- Put `outdir` on a **different physical device** from the sources when using `copy` mode. Otherwise head-of-line seek thrash halves throughput.
- Prefer `hardlink` when source and output are on the same filesystem: zero bytes, instant, and a single `rm` on the source does not lose the organised copy.
- Exclude the output dir from any backup/AV tool during a run; both will fight you for IO.

### 8.5 Optional semantic tier (post-v1, design it now, build later)

Purpose: find "same scene, different shot" — bursts, screenshots of the same photo, near-identical frames. **Not** duplicates. Keep it in a separate report, never auto-merged.

- Model: **DINOv2-small** or **CLIP ViT-B/32** via `candle` (pure Rust, no Python) or `ort` (ONNX Runtime).
- 384/512-dim embedding per image, L2-normalised, stored as `f16` blobs in a separate SQLite table or a **LanceDB** dataset.
- Index: **FAISS `IndexIVFPQ`** or **hnswlib** (M=32, efConstruction=200). 10M × 512 f16 = 10 GB raw; PQ compresses to ~640 MB.
- Threshold: cosine ≥ 0.92 is "very similar", ≥ 0.96 is "almost certainly the same shot". Calibrate per model; publish the number in the report.
- Cost: ~5 ms/image on a mid GPU in batches of 64, ~40 ms on CPU. That is **10× the whole rest of the pipeline** — hence opt-in, hence post-v1.
- Seam to leave now: `fingerprint.algorithm_set` string already versioned; add an `embedding` table later with its own `model_id`.

---

## 9. Safety invariants (test these, do not reason about them)

1. **No write to a source path, ever**, except the opt-in `xattr` mode, and only the `user.photoscan.*` namespace.
2. **`outdir` disjoint from all sources** (after realpath).
3. **`plan` is pure.** Generating a plan must not create files outside `outdir`.
4. **`apply` re-stat check.** If any source changed since indexing, abort.
5. **No deletion.** There is no `rm` call in the codebase. Not for corrupt files, not for duplicates, not for temp files outside `outdir`. Enforce with a lint/grep test in CI: `rg "remove_file|remove_dir_all"` may only appear in `undo.rs`.
6. **Undo works after a crash.** Journal rows are committed before the side effect; undo treats already-missing artefacts as no-ops.
7. **Deterministic plan.** Same inputs → identical bytes.
8. **Bounded everything.** No unbounded `Vec` keyed by item in the scan path; no unbounded channel; no unbounded libvips cache.
9. **A single bad file never kills a run.**
10. **Every report line is traceable to an `item_id` and a `cluster_id`.**

---

## 10. Configuration

Single TOML file, `--config`, plus per-run CLI overrides. Every constant from this document lives here. Freeze the config into `run.config_json` for reproducibility.

```toml
[paths]
outdir = "/mnt/work/photoscan-out"
# sources are passed on the CLI, not here

[walk]
follow_symlinks = false
skip_dirs = [".thumbnails", "__MACOSX", ".trashes", "#recycle", ".git"]
skip_globs = ["*.lrprev", "*.aae", "Thumbs.db", ".DS_Store"]
min_size = 1024          # bytes; below this, classify TINY and skip fingerprinting

[exact]
prehash_bytes = 65536
buffer_bytes  = 1048576

[decode]
decoder            = "vips"      # vips | nvjpeg (experimental)
concurrency        = 0           # 0 = physical cores
max_pixels         = 300_000_000
timeout_ms         = 10_000
autorotate         = true
colourspace        = "srgb"
alpha_background   = 128
thumb_long_edge    = 512         # hashes are computed from this
thumb_gui_edge     = 256
thumb_webp_quality = 75
thumb_webp_method  = 2
thumb_512          = true

[hash]
size = 8                         # 8x8 -> 64-bit
algos = ["dhash","phash","whash","ahash"]
color_bits = 4

[candidates]
bands_primary      = 4           # 4 x 16 bits, exact recall to r=3
max_distance       = 3
bands_secondary    = 8           # 8 x 8 bits, approximate to r=10
permutations       = 2
max_distance_wide  = 10
aspect_tolerance   = 8           # in units of aspect*1000
colour_tolerance   = 48          # max sum of |Δr4|+|Δg4|+|Δb4|
dense_cap          = 512         # max candidates per item before star topology

[verify]
size            = 128
ssim_copy       = 0.995
ssim_variant    = 0.90
delta_e_max     = 12
alignment_steps = 9              # fractional offsets tried before SSIM

[cluster]
transitivity_fix = true
max_hub_rounds   = 3

[canonical]
order = ["not_corrupt","resolution","quality","exif_date","no_letterbox","path","alpha"]

[apply]
mode              = "hardlink"   # xattr | hardlink | copy | symlink
workers           = 6
on_exdev          = "copy"       # copy | abort
quarantine_corrupt = false
verify_after_copy  = true        # re-hash the copy, 1 sample in 100

[report]
csv = true
markdown = true
language = "en"
```

---

## 11. Testing

### 11.1 Fixture generator (`xtask gen-fixtures`)

Must produce, deterministically from a seed:

- 50 base images (photographs, screenshots, text-heavy documents, flat colour, gradients).
- For each: 8 resized copies (25 %, 50 %, 200 %), 5 JPEG re-encodes at q=95/85/70, 3 brightness/contrast variants, 2 crops (5 %, 15 %), 1 rotation at 90/180/270, 1 EXIF-rotated copy, 1 with a watermark, 1 8-bit → 16-bit → 8-bit round trip, 1 PNG→JPEG.
- **Corruption fixtures:** truncate at 5 %, 20 %, 50 %, 90 %, 99 %; flip 100 random bytes in the scan region; zero a 64 × 64 block; strip EOI; corrupt the SOI; corrupt a PNG chunk CRC; rename a PNG to `.jpg`; write a JPEG with a bogus 60 000 × 60 000 SOF; a 0-byte file; a 500-byte fragment.
- **Negative fixtures:** 40 pairs of genuinely *different* photos that a naive tool merges (same scene different moment, same person different pose, colour-graded pairs, before/after edit).
- **Hardlink and symlink fixtures**, deep paths, unicode names, names with spaces and quotes.

Ground truth is written to `labels.json` as you generate: every fixture carries `{expected_cluster, expected_verdict, expected_flags}`.

### 11.2 Unit / property tests

- Hash stability: resizing to 25 % then back must stay within Hamming 4 of the original (document the real number you measure).
- Exact dedupe: property test with random byte strings — no false positives, ever.
- MIH recall: for 100k random 64-bit strings, banded search must return **exactly** the same pair set as brute force for `r ≤ 3`.
- SSIM: synthetic pairs with known MSE must produce monotone SSIM.
- Corruption: each fixture's verdict and flags must match `labels.json` exactly.
- Plan determinism: run twice, `cmp` the JSONL.
- Undo: apply → undo → hash every source path before and after → identical.

### 11.3 Integration tests

- Kill -9 at 10 random points during fingerprinting; resume; assert the run completes and total decoded files < 1.15 × file count (i.e. no wholesale recompute).
- Run against a read-only bind mount; assert success and no write attempts (strace in CI, or filesystem ACL).
- Disk full mid-apply → assert clean failure, journal consistent, undo works.
- 5M-row synthetic index → assert RSS ceiling with `/usr/bin/time -v`.

### 11.4 Accuracy evaluation harness (`xtask eval`)

A fixed labelled set of **2 000 real photos** + generated variants, with known cluster membership. Report:

- **Pairwise precision / recall** at each stage (candidates vs verified).
- **Cluster-level** exact-match rate.
- **False merge rate** (target < 0.1 %) — the metric that matters most; a false merge destroys two photos' worth of trust.
- **False split rate** (target < 2 %) — annoying, not dangerous.
- A sweep table over `max_distance ∈ {4,6,8,10,12}` and `ssim_copy ∈ {0.99,0.995,0.999}` so the defaults are *measured*, not guessed.

Run it in CI on every PR touching `fingerprint.rs`, `candidates.rs`, `verify.rs`, `cluster.rs`.

### 11.5 Benchmarks

`criterion` benches for: decode+hash per image, MIH build per 1M items, verify per pair, SSIM alignment, SQLite batch insert. Publish a `BENCHMARKS.md` and fail CI on > 15 % regression.

---

## 12. Milestones — build in this order

Each milestone ends with a **git tag** and a green CI run. Do not proceed on a red or skipped test.

### M0 — Skeleton (0.5 day)

Deliver: workspace, `engine` lib with empty modules, `config.rs` parsing the TOML above, `index.rs` creating the schema and running migrations, `photoscan --version`, `photoscan init <outdir>`, CI workflow (fmt, clippy `-D warnings`, test, cross-platform build).

DoD: `photoscan init /tmp/o` creates a valid DB; `sqlite3 /tmp/o/index.sqlite "PRAGMA user_version"` returns the migration number; CI green on Linux/macOS/Windows.

### M1 — Walk + exact dedupe (2 days)

Deliver: `walk.rs`, `exact.rs`, `photoscan walk`, `photoscan index --exact`, `photoscan report --exact`.

DoD: 1M-file fixture tree walked in < 90 s; exact grouping perfect on fixtures; kill/resume has zero duplicate rows; RSS < 120 MB; R1 test passes.

### M2 — Decode + fingerprint + thumbs (3 days)

Deliver: `decode.rs` (vips, shrink-on-load, autorotate, colourspace, flatten, pixel cap, timeout), `fingerprint.rs`, `thumbs.rs`, `photoscan index --fingerprint`.

DoD: R4 met (≥ 30 img/s/core on 12 MP); R3 met at 1M scale; every fixture gets 4 hashes + aspect + colour + sharpness; thumbnails correct and content-addressed; decode failures recorded, not raised; `vips_cache_set_max(0)` in place.

**This is the milestone to spend extra time on.** Everything downstream is cheap once fingerprints exist.

### M3 — Corruption classification (2 days)

Deliver: `corrupt.rs`, all checks in 7.2, `photoscan report --corrupt`, CSV + Markdown.

DoD: every corruption fixture classified with the exact expected flags; zero false `corrupt` on the 2 000-photo clean set; `jpeginfo`/`pngcheck` agreement on 100 % of fixtures; giant-header and timeout paths tested.

### M4 — Candidate search (2 days)

Deliver: `candidates.rs` with banded MIH, aspect and colour pre-filters, dense-cap star topology, spill table.

DoD: exact pair-set equality vs brute force for r ≤ 3 on 100k random hashes; 10M synthetic fingerprints → candidates < 3 min; recall ≥ 98 % vs brute force on 200k real hashes at r ≤ 10.

### M5 — Verification + clustering (3 days)

Deliver: `verify.rs` (SSIM + fractional alignment + ΔE), `cluster.rs` (hub-verified union-find), canonical selection with the lexicographic order.

DoD: false merge < 0.1 %, false split < 2 % on the eval set; no cluster has a member failing SSIM against its canonical; canonical choice matches a hand-labelled set of 50 clusters; clustering 10M in < 20 s.

### M6 — Plan + apply + undo (3 days)

Deliver: `plan.rs` (JSONL + summary, deterministic), `apply.rs` (4 modes, re-stat guard, EXDEV fallback, manifests, quarantine), journal + `undo`.

DoD: R1, R8 met; plan determinism `cmp` test; undo restores byte-identical tree on a 100k-file plan; interrupt-mid-apply leaves a consistent journal; no `remove_file` outside `undo.rs` (grep test).

### M7 — Reports + CLI polish (1.5 days)

Deliver: `photoscan report` producing `duplicates_report.csv`, `corrupt_report.csv`, `summary.md` with headline numbers (bytes reclaimable, corrupt count, recoverable-by-twin count). `--json` on every subcommand. Shell completion.

DoD: reports open cleanly in Excel and pandas; every row traceable to item_id; summary numbers reconcile with SQL counts.

### M8 — Server + Tauri GUI (5 days)

Deliver: `server/` JSON-RPC over a unix socket (Windows: named pipe), events for progress; Tauri app per Section 14.

DoD: GUI drives a full scan of 100k files without touching the engine's internals; grid scrolls 50k thumbs at 60 fps; plan review + apply + undo all reachable from the GUI; RSS of the GUI process < 250 MB.

### M9 — Hardening (3 days)

Deliver: full CI matrix, fuzz target on the decoders (cargo-fuzz, 24 h soak), 10M-row soak test, docs (`README.md`, `ARCHITECTURE.md`, `THREATS.md`), `SECURITY.md` noting that the tool parses untrusted images and therefore treats every decoder as hostile input.

DoD: R1–R10 all verified and checked off in `README.md` with a link to the test that proves each one.

**Total: ~25 working days for one competent agent, plus soak time.**

---

## 13. CLI reference (implement exactly these names)

```
photoscan --config <file> --outdir <dir> [global flags]

  init                          create outdir + index, print the resolved config
  walk <root>...                Stage 0
  index --exact                 Stage 1
  index --fingerprint           Stage 2 (+ corruption + thumbs)
  find --candidates             Stage 3
  find --verify                 Stage 4
  cluster                       Stage 5
  plan [--mode xattr|hardlink|copy|symlink] [--only <filter>]   Stage 6a
  apply --plan <run-id> [--dry-run] [--quarantine-corrupt]      Stage 6b
  undo  --plan <run-id>
  report [--format csv|json|md] [--out <dir>]
  stats                         counts, bytes, cache hit rate, timings
  gc [--thumbs] [--orphans]     delete derived data only, inside outdir
  verify-tree <dir>             compare a source tree against the index (read-only audit)
  bench [--n <count>]           micro-benchmarks
  eval --labels <labels.json>   accuracy harness
  serve [--socket <path>]       JSON-RPC for the GUI
```

Global flags: `--jobs N`, `--dry-run`, `--verbose/-v`, `--quiet/-q`, `--progress json|tty|none`, `--log <file>`.

**`--progress json`** emits newline-delimited JSON to stdout: `{"stage":"fingerprint","done":12345,"total":1000000,"rate":48.2,"eta_s":20400,"phase":"decode"}` — this is what the GUI consumes. Keep the format stable; version it.

Exit codes: `0` success, `1` generic error, `2` bad usage, `3` source changed (apply refused), `4` disk full, `5` partial success (some files failed, see report).

---

## 14. GUI specification (Tauri v2 + React + TypeScript)

### 14.1 Why Tauri

Rust backend = the engine can be linked directly (no JSON on the hot path), system webview instead of a bundled Chromium (installer ~8 MB vs ~120 MB), native file dialogs, and the process RSS stays under 250 MB even with a 50k-thumbnail grid. Slint (what Krokiet uses) is the alternative if you want a single compiled binary with no webview at all — choose it only if "no web runtime" is a hard requirement.

### 14.2 Screens (build in this order)

1. **Welcome / Setup.** Pick source folders (multi-add, with a "this looks like a recovery dump" hint if it sees `_RECOVERED_`, `$RECYCLE.BIN`, `found.000`). Pick output folder. Disk-space estimate. One big **Scan** button. Config summary expandable (every TOML value editable, with "reset to default").
2. **Live scan.** One screen, no tabs: a stacked progress bar per stage (walk → exact → fingerprint → candidates → verify → cluster), live counters (files/s, MB/s, ETA, decoded, failed), a **pause** and **stop** button (both map to the cancellation token), and a small log pane of warnings. Non-modal — the user can navigate away and come back.
3. **Duplicates.** The main screen. Three-pane:
   - Left: cluster list, virtualised, each row = representative thumb + member count + wasted bytes + flags. Sort by wasted bytes / count / quality. Filter chips: *all*, *exact*, *near*, *has corrupt member*, *recoverable by twin*.
   - Middle: **cluster grid** — every member as a 160 px tile, canonical badged `KEEP`, corrupt members red-bordered with the reason, SSIM and Hamming shown on hover. Click to select.
   - Right: **inspector** — full-size preview, side-by-side A/B with a wipe slider and a difference heat-map toggle, metadata, why-it-grouped explanation ("dhash Δ3 · SSIM 0.998 · same aspect"), and per-file actions: *keep as canonical*, *split from cluster*, *ignore*, *open in file manager*.
4. **Corruption.** Table sorted by severity, filter by flag code, with a "clean twin exists" column that links into the duplicates screen. Thumbnails shown with the damaged region outlined (compute from the zero-variance tile mask; store as a small mask PNG at scan time if cheap, else compute lazily on selection).
5. **Plan & apply.** The plan rendered as a human list grouped by cluster: *create folder*, *keep X*, *link Y → folder*. Totals: files touched, bytes written, bytes reclaimable. Mode selector (xattr/hardlink/copy/symlink) with a one-line explanation of each and its risk. Big **Apply** button behind a confirmation that states the exact number of files that will be created and that **no source file is modified**. Progress with per-file errors. Link to open the output folder on completion.
6. **History / Undo.** Every plan run with status, counts, duration, and an **Undo** button that explains precisely what it will remove.
7. **Settings.** Decoder threads, thresholds (advanced, collapsed by default with the defaults documented inline), theme, language.

### 14.3 Frontend engineering requirements

- **Virtualised grid** (`@tanstack/react-virtual`): render only visible tiles; prefetch thumbs ±2 screens; `IntersectionObserver`-free, index-based.
- **Thumbnails** served by a Tauri command that streams the WebP from `thumbs/` — never base64 through the IPC bridge for more than one image at a time; use `convertFileSrc` + `asset://`.
- **State:** Zustand or TanStack Query; no Redux. The plan is read once and held in a normalised map.
- **No layout thrash:** fixed-size tiles, CSS `content-visibility: auto`, `will-change` only on the wipe slider.
- **Keyboard:** `j/k` next/prev cluster, `space` toggle selection, `k` mark canonical, `x` split, `Enter` open, `Cmd/Ctrl+Z` undo last non-applied decision.
- **Accessibility:** every icon button has an `aria-label`; the A/B slider is operable by keyboard; light and dark themes; no colour-only status (badges have text).
- **i18n:** all strings in `en.json` from day one (the user base is Albanian/Italian/English — ship `en`, structure for `sq` and `it`).

### 14.4 Server contract

```ts
// engine → GUI (events)
{ "event": "progress", "stage": "fingerprint", "done": 12345, "total": 1000000, "rate": 48.2, "eta_s": 20400 }
{ "event": "warning", "stage": "fingerprint", "path": "...", "code": "W_UNREADABLE", "detail": "..." }
{ "event": "stage_done", "stage": "cluster", "elapsed_ms": 8412 }

// GUI → engine (requests, JSON-RPC 2.0)
scan.start   { roots: string[], mode: "full"|"exact_only", configOverrides: object }
scan.cancel  {}
plan.build   { mode: "hardlink", filters: {...} }
plan.get     { runId: string, offset: number, limit: number }
plan.apply   { runId: string, dryRun: boolean }
plan.undo    { runId: string }
cluster.page { offset, limit, sort, filter }
cluster.get  { id }
cluster.split{ id, itemIds: number[] }
cluster.setCanonical { id, itemId }
file.reveal  { path }
```

Every request returns either `{result}` or `{error:{code,message,detail}}`. The server holds **no state the DB does not** — restarting it must be transparent.

---

## 15. Risks and how to defuse them

| Risk | Likelihood | Impact | Mitigation |
|---|---|---|---|
| False merges destroy user trust | med | high | SSIM verify + star clusters + false-merge metric in CI + plan review before apply |
| A malformed image crashes/OOMs a worker | high | high | pixel cap, decode timeout, `fail_on`, panic=unwind per item, fuzz the decoders |
| RAM creep from an unbounded queue | high | med | bounded channels, soak test with RSS assertion in CI |
| Recovered trees contain 100k hardlinked danglers | med | med | `(dev,ino)` collapse in Stage 1 and byte accounting |
| RAW+JPEG siblings grouped as duplicates | high | med | prefer JPEG as canonical; `raw_preview` flag; option to keep pairs together |
| EXIF orientation ignored → wrong hashes | med | high | `autorotate: true` mandatory, fixture for each of the 8 orientations |
| EXIF thumbnails inside files get indexed as photos | med | med | filter `DUPLICATE_PREVIEW` via dimension + size match against the parent; or simply exclude < 200 px files from clustering with a flag |
| Windows path/unicode/MAX_PATH issues | med | med | `\\?\` prefix, `widestring`, CI on Windows from M0 |
| User applies with hardlink across devices | med | low | EXDEV detection + documented fallback |
| ANIMATED gif / Live Photo (HEIC+MOV) split | low | low | treat MOV as sidecar of HEIC by basename; hash first frame of animated formats |

---

## 16. Appendix

### 16.1 Crates

| Need | Crate |
|---|---|
| walk | `walkdir`, `ignore` (for gitignore-style skip) |
| hashing | `blake3` |
| decode | `libvips` (or `vips-sys`) — **not** `image` for the hot path |
| perceptual hash | `image_hasher` (or port czkawka's `image_hasher`) |
| parallel | `rayon`, `crossbeam-channel` |
| DB | `rusqlite` (bundled SQLite; `bundled` feature) |
| mmap | `memmap2` |
| CLI | `clap` v4 (derive), `indicatif`, `humantime` |
| config | `serde`, `toml` |
| logging | `tracing`, `tracing-subscriber` |
| EXIF | `kamadak-exif` (read-only) |
| times | `filetime` |
| xattr | `xattr` |
| RPC | `tokio`, `jsonrpsee` (unix socket) |
| GUI | `tauri` v2, React 18, `@tanstack/react-virtual`, `zustand` |
| bench | `criterion` |
| fuzz | `cargo-fuzz` + `arbitrary` |

### 16.2 Glossary

- **Hamming distance** — number of differing bits between two equal-length binaries; computed with `popcount(a ^ b)`, one instruction on x86 (`POPCNT`) and ARM (`CNT`+`ADDV`).
- **pHash / dHash / wHash / aHash** — perceptual hash families; 64-bit fingerprints of an image's low-frequency structure.
- **SSIM** — structural similarity, 1.0 = identical; insensitive to small brightness shifts, sensitive to structure.
- **MIH** — multi-index hashing; banding trick for sub-linear Hamming search.
- **Shrink-on-load** — decoding a JPEG at 1/2, 1/4 or 1/8 scale using only part of the DCT coefficients.
- **Union-find** — disjoint-set structure for transitive grouping; must be guarded against chaining.
- **Hardlink** — a second directory entry for the same inode; zero extra disk, deleting one path leaves the other intact.
- **Canonical** — the chosen "best" member of a duplicate cluster.

### 16.3 One-paragraph summary for whoever picks this up

Build a Rust engine that walks a tree, groups byte-identical files by size→partial→full BLAKE3, then decodes each image exactly once with libvips at 1/8 DCT scale to compute four 64-bit perceptual hashes plus aspect, mean colour and sharpness, and simultaneously to classify corruption via header checks, decoder warnings and zero-variance tile analysis. Index everything in one WAL SQLite file. Find candidate duplicates with 4×16-bit multi-index hashing (exact to Hamming 3) plus an 8×8-bit pass for wider radius, pre-filtered by aspect and colour. Verify survivors with SSIM at 128 px over nine fractional alignments. Cluster with hub-verified union-find so every member is compared to the canonical, not to a neighbour. Emit a deterministic, human-readable JSONL plan; never touch a source file until `apply`, and then only copy/hardlink/xattr, with a journal that makes every action reversible. Ship a Tauri GUI that is a thin client over the index and the plan. Targets: 30+ img/s/core, under 600 MB RSS at 10M files, under 0.1 % false merges, zero deletions, ever.
