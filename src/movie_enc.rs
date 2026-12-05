//! Pure-Rust image (PNG, TGA, baseline JPEG), Flash (SWF), and frame overlay encoders
//! for Export to Movie (`export.rs` / `movieui.rs`).

use crate::model::timecode;
use std::io::Write;
use std::path::Path;

// ================================================================ CRC32 & PNG

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            let m = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & m);
        }
    }
    !crc
}

fn png_chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let start = out.len();
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let c = crc32(&out[start..]);
    out.extend_from_slice(&c.to_be_bytes());
}

pub fn encode_png_bytes(rgba: &[u8], w: u32, h: u32, with_alpha: bool) -> Vec<u8> {
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    out.extend_from_slice(b"\x89PNG\r\n\x1a\n");
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&w.to_be_bytes());
    ihdr.extend_from_slice(&h.to_be_bytes());
    ihdr.push(8); // bit depth
    ihdr.push(if with_alpha { 6 } else { 2 }); // RGBA or RGB
    ihdr.extend_from_slice(&[0, 0, 0]);
    png_chunk(&mut out, b"IHDR", &ihdr);

    let bpp = if with_alpha { 4 } else { 3 };
    let stride = w as usize * bpp;
    let mut raw = Vec::with_capacity((stride + 1) * h as usize);
    for y in 0..h as usize {
        raw.push(0); // filter: None
        let row = &rgba[y * w as usize * 4..(y + 1) * w as usize * 4];
        if with_alpha {
            raw.extend_from_slice(row);
        } else {
            for px in row.chunks_exact(4) {
                raw.extend_from_slice(&px[..3]);
            }
        }
    }
    let idat = miniz_oxide::deflate::compress_to_vec_zlib(&raw, 6);
    png_chunk(&mut out, b"IDAT", &idat);
    png_chunk(&mut out, b"IEND", &[]);
    out
}

pub fn write_png_file(path: &Path, rgba: &[u8], w: u32, h: u32, with_alpha: bool) -> Result<(), String> {
    std::fs::write(path, encode_png_bytes(rgba, w, h, with_alpha)).map_err(|e| format!("Can't write PNG {}: {e}", path.display()))
}

// ================================================================ Targa (TGA)

pub fn write_tga_file(path: &Path, rgba: &[u8], w: u32, h: u32, with_alpha: bool) -> Result<(), String> {
    let bpp: u8 = if with_alpha { 32 } else { 24 };
    let mut hdr = [0u8; 18];
    hdr[2] = 2; // uncompressed true-color
    hdr[12..14].copy_from_slice(&(w as u16).to_le_bytes());
    hdr[14..16].copy_from_slice(&(h as u16).to_le_bytes());
    hdr[16] = bpp;
    hdr[17] = 0x20 | if with_alpha { 8 } else { 0 }; // top-to-bottom origin
    let mut buf = Vec::with_capacity(18 + (w * h) as usize * if with_alpha { 4 } else { 3 });
    buf.extend_from_slice(&hdr);
    for px in rgba.chunks_exact(4) {
        buf.push(px[2]);
        buf.push(px[1]);
        buf.push(px[0]);
        if with_alpha {
            buf.push(px[3]);
        }
    }
    std::fs::write(path, buf).map_err(|e| format!("Can't write TGA {}: {e}", path.display()))
}

// ================================================================ Baseline JPEG (ITU-T.81)

const ZIGZAG: [usize; 64] = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5,
    12, 19, 26, 33, 40, 48, 41, 34, 27, 20, 13, 6, 7, 14, 21, 28,
    35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51,
    58, 59, 52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63,
];

const STD_Y_QT: [u8; 64] = [
    16, 11, 10, 16, 24, 40, 51, 61, 12, 12, 14, 19, 26, 58, 60, 55,
    14, 13, 16, 24, 40, 57, 69, 56, 14, 17, 22, 29, 51, 87, 80, 62,
    18, 22, 37, 56, 68, 109, 103, 77, 24, 35, 55, 64, 81, 104, 113, 92,
    49, 64, 78, 87, 103, 121, 120, 101, 72, 92, 95, 98, 112, 100, 103, 99,
];

const STD_UV_QT: [u8; 64] = [
    17, 18, 24, 47, 99, 99, 99, 99, 18, 21, 26, 66, 99, 99, 99, 99,
    24, 26, 56, 99, 99, 99, 99, 99, 47, 66, 99, 99, 99, 99, 99, 99,
    99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99,
    99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99,
];

const DC_Y_BITS: [u8; 16] = [0, 1, 5, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0];
const DC_Y_VALS: [u8; 12] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11];
const DC_UV_BITS: [u8; 16] = [0, 3, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0];
const DC_UV_VALS: [u8; 12] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11];

