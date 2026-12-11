
# Things the building AI should ask before guessing

1. **Target OS.** Windows (NTFS + long paths + no hardlinks across volumes) vs
   Linux/macOS changes the apply layer materially. Default assumption: Linux first,
   Windows second, with the `EXDEV` fallback already coded.
2. **Scale target.** 1M, 10M, or 50M files? Above ~20M, the band index needs the
   mmap-backed variant in `pd-cluster::banding` rather than HashMaps.
3. **HEIC/RAW support.** `libheif` and `libraw` are C dependencies with build
   friction. v1 sniffs them, records them, and skips fingerprinting. Confirm that
   is acceptable before writing FFI.
4. **Is a "move" mode ever wanted,** or is hardlink+copies enough? Move is coded
   but should stay non-default.
5. **GUI stack.** The spec assumes Tauri (small binary, Rust backend, web UI).
   If the team is web-only, `pd-server` + a browser front end is the same
   JSON-RPC contract with no Tauri dependency.
