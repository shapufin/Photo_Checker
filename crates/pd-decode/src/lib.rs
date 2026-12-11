//! The only crate allowed to turn bytes into pixels.
//!
//! Rules (Build Spec §6.4), all of them load-bearing:
//!  * decode to a *downscaled* buffer (default 512 px long edge, 128 for verify)
//!  * apply EXIF orientation before hashing, or every rotated copy looks unique
//!  * flatten alpha onto white, or transparent PNGs all collide with black
//!  * convert to sRGB, or wide-gamut originals look like different photos
//!  * cap decoded pixels, and abort a decoder that exceeds its time budget

use pd_core::{DefectFlags, Format};

#[derive(Debug)]
pub struct Decoded {
    /// Tightly packed RGB8, len == w*h*3.
    pub rgb: Vec<u8>,
    pub width: u32,
    pub height: u32,
    /// Fraction of the declared pixel count the decoder actually produced.
    /// < 1.0 is the most reliable truncation signal there is.
    pub coverage: f32,
    pub flags: DefectFlags,
    pub orientation_applied: u16,
}

#[derive(Debug, thiserror::Error)]
pub enum DecodeError {
    #[error("unsupported format")]
    Unsupported,
    #[error("truncated at {decoded_of} of {declared} pixels")]
    Truncated { decoded_of: u64, declared: u64 },
    #[error("pixel budget exceeded: {0}")]
    TooLarge(u64),
    #[error("decoder error: {0}")]
    Corrupt(String),
    #[error("timeout after {0} ms")]
    Timeout(u64),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

#[derive(Debug, Clone, Copy)]
pub struct DecodeOptions {
    /// Long edge of the returned buffer. 512 for hashing, 128 for SSIM.
    pub target_long_edge: u32,
    pub max_pixels: u64,
    pub timeout_ms: u64,
}

impl Default for DecodeOptions {
    fn default() -> Self {
        Self {
            target_long_edge: 512,
            max_pixels: 120_000_000,
            timeout_ms: 8_000,
        }
    }
}

/// Magic-byte sniffing. Extension is evidence, never authority.
pub fn sniff(head: &[u8]) -> Format {
    if head.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return Format::Jpeg;
    }
    if head.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Format::Png;
    }
    if head.len() > 12 && &head[0..4] == b"RIFF" && &head[8..12] == b"WEBP" {
        return Format::Webp;
    }
    if head.starts_with(b"GIF87a") || head.starts_with(b"GIF89a") {
        return Format::Gif;
    }
    if head.starts_with(b"II*\x00") || head.starts_with(b"MM\x00*") {
        return Format::Tiff;
    }
    if head.starts_with(b"BM") {
        return Format::Bmp;
    }
    if head.len() > 12 && &head[4..8] == b"ftyp" {
        return Format::Heif;
    }
    Format::Other
}

/// Decode the whole file into a downscaled RGB8 buffer.
///
/// IMPLEMENTATION NOTE for the building AI: start with the `image` crate for
/// correctness, then add a `zune-jpeg` fast path for JPEG specifically, because
/// recovered corpora are 80 %+ JPEG and zune tolerates truncation far better
/// (it returns the rows it could decode instead of an error, which is exactly
/// the signal we want in `coverage`).
pub fn decode_file(path: &std::path::Path, opt: DecodeOptions) -> Result<Decoded, DecodeError> {
    let _ = (path, opt);
    Err(DecodeError::Unsupported)
}

/// Decode straight to the SSIM comparison size. Same code path, smaller target,
/// so the alignment maths is identical between scan and verification.
pub fn decode_for_verify(path: &std::path::Path, size: u32) -> Result<Decoded, DecodeError> {
    decode_file(
        path,
        DecodeOptions {
            target_long_edge: size,
            ..Default::default()
        },
    )
}