const AC_Y_BITS: [u8; 16] = [0, 2, 1, 3, 3, 2, 4, 3, 5, 5, 4, 4, 0, 0, 1, 0x7d];
const AC_Y_VALS: [u8; 162] = [
    0x01, 0x02, 0x03, 0x00, 0x04, 0x11, 0x05, 0x12, 0x21, 0x31, 0x41, 0x06, 0x13, 0x51, 0x61, 0x07,
    0x22, 0x71, 0x14, 0x32, 0x81, 0x91, 0xa1, 0x08, 0x23, 0x42, 0xb1, 0xc1, 0x15, 0x52, 0xd1, 0xf0,
    0x24, 0x33, 0x62, 0x72, 0x82, 0x09, 0x0a, 0x16, 0x17, 0x18, 0x19, 0x1a, 0x25, 0x26, 0x27, 0x28,
    0x29, 0x2a, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3a, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48, 0x49,
    0x4a, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5a, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68, 0x69,
    0x6a, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7a, 0x83, 0x84, 0x85, 0x86, 0x87, 0x88, 0x89,
    0x8a, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99, 0x9a, 0xa2, 0xa3, 0xa4, 0xa5, 0xa6, 0xa7,
    0xa8, 0xa9, 0xaa, 0xb2, 0xb3, 0xb4, 0xb5, 0xb6, 0xb7, 0xb8, 0xb9, 0xba, 0xc2, 0xc3, 0xc4, 0xc5,
    0xc6, 0xc7, 0xc8, 0xc9, 0xca, 0xd2, 0xd3, 0xd4, 0xd5, 0xd6, 0xd7, 0xd8, 0xd9, 0xda, 0xe1, 0xe2,
    0xe3, 0xe4, 0xe5, 0xe6, 0xe7, 0xe8, 0xe9, 0xea, 0xf1, 0xf2, 0xf3, 0xf4, 0xf5, 0xf6, 0xf7, 0xf8,
    0xf9, 0xfa,
];

const AC_UV_BITS: [u8; 16] = [0, 2, 1, 2, 4, 4, 3, 4, 7, 5, 4, 4, 0, 1, 2, 0x77];
const AC_UV_VALS: [u8; 162] = [
    0x00, 0x01, 0x02, 0x03, 0x11, 0x04, 0x05, 0x21, 0x31, 0x06, 0x12, 0x41, 0x51, 0x07, 0x61, 0x71,
    0x13, 0x22, 0x32, 0x81, 0x08, 0x14, 0x42, 0x91, 0xa1, 0xb1, 0xc1, 0x09, 0x23, 0x33, 0x52, 0xf0,
    0x15, 0x62, 0x72, 0xd1, 0x0a, 0x16, 0x24, 0x34, 0xe1, 0x25, 0xf1, 0x17, 0x18, 0x19, 0x1a, 0x26,
    0x27, 0x28, 0x29, 0x2a, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3a, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48,
    0x49, 0x4a, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5a, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68,
    0x69, 0x6a, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7a, 0x82, 0x83, 0x84, 0x85, 0x86, 0x87,
    0x88, 0x89, 0x8a, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99, 0x9a, 0xa2, 0xa3, 0xa4, 0xa5,
    0xa6, 0xa7, 0xa8, 0xa9, 0xaa, 0xb2, 0xb3, 0xb4, 0xb5, 0xb6, 0xb7, 0xb8, 0xb9, 0xba, 0xc2, 0xc3,
    0xc4, 0xc5, 0xc6, 0xc7, 0xc8, 0xc9, 0xca, 0xd2, 0xd3, 0xd4, 0xd5, 0xd6, 0xd7, 0xd8, 0xd9, 0xda,
    0xe2, 0xe3, 0xe4, 0xe5, 0xe6, 0xe7, 0xe8, 0xe9, 0xea, 0xf2, 0xf3, 0xf4, 0xf5, 0xf6, 0xf7, 0xf8,
    0xf9, 0xfa,
];

fn build_huff(bits: &[u8; 16], vals: &[u8]) -> [(u16, u8); 256] {
    let mut tbl = [(0u16, 0u8); 256];
    let mut code = 0u16;
    let mut idx = 0usize;
    for (len_m1, &cnt) in bits.iter().enumerate() {
        let len = (len_m1 + 1) as u8;
        for _ in 0..cnt {
            let sym = vals[idx] as usize;
            tbl[sym] = (code, len);
            code += 1;
            idx += 1;
        }
        code <<= 1;
    }
    tbl
}

struct JpgBits {
    out: Vec<u8>,
    acc: u32,
    n: u32,
}

impl JpgBits {
    fn put(&mut self, bits: u16, len: u8) {
        for i in (0..len).rev() {
            self.acc = (self.acc << 1) | (((bits >> i) & 1) as u32);
            self.n += 1;
            if self.n == 8 {
                let b = self.acc as u8;
                self.out.push(b);
                if b == 0xFF {
                    self.out.push(0x00);
                }
                self.acc = 0;
                self.n = 0;
            }
        }
    }
    fn put_s(&mut self, val: i32, dc_huff: &[(u16, u8); 256], ac_huff: &[(u16, u8); 256], sym_prefix: u8, is_dc: bool) -> u8 {
        if val == 0 {
            if is_dc {
                let (c, l) = dc_huff[0];
                self.put(c, l);
            }
            return 0;
        }
        let abs = val.unsigned_abs();
        let bits = (32 - abs.leading_zeros()) as u8;
        let sym = (sym_prefix << 4) | bits;
        let (c, l) = if is_dc { dc_huff[sym as usize] } else { ac_huff[sym as usize] };
        self.put(c, l);
        let mag = if val < 0 { val - 1 } else { val } as u16 & ((1u16 << bits) - 1);
        self.put(mag, bits);
        bits
    }
    fn flush(&mut self) {
        if self.n > 0 {
            let pad = (8 - self.n) as u8;
            self.put((1u16 << pad) - 1, pad);
        }
    }
}

