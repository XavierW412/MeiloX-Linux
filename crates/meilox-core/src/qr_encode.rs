//! Minimal, deterministic ISO/IEC 18004 QR Code encoder (Byte mode, Error Correction Level M,
//! Versions 1..=10) with zero external dependencies and zero disk/network side effects.
//!
//! Covers up to 213 UTF-8 bytes (NetEase QR URLs are ~72 bytes -> Version 5-M, 37×37 modules).

use meilox_model::QrMatrix;
use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum QrEncodeError {
    #[error("QR payload is empty")]
    Empty,
    #[error("QR payload exceeds maximum 213-byte capacity ({0} bytes)")]
    TooLong(usize),
}

struct VersionSpec {
    version: u8,
    size: usize,
    total_codewords: usize,
    ec_per_block: usize,
    group1_blocks: usize,
    group1_data: usize,
    group2_blocks: usize,
    group2_data: usize,
    alignments: &'static [usize],
}

// ISO/IEC 18004 Table 9 (Error Correction Level M) for Versions 1..=10.
const VERSION_SPECS_M: &[VersionSpec] = &[
    VersionSpec {
        version: 1,
        size: 21,
        total_codewords: 26,
        ec_per_block: 10,
        group1_blocks: 1,
        group1_data: 16,
        group2_blocks: 0,
        group2_data: 0,
        alignments: &[],
    },
    VersionSpec {
        version: 2,
        size: 25,
        total_codewords: 44,
        ec_per_block: 16,
        group1_blocks: 1,
        group1_data: 28,
        group2_blocks: 0,
        group2_data: 0,
        alignments: &[6, 18],
    },
    VersionSpec {
        version: 3,
        size: 29,
        total_codewords: 70,
        ec_per_block: 26,
        group1_blocks: 1,
        group1_data: 44,
        group2_blocks: 0,
        group2_data: 0,
        alignments: &[6, 22],
    },
    VersionSpec {
        version: 4,
        size: 33,
        total_codewords: 100,
        ec_per_block: 18,
        group1_blocks: 2,
        group1_data: 32,
        group2_blocks: 0,
        group2_data: 0,
        alignments: &[6, 26],
    },
    VersionSpec {
        version: 5,
        size: 37,
        total_codewords: 134,
        ec_per_block: 24,
        group1_blocks: 2,
        group1_data: 43,
        group2_blocks: 0,
        group2_data: 0,
        alignments: &[6, 30],
    },
    VersionSpec {
        version: 6,
        size: 41,
        total_codewords: 172,
        ec_per_block: 16,
        group1_blocks: 4,
        group1_data: 27,
        group2_blocks: 0,
        group2_data: 0,
        alignments: &[6, 34],
    },
    VersionSpec {
        version: 7,
        size: 45,
        total_codewords: 196,
        ec_per_block: 18,
        group1_blocks: 4,
        group1_data: 31,
        group2_blocks: 0,
        group2_data: 0,
        alignments: &[6, 22, 38],
    },
    VersionSpec {
        version: 8,
        size: 49,
        total_codewords: 242,
        ec_per_block: 22,
        group1_blocks: 2,
        group1_data: 38,
        group2_blocks: 2,
        group2_data: 39,
        alignments: &[6, 24, 42],
    },
    VersionSpec {
        version: 9,
        size: 53,
        total_codewords: 292,
        ec_per_block: 22,
        group1_blocks: 3,
        group1_data: 36,
        group2_blocks: 2,
        group2_data: 37,
        alignments: &[6, 26, 46],
    },
    VersionSpec {
        version: 10,
        size: 57,
        total_codewords: 346,
        ec_per_block: 26,
        group1_blocks: 4,
        group1_data: 43,
        group2_blocks: 1,
        group2_data: 44,
        alignments: &[6, 28, 50],
    },
];

// Version information bit sequences (18-bit Golay) for versions 7..=10.
const VERSION_INFO_BITS: &[u32] = &[0x07C94, 0x085BC, 0x09A99, 0x0A4D3];

