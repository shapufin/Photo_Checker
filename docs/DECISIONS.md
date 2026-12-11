
# Decision log

One entry per decision a future AI might otherwise undo. Append, never rewrite.

---

### D1 - Rust, not Python
Millions of files, bounded RAM, no GIL, a `seq_file`-style streaming walker,
and a single static binary we can ship to a recovery workstation.
Python gets 5-15x slower walkers and an RSS that follows the allocator, not the data.
Verdict: Rust. FFI to `libvips` is available later if decode becomes the bottleneck.

### D2 - SQLite as the index, not in-memory structures
A run can be interrupted at hour 9 of 12. SQLite with WAL gives crash-safe resume,
a query language for the GUI, and inspectability with any SQL browser.
Cost: ~8 GB per 10M files with generous indices. Acceptable; it lives on the
machine doing the scan, not on the recovered drive.

### D3 - Four hashes, always
dHash alone misses brightness shifts; pHash alone misses crops; wHash alone is
noisier. Computing all three costs ~1 ms extra per image because the downscale
and grayscale are shared. The saved debugging time is worth far more.

### D4 - Hamming radius via banding, not a KD-tree
64-bit Hamming space has no meaningful metric tree. Multi-index hashing with
4x16-bit bands is exact for radius 3 and a strong filter beyond, in O(1) map
lookups. Trip: two hashes at distance > 3 may share no band, so radius > 3 is
recall-lossy by construction. That is why `max_hamming` defaults to 10 and
the SSIM pass, not the hash pass, has final authority.

### D5 - SSIM vs the canonical, never vs a neighbour
Prevents chained merges. Verified by the `rejects_transitive_chain` unit test.

### D6 - Hardlink by default, not move
Hardlinks make the quarantine tree a *view* over untouched data. Disk usage of
duplicate groups drops to ~0. Undo is a single `unlink`. `move` exists but is
never the default, because a wrong move on a 4 TB library is unrecoverable
without the journal and a lot of patience.

### D7 - No GPU in v1
Hash computation is ~1 ms/image and dominated by decode; decode is CPU-only in
`image`/`zune-jpeg`. A GPU path would add CUDA/ROCm/DirectML builds and VRAM
management for near-zero wall-clock gain. The `Decoder` trait seam exists so it
can be added when the profile actually says so (Build Spec §8.4).

### D8 - Damage is data, not an error path
A decode failure must never abort a run. It becomes a `corruption` row and the
run continues. This is also why a corrupt file with a clean twin is the
product's most valuable output.

### D9 - The 25 % guard
Refuse to apply a plan that would touch more than a quarter of the scanned tree.
In practice this fires when someone points the tool at `/` or at a directory of
symlinks; it has saved more libraries than any other single check.