fn fdct8x8(block: &mut [f32; 64]) {
    let mut tmp = [0.0f32; 64];
    for i in 0..8 {
        for u in 0..8 {
            let mut sum = 0.0f32;
            let cu = if u == 0 { 0.70710678 } else { 1.0 };
            for x in 0..8 {
                let ang = (2 * x + 1) as f32 * u as f32 * std::f32::consts::PI / 16.0;
                sum += block[i * 8 + x] * ang.cos();
            }
            tmp[i * 8 + u] = 0.5 * cu * sum;
        }
    }
    for j in 0..8 {
        for v in 0..8 {
            let mut sum = 0.0f32;
            let cv = if v == 0 { 0.70710678 } else { 1.0 };
            for y in 0..8 {
                let ang = (2 * y + 1) as f32 * v as f32 * std::f32::consts::PI / 16.0;
                sum += tmp[y * 8 + j] * ang.cos();
            }
            block[v * 8 + j] = 0.5 * cv * sum;
        }
    }
}

pub fn encode_jpeg_bytes(rgba: &[u8], w: u32, h: u32, quality: u8) -> Vec<u8> {
    let q = quality.clamp(1, 100) as i32;
    let scale = if q < 50 { 5000 / q } else { 200 - 2 * q };
    let scale_qt = |base: &[u8; 64]| -> [u8; 64] {
        let mut out = [0u8; 64];
        for i in 0..64 {
            let v = (base[i] as i32 * scale + 50) / 100;
            out[i] = v.clamp(1, 255) as u8;
        }
        out
    };
    let y_qt = scale_qt(&STD_Y_QT);
    let uv_qt = scale_qt(&STD_UV_QT);
    let dc_y = build_huff(&DC_Y_BITS, &DC_Y_VALS);
    let dc_uv = build_huff(&DC_UV_BITS, &DC_UV_VALS);
    let ac_y = build_huff(&AC_Y_BITS, &AC_Y_VALS);
    let ac_uv = build_huff(&AC_UV_BITS, &AC_UV_VALS);

    let mut out = Vec::with_capacity((w * h) as usize);
    out.extend_from_slice(&[0xFF, 0xD8]); // SOI
    out.extend_from_slice(&[0xFF, 0xE0, 0x00, 0x10, b'J', b'F', b'I', b'F', 0, 1, 1, 0, 0, 1, 0, 1, 0, 0]);
    for (id, qt) in [(0u8, &y_qt), (1u8, &uv_qt)] {
        out.extend_from_slice(&[0xFF, 0xDB, 0x00, 67, id]);
        for &z in &ZIGZAG {
            out.push(qt[z]);
        }
    }
    // SOF0: 3 components, 1x1 sampling (4:4:4)
    out.extend_from_slice(&[0xFF, 0xC0, 0x00, 17, 8]);
    out.extend_from_slice(&(h as u16).to_be_bytes());
    out.extend_from_slice(&(w as u16).to_be_bytes());
    out.extend_from_slice(&[3, 1, 0x11, 0, 2, 0x11, 1, 3, 0x11, 1]);
    // DHT
    let write_dht = |out: &mut Vec<u8>, class_id: u8, bits: &[u8; 16], vals: &[u8]| {
        let len = (3 + 16 + vals.len()) as u16;
        out.extend_from_slice(&[0xFF, 0xC4]);
        out.extend_from_slice(&len.to_be_bytes());
        out.push(class_id);
        out.extend_from_slice(bits);
        out.extend_from_slice(vals);
    };
    write_dht(&mut out, 0x00, &DC_Y_BITS, &DC_Y_VALS);
    write_dht(&mut out, 0x10, &AC_Y_BITS, &AC_Y_VALS);
    write_dht(&mut out, 0x01, &DC_UV_BITS, &DC_UV_VALS);
    write_dht(&mut out, 0x11, &AC_UV_BITS, &AC_UV_VALS);
    // SOS
    out.extend_from_slice(&[0xFF, 0xDA, 0x00, 12, 3, 1, 0x00, 2, 0x11, 3, 0x11, 0, 63, 0]);

    let mut jb = JpgBits { out, acc: 0, n: 0 };
    let mut prev_dc = [0i32; 3];
    let (wu, hu) = (w as usize, h as usize);
    for by in (0..hu).step_by(8) {
        for bx in (0..wu).step_by(8) {
            let mut b0 = [0.0f32; 64];
            let mut b1 = [0.0f32; 64];
            let mut b2 = [0.0f32; 64];
            for y in 0..8 {
                for x in 0..8 {
                    let sy = (by + y).min(hu - 1);
                    let sx = (bx + x).min(wu - 1);
                    let i = (sy * wu + sx) * 4;
                    let (r, g, b) = (rgba[i] as f32, rgba[i + 1] as f32, rgba[i + 2] as f32);
                    b0[y * 8 + x] = (0.299 * r + 0.587 * g + 0.114 * b) - 128.0;
                    b1[y * 8 + x] = -0.168736 * r - 0.331264 * g + 0.5 * b;
                    b2[y * 8 + x] = 0.5 * r - 0.418688 * g - 0.081312 * b;
                }
            }
            for (ci, (blk, qt, dch, ach)) in [(&mut b0, &y_qt, &dc_y, &ac_y), (&mut b1, &uv_qt, &dc_uv, &ac_uv), (&mut b2, &uv_qt, &dc_uv, &ac_uv)].into_iter().enumerate() {
                fdct8x8(blk);
                let mut zz = [0i32; 64];
                for k in 0..64 {
                    let zi = ZIGZAG[k];
                    zz[k] = (blk[zi] / qt[zi] as f32).round() as i32;
                }
                let diff = zz[0] - prev_dc[ci];
                prev_dc[ci] = zz[0];
                jb.put_s(diff, dch, ach, 0, true);
                let mut last_nz = 0usize;
                for k in (1..64).rev() {
                    if zz[k] != 0 {
                        last_nz = k;
                        break;
                    }
                }
                let mut k = 1usize;
                while k <= last_nz {
                    let mut zeros = 0u8;
                    while zz[k] == 0 {
                        zeros += 1;
                        k += 1;
                    }
                    while zeros >= 16 {
                        let (c, l) = ach[0xF0];
                        jb.put(c, l);
                        zeros -= 16;
                    }
                    jb.put_s(zz[k], dch, ach, zeros, false);
                    k += 1;
                }
                if last_nz < 63 {
                    let (c, l) = ach[0x00];
                    jb.put(c, l);
                }
            }
        }
    }
    jb.flush();
    jb.out.extend_from_slice(&[0xFF, 0xD9]); // EOI
    jb.out
}