/// Encodes UTF-8 bytes into an ISO/IEC 18004 Level-M QR Code matrix and crisp SVG path.
pub fn encode_qr_matrix(text: &str) -> Result<QrMatrix, QrEncodeError> {
    let bytes = text.as_bytes();
    if bytes.is_empty() {
        return Err(QrEncodeError::Empty);
    }
    let spec = select_version(bytes.len())?;
    let data_codewords = build_data_codewords(bytes, spec);
    let interleaved = interleave_with_ecc(&data_codewords, spec);

    let size = spec.size;
    let mut modules = vec![false; size * size];
    let mut is_function = vec![false; size * size];

    place_function_patterns(spec, &mut modules, &mut is_function);
    place_data_bits(&interleaved, size, &mut modules, &is_function);

    // Choose the best mask pattern (0..8) minimizing ISO penalty score.
    let mut best_mask = 0u8;
    let mut best_penalty = u32::MAX;
    let mut best_modules = Vec::new();
    for mask in 0..8u8 {
        let mut candidate = modules.clone();
        apply_mask(mask, size, &mut candidate, &is_function);
        write_format_info(mask, size, &mut candidate);
        if spec.version >= 7 {
            write_version_info(spec.version, size, &mut candidate);
        }
        let penalty = compute_penalty(&candidate, size);
        if penalty < best_penalty {
            best_penalty = penalty;
            best_mask = mask;
            best_modules = candidate;
        }
    }
    let _ = best_mask;

    let svg_path = modules_to_svg_path(&best_modules, size);
    Ok(QrMatrix {
        size: u8::try_from(size).unwrap_or(57),
        svg_path,
    })
}

fn select_version(byte_len: usize) -> Result<&'static VersionSpec, QrEncodeError> {
    for spec in VERSION_SPECS_M {
        let total_data =
            spec.group1_blocks * spec.group1_data + spec.group2_blocks * spec.group2_data;
        let count_bits: usize = if spec.version <= 9 { 8 } else { 16 };
        let overhead_bytes = (4 + count_bits).div_ceil(8);
        if byte_len + overhead_bytes <= total_data {
            return Ok(spec);
        }
    }
    Err(QrEncodeError::TooLong(byte_len))
}

const PAD_BYTES: [u8; 2] = [0xEC, 0x11];

fn build_data_codewords(bytes: &[u8], spec: &VersionSpec) -> Vec<u8> {
    let total_data = spec.group1_blocks * spec.group1_data + spec.group2_blocks * spec.group2_data;
    let mut bits: Vec<bool> = Vec::with_capacity(total_data * 8);

    // Mode indicator: Byte mode = 0100
    push_bits(&mut bits, 0b0100, 4);
    let count_bits = if spec.version <= 9 { 8 } else { 16 };
    push_bits(
        &mut bits,
        u32::try_from(bytes.len()).unwrap_or(0),
        count_bits,
    );
    for &b in bytes {
        push_bits(&mut bits, u32::from(b), 8);
    }

    // Terminator (up to 4 zero bits)
    let capacity_bits = total_data * 8;
    let term = (capacity_bits - bits.len()).min(4);
    push_bits(&mut bits, 0, term);

    // Pad to byte boundary
    while !bits.len().is_multiple_of(8) {
        bits.push(false);
    }

    let mut codewords = Vec::with_capacity(total_data);
    for chunk in bits.as_chunks::<8>().0 {
        let mut byte = 0u8;
        for &bit in chunk {
            byte = (byte << 1) | u8::from(bit);
        }
        codewords.push(byte);
    }
    let mut pad_idx = 0usize;
    while codewords.len() < total_data {
        codewords.push(PAD_BYTES[pad_idx & 1]);
        pad_idx += 1;
    }
    codewords
}

fn push_bits(out: &mut Vec<bool>, val: u32, count: usize) {
    for shift in (0..count).rev() {
        out.push(((val >> shift) & 1) != 0);
    }
}

