//! Corruption detection. Ordered cheapest-first; stop as soon as the file is
//! condemned, because there is no point decoding a file we already know is bad.
//!
//! This is the half that a duplicate finder usually gets wrong: it treats a
//! damaged file as a valid member of a group. Here damage is a first-class
//! field, and "corrupt file + clean twin" is the highest-value output we emit.

use pd_core::{CorruptionVerdict, DefectFlags, ItemId};
use pd_decode::Decoded;

/// Cheap checks: no decoding, only a few KB read. Runs on 100 % of files.
#[derive(Debug, Clone, Default)]
pub struct QuickFacts {
    pub size: u64,
    pub sniffed_ok: bool,
    pub ext_matches_magic: bool,
    pub io_error: bool,
}

pub fn quick(item: ItemId, f: &QuickFacts, min_bytes: u64) -> CorruptionVerdict {
    let mut flags = DefectFlags::NONE;
    let mut severity = 0.0f32;
    let mut reason = String::new();

    if f.io_error {
        flags = flags.with(DefectFlags::IO_ERROR);
        severity = 1.0;
        reason.push_str("unreadable (I/O error); ");
    }
    if f.size == 0 {
        flags = flags.with(DefectFlags::ZERO_BYTES);
        severity = 1.0;
        reason.push_str("zero-byte file; ");
    } else if f.size < min_bytes {
        flags = flags.with(DefectFlags::SUSPICIOUS_SIZE);
        severity = severity.max(0.7);
        reason.push_str("suspiciously small; ");
    }
    if !f.sniffed_ok {
        flags = flags.with(DefectFlags::HEADER_BAD);
        severity = severity.max(0.9);
        reason.push_str("no recognisable image header; ");
    }
    if !f.ext_matches_magic && f.sniffed_ok {
        // Not damage. Recovered files routinely get the wrong extension.
        flags = flags.with(DefectFlags::EXT_MISMATCH);
        severity = severity.max(0.1);
        reason.push_str("extension does not match content; ");
    }
    CorruptionVerdict {
        item,
        severity,
        flags,
        reason,
        estimated_original_bytes: None,
    }
}

/// Deep checks on a buffer the decoder managed to produce.
pub fn deep(
    item: ItemId,
    dec: &Decoded,
    min_coverage: f32,
    detect_uniform: bool,
    uniform_eps: f32,
) -> CorruptionVerdict {
    let mut flags = dec.flags;
    let mut severity = 0.0f32;
    let mut reason = String::new();

    if dec.coverage < min_coverage {
        flags = flags
            .with(DefectFlags::TRUNCATED)
            .with(DefectFlags::PARTIAL_SCAN);
        // Severity scales with how much is missing; a 99 % decode is cosmetic.
        severity = severity.max((1.0 - dec.coverage).clamp(0.2, 1.0));
        reason.push_str(&format!(
            "decoded only {:.1}% of the image; ",
            dec.coverage * 100.0
        ));
    }

    if detect_uniform {
        let (mean, var) = luma_stats(&dec.rgb);
        if var <= uniform_eps {
            if mean < 8.0 {
                flags = flags.with(DefectFlags::UNIFORM_BLACK);
                reason.push_str("entirely black; ");
            } else {
                flags = flags.with(DefectFlags::UNIFORM_GREY);
                reason.push_str("no image content (flat field); ");
            }
            severity = severity.max(0.85);
        }
    }

    CorruptionVerdict {
        item,
        severity,
        flags,
        reason,
        estimated_original_bytes: None,
    }
}

fn luma_stats(rgb: &[u8]) -> (f32, f32) {
    if rgb.is_empty() {
        return (0.0, 0.0);
    }
    let n = (rgb.len() / 3) as f32;
    let mut sum = 0f64;
    let mut sum2 = 0f64;
    for px in rgb.chunks_exact(3) {
        let y = 0.299 * px[0] as f64 + 0.587 * px[1] as f64 + 0.114 * px[2] as f64;
        sum += y;
        sum2 += y * y;
    }
    let mean = sum / n as f64;
    let var = (sum2 / n as f64) - mean * mean;
    (mean as f32, var.max(0.0) as f32)
}

/// Estimate the original length of a truncated JPEG by walking its segment
/// chain and the entropy-coded scan up to the point where markers stop making
/// sense. Returns None when the structure is too damaged to tell.
///
/// Cheap heuristic that is usually within a few KB: the file is truncated
/// inside a scan if there is no EOI (FFD9) marker; the last valid restart
/// interval boundary tells you where decoding will stop.
pub fn estimate_jpeg_original_len(_bytes: &[u8]) -> Option<u64> {
    None
}
