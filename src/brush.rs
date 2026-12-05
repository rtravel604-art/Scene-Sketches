//! The Brush tool: shapes made from your strokes, filled with colour or textures.
//!
//! - `BrushLook`: everything the Brush Properties dialog sets (Tip, Smoothing, Transparency,
//!   Dual Tip and Paper Texture tabs). Each brush line keeps its own copy, so it redraws the same.
//! - The tip library: Circle, Diamond and Square, a set of textured tips, and tips imported from
//!   pictures (black is opaque, white is transparent).
//! - `brush_mask`: a brush line turned into coverage, stamp by stamp.
//! - `BrushSettings`: the current brush, its presets and the drawing options.

use crate::model::*;
use crate::pencil::{factor, flatten_sv};
use crate::raster::{self, IRect};
use serde::{Deserialize, Serialize};
use std::sync::RwLock;

pub const SHAPE_TIPS: [&str; 3] = ["Circle", "Diamond", "Square"];
/// The textured tips that come with the app (made here, not loaded).
pub const TEXTURED_TIPS: [&str; 8] = ["Bristle", "Sponge", "Splatter", "Dry Brush", "Chalk Tip", "Spray", "Flat Bristle", "Ink Blot"];
pub const TIP_RES: u32 = 64;
pub const BLEND_MODES: [&str; 3] = ["Multiply", "Colour Dodge", "Combine"];
pub const ANGLE_FUNCTIONS: [&str; 4] = ["Constant", "Heading", "Azimuth", "Twist (if supported by pen)"];

/// A picture tip: coverage 0..255, TIP_RES x TIP_RES (or its own size for imported tips).
#[derive(Clone)]
pub struct TipImg {
    pub name: String,
    pub w: u32,
    pub h: u32,
    pub a: Vec<u8>,
}

/// Picture tips: the textured tips, then imported ones. Tip index = 3 + position here.
pub static TIPS: RwLock<Vec<TipImg>> = RwLock::new(Vec::new());

fn h32(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846ca68b);
    x ^= x >> 16;
    x
}
/// A repeatable random number 0..1 from a seed and a counter.
pub fn rnd(seed: u32, k: u32) -> f32 {
    (h32(seed ^ h32(k.wrapping_add(0x9e37))) & 0xffffff) as f32 / 16777215.0
}
fn noise(x: f32, y: f32, seed: u32) -> f32 {
    let (xi, yi) = (x.floor() as i32, y.floor() as i32);
    let (fx, fy) = (x - xi as f32, y - yi as f32);
    let g = |a: i32, b: i32| rnd(seed, (a as u32).wrapping_mul(73856093) ^ (b as u32).wrapping_mul(19349663));
    let s = |t: f32| t * t * (3.0 - 2.0 * t);
    let (ux, uy) = (s(fx), s(fy));
    let top = g(xi, yi) + (g(xi + 1, yi) - g(xi, yi)) * ux;
    let bot = g(xi, yi + 1) + (g(xi + 1, yi + 1) - g(xi, yi + 1)) * ux;
    top + (bot - top) * uy
}