pub fn write_jpeg_file(path: &Path, rgba: &[u8], w: u32, h: u32, quality: u8) -> Result<(), String> {
    std::fs::write(path, encode_jpeg_bytes(rgba, w, h, quality)).map_err(|e| format!("Can't write JPEG {}: {e}", path.display()))
}

// ================================================================ Flash SWF

struct SwfBits {
    out: Vec<u8>,
    acc: u8,
    n: u8,
}

impl SwfBits {
    fn new() -> Self {
        Self { out: vec![], acc: 0, n: 0 }
    }
    fn put(&mut self, v: i32, bits: u8) {
        for i in (0..bits).rev() {
            self.acc = (self.acc << 1) | (((v >> i) & 1) as u8);
            self.n += 1;
            if self.n == 8 {
                self.out.push(self.acc);
                self.acc = 0;
                self.n = 0;
            }
        }
    }
    fn align(&mut self) {
        if self.n > 0 {
            self.out.push(self.acc << (8 - self.n));
            self.acc = 0;
            self.n = 0;
        }
    }
    fn rect(&mut self, w_twips: i32, h_twips: i32) {
        let m = w_twips.max(h_twips).max(1);
        let bits = (33 - m.leading_zeros()) as u8;
        self.put(bits as i32, 5);
        self.put(0, bits);
        self.put(w_twips, bits);
        self.put(0, bits);
        self.put(h_twips, bits);
        self.align();
    }
}

fn swf_tag(body: &mut Vec<u8>, code: u16, data: &[u8]) {
    let len = data.len();
    if len < 63 {
        body.extend_from_slice(&((code << 6) | len as u16).to_le_bytes());
    } else {
        body.extend_from_slice(&((code << 6) | 63).to_le_bytes());
        body.extend_from_slice(&(len as u32).to_le_bytes());
    }
    body.extend_from_slice(data);
}

fn swf_shape(shape_id: u16, bmp_id: u16, w_twips: i32, h_twips: i32) -> Vec<u8> {
    let mut b = SwfBits::new();
    b.out.extend_from_slice(&shape_id.to_le_bytes());
    b.rect(w_twips, h_twips);
    // FillStyleArray: 1 clipped bitmap fill (0x43)
    b.out.push(1);
    b.out.push(0x43);
    b.out.extend_from_slice(&bmp_id.to_le_bytes());
    // Matrix: scale 20.0 (20 << 16 = 0x140000) -> 22 bits signed
    b.put(1, 1); // HasScale
    b.put(22, 5); // NScaleBits
    b.put(20 << 16, 22);
    b.put(20 << 16, 22);
    b.put(0, 1); // NoRotate
    b.put(1, 5); // NTranslateBits = 1 bit (0)
    b.put(0, 1);
    b.put(0, 1);
    b.align();
    // LineStyleArray: 0
    b.out.push(0);
    // NumFillBits = 1, NumLineBits = 0
    b.put(1, 4);
    b.put(0, 4);
    // StyleChangeRecord: move to (0,0), FillStyle0 = 1
    b.put(0, 1);
    b.put(0, 1); // no new styles
    b.put(0, 1); // no line
    b.put(0, 1); // no fill1
    b.put(1, 1); // fill0
    b.put(1, 1); // moveTo
    b.put(1, 5); // moveBits
    b.put(0, 1);
    b.put(0, 1);
    b.put(1, 1); // fill0 = 1
    // 4 straight edges forming rectangle
    let maxd = w_twips.max(h_twips).max(1);
    let ebits = (33 - maxd.leading_zeros()).max(2) as u8;
    let edge = |b: &mut SwfBits, horiz: bool, delta: i32| {
        b.put(1, 1); // EdgeRecord
        b.put(1, 1); // StraightEdge
        b.put((ebits - 2) as i32, 4);
        b.put(0, 1); // not general
        b.put(if horiz { 0 } else { 1 }, 1);
        b.put(delta, ebits);
    };
    edge(&mut b, true, w_twips);
    edge(&mut b, false, h_twips);
    edge(&mut b, true, -w_twips);
    edge(&mut b, false, -h_twips);
    // EndShapeRecord
    b.put(0, 6);
    b.align();
    b.out
}

