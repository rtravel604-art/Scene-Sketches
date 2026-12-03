//! Pixel drawing: brush dabs, stroke compositing, fills, shapes, selections,
//! transforms and panel compositing. Buffers are RGBA with straight alpha.

use crate::model::Panel;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IRect {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
}

impl IRect {
    pub const EMPTY: IRect = IRect { x0: i32::MAX, y0: i32::MAX, x1: i32::MIN, y1: i32::MIN };
    pub fn new(x0: i32, y0: i32, x1: i32, y1: i32) -> IRect {
        IRect { x0, y0, x1, y1 }
    }
    pub fn is_empty(&self) -> bool {
        self.x1 <= self.x0 || self.y1 <= self.y0
    }
    pub fn union(&self, o: &IRect) -> IRect {
        if o.is_empty() {
            return *self;
        }
        if self.is_empty() {
            return *o;
        }
        IRect { x0: self.x0.min(o.x0), y0: self.y0.min(o.y0), x1: self.x1.max(o.x1), y1: self.y1.max(o.y1) }
    }
    pub fn clamp(&self, w: u32, h: u32) -> IRect {
        IRect { x0: self.x0.max(0), y0: self.y0.max(0), x1: self.x1.min(w as i32), y1: self.y1.min(h as i32) }
    }
    pub fn w(&self) -> i32 {
        self.x1 - self.x0
    }
    pub fn h(&self) -> i32 {
        self.y1 - self.y0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StampShape {
    Star,
    Leaf,
    Grass,
    Square,
    Ring,
}

impl StampShape {
    pub const ALL: [StampShape; 5] = [StampShape::Star, StampShape::Leaf, StampShape::Grass, StampShape::Square, StampShape::Ring];
    pub fn name(&self) -> &'static str {
        match self {
            StampShape::Star => "Star",
            StampShape::Leaf => "Leaf",
            StampShape::Grass => "Grass",
            StampShape::Square => "Square",
            StampShape::Ring => "Ring",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tip {
    Round { hardness: f32 },
    Pencil,
    Stamp(StampShape),
}

fn hash(x: i32, y: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(374761393) ^ (y as u32).wrapping_mul(668265263);
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    h ^= h >> 16;
    (h & 0xffff) as f32 / 65535.0
}

fn point_in_poly(x: f32, y: f32, poly: &[(f32, f32)]) -> bool {
    let mut inside = false;
    let n = poly.len();
    let mut j = n - 1;
    for i in 0..n {
        let (xi, yi) = poly[i];
        let (xj, yj) = poly[j];
        if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi {
            inside = !inside;
        }
        j = i;
    }
    inside
}

fn star_poly() -> Vec<(f32, f32)> {
    (0..10)
        .map(|i| {
            let a = i as f32 * std::f32::consts::PI / 5.0 - std::f32::consts::FRAC_PI_2;
            let r = if i % 2 == 0 { 1.0 } else { 0.42 };
            (a.cos() * r, a.sin() * r)
        })
        .collect()
}

fn shape_inside(shape: StampShape, u: f32, v: f32, star: &[(f32, f32)]) -> bool {
    match shape {
        StampShape::Star => point_in_poly(u, v, star),
        StampShape::Leaf => u.abs() <= 0.5 * (1.0 - v * v) && v.abs() <= 1.0,
        StampShape::Square => u.abs() <= 0.8 && v.abs() <= 0.8,
        StampShape::Ring => {
            let r = (u * u + v * v).sqrt();
            (0.62..=1.0).contains(&r)
        }
        StampShape::Grass => {
            // three blades rising from the bottom
            let blade = |cx: f32, lean: f32, top: f32| {
                let t = (1.0 - v) / (1.0 - top); // 0 at bottom, 1 at tip
                if !(0.0..=1.0).contains(&t) {
                    return false;
                }
                let center = cx + lean * t * t;
                (u - center).abs() <= 0.16 * (1.0 - t)
            };
            blade(0.0, 0.1, -1.0) || blade(-0.35, -0.45, -0.55) || blade(0.35, 0.45, -0.45)
        }
    }
}

/// Stamp one brush dab into a coverage mask (keeps the maximum coverage per pixel).
#[allow(clippy::too_many_arguments)]
pub fn dab(mask: &mut [u8], w: u32, h: u32, cx: f32, cy: f32, radius: f32, alpha: f32, tip: Tip, angle: f32) -> IRect {
    let r = radius.max(0.5);
    let rect = IRect::new((cx - r - 1.0).floor() as i32, (cy - r - 1.0).floor() as i32, (cx + r + 2.0).ceil() as i32, (cy + r + 2.0).ceil() as i32)
        .clamp(w, h);
    if rect.is_empty() {
        return rect;
    }
    let star = if matches!(tip, Tip::Stamp(StampShape::Star)) { star_poly() } else { vec![] };
    let (sa, ca) = (-angle).sin_cos();
    for y in rect.y0..rect.y1 {
        for x in rect.x0..rect.x1 {
            let dx = x as f32 + 0.5 - cx;
            let dy = y as f32 + 0.5 - cy;
            let v = match tip {
                Tip::Round { hardness } => {
                    let dist = (dx * dx + dy * dy).sqrt();
                    let edge = (r - dist + 0.5).clamp(0.0, 1.0);
                    if edge <= 0.0 {
                        0.0
                    } else if hardness >= 0.999 {
                        edge
                    } else {
                        let t = ((dist / r - hardness) / (1.0 - hardness)).clamp(0.0, 1.0);
                        edge * (1.0 - t * t * (3.0 - 2.0 * t))
                    }
                }
                Tip::Pencil => {
                    let dist = (dx * dx + dy * dy).sqrt();
                    let edge = (r - dist + 0.5).clamp(0.0, 1.0);
                    edge * (0.5 + 0.5 * hash(x, y))
                }
                Tip::Stamp(shape) => {
                    // 2x2 supersampling for smooth edges
                    let mut c = 0;
                    for (ox, oy) in [(-0.25, -0.25), (0.25, -0.25), (-0.25, 0.25), (0.25, 0.25)] {
                        let px = dx + ox;
                        let py = dy + oy;
                        let u = (px * ca - py * sa) / r;
                        let vv = (px * sa + py * ca) / r;
                        if shape_inside(shape, u, vv, &star) {
                            c += 1;
                        }
                    }
                    c as f32 / 4.0
                }
            };
            if v > 0.0 {
                let i = (y as u32 * w + x as u32) as usize;
                let nv = (v * alpha * 255.0).round().clamp(0.0, 255.0) as u8;
                if nv > mask[i] {
                    mask[i] = nv;
                }
            }
        }
    }
    rect
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StrokeMode {
    Paint,
    Erase,
    /// Paint only on top of existing artwork, keeping its shape.
    Stencil,
}

#[inline]
pub fn over(dst: &mut [u8], c: [u8; 3], sa: f32) {
    let da = dst[3] as f32 / 255.0;
    let oa = sa + da * (1.0 - sa);
    if oa <= 0.0 {
        dst.copy_from_slice(&[0, 0, 0, 0]);
        return;
    }
    for k in 0..3 {
        let v = (c[k] as f32 * sa + dst[k] as f32 * da * (1.0 - sa)) / oa;
        dst[k] = v.round().clamp(0.0, 255.0) as u8;
    }
    dst[3] = (oa * 255.0).round() as u8;
}

/// Recompute `rect` of `dst` from the pre-stroke pixels and the stroke's coverage mask.
#[allow(clippy::too_many_arguments)]
pub fn apply_stroke(dst: &mut [u8], orig: &[u8], mask: &[u8], w: u32, rect: IRect, mode: StrokeMode, color: [u8; 3], opacity: f32) {
    for y in rect.y0..rect.y1 {
        for x in rect.x0..rect.x1 {
            let i = (y as u32 * w + x as u32) as usize;
            let p = i * 4;
            let m = mask[i] as f32 / 255.0 * opacity;
            let o = &orig[p..p + 4];
            let d = &mut dst[p..p + 4];
            d.copy_from_slice(o);
            if m <= 0.0 {
                continue;
            }
            match mode {
                StrokeMode::Paint => over(d, color, m),
                StrokeMode::Erase => {
                    d[3] = (o[3] as f32 * (1.0 - m)).round() as u8;
                }
                StrokeMode::Stencil => {
                    if o[3] > 0 {
                        for k in 0..3 {
                            d[k] = (o[k] as f32 + (color[k] as f32 - o[k] as f32) * m).round() as u8;
                        }
                    }
                }
            }
        }
    }
}

/// Paint coverage `mask` (rect-sized or full) into the layer.
pub fn paint_mask(dst: &mut [u8], w: u32, mask: &[u8], rect: IRect, color: [u8; 3], opacity: f32) {
    for y in rect.y0..rect.y1 {
        for x in rect.x0..rect.x1 {
            let i = (y as u32 * w + x as u32) as usize;
            let m = mask[i] as f32 / 255.0 * opacity;
            if m > 0.0 {
                over(&mut dst[i * 4..i * 4 + 4], color, m);
            }
        }
    }
}

// ---------------------------------------------------------------- fill

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FillMode {
    Paint,
    PaintUnpainted,
    Unpaint,
}

fn dilate(mask: &mut Vec<bool>, w: usize, h: usize, steps: u32, allowed: Option<&[bool]>) {
    for _ in 0..steps {
        let src = mask.clone();
        for y in 0..h {
            for x in 0..w {
                let i = y * w + x;
                if src[i] {
                    continue;
                }
                if let Some(a) = allowed {
                    if !a[i] {
                        continue;
                    }
                }
                let n = (x > 0 && src[i - 1]) || (x + 1 < w && src[i + 1]) || (y > 0 && src[i - w]) || (y + 1 < h && src[i + w]);
                if n {
                    mask[i] = true;
                }
            }
        }
    }
}

fn flood(open: &[bool], w: usize, h: usize, sx: usize, sy: usize) -> Vec<bool> {
    let mut region = vec![false; w * h];
    let mut stack = vec![(sx, sy)];
    while let Some((x, y)) = stack.pop() {
        let i = y * w + x;
        if region[i] || !open[i] {
            continue;
        }
        let mut l = x;
        while l > 0 && open[y * w + l - 1] && !region[y * w + l - 1] {
            l -= 1;
        }
        let mut r = x;
        while r + 1 < w && open[y * w + r + 1] && !region[y * w + r + 1] {
            r += 1;
        }
        for xx in l..=r {
            region[y * w + xx] = true;
            if y > 0 && open[(y - 1) * w + xx] && !region[(y - 1) * w + xx] {
                stack.push((xx, y - 1));
            }
            if y + 1 < h && open[(y + 1) * w + xx] && !region[(y + 1) * w + xx] {
                stack.push((xx, y + 1));
            }
        }
    }
    region
}

/// The closed zone around (sx, sy): pixels similar to the clicked one, bounded by lines.
pub fn zone(reference: &[u8], w: u32, h: u32, sx: i32, sy: i32, tolerance: u8) -> Option<(Vec<bool>, IRect)> {
    if sx < 0 || sy < 0 || sx >= w as i32 || sy >= h as i32 {
        return None;
    }
    let (wu, hu) = (w as usize, h as usize);
    let si = sy as usize * wu + sx as usize;
    let pm = |p: &[u8]| -> [i32; 4] {
        let a = p[3] as i32;
        [p[0] as i32 * a / 255, p[1] as i32 * a / 255, p[2] as i32 * a / 255, a]
    };
    let seed = pm(&reference[si * 4..si * 4 + 4]);
    let tol = tolerance as i32;
    let open: Vec<bool> = reference.chunks_exact(4).map(|p| {
        let c = pm(p);
        (0..4).all(|k| (c[k] - seed[k]).abs() <= tol)
    }).collect();
    let region = flood(&open, wu, hu, sx as usize, sy as usize);
    let mut r = IRect::EMPTY;
    for y in 0..hu {
        let row = &region[y * wu..(y + 1) * wu];
        if let (Some(a), Some(b)) = (row.iter().position(|v| *v), row.iter().rposition(|v| *v)) {
            r = r.union(&IRect::new(a as i32, y as i32, b as i32 + 1, y as i32 + 1));
        }
    }
    Some((region, r))
}

/// Flood fill. `reference` decides the region (the layer itself or all visible layers);
/// `gap` closes small gaps in outlines. Returns the changed area.
#[allow(clippy::too_many_arguments)]
pub fn fill(layer: &mut [u8], reference: &[u8], w: u32, h: u32, sx: i32, sy: i32, shade: &dyn Fn(usize, usize) -> [u8; 3], opacity: f32, tolerance: u8, gap: u32, mode: FillMode) -> Option<IRect> {
    if sx < 0 || sy < 0 || sx >= w as i32 || sy >= h as i32 {
        return None;
    }
    let (wu, hu) = (w as usize, h as usize);
    let si = sy as usize * wu + sx as usize;
    match mode {
        FillMode::PaintUnpainted if layer[si * 4 + 3] > 16 => return None,
        FillMode::Unpaint if layer[si * 4 + 3] <= 16 => return None,
        _ => {}
    }
    let pm = |p: &[u8]| -> [i32; 4] {
        let a = p[3] as i32;
        [p[0] as i32 * a / 255, p[1] as i32 * a / 255, p[2] as i32 * a / 255, a]
    };
    let seed = pm(&reference[si * 4..si * 4 + 4]);
    let tol = tolerance as i32;
    let similar: Vec<bool> = reference
        .chunks_exact(4)
        .map(|p| {
            let c = pm(p);
            (0..4).all(|k| (c[k] - seed[k]).abs() <= tol)
        })
        .collect();
    let mut open = similar.clone();
    if gap > 0 {
        let mut barrier: Vec<bool> = similar.iter().map(|s| !s).collect();
        dilate(&mut barrier, wu, hu, gap, None);
        let o2: Vec<bool> = barrier.iter().map(|b| !b).collect();
        if o2[si] {
            open = o2;
        }
    }
    let core = flood(&open, wu, hu, sx as usize, sy as usize);
    let mut grown = core.clone();
    if gap > 0 {
        dilate(&mut grown, wu, hu, gap, Some(&similar));
    }
    let core_full = grown.clone();
    dilate(&mut grown, wu, hu, 1, None);

    let mut rect = IRect::EMPTY;
    for y in 0..hu {
        for x in 0..wu {
            let i = y * wu + x;
            if !grown[i] {
                continue;
            }
            rect = rect.union(&IRect::new(x as i32, y as i32, x as i32 + 1, y as i32 + 1));
            let d = &mut layer[i * 4..i * 4 + 4];
            let color = if mode == FillMode::Unpaint { [0, 0, 0] } else { shade(x, y) };
            match mode {
                FillMode::Unpaint => {
                    if core_full[i] {
                        d[3] = 0;
                    }
                }
                _ => {
                    if core_full[i] {
                        let orig = [d[0], d[1], d[2], d[3]];
                        if opacity >= 0.999 {
                            d.copy_from_slice(&[color[0], color[1], color[2], 255]);
                        } else {
                            over(d, color, opacity);
                        }
                        let _ = orig;
                    } else {
                        // edge pixel (anti-aliased outline): tuck the fill behind it
                        let orig = [d[0], d[1], d[2], d[3]];
                        d.copy_from_slice(&[color[0], color[1], color[2], (opacity * 255.0) as u8]);
                        over(d, [orig[0], orig[1], orig[2]], orig[3] as f32 / 255.0);
                    }
                }
            }
        }
    }
    if rect.is_empty() { None } else { Some(rect) }
}

// ---------------------------------------------------------------- shapes

/// Anti-aliased polygon fill into a coverage mask.
pub fn fill_polygon(mask: &mut [u8], w: u32, h: u32, pts: &[(f32, f32)], alpha: f32) -> IRect {
    if pts.len() < 3 {
        return IRect::EMPTY;
    }
    let miny = pts.iter().map(|p| p.1).fold(f32::MAX, f32::min).floor().max(0.0) as i32;
    let maxy = pts.iter().map(|p| p.1).fold(f32::MIN, f32::max).ceil().min(h as f32) as i32;
    let minx = pts.iter().map(|p| p.0).fold(f32::MAX, f32::min).floor().max(0.0) as i32;
    let maxx = pts.iter().map(|p| p.0).fold(f32::MIN, f32::max).ceil().min(w as f32) as i32;
    if maxx <= minx || maxy <= miny {
        return IRect::EMPTY;
    }
    let mut row = vec![0f32; (maxx - minx + 1) as usize];
    const SUB: i32 = 4;
    for y in miny..maxy {
        row.iter_mut().for_each(|v| *v = 0.0);
        for s in 0..SUB {
            let sy = y as f32 + (s as f32 + 0.5) / SUB as f32;
            let mut xs: Vec<f32> = vec![];
            let n = pts.len();
            for i in 0..n {
                let (x0, y0) = pts[i];
                let (x1, y1) = pts[(i + 1) % n];
                if (y0 <= sy) != (y1 <= sy) {
                    xs.push(x0 + (sy - y0) / (y1 - y0) * (x1 - x0));
                }
            }
            xs.sort_by(|a, b| a.partial_cmp(b).unwrap());
            for pair in xs.chunks_exact(2) {
                let a = pair[0].max(minx as f32);
                let b = pair[1].min(maxx as f32);
                if b <= a {
                    continue;
                }
                let ia = a.floor() as i32;
                let ib = b.floor() as i32;
                for x in ia..=ib.min(maxx - 1) {
                    let l = (x as f32).max(a);
                    let r = ((x + 1) as f32).min(b);
                    if r > l {
                        row[(x - minx) as usize] += (r - l) / SUB as f32;
                    }
                }
            }
        }
        for x in minx..maxx {
            let v = row[(x - minx) as usize].min(1.0);
            if v > 0.0 {
                let i = (y as u32 * w + x as u32) as usize;
                let nv = (v * alpha * 255.0).round() as u8;
                if nv > mask[i] {
                    mask[i] = nv;
                }
            }
        }
    }
    IRect::new(minx, miny, maxx, maxy)
}

pub fn stroke_segment(mask: &mut [u8], w: u32, h: u32, a: (f32, f32), b: (f32, f32), radius: f32, tip: Tip) -> IRect {
    let len = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
    let step = (radius * 0.25).max(0.4);
    let n = (len / step).ceil().max(1.0) as i32;
    let mut rect = IRect::EMPTY;
    for i in 0..=n {
        let t = i as f32 / n as f32;
        let r = dab(mask, w, h, a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t, radius, 1.0, tip, 0.0);
        rect = rect.union(&r);
    }
    rect
}

pub fn stroke_path(mask: &mut [u8], w: u32, h: u32, pts: &[(f32, f32)], closed: bool, radius: f32) -> IRect {
    let mut rect = IRect::EMPTY;
    let tip = Tip::Round { hardness: 1.0 };
    for i in 0..pts.len().saturating_sub(1) {
        rect = rect.union(&stroke_segment(mask, w, h, pts[i], pts[i + 1], radius, tip));
    }
    if closed && pts.len() > 2 {
        rect = rect.union(&stroke_segment(mask, w, h, *pts.last().unwrap(), pts[0], radius, tip));
    }
    if pts.len() == 1 {
        rect = dab(mask, w, h, pts[0].0, pts[0].1, radius, 1.0, tip, 0.0);
    }
    rect
}

pub fn ellipse_points(a: (f32, f32), b: (f32, f32)) -> Vec<(f32, f32)> {
    let cx = (a.0 + b.0) / 2.0;
    let cy = (a.1 + b.1) / 2.0;
    let rx = (b.0 - a.0).abs() / 2.0;
    let ry = (b.1 - a.1).abs() / 2.0;
    (0..160)
        .map(|i| {
            let t = i as f32 / 160.0 * std::f32::consts::TAU;
            (cx + rx * t.cos(), cy + ry * t.sin())
        })
        .collect()
}

pub fn rect_points(a: (f32, f32), b: (f32, f32)) -> Vec<(f32, f32)> {
    vec![(a.0, a.1), (b.0, a.1), (b.0, b.1), (a.0, b.1)]
}

// ---------------------------------------------------------------- transforms

/// 2D affine: x' = a x + c y + e ; y' = b x + d y + f
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Affine {
    pub a: f32,
    pub b: f32,
    pub c: f32,
    pub d: f32,
    pub e: f32,
    pub f: f32,
}

impl Affine {
    pub const IDENTITY: Affine = Affine { a: 1.0, b: 0.0, c: 0.0, d: 1.0, e: 0.0, f: 0.0 };
    pub fn translate(x: f32, y: f32) -> Affine {
        Affine { e: x, f: y, ..Affine::IDENTITY }
    }
    pub fn scale(x: f32, y: f32) -> Affine {
        Affine { a: x, d: y, ..Affine::IDENTITY }
    }
    pub fn rotate(t: f32) -> Affine {
        let (s, c) = t.sin_cos();
        Affine { a: c, b: s, c: -s, d: c, e: 0.0, f: 0.0 }
    }
    pub fn skew(kx: f32, ky: f32) -> Affine {
        Affine { a: 1.0, b: ky, c: kx, d: 1.0, e: 0.0, f: 0.0 }
    }
    /// self after o (apply o first)
    pub fn then(&self, o: &Affine) -> Affine {
        // result = o ∘ self ... we want: apply self, then o
        Affine {
            a: o.a * self.a + o.c * self.b,
            b: o.b * self.a + o.d * self.b,
            c: o.a * self.c + o.c * self.d,
            d: o.b * self.c + o.d * self.d,
            e: o.a * self.e + o.c * self.f + o.e,
            f: o.b * self.e + o.d * self.f + o.f,
        }
    }
    pub fn apply(&self, x: f32, y: f32) -> (f32, f32) {
        (self.a * x + self.c * y + self.e, self.b * x + self.d * y + self.f)
    }
    pub fn det(&self) -> f32 {
        self.a * self.d - self.b * self.c
    }
    pub fn inverse(&self) -> Option<Affine> {
        let det = self.det();
        if det.abs() < 1e-8 {
            return None;
        }
        let ia = self.d / det;
        let ib = -self.b / det;
        let ic = -self.c / det;
        let id = self.a / det;
        Some(Affine { a: ia, b: ib, c: ic, d: id, e: -(ia * self.e + ic * self.f), f: -(ib * self.e + id * self.f) })
    }
}

/// Cut the selected pixels out of a layer. Returns the lifted pixels (bbox-sized).
pub fn lift(layer: &mut [u8], w: u32, sel: &[u8], bbox: IRect) -> Vec<u8> {
    let bw = bbox.w() as usize;
    let mut out = vec![0u8; bw * bbox.h() as usize * 4];
    for y in bbox.y0..bbox.y1 {
        for x in bbox.x0..bbox.x1 {
            let i = (y as u32 * w + x as u32) as usize;
            let m = sel[i] as f32 / 255.0;
            if m <= 0.0 {
                continue;
            }
            let o = ((y - bbox.y0) as usize * bw + (x - bbox.x0) as usize) * 4;
            let p = &mut layer[i * 4..i * 4 + 4];
            out[o..o + 3].copy_from_slice(&p[0..3]);
            out[o + 3] = (p[3] as f32 * m).round() as u8;
            p[3] = (p[3] as f32 * (1.0 - m)).round() as u8;
        }
    }
    out
}

fn sample_bilinear(src: &[u8], sw: i32, sh: i32, x: f32, y: f32) -> [f32; 4] {
    // premultiplied bilinear sample at pixel-centre coordinates
    let fx = x - 0.5;
    let fy = y - 0.5;
    let x0 = fx.floor() as i32;
    let y0 = fy.floor() as i32;
    let tx = fx - x0 as f32;
    let ty = fy - y0 as f32;
    let mut acc = [0f32; 4];
    for (dx, dy, wgt) in [(0, 0, (1.0 - tx) * (1.0 - ty)), (1, 0, tx * (1.0 - ty)), (0, 1, (1.0 - tx) * ty), (1, 1, tx * ty)] {
        let xx = x0 + dx;
        let yy = y0 + dy;
        if xx < 0 || yy < 0 || xx >= sw || yy >= sh || wgt <= 0.0 {
            continue;
        }
        let i = ((yy * sw + xx) * 4) as usize;
        let a = src[i + 3] as f32 / 255.0;
        acc[0] += src[i] as f32 * a * wgt;
        acc[1] += src[i + 1] as f32 * a * wgt;
        acc[2] += src[i + 2] as f32 * a * wgt;
        acc[3] += a * wgt;
    }
    acc
}

/// Draw `src` (sw x sh) into `dst` through affine `m` (source pixel coords -> canvas coords).
pub fn draw_affine(dst: &mut [u8], w: u32, h: u32, src: &[u8], sw: u32, sh: u32, m: &Affine) -> IRect {
    let Some(inv) = m.inverse() else { return IRect::EMPTY };
    let corners = [m.apply(0.0, 0.0), m.apply(sw as f32, 0.0), m.apply(0.0, sh as f32), m.apply(sw as f32, sh as f32)];
    let minx = corners.iter().map(|c| c.0).fold(f32::MAX, f32::min).floor() as i32;
    let maxx = corners.iter().map(|c| c.0).fold(f32::MIN, f32::max).ceil() as i32;
    let miny = corners.iter().map(|c| c.1).fold(f32::MAX, f32::min).floor() as i32;
    let maxy = corners.iter().map(|c| c.1).fold(f32::MIN, f32::max).ceil() as i32;
    let rect = IRect::new(minx, miny, maxx + 1, maxy + 1).clamp(w, h);
    let identity_like = (m.a - 1.0).abs() < 1e-4 && (m.d - 1.0).abs() < 1e-4 && m.b.abs() < 1e-4 && m.c.abs() < 1e-4 && (m.e.fract().abs() < 1e-4) && (m.f.fract().abs() < 1e-4);
    for y in rect.y0..rect.y1 {
        for x in rect.x0..rect.x1 {
            let (sx, sy) = inv.apply(x as f32 + 0.5, y as f32 + 0.5);
            if sx < -1.0 || sy < -1.0 || sx > sw as f32 + 1.0 || sy > sh as f32 + 1.0 {
                continue;
            }
            let s = if identity_like {
                let xi = sx.floor() as i32;
                let yi = sy.floor() as i32;
                if xi < 0 || yi < 0 || xi >= sw as i32 || yi >= sh as i32 {
                    continue;
                }
                let i = ((yi * sw as i32 + xi) * 4) as usize;
                let a = src[i + 3] as f32 / 255.0;
                [src[i] as f32 * a, src[i + 1] as f32 * a, src[i + 2] as f32 * a, a]
            } else {
                sample_bilinear(src, sw as i32, sh as i32, sx, sy)
            };
            if s[3] <= 0.001 {
                continue;
            }
            let c = [(s[0] / s[3]) as u8, (s[1] / s[3]) as u8, (s[2] / s[3]) as u8];
            let i = ((y as u32 * w + x as u32) * 4) as usize;
            over(&mut dst[i..i + 4], c, s[3].min(1.0));
        }
    }
    rect
}

// ---------------------------------------------------------------- compositing

/// Composite a panel's visible layers. `bg` paints an opaque paper colour first.
pub fn composite(panel: &Panel, w: u32, h: u32, bg: Option<[u8; 3]>) -> Vec<u8> {
    let mut out = vec![0u8; (w * h * 4) as usize];
    if let Some(c) = bg {
        for p in out.chunks_exact_mut(4) {
            p.copy_from_slice(&[c[0], c[1], c[2], 255]);
        }
    }
    for (li, op) in panel.render_stack() {
        let Some(px) = &panel.layers[li].pixels else { continue };
        if px.len() != out.len() {
            continue;
        }
        for (d, s) in out.chunks_exact_mut(4).zip(px.chunks_exact(4)) {
            if s[3] == 0 {
                continue;
            }
            over(d, [s[0], s[1], s[2]], s[3] as f32 / 255.0 * op);
        }
    }
    out
}

/// Area-average downscale of an RGBA buffer.
pub fn downscale(src: &[u8], w: u32, h: u32, tw: u32, th: u32) -> Vec<u8> {
    let mut out = vec![0u8; (tw * th * 4) as usize];
    let sx = w as f32 / tw as f32;
    let sy = h as f32 / th as f32;
    for ty in 0..th {
        let y0 = (ty as f32 * sy) as u32;
        let y1 = (((ty + 1) as f32 * sy) as u32).clamp(y0 + 1, h);
        for tx in 0..tw {
            let x0 = (tx as f32 * sx) as u32;
            let x1 = (((tx + 1) as f32 * sx) as u32).clamp(x0 + 1, w);
            let mut acc = [0u32; 4];
            let mut n = 0u32;
            // sample a sparse grid for speed on large factors
            let stepy = ((y1 - y0) / 4).max(1);
            let stepx = ((x1 - x0) / 4).max(1);
            let mut y = y0;
            while y < y1 {
                let mut x = x0;
                while x < x1 {
                    let i = ((y * w + x) * 4) as usize;
                    let a = src[i + 3] as u32;
                    acc[0] += src[i] as u32 * a;
                    acc[1] += src[i + 1] as u32 * a;
                    acc[2] += src[i + 2] as u32 * a;
                    acc[3] += a;
                    n += 1;
                    x += stepx;
                }
                y += stepy;
            }
            let o = ((ty * tw + tx) * 4) as usize;
            if acc[3] > 0 {
                out[o] = (acc[0] / acc[3]) as u8;
                out[o + 1] = (acc[1] / acc[3]) as u8;
                out[o + 2] = (acc[2] / acc[3]) as u8;
                out[o + 3] = (acc[3] / n.max(1)) as u8;
            }
        }
    }
    out
}

/// Tint a composite for onion skinning: keep the shapes, recolour them, lower opacity.
pub fn onion_tint(src: &[u8], tint: [u8; 3], opacity: f32) -> Vec<u8> {
    let mut out = vec![0u8; src.len()];
    for (d, s) in out.chunks_exact_mut(4).zip(src.chunks_exact(4)) {
        if s[3] == 0 {
            continue;
        }
        // darker strokes keep more opacity
        let lum = (s[0] as f32 * 0.3 + s[1] as f32 * 0.59 + s[2] as f32 * 0.11) / 255.0;
        let a = s[3] as f32 / 255.0 * (1.0 - lum * 0.7) * opacity;
        d.copy_from_slice(&[tint[0], tint[1], tint[2], (a * 255.0) as u8]);
    }
    out
}

/// Pixels whose colour matches the clicked one (for Select by Colour).
pub fn colour_mask(layer: &[u8], w: u32, h: u32, x: i32, y: i32, tolerance: u8) -> (Vec<u8>, IRect) {
    let mut mask = vec![0u8; (w * h) as usize];
    if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 {
        return (mask, IRect::EMPTY);
    }
    let i = ((y as u32 * w + x as u32) * 4) as usize;
    let seed = [layer[i] as i32, layer[i + 1] as i32, layer[i + 2] as i32, layer[i + 3] as i32];
    if seed[3] == 0 {
        return (mask, IRect::EMPTY);
    }
    let tol = tolerance as i32;
    let mut rect = IRect::EMPTY;
    for yy in 0..h {
        for xx in 0..w {
            let j = (yy * w + xx) as usize;
            let p = &layer[j * 4..j * 4 + 4];
            if p[3] > 0 && (0..3).all(|k| (p[k] as i32 - seed[k]).abs() <= tol) {
                mask[j] = 255;
                rect = rect.union(&IRect::new(xx as i32, yy as i32, xx as i32 + 1, yy as i32 + 1));
            }
        }
    }
    (mask, rect)
}

/// Bounding box of non-transparent pixels.
pub fn content_bounds(px: &[u8], w: u32, h: u32) -> IRect {
    let mut r = IRect::EMPTY;
    for y in 0..h {
        let row = &px[(y * w * 4) as usize..((y + 1) * w * 4) as usize];
        let mut first = None;
        let mut last = 0;
        for x in 0..w as usize {
            if row[x * 4 + 3] != 0 {
                if first.is_none() {
                    first = Some(x);
                }
                last = x;
            }
        }
        if let Some(f) = first {
            r = r.union(&IRect::new(f as i32, y as i32, last as i32 + 1, y as i32 + 1));
        }
    }
    r
}

/// Rasterise text with a TrueType font into a coverage mask; returns the touched area.
pub fn text_mask(mask: &mut [u8], w: u32, h: u32, font: &fontdue::Font, text: &str, x: f32, y: f32, size: f32) -> IRect {
    let mut rect = IRect::EMPTY;
    let line_h = size * 1.25;
    for (li, line) in text.split('\n').enumerate() {
        let mut pen_x = x;
        let base = y + size + li as f32 * line_h;
        for ch in line.chars() {
            let (m, bmp) = font.rasterize(ch, size);
            let gx = pen_x.round() as i32 + m.xmin;
            let gy = base.round() as i32 - m.height as i32 - m.ymin;
            for row in 0..m.height {
                for col in 0..m.width {
                    let px = gx + col as i32;
                    let py = gy + row as i32;
                    if px < 0 || py < 0 || px >= w as i32 || py >= h as i32 {
                        continue;
                    }
                    let v = bmp[row * m.width + col];
                    let i = (py as u32 * w + px as u32) as usize;
                    if v > mask[i] {
                        mask[i] = v;
                    }
                }
            }
            if m.width > 0 {
                rect = rect.union(&IRect::new(gx, gy, gx + m.width as i32, gy + m.height as i32).clamp(w, h));
            }
            pen_x += m.advance_width;
        }
    }
    rect
}