fn interleave_with_ecc(data: &[u8], spec: &VersionSpec) -> Vec<u8> {
    let generator = rs_generator_poly(spec.ec_per_block);
    let mut data_blocks: Vec<&[u8]> = Vec::new();
    let mut ecc_blocks: Vec<Vec<u8>> = Vec::new();
    let mut offset = 0usize;

    for _ in 0..spec.group1_blocks {
        let slice = &data[offset..offset + spec.group1_data];
        offset += spec.group1_data;
        ecc_blocks.push(rs_remainder(slice, &generator));
        data_blocks.push(slice);
    }
    for _ in 0..spec.group2_blocks {
        let slice = &data[offset..offset + spec.group2_data];
        offset += spec.group2_data;
        ecc_blocks.push(rs_remainder(slice, &generator));
        data_blocks.push(slice);
    }

    let mut result = Vec::with_capacity(spec.total_codewords);
    let max_data = spec.group1_data.max(spec.group2_data);
    for i in 0..max_data {
        for block in &data_blocks {
            if i < block.len() {
                result.push(block[i]);
            }
        }
    }
    for i in 0..spec.ec_per_block {
        for ecc in &ecc_blocks {
            result.push(ecc[i]);
        }
    }
    result
}

fn gf_mul(mut x: u8, mut y: u8) -> u8 {
    let mut z = 0u8;
    for _ in 0..8 {
        if (y & 1) != 0 {
            z ^= x;
        }
        let hi = (x & 0x80) != 0;
        x <<= 1;
        if hi {
            x ^= 0x1D; // GF(256) primitive polynomial x^8 + x^4 + x^3 + x^2 + 1
        }
        y >>= 1;
    }
    z
}

fn rs_generator_poly(degree: usize) -> Vec<u8> {
    let mut poly = vec![1u8];
    let mut root = 1u8;
    for _ in 0..degree {
        let mut next = vec![0u8; poly.len() + 1];
        for (i, &coef) in poly.iter().enumerate() {
            next[i] ^= coef;
            next[i + 1] ^= gf_mul(coef, root);
        }
        poly = next;
        root = gf_mul(root, 2);
    }
    poly
}

fn rs_remainder(data: &[u8], generator: &[u8]) -> Vec<u8> {
    let deg = generator.len() - 1;
    let mut rem = vec![0u8; deg];
    for &byte in data {
        let factor = byte ^ rem[0];
        rem.rotate_left(1);
        rem[deg - 1] = 0;
        for i in 0..deg {
            rem[i] ^= gf_mul(generator[i + 1], factor);
        }
    }
    rem
}

fn set_fn(modules: &mut [bool], is_fn: &mut [bool], size: usize, x: usize, y: usize, dark: bool) {
    let idx = y * size + x;
    modules[idx] = dark;
    is_fn[idx] = true;
}

fn place_finder(modules: &mut [bool], is_fn: &mut [bool], size: usize, cx: usize, cy: usize) {
    for dy in -4isize..=4 {
        for dx in -4isize..=4 {
            let x = cx.cast_signed() + dx;
            let y = cy.cast_signed() + dy;
            if let (Ok(ux), Ok(uy)) = (usize::try_from(x), usize::try_from(y))
                && ux < size
                && uy < size
            {
                let dist = dx.abs().max(dy.abs());
                let dark = dist != 2 && dist != 4;
                set_fn(modules, is_fn, size, ux, uy, dark);
            }
        }
    }
}

fn place_alignment(modules: &mut [bool], is_fn: &mut [bool], size: usize, cx: usize, cy: usize) {
    for dy in -2isize..=2 {
        for dx in -2isize..=2 {
            if let (Ok(x), Ok(y)) = (
                usize::try_from(cx.cast_signed() + dx),
                usize::try_from(cy.cast_signed() + dy),
            ) {
                let dark = dx.abs().max(dy.abs()) != 1;
                set_fn(modules, is_fn, size, x, y, dark);
            }
        }
    }
}