pub fn write_swf(path: &Path, w: u32, h: u32, fps: u32, frames: &[Vec<u8>], protect: bool, compress: bool, jpeg_q: u8) -> Result<(), String> {
    let wt = (w as i32) * 20;
    let ht = (h as i32) * 20;
    let mut body = Vec::new();
    let mut rb = SwfBits::new();
    rb.rect(wt, ht);
    body.extend_from_slice(&rb.out);
    body.extend_from_slice(&((fps as u16) << 8).to_le_bytes());
    body.extend_from_slice(&(frames.len().max(1) as u16).to_le_bytes());
    swf_tag(&mut body, 9, &[255, 255, 255]); // SetBackgroundColor
    if protect {
        swf_tag(&mut body, 24, &[]); // Protect
    }
    let mut next_id = 1u16;
    let mut prev_shape: Option<u16> = None;
    let mut prev_bytes: Option<&[u8]> = None;
    for fr in frames {
        let same = prev_bytes.map(|p| p == fr.as_slice()).unwrap_or(false);
        if !same {
            if let Some(old) = prev_shape {
                let mut rm = vec![1, 0]; // RemoveObject2 depth 1
                rm[..2].copy_from_slice(&1u16.to_le_bytes());
                let _ = old;
                swf_tag(&mut body, 28, &rm);
            }
            let bmp_id = next_id;
            next_id = next_id.wrapping_add(1).max(1);
            let shape_id = next_id;
            next_id = next_id.wrapping_add(1).max(1);
            let mut jpg = Vec::new();
            jpg.extend_from_slice(&bmp_id.to_le_bytes());
            jpg.extend_from_slice(&encode_jpeg_bytes(fr, w, h, jpeg_q));
            swf_tag(&mut body, 21, &jpg); // DefineBitsJPEG2
            swf_tag(&mut body, 2, &swf_shape(shape_id, bmp_id, wt, ht)); // DefineShape
            let mut po = vec![0x06]; // HasCharacter + HasMatrix, depth 1
            po.extend_from_slice(&1u16.to_le_bytes());
            po.extend_from_slice(&shape_id.to_le_bytes());
            po.push(0); // identity matrix (all 0 bits)
            swf_tag(&mut body, 26, &po); // PlaceObject2
            prev_shape = Some(shape_id);
            prev_bytes = Some(fr.as_slice());
        }
        swf_tag(&mut body, 1, &[]); // ShowFrame
    }
    swf_tag(&mut body, 0, &[]); // End

    let total_len = (8 + body.len()) as u32;
    let mut out = Vec::new();
    out.extend_from_slice(if compress { b"CWS" } else { b"FWS" });
    out.push(8); // SWF version 8
    out.extend_from_slice(&total_len.to_le_bytes());
    if compress {
        out.extend_from_slice(&miniz_oxide::deflate::compress_to_vec_zlib(&body, 6));
    } else {
        out.extend_from_slice(&body);
    }
    let mut f = std::fs::File::create(path).map_err(|e| format!("Can't write SWF {}: {e}", path.display()))?;
    f.write_all(&out).map_err(|e| e.to_string())
}

// ================================================================ Frame Overlays (Burn-In, Grids, Captions)

#[derive(Clone)]
pub struct FrameOverlayMeta<'a> {
    pub global_frame: u32,
    pub panel_elapsed: u32,
    pub scene_elapsed: u32,
    pub seq_elapsed: u32,
    pub fps: u32,
    pub scene_name: &'a str,
    pub panel_num: usize,
    pub panel_count: usize,
    pub caption_text: &'a str,
}

fn fill_rect(rgba: &mut [u8], w: u32, h: u32, x0: i32, y0: i32, rw: i32, rh: i32, col: [u8; 4]) {
    let (x0, y0) = (x0.max(0), y0.max(0));
    let (x1, y1) = ((x0 + rw).min(w as i32), (y0 + rh).min(h as i32));
    let a = col[3] as f32 / 255.0;
    for y in y0..y1 {
        for x in x0..x1 {
            let i = ((y as u32 * w + x as u32) * 4) as usize;
            if col[3] == 255 {
                rgba[i..i + 4].copy_from_slice(&col);
            } else {
                for k in 0..3 {
                    rgba[i + k] = (rgba[i + k] as f32 * (1.0 - a) + col[k] as f32 * a).round() as u8;
                }
                rgba[i + 3] = rgba[i + 3].max(col[3]);
            }
        }
    }
}

fn draw_dashed_rect(rgba: &mut [u8], w: u32, h: u32, x0: i32, y0: i32, x1: i32, y1: i32, col: [u8; 4]) {
    let put = |rgba: &mut [u8], x: i32, y: i32| {
        if x >= 0 && y >= 0 && (x as u32) < w && (y as u32) < h {
            let i = ((y as u32 * w + x as u32) * 4) as usize;
            rgba[i..i + 4].copy_from_slice(&col);
        }
    };
    for x in x0..=x1 {
        if ((x - x0) / 8) % 2 == 0 {
            put(rgba, x, y0);
            put(rgba, x, y1);
        }
    }
    for y in y0..=y1 {
        if ((y - y0) / 8) % 2 == 0 {
            put(rgba, x0, y);
            put(rgba, x1, y);
        }
    }
}

