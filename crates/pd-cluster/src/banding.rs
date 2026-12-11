//! Reserved for the persistent, mmap-backed band index used on very large
//! corpora (>2M images), where an in-memory HashMap per band gets expensive.
//! v1 may keep everything in `BandIndex`; this module is the escape hatch.

pub const DEFAULT_BANDS: u8 = 4;