fn place_function_patterns(spec: &VersionSpec, modules: &mut [bool], is_fn: &mut [bool]) {
    let size = spec.size;
    // Timing patterns
    for i in 0..size {
        set_fn(modules, is_fn, size, 6, i, i.is_multiple_of(2));
        set_fn(modules, is_fn, size, i, 6, i.is_multiple_of(2));
    }
    // 3 Finder patterns + separators
    place_finder(modules, is_fn, size, 3, 3);
    place_finder(modules, is_fn, size, size - 4, 3);
    place_finder(modules, is_fn, size, 3, size - 4);

    // Alignment patterns
    let coords = spec.alignments;
    for (i, &cy) in coords.iter().enumerate() {
        for (j, &cx) in coords.iter().enumerate() {
            let last = coords.len() - 1;
            let is_corner = (i == 0 && (j == 0 || j == last)) || (i == last && j == 0);
            if !is_corner {
                place_alignment(modules, is_fn, size, cx, cy);
            }
        }
    }

    // Reserve format information areas & dark module
    for i in 0..9 {
        if i != 6 {
            set_fn(modules, is_fn, size, 8, i, false);
            set_fn(modules, is_fn, size, i, 8, false);
        }
    }
    for i in 0..8 {
        set_fn(modules, is_fn, size, size - 1 - i, 8, false);
        set_fn(modules, is_fn, size, 8, size - 1 - i, false);
    }
    set_fn(modules, is_fn, size, 8, size - 8, true);

    // Reserve version info areas for versions >= 7
    if spec.version >= 7 {
        for i in 0..6 {
            for j in 0..3 {
                set_fn(modules, is_fn, size, size - 11 + j, i, false);
                set_fn(modules, is_fn, size, i, size - 11 + j, false);
            }
        }
    }
}

fn place_data_bits(codewords: &[u8], size: usize, modules: &mut [bool], is_fn: &[bool]) {
    let mut bit_idx = 0usize;
    let total_bits = codewords.len() * 8;
    let mut upward = true;
    let mut right = size.cast_signed() - 1;

    while right >= 1 {
        if right == 6 {
            right -= 1;
        }
        for vert in 0..size {
            let y = if upward { size - 1 - vert } else { vert };
            for j in 0..2 {
                let Ok(x) = usize::try_from(right - j) else {
                    continue;
                };
                let idx = y * size + x;
                if !is_fn[idx] {
                    let dark = if bit_idx < total_bits {
                        ((codewords[bit_idx / 8] >> (7 - (bit_idx % 8))) & 1) != 0
                    } else {
                        false
                    };
                    modules[idx] = dark;
                    bit_idx += 1;
                }
            }
        }
        upward = !upward;
        right -= 2;
    }
}

fn apply_mask(mask: u8, size: usize, modules: &mut [bool], is_fn: &[bool]) {
    for y in 0..size {
        for x in 0..size {
            let idx = y * size + x;
            if is_fn[idx] {
                continue;
            }
            let invert = match mask {
                0 => (x + y).is_multiple_of(2),
                1 => y.is_multiple_of(2),
                2 => x.is_multiple_of(3),
                3 => (x + y).is_multiple_of(3),
                4 => ((y / 2) + (x / 3)).is_multiple_of(2),
                5 => (x * y) % 2 + (x * y) % 3 == 0,
                6 => (((x * y) % 2) + ((x * y) % 3)).is_multiple_of(2),
                _ => (((x + y) % 2) + ((x * y) % 3)).is_multiple_of(2),
            };
            if invert {
                modules[idx] = !modules[idx];
            }
        }
    }
}

fn write_format_info(mask: u8, size: usize, modules: &mut [bool]) {
    // Error Correction Level M format bits = 00
    let data: u32 = u32::from(mask);
    let mut rem = data << 10;
    for i in (0..5).rev() {
        if ((rem >> (i + 10)) & 1) != 0 {
            rem ^= 0x537 << i;
        }
    }
    let bits = ((data << 10) | rem) ^ 0x5412;

    for i in 0..6 {
        modules[i * size + 8] = ((bits >> i) & 1) != 0;
    }
    modules[7 * size + 8] = ((bits >> 6) & 1) != 0;
    modules[8 * size + 8] = ((bits >> 7) & 1) != 0;
    modules[8 * size + 7] = ((bits >> 8) & 1) != 0;
    for i in 9..15 {
        modules[8 * size + (14 - i)] = ((bits >> i) & 1) != 0;
    }
    for i in 0..8 {
        modules[8 * size + (size - 1 - i)] = ((bits >> i) & 1) != 0;
    }
    for i in 8..15 {
        modules[(size - 15 + i) * size + 8] = ((bits >> i) & 1) != 0;
    }
    modules[(size - 8) * size + 8] = true;
}