fn draw_text_rgba(rgba: &mut [u8], w: u32, h: u32, font: &fontdue::Font, text: &str, x0: f32, y0: f32, size: f32, col: [u8; 3]) {
    let mut x = x0;
    for ch in text.chars() {
        let (m, bmp) = font.rasterize(ch, size);
        let gx0 = x.round() as i32 + m.xmin;
        let gy0 = y0.round() as i32 - m.ymin - m.height as i32;
        for row in 0..m.height {
            for col_x in 0..m.width {
                let a = bmp[row * m.width + col_x];
                if a == 0 {
                    continue;
                }
                let px = gx0 + col_x as i32;
                let py = gy0 + row as i32;
                if px < 0 || py < 0 || px >= w as i32 || py >= h as i32 {
                    continue;
                }
                let i = ((py as u32 * w + px as u32) * 4) as usize;
                let fa = a as f32 / 255.0;
                for k in 0..3 {
                    rgba[i + k] = (rgba[i + k] as f32 * (1.0 - fa) + col[k] as f32 * fa).round() as u8;
                }
                rgba[i + 3] = rgba[i + 3].max(a);
            }
        }
        x += m.advance_width;
    }
}

fn measure_font(font: &fontdue::Font, text: &str, size: f32) -> f32 {
    text.chars().map(|ch| font.metrics(ch, size).advance_width).sum()
}

fn wrap_font(font: &fontdue::Font, text: &str, max_w: f32, size: f32) -> Vec<String> {
    let mut out = vec![];
    for para in text.split('\n') {
        let mut line = String::new();
        for word in para.split_whitespace() {
            let cand = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
            if measure_font(font, &cand, size) <= max_w || line.is_empty() {
                line = cand;
            } else {
                out.push(std::mem::take(&mut line));
                line = word.to_string();
            }
        }
        if !line.is_empty() {
            out.push(line);
        }
    }
    out
}

pub fn load_export_font(name: &str) -> Option<fontdue::Font> {
    let paths: &[&str] = match name {
        "Sans Bold" => &["C:/Windows/Fonts/arialbd.ttf", "C:/Windows/Fonts/segoeuib.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf"],
        "Monospace" => &["C:/Windows/Fonts/consola.ttf", "C:/Windows/Fonts/cour.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf"],
        _ => &["C:/Windows/Fonts/arial.ttf", "C:/Windows/Fonts/segoeui.ttf", "/System/Library/Fonts/Helvetica.ttc", "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"],
    };
    for p in paths {
        if let Ok(b) = std::fs::read(p) {
            if let Ok(f) = fontdue::Font::from_bytes(b, fontdue::FontSettings::default()) {
                return Some(f);
            }
        }
    }
    None
}