/// Make the textured tips (once).
pub fn ensure_tips() {
    if TIPS.read().map(|t| !t.is_empty()).unwrap_or(true) {
        return;
    }
    let n = TIP_RES as usize;
    let mut v = vec![];
    for (k, name) in TEXTURED_TIPS.iter().enumerate() {
        let seed = 1000 + k as u32 * 77;
        let mut a = vec![0u8; n * n];
        for y in 0..n {
            for x in 0..n {
                let u = (x as f32 + 0.5) / n as f32 * 2.0 - 1.0;
                let w = (y as f32 + 0.5) / n as f32 * 2.0 - 1.0;
                let r = (u * u + w * w).sqrt();
                let val: f32 = match k {
                    // bristles: clumps of fine dots inside a circle
                    0 => {
                        if r > 1.0 { 0.0 } else { ((noise(u * 9.0, w * 9.0, seed) - 0.35) * 2.6).clamp(0.0, 1.0) * (1.0 - r * r * 0.5) }
                    }
                    // sponge: holes all over
                    1 => {
                        if r > 0.95 { 0.0 } else { ((noise(u * 5.0, w * 5.0, seed) * 0.7 + noise(u * 12.0, w * 12.0, seed + 1) * 0.3 - 0.38) * 3.0).clamp(0.0, 1.0) }
                    }
                    // splatter: blobs of different sizes
                    2 => {
                        let mut c = 0.0f32;
                        for i in 0..14 {
                            let (bx, by) = (rnd(seed, i * 3) * 1.6 - 0.8, rnd(seed, i * 3 + 1) * 1.6 - 0.8);
                            let br = 0.06 + rnd(seed, i * 3 + 2) * 0.22;
                            let d = ((u - bx).powi(2) + (w - by).powi(2)).sqrt();
                            c = c.max(((br - d) / 0.03).clamp(0.0, 1.0));
                        }
                        c
                    }
                    // dry brush: streaks across
                    3 => {
                        if r > 1.0 { 0.0 } else { ((noise(u * 1.5, w * 14.0, seed) - 0.3) * 2.2).clamp(0.0, 1.0) * (1.0 - r).sqrt() }
                    }
                    // chalk: a rough-edged grainy circle
                    4 => {
                        let edge = 0.8 + noise(u * 6.0, w * 6.0, seed) * 0.25;
                        if r > edge { 0.0 } else { (0.55 + noise(u * 20.0, w * 20.0, seed + 2) * 0.6).min(1.0) }
                    }
                    // spray: sparse dots, thinning out to the edge
                    5 => {
                        let d = rnd(seed, (x * 131 + y * 7919) as u32);
                        if r < 1.0 && d > 0.55 + r * 0.4 { 1.0 } else { 0.0 }
                    }
                    // flat bristle: a wide flat tip with gaps between bristles
                    6 => {
                        if u.abs() > 0.95 || w.abs() > 0.4 { 0.0 } else { ((noise(u * 22.0, w * 1.2, seed) - 0.25) * 2.0).clamp(0.0, 1.0) }
                    }
                    // ink blot: an uneven blob
                    _ => {
                        let ang = w.atan2(u);
                        let edge = 0.7 + (noise(ang.cos() * 2.0 + 3.0, ang.sin() * 2.0 + 3.0, seed) - 0.5) * 0.5;
                        ((edge - r) / 0.05).clamp(0.0, 1.0)
                    }
                };
                a[y * n + x] = (val.clamp(0.0, 1.0) * 255.0) as u8;
            }
        }
        v.push(TipImg { name: name.to_string(), w: TIP_RES, h: TIP_RES, a });
    }
    if let Ok(mut t) = TIPS.write() {
        if t.is_empty() {
            *t = v;
        }
    }
}

/// Every tip: (index, name).
pub fn tip_names() -> Vec<(u16, String)> {
    ensure_tips();
    let mut v: Vec<(u16, String)> = SHAPE_TIPS.iter().enumerate().map(|(i, n)| (i as u16, n.to_string())).collect();
    if let Ok(t) = TIPS.read() {
        for (i, x) in t.iter().enumerate() {
            v.push((3 + i as u16, x.name.clone()));
        }
    }
    v
}

/// Import a brush tip from a picture: black is opaque, white transparent (alpha is ignored).
pub fn import_tip(name: &str, w: u32, h: u32, rgba: &[u8]) -> u16 {
    ensure_tips();
    let a = rgba.chunks_exact(4).map(|c| 255 - ((c[0] as u32 + c[1] as u32 + c[2] as u32) / 3) as u8).collect();
    let mut t = TIPS.write().unwrap();
    t.push(TipImg { name: name.to_string(), w, h, a });
    3 + (t.len() - 1) as u16
}

/// The dual tip: a second tip working with the first one.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct DualTip {
    pub tip: u16,
    /// 0 Multiply, 1 Colour Dodge, 2 Combine
    pub blend: u8,
    pub size: f32,
    pub min: f32,
    pub roundness: f32,
    pub angle: f32,
    pub hardness: f32,
    pub spacing: f32,
    pub count: u32,
    pub rnd_size: f32,
    pub rnd_angle: f32,
    pub rnd_spacing: f32,
    pub rnd_count: f32,
    pub rnd_off_x: f32,
    pub rnd_off_y: f32,
}