fn write_version_info(version: u8, size: usize, modules: &mut [bool]) {
    let bits = VERSION_INFO_BITS[usize::from(version - 7)];
    for i in 0..18 {
        let dark = ((bits >> i) & 1) != 0;
        let a = size - 11 + (i % 3);
        let b = i / 3;
        modules[b * size + a] = dark;
        modules[a * size + b] = dark;
    }
}

fn compute_penalty(modules: &[bool], size: usize) -> u32 {
    let mut penalty = 0u32;
    // Rule 1: adjacent runs >= 5 in rows and columns
    for y in 0..size {
        let mut run = 1u32;
        for x in 1..size {
            if modules[y * size + x] == modules[y * size + x - 1] {
                run += 1;
                if run == 5 {
                    penalty += 3;
                } else if run > 5 {
                    penalty += 1;
                }
            } else {
                run = 1;
            }
        }
    }
    for x in 0..size {
        let mut run = 1u32;
        for y in 1..size {
            if modules[y * size + x] == modules[(y - 1) * size + x] {
                run += 1;
                if run == 5 {
                    penalty += 3;
                } else if run > 5 {
                    penalty += 1;
                }
            } else {
                run = 1;
            }
        }
    }
    // Rule 2: 2x2 blocks
    for y in 0..(size - 1) {
        for x in 0..(size - 1) {
            let c = modules[y * size + x];
            if c == modules[y * size + x + 1]
                && c == modules[(y + 1) * size + x]
                && c == modules[(y + 1) * size + x + 1]
            {
                penalty += 3;
            }
        }
    }
    // Rule 4: dark/light balance
    let dark_count = modules.iter().filter(|&&b| b).count();
    let total = size * size;
    let diff = dark_count.abs_diff(total / 2);
    let pct_steps = (diff * 20) / total;
    penalty + u32::try_from(pct_steps).unwrap_or(0) * 10
}

fn modules_to_svg_path(modules: &[bool], size: usize) -> String {
    use std::fmt::Write;
    let mut path = String::with_capacity(size * size * 4);
    for y in 0..size {
        let mut x = 0usize;
        while x < size {
            if modules[y * size + x] {
                let start = x;
                while x < size && modules[y * size + x] {
                    x += 1;
                }
                let run = x - start;
                let _ = write!(path, "M{start} {y}h{run}v1h-{run}z");
            } else {
                x += 1;
            }
        }
    }
    path
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_netease_qr_url_into_version5_matrix_with_finder_patterns() {
        let url = "https://music.163.com/login?codekey=01234567-89ab-cdef-0123-456789abcdef";
        let qr = encode_qr_matrix(url).expect("encode qr");
        assert_eq!(qr.size, 37);
        assert!(qr.svg_path.starts_with("M0 0h7v1h-7z"));
        if std::env::var_os("MEILOX_DUMP_QR").is_some() {
            println!("QR_V5|{}|{}", qr.size, qr.svg_path);
            let long_url = format!("https://music.163.com/login?codekey={}", "a".repeat(120));
            let qr_long = encode_qr_matrix(&long_url).expect("encode v8 qr");
            println!("QR_V8|{}|{}", qr_long.size, qr_long.svg_path);
        }
        assert_eq!(encode_qr_matrix(""), Err(QrEncodeError::Empty));
        assert!(matches!(
            encode_qr_matrix(&"a".repeat(300)),
            Err(QrEncodeError::TooLong(300))
        ));
    }
}