/// Apply Camera Grids, Burn-In text, and Captions overlays onto an RGBA export frame.
pub fn apply_frame_overlays(rgba: &mut [u8], w: u32, h: u32, m: &FrameOverlayMeta, opts: &crate::export::MovieExportOpts, font: Option<&fontdue::Font>) {
    let grid_col = [90, 120, 160, 220];
    if opts.grid_action_safe {
        let ix = (w as f32 * 0.05) as i32;
        let iy = (h as f32 * 0.05) as i32;
        draw_dashed_rect(rgba, w, h, ix, iy, w as i32 - 1 - ix, h as i32 - 1 - iy, grid_col);
    }
    if opts.grid_title_safe {
        let ix = (w as f32 * 0.10) as i32;
        let iy = (h as f32 * 0.10) as i32;
        draw_dashed_rect(rgba, w, h, ix, iy, w as i32 - 1 - ix, h as i32 - 1 - iy, grid_col);
    }
    if opts.grid_43_ref || opts.grid_43_safe {
        let fw = ((h as f32 * 4.0 / 3.0).round() as i32).min(w as i32);
        let ox = (w as i32 - fw) / 2;
        if opts.grid_43_ref {
            draw_dashed_rect(rgba, w, h, ox, 2, ox + fw - 1, h as i32 - 3, [150, 110, 80, 220]);
        }
        if opts.grid_43_safe {
            let ax = ox + (fw as f32 * 0.05) as i32;
            let ay = (h as f32 * 0.05) as i32;
            draw_dashed_rect(rgba, w, h, ax, ay, ox + fw - 1 - (fw as f32 * 0.05) as i32, h as i32 - 1 - ay, [130, 160, 100, 220]);
            let tx = ox + (fw as f32 * 0.10) as i32;
            let ty = (h as f32 * 0.10) as i32;
            draw_dashed_rect(rgba, w, h, tx, ty, ox + fw - 1 - (fw as f32 * 0.10) as i32, h as i32 - 1 - ty, [130, 160, 100, 220]);
        }
    }

    let Some(font) = font else { return };
    let bsz = (h as f32 * 0.032).clamp(12.0, 42.0);
    let pad = (bsz * 0.35).round() as i32;
    let draw_pill = |rgba: &mut [u8], txt: &str, x: i32, y: i32| {
        let tw = measure_font(font, txt, bsz).ceil() as i32;
        fill_rect(rgba, w, h, x - pad, y - pad, tw + pad * 2, bsz as i32 + pad * 2, [20, 20, 24, 195]);
        draw_text_rgba(rgba, w, h, font, txt, x as f32, y as f32 + bsz * 0.85, bsz, [245, 245, 245]);
    };

    if opts.burn_tc {
        draw_pill(rgba, &timecode(m.global_frame, m.fps), 14, 14);
    }
    if opts.burn_scene_panel {
        let s = format!("Scene {}  Panel {}/{}", m.scene_name, m.panel_num, m.panel_count);
        let tw = measure_font(font, &s, bsz).ceil() as i32;
        draw_pill(rgba, &s, (w as i32 - tw - 14).max(14), 14);
    }
    if opts.burn_dur {
        let ef = match opts.burn_repeat {
            crate::export::BurnRepeat::PerPanel => m.panel_elapsed,
            crate::export::BurnRepeat::PerScene => m.scene_elapsed,
            crate::export::BurnRepeat::PerSequence => m.seq_elapsed,
        };
        let txt = match opts.burn_units {
            crate::export::BurnUnits::TimeCode => timecode(ef, m.fps),
            crate::export::BurnUnits::Frames => format!("{}f", ef),
        };
        let y = if opts.burn_tc { 14 + bsz as i32 + pad * 2 + 6 } else { 14 };
        draw_pill(rgba, &txt, 14, y);
    }

    if opts.cap_source != crate::export::CaptionSource::None && !m.caption_text.trim().is_empty() {
        let lh = (h as f32 * opts.cap_height_pct.clamp(1, 20) as f32 / 100.0).max(12.0);
        let max_lines = opts.cap_max_lines.clamp(1, 10) as usize;
        let mut lines = wrap_font(font, m.caption_text, w as f32 * 0.86, lh);
        if lines.len() > max_lines {
            lines.truncate(max_lines);
            if let Some(last) = lines.last_mut() {
                last.push_str("...");
            }
        }
        let top = matches!(opts.cap_pos, crate::export::CaptionPos::TopLeft | crate::export::CaptionPos::TopCentre | crate::export::CaptionPos::TopRight);
        let block_h = max_lines as f32 * lh * 1.15;
        let base_y = if top { 16.0 } else { (h as f32 - block_h - 16.0).max(16.0) };
        let cpad = (lh * 0.25).round() as i32;
        for (li, line) in lines.iter().enumerate() {
            let tw = measure_font(font, line, lh);
            let lx = match opts.cap_pos {
                crate::export::CaptionPos::TopLeft | crate::export::CaptionPos::BottomLeft => 20.0,
                crate::export::CaptionPos::TopRight | crate::export::CaptionPos::BottomRight => (w as f32 - tw - 20.0).max(12.0),
                _ => ((w as f32 - tw) / 2.0).max(12.0),
            };
            let ly = base_y + li as f32 * lh * 1.15;
            if opts.cap_use_bg {
                fill_rect(rgba, w, h, lx as i32 - cpad, ly as i32 - 2, tw.ceil() as i32 + cpad * 2, (lh * 1.1).ceil() as i32, [opts.cap_bg_color[0], opts.cap_bg_color[1], opts.cap_bg_color[2], 210]);
            }
            draw_text_rgba(rgba, w, h, font, line, lx, ly + lh * 0.85, lh, opts.cap_text_color);
        }
    }
}