impl Default for DualTip {
    fn default() -> DualTip {
        // picture-59: Multiply, size 12, minimum 25 %, Random Angle 360
        DualTip { tip: 4, blend: 0, size: 12.0, min: 0.25, roundness: 1.0, angle: 0.0, hardness: 1.0, spacing: 0.07, count: 1, rnd_size: 0.0, rnd_angle: 360.0, rnd_spacing: 0.0, rnd_count: 0.0, rnd_off_x: 0.0, rnd_off_y: 0.0 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Paper {
    pub tex: u8,
    pub scale: f32,
    pub additive: bool,
    pub aligned: bool,
}

impl Default for Paper {
    fn default() -> Paper {
        Paper { tex: 0, scale: 1.0, additive: true, aligned: true }
    }
}

/// How a brush line looks (everything in the Brush Properties dialog).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BrushLook {
    /// Brush Type: false = Solid Vector, true = Textured Vector (bitmap layers are always textured)
    pub textured: bool,
    pub tip: u16,
    pub size_dyn: Dynamics,
    pub roundness: f32,
    /// degrees, counter-clockwise
    pub angle: f32,
    pub tilt_sens: f32,
    /// 0 Constant, 1 Heading, 2 Azimuth, 3 Twist
    pub angle_fn: u8,
    pub hardness: f32,
    /// space between stamps, as a part of the tip's width
    pub spacing: f32,
    pub count: u32,
    pub rnd_size: f32,
    /// degrees (the whole range)
    pub rnd_angle: f32,
    pub rnd_spacing: f32,
    pub rnd_count: f32,
    pub rnd_off_x: f32,
    pub rnd_off_y: f32,
    pub center: f32,
    pub contour: f32,
    pub antialias: bool,
    pub flow: f32,
    pub flow_dyn: Dynamics,
    pub op_dyn: Dynamics,
    pub rnd_flow: f32,
    pub rnd_opacity: f32,
    pub dual_on: bool,
    pub dual: DualTip,
    pub paper_on: bool,
    pub paper: Paper,
}

impl Default for BrushLook {
    fn default() -> BrushLook {
        BrushLook {
            textured: false,
            tip: 0,
            size_dyn: Dynamics::new(0.05, true),
            roundness: 1.0,
            angle: 0.0,
            tilt_sens: 0.0,
            angle_fn: 0,
            hardness: 1.0,
            spacing: 0.07,
            count: 1,
            rnd_size: 0.0,
            rnd_angle: 0.0,
            rnd_spacing: 0.0,
            rnd_count: 0.0,
            rnd_off_x: 0.0,
            rnd_off_y: 0.0,
            center: 0.0,
            contour: 20.0,
            antialias: true,
            flow: 1.0,
            flow_dyn: Dynamics::new(0.0, true),
            op_dyn: Dynamics::new(0.0, true),
            rnd_flow: 0.0,
            rnd_opacity: 0.0,
            dual_on: false,
            dual: DualTip::default(),
            paper_on: false,
            paper: Paper::default(),
        }
    }
}

/// Coverage (0..1) of a tip at (u, v) in tip space (-1..1), with this hardness.
pub fn tip_value(tip: u16, u: f32, v: f32, hardness: f32, tips: &[TipImg]) -> f32 {
    let soft = |d: f32| {
        if d > 1.0 {
            0.0
        } else if hardness >= 0.999 {
            1.0
        } else {
            let t = ((d - hardness) / (1.0 - hardness).max(1e-3)).clamp(0.0, 1.0);
            1.0 - t * t * (3.0 - 2.0 * t)
        }
    };
    match tip {
        0 => soft((u * u + v * v).sqrt()),
        1 => soft(u.abs() + v.abs()),
        2 => soft(u.abs().max(v.abs()) / 0.85),
        k => {
            let Some(t) = tips.get((k - 3) as usize) else { return soft((u * u + v * v).sqrt()) };
            if u.abs() > 1.0 || v.abs() > 1.0 {
                return 0.0;
            }
            let x = (((u + 1.0) / 2.0) * t.w as f32).clamp(0.0, t.w as f32 - 1.0) as u32;
            let y = (((v + 1.0) / 2.0) * t.h as f32).clamp(0.0, t.h as f32 - 1.0) as u32;
            let a = t.a[(y * t.w + x) as usize] as f32 / 255.0;
            // hardness softens picture tips towards their edge
            a * soft((u * u + v * v).sqrt().min(1.0) * 0.999)
        }
    }
}

struct Stamps<'a> {
    tip: u16,
    hardness: f32,
    roundness: f32,
    tips: &'a [TipImg],
}

/// Stamp one tip into a float buffer (x0, y0, w, h) with this flow; cumulative or by maximum.
#[allow(clippy::too_many_arguments)]
fn stamp(buf: &mut [f32], bx: i32, by: i32, bw: i32, bh: i32, cx: f32, cy: f32, r: f32, angle_deg: f32, flow: f32, st: &Stamps, add: bool, paper: Option<(&Paper, f32, f32)>) {
    let r = r.max(0.35);
    let rr = r * 1.42 + 1.0;
    let (sa, ca) = (-angle_deg.to_radians()).sin_cos();
    let x0 = ((cx - rr).floor() as i32).max(bx);
    let x1 = ((cx + rr).ceil() as i32).min(bx + bw);
    let y0 = ((cy - rr).floor() as i32).max(by);
    let y1 = ((cy + rr).ceil() as i32).min(by + bh);
    let ss: &[(f32, f32)] = if r < 3.0 { &[(-0.25, -0.25), (0.25, -0.25), (-0.25, 0.25), (0.25, 0.25)] } else { &[(0.0, 0.0)] };
    for y in y0..y1 {
        for x in x0..x1 {
            let mut c = 0.0;
            for (ox, oy) in ss {
                let dx = x as f32 + 0.5 + ox - cx;
                let dy = y as f32 + 0.5 + oy - cy;
                // rotate into the tip's frame, then undo the squash
                let u = (dx * ca - dy * sa) / r;
                let v = (dx * sa + dy * ca) / (r * st.roundness.max(0.01));
                c += tip_value(st.tip, u, v, st.hardness, st.tips);
            }
            c /= ss.len() as f32;
            if c <= 0.0 {
                continue;
            }
            if let Some((p, ox, oy)) = paper {
                c *= raster::tex_sample(p.tex, x as f32 + 0.5 + ox, y as f32 + 0.5 + oy, p.scale, 1.0);
            }
            let i = ((y - by) * bw + (x - bx)) as usize;
            let a = (c * flow).clamp(0.0, 1.0);
            if add {
                buf[i] = buf[i] + a * (1.0 - buf[i]);
            } else if a > buf[i] {
                buf[i] = a;
            }
        }
    }
}

struct TipRun {
    tip: u16,
    size: f32,
    size_dyn: Dynamics,
    roundness: f32,
    angle: f32,
    angle_fn: u8,
    hardness: f32,
    spacing: f32,
    count: u32,
    rnd_size: f32,
    rnd_angle: f32,
    rnd_spacing: f32,
    rnd_count: f32,
    rnd_off_x: f32,
    rnd_off_y: f32,
}

/// Where a tip run along a line got to (so drawing can carry on from there next frame).
#[derive(Clone, Copy, Default)]
pub struct RunState {
    k: u32,
    next: f32,
    seg: usize,
    seg_start: f32,
}

/// Run one tip along the line into coverage `cov` and per-pixel opacity `op`, from `rs` on.
/// Returns the area stamped.
#[allow(clippy::too_many_arguments)]
fn run_tip(pts: &[(f32, f32, f32, f32)], total: Option<f32>, t: &TipRun, look: &BrushLook, textured: bool, seed: u32, cov: &mut [f32], op: Option<&mut [f32]>, b: (i32, i32, i32, i32), tips: &[TipImg], rs: &mut RunState) -> IRect {
    let (bx, by, bw, bh) = b;
    let mut dirty = IRect::EMPTY;
    let st = Stamps { tip: t.tip, hardness: if textured { t.hardness } else { 1.0 }, roundness: t.roundness, tips };
    let paper_shift = if look.paper.aligned { (0.0, 0.0) } else { (rnd(seed, 7) * 997.0, rnd(seed, 11) * 997.0) };
    let paper = if textured && look.paper_on && look.paper.tex > 0 { Some((&look.paper, paper_shift.0, paper_shift.1)) } else { None };
    let add = textured && (paper.is_none() || look.paper.additive);
    let per_stamp_paper = if look.paper.additive { paper } else { None };
    let mut op = op;
    let RunState { mut k, mut next, mut seg, mut seg_start } = *rs;
    let mut arc;
    let n = pts.len();
    if n == 0 {
        return dirty;
    }
    loop {
        // the point at arc length `next`
        while seg + 1 < n {
            let l = ((pts[seg + 1].0 - pts[seg].0).powi(2) + (pts[seg + 1].1 - pts[seg].1).powi(2)).sqrt();
            if seg_start + l >= next {
                break;
            }
            seg_start += l;
            seg += 1;
        }
        if seg + 1 >= n && next > seg_start + 1e-3 && k > 0 {
            break;
        }
        let (px, py, pp, pv, dir) = if seg + 1 < n {
            let (a, c) = (pts[seg], pts[seg + 1]);
            let l = ((c.0 - a.0).powi(2) + (c.1 - a.1).powi(2)).sqrt().max(1e-4);
            let f = ((next - seg_start) / l).clamp(0.0, 1.0);
            (a.0 + (c.0 - a.0) * f, a.1 + (c.1 - a.1) * f, a.2 + (c.2 - a.2) * f, a.3 + (c.3 - a.3) * f, ((c.0 - a.0) / l, (c.1 - a.1) / l))
        } else {
            let a = pts[n - 1];
            let d = if n >= 2 { let l = ((a.0 - pts[n - 2].0).powi(2) + (a.1 - pts[n - 2].1).powi(2)).sqrt().max(1e-4); ((a.0 - pts[n - 2].0) / l, (a.1 - pts[n - 2].1) / l) } else { (1.0, 0.0) };
            (a.0, a.1, a.2, a.3, d)
        };
        arc = next;
        let mut sf = factor(&t.size_dyn, pp, pv, arc, total);
        if t.rnd_size > 0.0 {
            // light pressure: random values near the minimum; heavy: near the maximum
            let r = rnd(seed, k * 13 + 1);
            sf *= 1.0 - t.rnd_size.clamp(0.0, 1.0) * r * (1.0 - pp.clamp(0.0, 1.0) * 0.5);
        }
        let r = t.size / 2.0 * sf;
        let heading = if t.angle_fn == 1 { -dir.1.atan2(dir.0).to_degrees() } else { 0.0 };
        let mut count = t.count.max(1) as f32;
        if t.rnd_count > 0.0 {
            count = (count * (1.0 + t.rnd_count * (rnd(seed, k * 13 + 2) * 2.0 - 1.0))).round().max(0.0);
        }
        let flow_v = if textured {
            let mut f = look.flow * factor(&look.flow_dyn, pp, pv, arc, total);
            if look.rnd_flow > 0.0 {
                f *= 1.0 - look.rnd_flow * rnd(seed, k * 13 + 3) * (1.0 - pp.clamp(0.0, 1.0) * 0.5);
            }
            f
        } else {
            1.0
        };
        let mut o_v = if textured { factor(&look.op_dyn, pp, pv, arc, total) } else { 1.0 };
        if textured && look.rnd_opacity > 0.0 {
            o_v *= 1.0 - look.rnd_opacity * rnd(seed, k * 13 + 4) * (1.0 - pp.clamp(0.0, 1.0) * 0.5);
        }
        if r >= 0.3 {
            for c in 0..count as u32 {
                let kk = k * 31 + c * 7;
                let ang = t.angle + heading + if t.rnd_angle > 0.0 { (rnd(seed, kk + 5) - 0.5) * t.rnd_angle } else { 0.0 };
                let (ox, oy) = (
                    if t.rnd_off_x > 0.0 { (rnd(seed, kk + 6) - 0.5) * t.rnd_off_x * r * 2.0 } else { 0.0 },
                    if t.rnd_off_y > 0.0 { (rnd(seed, kk + 8) - 0.5) * t.rnd_off_y * r * 2.0 } else { 0.0 },
                );
                // offsets along the line (X) and across it (Y)
                let cx = px + dir.0 * ox - dir.1 * oy;
                let cy = py + dir.1 * ox + dir.0 * oy;
                stamp(cov, bx, by, bw, bh, cx, cy, r, ang, flow_v, &st, add, per_stamp_paper);
                let rr = r * 1.42 + 2.0;
                dirty = dirty.union(&IRect::new((cx - rr).floor() as i32, (cy - rr).floor() as i32, (cx + rr).ceil() as i32, (cy + rr).ceil() as i32));
                if let Some(o) = op.as_deref_mut() {
                    // opacity: the most any stamp asks for (non-cumulative)
                    stamp(o, bx, by, bw, bh, cx, cy, r, ang, o_v, &st, false, None);
                }
            }
        }
        let mut sp = t.spacing.max(0.01);
        if t.rnd_spacing > 0.0 {
            sp *= 1.0 + t.rnd_spacing * (rnd(seed, k * 13 + 9) - 0.5);
        }
        let step = (sp * r * 2.0).max(if textured { 0.5 } else { 0.35 });
        next += step;
        k += 1;
        if k > 200_000 {
            break;
        }
    }
    *rs = RunState { k, next, seg, seg_start };
    dirty
}

fn main_run(look: &BrushLook, size: f32, textured: bool) -> TipRun {
    TipRun {
        tip: if textured { look.tip } else { look.tip.min(2) },
        size,
        size_dyn: look.size_dyn,
        roundness: look.roundness,
        angle: look.angle,
        angle_fn: look.angle_fn,
        hardness: look.hardness,
        spacing: if textured { look.spacing } else { 0.07 },
        count: if textured { look.count } else { 1 },
        rnd_size: if textured { look.rnd_size } else { 0.0 },
        rnd_angle: if textured { look.rnd_angle } else { 0.0 },
        rnd_spacing: if textured { look.rnd_spacing } else { 0.0 },
        rnd_count: if textured { look.rnd_count } else { 0.0 },
        rnd_off_x: if textured { look.rnd_off_x } else { 0.0 },
        rnd_off_y: if textured { look.rnd_off_y } else { 0.0 },
    }
}

fn dual_run(look: &BrushLook) -> TipRun {
    let d = look.dual;
    TipRun {
        tip: d.tip,
        size: d.size,
        size_dyn: Dynamics { min: d.min, ..look.size_dyn },
        roundness: d.roundness,
        angle: d.angle,
        angle_fn: 0,
        hardness: d.hardness,
        spacing: d.spacing,
        count: d.count,
        rnd_size: d.rnd_size,
        rnd_angle: d.rnd_angle,
        rnd_spacing: d.rnd_spacing,
        rnd_count: d.rnd_count,
        rnd_off_x: d.rnd_off_x,
        rnd_off_y: d.rnd_off_y,
    }
}

pub fn seed_of(id: Id) -> u32 {
    (id as u32) ^ ((id >> 32) as u32)
}

/// One pixel's coverage from the tip runs: dual tip blend, paper laid once, opacity, antialiasing.
#[allow(clippy::too_many_arguments)]
fn compose(look: &BrushLook, textured: bool, a: f32, d: f32, o: f32, gx: i32, gy: i32, seed: u32) -> f32 {
    let mut c = a;
    if textured && look.dual_on {
        c = match look.dual.blend {
            // the tips cut each other out
            0 => a * d,
            // the primary tip, darker where the dual tip overlaps
            1 => {
                if a > 0.0 { (a * (0.35 + 1.3 * d)).min(1.0) } else { 0.0 }
            }
            // two brushes on the same path
            _ => a + d - a * d,
        };
    }
    if c <= 0.0 {
        return 0.0;
    }
    if textured && look.paper_on && look.paper.tex > 0 && !look.paper.additive {
        // not additive: the texture is laid once over the whole line
        let (ox, oy) = if look.paper.aligned { (0.0, 0.0) } else { (rnd(seed, 7) * 997.0, rnd(seed, 11) * 997.0) };
        c *= raster::tex_sample(look.paper.tex, gx as f32 + 0.5 + ox, gy as f32 + 0.5 + oy, look.paper.scale, 1.0);
    }
    let o = if textured && look.dual_on && look.dual.blend == 2 { o.max(if d > 0.0 { 1.0 } else { 0.0 }) } else { o };
    let mut v = c * o.min(1.0);
    if textured && !look.antialias {
        v = if v >= 0.5 { 1.0 } else { 0.0 };
    }
    v
}

/// Coverage of a finished brush line in `mask`.
pub fn brush_mask(mask: &mut [u8], w: u32, h: u32, s: &VStroke, done: bool) -> IRect {
    let Some(look) = s.brush.as_deref() else { return IRect::EMPTY };
    ensure_tips();
    let tips = TIPS.read().map(|t| t.clone()).unwrap_or_default();
    let mut pts = flatten_sv(s);
    if pts.is_empty() {
        return IRect::EMPTY;
    }
    smooth_profile(&mut pts, look.contour);
    let mut total = 0.0;
    for k in 1..pts.len() {
        total += ((pts[k].0 - pts[k - 1].0).powi(2) + (pts[k].1 - pts[k - 1].1).powi(2)).sqrt();
    }
    let tot = if done { Some(total) } else { None };
    let textured = look.textured;
    let reach = s.size.max(if look.dual_on { look.dual.size } else { 0.0 }) * (1.5 + look.rnd_off_x.max(look.rnd_off_y).max(look.dual.rnd_off_x).max(look.dual.rnd_off_y)) + 4.0;
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for p in &pts {
        x0 = x0.min(p.0);
        y0 = y0.min(p.1);
        x1 = x1.max(p.0);
        y1 = y1.max(p.1);
    }
    let bx = ((x0 - reach).floor() as i32).max(0);
    let by = ((y0 - reach).floor() as i32).max(0);
    let ex = ((x1 + reach).ceil() as i32).min(w as i32);
    let ey = ((y1 + reach).ceil() as i32).min(h as i32);
    if ex <= bx || ey <= by {
        return IRect::EMPTY;
    }
    let (bw, bh) = (ex - bx, ey - by);
    let n = (bw * bh) as usize;
    let mut cov = vec![0f32; n];
    let mut op = vec![0f32; n];
    let mut dc = vec![0f32; if textured && look.dual_on { n } else { 0 }];
    let seed = seed_of(s.id);
    let b = (bx, by, bw, bh);
    run_tip(&pts, tot, &main_run(look, s.size, textured), look, textured, seed, &mut cov, Some(&mut op), b, &tips, &mut RunState::default());
    if textured && look.dual_on {
        run_tip(&pts, tot, &dual_run(look), look, true, seed ^ 0x5bd1e995, &mut dc, None, b, &tips, &mut RunState::default());
    }
    let mut rect = IRect::EMPTY;
    for y in 0..bh {
        for x in 0..bw {
            let i = (y * bw + x) as usize;
            let v = compose(look, textured, cov[i], dc.get(i).copied().unwrap_or(0.0), op[i], bx + x, by + y, seed);
            if v <= 0.0 {
                continue;
            }
            let gi = ((by + y) as u32 * w + (bx + x) as u32) as usize;
            let nv = (v * 255.0).round().clamp(0.0, 255.0) as u8;
            if nv > mask[gi] {
                mask[gi] = nv;
            }
            rect = rect.union(&IRect::new(bx + x, by + y, bx + x + 1, by + y + 1));
        }
    }
    rect
}

/// A brush line being drawn: whole-canvas buffers the new stamps of each frame go into.
pub struct LiveBrush {
    cov: Vec<f32>,
    op: Vec<f32>,
    dc: Vec<f32>,
    main: RunState,
    dual: RunState,
}

impl LiveBrush {
    /// Start over (a Shift straight line is redrawn whole each frame).
    pub fn reset(&mut self) {
        self.cov.fill(0.0);
        self.op.fill(0.0);
        self.dc.fill(0.0);
        self.main = RunState::default();
        self.dual = RunState::default();
    }
    pub fn new(w: u32, h: u32, dual: bool) -> LiveBrush {
        let n = (w * h) as usize;
        LiveBrush { cov: vec![0.0; n], op: vec![0.0; n], dc: if dual { vec![0.0; n] } else { vec![] }, main: RunState::default(), dual: RunState::default() }
    }
    /// Stamp what the line gained since last time; write the changed area into `mask`.
    pub fn advance(&mut self, mask: &mut [u8], w: u32, h: u32, s: &VStroke) -> IRect {
        let Some(look) = s.brush.as_deref() else { return IRect::EMPTY };
        ensure_tips();
        let tips = TIPS.read().map(|t| t.clone()).unwrap_or_default();
        let pts = flatten_sv(s);
        let textured = look.textured;
        let seed = seed_of(s.id);
        let b = (0, 0, w as i32, h as i32);
        let mut r = run_tip(&pts, None, &main_run(look, s.size, textured), look, textured, seed, &mut self.cov, Some(&mut self.op), b, &tips, &mut self.main);
        if textured && look.dual_on && !self.dc.is_empty() {
            r = r.union(&run_tip(&pts, None, &dual_run(look), look, true, seed ^ 0x5bd1e995, &mut self.dc, None, b, &tips, &mut self.dual));
        }
        let r = r.clamp(w, h);
        for y in r.y0.max(0)..r.y1 {
            for x in r.x0.max(0)..r.x1 {
                let i = (y as u32 * w + x as u32) as usize;
                let v = compose(look, textured, self.cov[i], self.dc.get(i).copied().unwrap_or(0.0), self.op[i], x, y, seed);
                mask[i] = (v * 255.0).round().clamp(0.0, 255.0) as u8;
            }
        }
        r
    }
}

fn smooth_profile(pts: &mut [(f32, f32, f32, f32)], contour: f32) {
    let win = (contour.clamp(0.0, 100.0) / 100.0 * 24.0).round() as usize;
    if win == 0 || pts.len() < 3 {
        return;
    }
    let src: Vec<(f32, f32)> = pts.iter().map(|p| (p.2, p.3)).collect();
    let n = src.len();
    for i in 0..n {
        let a = i.saturating_sub(win);
        let b = (i + win).min(n - 1);
        let k = (b - a + 1) as f32;
        let (sp, sv) = src[a..=b].iter().fold((0.0, 0.0), |acc, v| (acc.0 + v.0, acc.1 + v.1));
        pts[i].2 = sp / k;
        pts[i].3 = sv / k;
    }
}

// ---------------------------------------------------------------- settings and presets

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BrushPreset {
    pub name: String,
    pub size: f32,
    pub opacity: f32,
    pub look: BrushLook,
}

fn preset(name: &str, size: f32, f: impl FnOnce(&mut BrushLook)) -> BrushPreset {
    let mut look = BrushLook::default();
    f(&mut look);
    BrushPreset { name: name.into(), size, opacity: 1.0, look }
}

/// The presets a new install starts with (picture-37 shows this set and these sizes).
pub fn default_presets() -> Vec<BrushPreset> {
    let fixed = |l: &mut BrushLook| l.size_dyn = Dynamics::new(1.0, false);
    let tex = |l: &mut BrushLook, tip: u16, hard: f32, spacing: f32| {
        l.textured = true;
        l.tip = tip;
        l.hardness = hard;
        l.spacing = spacing;
    };
    vec![
        preset("Solid Brush 1", 5.0, |_| {}),
        preset("Solid Brush 2", 10.0, |_| {}),
        preset("Solid Brush 3", 15.0, |_| {}),
        preset("Solid Brush 4", 25.0, |_| {}),
        preset("Fixed Width 1", 1.0, fixed),
        preset("Fixed Width 2", 10.0, fixed),
        preset("Soft Lead", 12.0, |l| {
            tex(l, 0, 0.3, 0.1);
            l.flow = 0.5;
        }),
        preset("Fine Pencil", 7.0, |l| {
            tex(l, 7, 0.8, 0.1);
            l.paper_on = true;
            l.paper.tex = 1;
        }),
        preset("Tilting Pencil", 20.0, |l| {
            tex(l, 0, 0.6, 0.08);
            l.roundness = 0.35;
            l.tilt_sens = 0.5;
        }),
        preset("Chisel Tip", 20.0, |l| {
            tex(l, 2, 1.0, 0.05);
            l.roundness = 0.25;
            l.angle = 45.0;
        }),
        preset("Ink Brush", 20.0, |l| {
            tex(l, 0, 0.95, 0.04);
            l.size_dyn.start_taper = true;
            l.size_dyn.end_taper = true;
            l.size_dyn.start_len = 30.0;
            l.size_dyn.end_len = 40.0;
        }),
        preset("Wax Crayon", 10.0, |l| {
            tex(l, 7, 0.9, 0.1);
            l.paper_on = true;
            l.paper.tex = 3;
        }),
        preset("Coloured Pencil", 10.0, |l| {
            tex(l, 7, 0.7, 0.1);
            l.paper_on = true;
            l.paper.tex = 1;
            l.flow = 0.7;
        }),
        preset("Ballpoint", 10.0, |l| {
            tex(l, 0, 0.9, 0.05);
            l.size_dyn.min = 0.6;
        }),
        preset("Marker 1", 15.0, |l| {
            tex(l, 2, 0.9, 0.05);
            l.roundness = 0.6;
            l.op_dyn = Dynamics::new(0.8, false);
            l.flow = 0.35;
        }),
        preset("Marker 2", 25.0, |l| {
            tex(l, 0, 0.7, 0.05);
            l.flow = 0.25;
        }),
        preset("Airbrush", 40.0, |l| {
            tex(l, 0, 0.0, 0.1);
            l.flow = 0.08;
        }),
        preset("Soft Shading", 30.0, |l| {
            tex(l, 4, 0.2, 0.15);
            l.flow = 0.2;
        }),
        preset("Hard Shading", 30.0, |l| {
            tex(l, 4, 0.9, 0.15);
            l.flow = 0.4;
        }),
        preset("Textured Ink", 14.0, |l| {
            tex(l, 3, 0.9, 0.08);
            l.rnd_angle = 360.0;
        }),
    ]
}

pub struct BrushSettings {
    pub look: BrushLook,
    pub presets: Vec<BrushPreset>,
    pub preset: Option<usize>,
    pub view: crate::pencil::PresetView,
    pub presets_open: bool,
    pub draw_behind: bool,
    pub auto_fill: bool,
    pub stencil: bool,
    /// Stencil Brush mode: false = Overlay, true = Repaint
    pub repaint: bool,
    pub auto_flatten: bool,
    pub snapping: bool,
    pub snap_guides: bool,
    /// Brush Properties dialog tab: 0 Tip, 1 Smoothing, 2 Transparency, 3 Dual Tip, 4 Paper Texture
    pub tab: u8,
    /// Size (0), Flow (1) or Opacity (2) Properties pop-up; dual tip size (3)
    pub popup: Option<u8>,
    pub randomness_open: bool,
    pub persist: bool,
}

impl BrushSettings {
    pub fn new(persist: bool) -> BrushSettings {
        let presets = if persist { load_presets().unwrap_or_else(default_presets) } else { default_presets() };
        BrushSettings {
            look: presets.first().map(|p| p.look).unwrap_or_default(),
            presets,
            preset: Some(0),
            view: crate::pencil::PresetView::Large,
            presets_open: true,
            draw_behind: false,
            auto_fill: false,
            stencil: false,
            repaint: false,
            auto_flatten: false,
            snapping: false,
            snap_guides: true,
            tab: 0,
            popup: None,
            randomness_open: true,
            persist,
        }
    }
}

pub fn presets_path() -> std::path::PathBuf {
    crate::io::app_dir().join("brush_presets.json")
}
fn load_presets() -> Option<Vec<BrushPreset>> {
    let s = std::fs::read_to_string(presets_path()).ok()?;
    serde_json::from_str(&s).ok()
}
