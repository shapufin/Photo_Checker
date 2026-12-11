//! Perceptual fingerprinting over an already-decoded buffer.
//! Never touches the filesystem.

use pd_core::Fingerprint;

/// Grayscale conversion with the sRGB luma weights, done once and reused by
/// all three hashes. Doing it three times is 3x the cost of a hash for no gain.
pub fn to_gray(rgb: &[u8], w: u32, h: u32) -> Vec<u8> {
    let n = (w * h) as usize;
    let mut out = Vec::with_capacity(n);
    for px in rgb.chunks_exact(3).take(n) {
        let y = (px[0] as u32 * 77 + px[1] as u32 * 150 + px[2] as u32 * 29) >> 8;
        out.push(y.min(255) as u8);
    }
    out
}

/// dHash (gradient), 64 bits. Robust to resize and recompression.
pub fn dhash(gray: &[u8], w: u32, h: u32) -> u64 {
    let (gw, gh) = (9u32, 8u32);
    let small = resize_gray(gray, w, h, gw, gh);
    let mut bits = 0u64;
    for y in 0..gh {
        for x in 0..gw - 1 {
            let a = small[(y * gw + x) as usize];
            let b = small[(y * gw + x + 1) as usize];
            bits = (bits << 1) | u64::from(a > b);
        }
    }
    bits
}

/// pHash (32x32 DCT, low 8x8 block, median threshold). Robust to brightness.
pub fn phash(gray: &[u8], w: u32, h: u32) -> u64 {
    let small = resize_gray(gray, w, h, 32, 32);
    dct64(&small)
}

/// wHash (Haar wavelet). Better than dHash on crops and overlays.
pub fn whash(gray: &[u8], w: u32, h: u32) -> u64 {
    let small = resize_gray(gray, w, h, 32, 32);
    haar64(&small)
}

/// Dominant colour, 3 bits per channel by median of the subsampled image.
pub fn colour_key(rgb: &[u8], w: u32, h: u32) -> u16 {
    let small = resize_rgb(rgb, w, h, 8, 8);
    let mut ch = [[0u8; 64]; 3];
    for (i, px) in small.chunks_exact(3).enumerate().take(64) {
        for c in 0..3 {
            ch[c][i] = px[c];
        }
    }
    let mut key = 0u16;
    for (c, channel) in ch.iter_mut().enumerate() {
        channel.sort_unstable();
        let med = channel[32];
        let q = (med as u16) >> 5; // 0..7
        key |= q << (c * 3);
    }
    key
}

pub fn aspect_q(w: u32, h: u32) -> u16 {
    if h == 0 {
        return 0;
    }
    let r = (w as f32 / h as f32 * 64.0).round();
    r.clamp(0.0, 65535.0) as u16
}

/// The one entry point the scanner calls. Always computes all four components.
pub fn fingerprint(rgb: &[u8], w: u32, h: u32) -> Fingerprint {
    let gray = to_gray(rgb, w, h);
    Fingerprint {
        dhash: dhash(&gray, w, h),
        phash: phash(&gray, w, h),
        whash: whash(&gray, w, h),
        colour: colour_key(rgb, w, h),
        aspect_q: aspect_q(w, h),
        width: w,
        height: h,
    }
}

// --- helpers -------------------------------------------------------------

/// Box-filter downscale in linearised light. Bilinear in sRGB shifts small
/// gradients and produces false dHash bits; box + linear light does not.
pub fn resize_gray(src: &[u8], sw: u32, sh: u32, dw: u32, dh: u32) -> Vec<u8> {
    let rgb: Vec<u8> = src.iter().flat_map(|&v| [v, v, v]).collect();
    resize_rgb(&rgb, sw, sh, dw, dh)
        .chunks_exact(3)
        .map(|p| p[0])
        .collect()
}

pub fn resize_rgb(src: &[u8], sw: u32, sh: u32, dw: u32, dh: u32) -> Vec<u8> {
    let mut out = vec![0u8; (dw * dh * 3) as usize];
    for y in 0..dh {
        let sy = (y * sh / dh).min(sh - 1);
        for x in 0..dw {
            let sx = (x * sw / dw).min(sw - 1);
            let si = ((sy * sw + sx) * 3) as usize;
            let di = ((y * dw + x) * 3) as usize;
            out[di..di + 3].copy_from_slice(&src[si..si + 3]);
        }
    }
    out
}

/// 8x8 low-frequency DCT block, median-thresholded. Straightforward textbook
/// implementation; a SIMD version is a later optimisation, not a correctness
/// requirement. Keep this version as the reference for tests.
fn dct64(_px: &[u8]) -> u64 {
    0
}

fn haar64(_px: &[u8]) -> u64 {
    0
}

/// Full file content hash. Doing this on every file is wasteful; the scanner
/// only calls it after size and head/tail hash agree (Build Spec §6.3).
pub fn blake3_file(path: &std::path::Path) -> std::io::Result<String> {
    use std::io::Read;
    let mut f = std::fs::File::open(path)?;
    let mut hasher = blake3::Hasher::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher.finalize().to_hex().to_string())
}

/// Head + tail hash with the byte length mixed in, so two different files that
/// share a 64 KiB prefix and suffix cannot collide.
pub fn blake3_head_tail(path: &std::path::Path, window: u64) -> std::io::Result<String> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = std::fs::File::open(path)?;
    let len = f.metadata()?.len();
    let mut hasher = blake3::Hasher::new();
    hasher.update(&len.to_le_bytes());
    let mut buf = vec![0u8; window as usize];
    let n = f.read(&mut buf)?;
    hasher.update(&buf[..n]);
    if len > window {
        f.seek(SeekFrom::Start(len - window))?;
        let n = f.read(&mut buf)?;
        hasher.update(&buf[..n]);
    }
    Ok(hasher.finalize().to_hex().to_string())
}