/// Bilinear RGBA resize (handles both upscale and downscale).
pub fn resize_rgba(src: &[u8], sw: u32, sh: u32, tw: u32, th: u32) -> Vec<u8> {
    if sw == tw && sh == th {
        return src.to_vec();
    }
    if tw <= sw && th <= sh {
        return crate::raster::downscale(src, sw, sh, tw, th);
    }
    let mut out = vec![0u8; (tw * th * 4) as usize];
    for y in 0..th {
        let sy = (y as f32 + 0.5) * sh as f32 / th as f32 - 0.5;
        let y0 = (sy.floor() as i32).clamp(0, sh as i32 - 1) as u32;
        let y1 = (y0 + 1).min(sh - 1);
        let fy = (sy - sy.floor()).clamp(0.0, 1.0);
        for x in 0..tw {
            let sx = (x as f32 + 0.5) * sw as f32 / tw as f32 - 0.5;
            let x0 = (sx.floor() as i32).clamp(0, sw as i32 - 1) as u32;
            let x1 = (x0 + 1).min(sw - 1);
            let fx = (sx - sx.floor()).clamp(0.0, 1.0);
            let idx = |px: u32, py: u32| ((py * sw + px) * 4) as usize;
            let (i00, i10, i01, i11) = (idx(x0, y0), idx(x1, y0), idx(x0, y1), idx(x1, y1));
            let o = ((y * tw + x) * 4) as usize;
            for c in 0..4 {
                let top = src[i00 + c] as f32 * (1.0 - fx) + src[i10 + c] as f32 * fx;
                let bot = src[i01 + c] as f32 * (1.0 - fx) + src[i11 + c] as f32 * fx;
                out[o + c] = (top * (1.0 - fy) + bot * fy).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    out
}

/// Draw crisp label text with an optional pill background into an RGBA buffer.
pub fn draw_label_on_rgba(rgba: &mut [u8], w: u32, h: u32, font: Option<&fontdue::Font>, text: &str, x: i32, y: i32, sz: f32, fg: [u8; 3], bg: Option<[u8; 4]>) {
    let tw = font.map(|f| measure_font(f, text, sz).ceil() as i32).unwrap_or(text.len() as i32 * (sz * 0.6) as i32) + 8;
    if let Some(bgc) = bg {
        let th = (sz * 1.25).ceil() as i32 + 4;
        fill_rect(rgba, w, h, x, y, tw, th, bgc);
    }
    if let Some(f) = font {
        draw_text_rgba(rgba, w, h, f, text, x as f32 + 4.0, y as f32 + sz + 1.0, sz, fg);
    }
}

// ================================================================ Adobe Photoshop PSD

pub struct PsdLayer<'a> {
    pub name: String,
    pub rgba: &'a [u8],
    pub opacity: u8,
    pub visible: bool,
}

/// Write a standard Adobe Photoshop (.psd) v1 RGBA file, optionally preserving individual layers.
pub fn write_psd_file(path: &Path, w: u32, h: u32, composite_rgba: &[u8], layers: &[PsdLayer<'_>]) -> Result<(), String> {
    let plane_len = (w as usize) * (h as usize);
    if composite_rgba.len() != plane_len * 4 {
        return Err("PSD buffer size mismatch".into());
    }
    let mut out: Vec<u8> = Vec::with_capacity(plane_len * 4 * (layers.len().max(1) + 1));
    // File Header (26 bytes)
    out.extend_from_slice(b"8BPS");
    out.extend_from_slice(&1u16.to_be_bytes()); // version 1
    out.extend_from_slice(&[0u8; 6]); // reserved
    out.extend_from_slice(&4u16.to_be_bytes()); // channels: R, G, B, A
    out.extend_from_slice(&h.to_be_bytes());
    out.extend_from_slice(&w.to_be_bytes());
    out.extend_from_slice(&8u16.to_be_bytes()); // depth: 8 bits/channel
    out.extend_from_slice(&3u16.to_be_bytes()); // colour mode: RGB

    // Color Mode Data + Image Resources (both empty)
    out.extend_from_slice(&0u32.to_be_bytes());
    out.extend_from_slice(&0u32.to_be_bytes());

    // Layer and Mask Information
    if layers.is_empty() {
        out.extend_from_slice(&0u32.to_be_bytes());
    } else {
        let mut layer_info: Vec<u8> = Vec::new();
        layer_info.extend_from_slice(&(layers.len() as i16).to_be_bytes());
        let chan_data_len = (2 + plane_len) as u32; // compression(2) + raw plane
        for l in layers {
            layer_info.extend_from_slice(&0i32.to_be_bytes()); // top
            layer_info.extend_from_slice(&0i32.to_be_bytes()); // left
            layer_info.extend_from_slice(&(h as i32).to_be_bytes()); // bottom
            layer_info.extend_from_slice(&(w as i32).to_be_bytes()); // right
            layer_info.extend_from_slice(&4u16.to_be_bytes()); // 4 channels: A, R, G, B
            for cid in [-1i16, 0, 1, 2] {
                layer_info.extend_from_slice(&cid.to_be_bytes());
                layer_info.extend_from_slice(&chan_data_len.to_be_bytes());
            }
            layer_info.extend_from_slice(b"8BIM");
            layer_info.extend_from_slice(b"norm");
            layer_info.push(l.opacity);
            layer_info.push(0); // clipping: base
            layer_info.push(if l.visible { 0 } else { 2 }); // bit 1 = hidden
            layer_info.push(0); // filler
            let mut extra: Vec<u8> = Vec::new();
            extra.extend_from_slice(&0u32.to_be_bytes()); // layer mask data = 0
            extra.extend_from_slice(&0u32.to_be_bytes()); // blending ranges = 0
            let bytes: Vec<u8> = l.name.bytes().take(255).collect();
            extra.push(bytes.len() as u8);
            extra.extend_from_slice(&bytes);
            let pad = (4 - ((1 + bytes.len()) % 4)) % 4;
            extra.resize(extra.len() + pad, 0);
            layer_info.extend_from_slice(&(extra.len() as u32).to_be_bytes());
            layer_info.extend_from_slice(&extra);
        }
        // Channel image data for each layer (A=-1, R=0, G=1, B=2)
        for l in layers {
            for comp in [3usize, 0, 1, 2] {
                layer_info.extend_from_slice(&0u16.to_be_bytes()); // raw compression
                for px in l.rgba.chunks_exact(4) {
                    layer_info.push(px[comp]);
                }
            }
        }
        if layer_info.len() % 2 == 1 {
            layer_info.push(0);
        }
        let section_len = 4 + layer_info.len() + 4; // layer_info_len + layer_info + global_mask_len(0)
        out.extend_from_slice(&(section_len as u32).to_be_bytes());
        out.extend_from_slice(&(layer_info.len() as u32).to_be_bytes());
        out.extend_from_slice(&layer_info);
        out.extend_from_slice(&0u32.to_be_bytes()); // global layer mask info = 0
    }

    // Merged Image Data (raw compression, planar R, G, B, A)
    out.extend_from_slice(&0u16.to_be_bytes());
    for comp in [0usize, 1, 2, 3] {
        for px in composite_rgba.chunks_exact(4) {
            out.push(px[comp]);
        }
    }
    std::fs::write(path, out).map_err(|e| format!("Can't write PSD: {e}"))
}
