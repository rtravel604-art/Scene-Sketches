//! Editable lines: turning stroke points (with Bezier handles) back into pixels,
//! plus the geometry the Contour Editor needs (hit tests, splitting, bending, smoothing).

use crate::model::*;
use crate::raster::{self, IRect, StampShape, StrokeMode, Tip};
use std::sync::Arc;

fn lerp(a: (f32, f32), b: (f32, f32), t: f32) -> (f32, f32) {
    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
}

/// The four Bezier control points of segment `i` (from point i to the next one).
pub fn seg_ctrl(s: &VStroke, i: usize) -> [(f32, f32); 4] {
    let n = s.points.len();
    let a = s.points[i];
    let b = s.points[(i + 1) % n];
    [(a.x, a.y), (a.x + a.hout.0, a.y + a.hout.1), (b.x + b.hin.0, b.y + b.hin.1), (b.x, b.y)]
}

pub fn seg_count(s: &VStroke) -> usize {
    let n = s.points.len();
    if n < 2 {
        0
    } else if s.closed {
        n
    } else {
        n - 1
    }
}

pub fn bez(c: &[(f32, f32); 4], t: f32) -> (f32, f32) {
    let u = 1.0 - t;
    let (a, b, cc, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
    (a * c[0].0 + b * c[1].0 + cc * c[2].0 + d * c[3].0, a * c[0].1 + b * c[1].1 + cc * c[2].1 + d * c[3].1)
}

/// The line as a dense list of (x, y, pressure).
pub fn flatten(s: &VStroke) -> Vec<(f32, f32, f32)> {
    let n = s.points.len();
    let mut out = vec![];
    if n == 0 {
        return out;
    }
    if n == 1 {
        let p = s.points[0];
        return vec![(p.x, p.y, p.p)];
    }
    for i in 0..seg_count(s) {
        let a = s.points[i];
        let b = s.points[(i + 1) % n];
        let c = seg_ctrl(s, i);
        let straight = a.hout == (0.0, 0.0) && b.hin == (0.0, 0.0);
        if straight {
            out.push((a.x, a.y, a.p));
        } else {
            let est = dist(c[0], c[1]) + dist(c[1], c[2]) + dist(c[2], c[3]);
            let steps = (est / 2.0).ceil().clamp(2.0, 300.0) as usize;
            for k in 0..steps {
                let t = k as f32 / steps as f32;
                let q = bez(&c, t);
                out.push((q.0, q.1, a.p + (b.p - a.p) * t));
            }
        }
    }
    let last = if s.closed { s.points[0] } else { s.points[n - 1] };
    out.push((last.x, last.y, last.p));
    out
}

fn dist(a: (f32, f32), b: (f32, f32)) -> f32 {
    ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt()
}

pub fn tip_of(s: &VStroke) -> Tip {
    match s.kind {
        StrokeKind::Pencil => Tip::Pencil,
        StrokeKind::Stamp(i) => Tip::Stamp(StampShape::ALL[(i as usize).min(StampShape::ALL.len() - 1)]),
        StrokeKind::Eraser => Tip::Round { hardness: 0.85 },
        StrokeKind::Shape => Tip::Round { hardness: 1.0 },
        _ => Tip::Round { hardness: s.hardness },
    }
}

pub fn mode_of(s: &VStroke) -> StrokeMode {
    match s.kind {
        StrokeKind::Eraser => StrokeMode::Erase,
        StrokeKind::Stencil => StrokeMode::Stencil,
        _ => StrokeMode::Paint,
    }
}

/// Same pressure response as live drawing.
pub fn radius(s: &VStroke, pressure: f32) -> f32 {
    let p = pressure.clamp(0.0, 1.0);
    let f = if s.pressure_size {
        match s.kind {
            StrokeKind::Pencil => 0.55 + 0.45 * p,
            StrokeKind::Stamp(_) => 0.6 + 0.4 * p,
            StrokeKind::Shape => 1.0,
            _ => 0.12 + 0.88 * p,
        }
    } else {
        1.0
    };
    (s.size / 2.0 * f).max(0.5)
}

pub fn alpha(s: &VStroke, pressure: f32) -> f32 {
    if s.pressure_opacity || s.kind == StrokeKind::Pencil { (0.25 + 0.75 * pressure).min(1.0) } else { 1.0 }
}

pub fn spacing(s: &VStroke, r: f32) -> f32 {
    match s.kind {
        StrokeKind::Stamp(_) => (r * 2.0 * s.spacing.max(0.2)).max(2.0),
        StrokeKind::Pencil => (r * 0.3).max(0.35),
        _ => (r * 0.15).max(0.35),
    }
}

/// Coverage of one line in `mask`; returns the touched area.
pub fn stroke_mask(mask: &mut [u8], w: u32, h: u32, s: &VStroke) -> IRect {
    if matches!(s.kind, StrokeKind::Fill | StrokeKind::Gap) {
        return IRect::EMPTY;
    }
    if s.kind == StrokeKind::Pencil && s.pen.is_some() {
        return crate::pencil::pen_mask(mask, w, h, s, true);
    }
    if matches!(s.kind, StrokeKind::Brush | StrokeKind::Stencil) && s.brush.is_some() {
        return crate::brush::brush_mask(mask, w, h, s, true);
    }
    let pts = flatten(s);
    if pts.is_empty() {
        return IRect::EMPTY;
    }
    let mut rect = IRect::EMPTY;
    if s.kind == StrokeKind::Shape {
        let poly: Vec<(f32, f32)> = pts.iter().map(|p| (p.0, p.1)).collect();
        if s.closed && s.filled && poly.len() >= 3 {
            rect = rect.union(&raster::fill_polygon(mask, w, h, &poly, 1.0));
        }
        if s.size > 0.0 {
            rect = rect.union(&raster::stroke_path(mask, w, h, &poly, false, s.size / 2.0));
        }
    } else {
        let tip = tip_of(s);
        let stamp = matches!(s.kind, StrokeKind::Stamp(_));
        let pencil_arc = s.kind == StrokeKind::Pencil && s.texture > 0;
        let tex = s.texture;
        let ts = s.texture_scale;
        let tst = s.texture_strength;
        let p0 = pts[0];
        let arc0 = if pencil_arc {
            if pts.len() >= 2 {
                let dx = pts[1].0 - p0.0;
                let dy = pts[1].1 - p0.1;
                let l = (dx * dx + dy * dy).sqrt();
                if l > 1e-4 { Some((0.0, dx / l, dy / l)) } else { Some((0.0, 1.0, 0.0)) }
            } else {
                Some((0.0, 1.0, 0.0))
            }
        } else {
            None
        };
        rect = rect.union(&raster::dab_tex(mask, w, h, p0.0, p0.1, radius(s, p0.2), alpha(s, p0.2), tip, 0.0, tex, ts, tst, arc0));
        let mut carry = 0.0f32;
        let mut arc_s = 0.0f32;
        for k in 1..pts.len() {
            let (ax, ay, ap) = pts[k - 1];
            let (bx, by, bp) = pts[k];
            let dx = bx - ax;
            let dy = by - ay;
            let len = (dx * dx + dy * dy).sqrt();
            if len < 0.01 {
                continue;
            }
            let (ux, uy) = (dx / len, dy / len);
            let angle = uy.atan2(ux) + std::f32::consts::FRAC_PI_2;
            let mut t = carry;
            while t <= len {
                let kk = t / len;
                let pr = ap + (bp - ap) * kk;
                let r = radius(s, pr);
                let adir = if pencil_arc { Some((arc_s + t, ux, uy)) } else { None };
                rect = rect.union(&raster::dab_tex(mask, w, h, ax + ux * t, ay + uy * t, r, alpha(s, pr), tip, if stamp { angle } else { 0.0 }, tex, ts, tst, adir));
                t += spacing(s, r);
            }
            carry = t - len;
            arc_s += len;
        }
    }
    // flat tips: cut the round end off at the end point
    let rr = |p: f32| radius(s, p) + 2.0;
    cut_caps(mask, w, h, s, &pts, &rr);
    if s.join != Join::Round {
        rect = rect.union(&crate::pencil::add_joins(mask, w, h, s));
    }
    rect.clamp(w, h)
}

/// Flat (and bevelled) tips: cut the round end of an open line off at its end points.
pub fn cut_caps(mask: &mut [u8], w: u32, h: u32, s: &VStroke, pts: &[(f32, f32, f32)], rr: &dyn Fn(f32) -> f32) {
    if !s.closed && pts.len() >= 2 {
        let n = pts.len();
        for (cap, e, nb) in [(s.cap_start, pts[0], pts[1.min(n - 1)]), (s.cap_end, pts[n - 1], pts[n.saturating_sub(2)])] {
            if cap == Cap::Round {
                continue;
            }
            let (dx, dy) = (e.0 - nb.0, e.1 - nb.1);
            let l = (dx * dx + dy * dy).sqrt();
            if l < 1e-4 {
                continue;
            }
            let (mut dx, mut dy) = (dx / l, dy / l);
            // Bevel: cut at the angle of the cut (the cutter stroke), facing out of the line
            if let Cap::Bevel(nx, ny) = cap {
                let k = (nx * nx + ny * ny).sqrt();
                if k > 1e-4 {
                    let (mut bx, mut by) = (nx / k, ny / k);
                    if bx * dx + by * dy < 0.0 {
                        bx = -bx;
                        by = -by;
                    }
                    // not too sharp a point
                    if bx * dx + by * dy > 0.25 {
                        dx = bx;
                        dy = by;
                    }
                }
            }
            let r = rr(e.2);
            let x0 = ((e.0 - r).floor() as i32).max(0);
            let x1 = ((e.0 + r).ceil() as i32).min(w as i32);
            let y0 = ((e.1 - r).floor() as i32).max(0);
            let y1 = ((e.1 + r).ceil() as i32).min(h as i32);
            for y in y0..y1 {
                for x in x0..x1 {
                    let px = x as f32 + 0.5 - e.0;
                    let py = y as f32 + 0.5 - e.1;
                    let d = px * dx + py * dy;
                    if d > 0.0 {
                        let i = (y as u32 * w + x as u32) as usize;
                        let keep = (0.5 - d).clamp(0.0, 1.0);
                        mask[i] = (mask[i] as f32 * keep) as u8;
                    }
                }
            }
        }
    }
}

/// Composite one line onto pixels in place.
pub fn apply_inplace(px: &mut [u8], mask: &[u8], w: u32, rect: IRect, s: &VStroke) {
    let mode = mode_of(s);
    for y in rect.y0..rect.y1 {
        for x in rect.x0..rect.x1 {
            let i = (y as u32 * w + x as u32) as usize;
            let m = mask[i] as f32 / 255.0 * s.opacity;
            if m <= 0.0 {
                continue;
            }
            let d = &mut px[i * 4..i * 4 + 4];
            match mode {
                StrokeMode::Paint => raster::over(d, s.color, m),
                StrokeMode::Erase => d[3] = (d[3] as f32 * (1.0 - m)).round() as u8,
                StrokeMode::Stencil => {
                    // Repaint: the colour is replaced where the brush covers enough
                    let m = if s.repaint { (m * 2.0).min(1.0) } else { m };
                    if d[3] > 0 {
                        for k in 0..3 {
                            d[k] = (d[k] as f32 + (s.color[k] as f32 - d[k] as f32) * m).round() as u8;
                        }
                    }
                }
            }
        }
    }
}

/// Colour of a gradient (or plain colour) at a pixel.
pub fn shade_at(c1: [u8; 3], g: &Option<Gradient>, x: usize, y: usize) -> [u8; 3] {
    let Some(g) = g else { return c1 };
    let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
    let (dx, dy) = (g.b.0 - g.a.0, g.b.1 - g.a.1);
    let l2 = (dx * dx + dy * dy).max(1e-3);
    let t = if g.radial {
        (((px - g.a.0).powi(2) + (py - g.a.1).powi(2)) / l2).sqrt()
    } else {
        ((px - g.a.0) * dx + (py - g.a.1) * dy) / l2
    }
    .clamp(0.0, 1.0);
    [0, 1, 2].map(|k| (c1[k] as f32 + (g.c2[k] as f32 - c1[k] as f32) * t).round() as u8)
}

/// Gap lines become solid walls in the picture the Paint tools look at.
pub fn with_gaps(px: &[u8], w: u32, h: u32, gaps: &[VStroke]) -> Vec<u8> {
    let mut reference = px.to_vec();
    if gaps.is_empty() {
        return reference;
    }
    let mut mask = vec![0u8; (w * h) as usize];
    for g in gaps {
        let poly: Vec<(f32, f32)> = flatten(g).iter().map(|p| (p.0, p.1)).collect();
        raster::stroke_path(&mut mask, w, h, &poly, false, 1.5);
    }
    for (i, m) in mask.iter().enumerate() {
        if *m > 60 {
            reference[i * 4..i * 4 + 4].copy_from_slice(&[0, 0, 0, 255]);
        }
    }
    reference
}

/// Replay a Paint click on the layer's own pixels. Returns true when something changed.
pub fn render_fill(px: &mut [u8], w: u32, h: u32, s: &VStroke, gaps: &[VStroke]) -> bool {
    let (Some(f), Some(p)) = (s.fill, s.points.first()) else { return false };
    let reference = with_gaps(px, w, h, gaps);
    let mode = match f.mode {
        1 => raster::FillMode::PaintUnpainted,
        2 => raster::FillMode::Unpaint,
        _ => raster::FillMode::Paint,
    };
    let c1 = s.color;
    let grad = f.grad;
    let shade = move |x: usize, y: usize| shade_at(c1, &grad, x, y);
    raster::fill(px, &reference, w, h, p.x.floor() as i32, p.y.floor() as i32, &shade, s.opacity, f.tolerance, f.gap, mode).is_some()
}

/// Draw one more record (line or paint click) onto existing pixels.
pub fn draw_onto(px: &mut [u8], w: u32, h: u32, s: &VStroke, gaps: &[VStroke]) {
    if s.kind == StrokeKind::Fill {
        render_fill(px, w, h, s, gaps);
        return;
    }
    let mut mask = vec![0u8; (w * h) as usize];
    let r = stroke_mask(&mut mask, w, h, s);
    if !r.is_empty() {
        apply_inplace(px, &mask, w, r, s);
    }
}

pub fn gaps_of(strokes: &[VStroke]) -> Vec<VStroke> {
    strokes.iter().filter(|s| s.kind == StrokeKind::Gap).cloned().collect()
}

/// Rebuild a layer's pixels from its flattened base and its editable lines.
pub fn rerender(l: &mut Layer, w: u32, h: u32) {
    let px = render_pixels(l.base.as_ref(), &l.strokes, w, h);
    l.pixels = Some(Arc::new(px));
    l.version = new_version();
}

/// The picture a base and a list of lines make (safe to run on another thread).
pub fn render_pixels(base: Option<&Arc<Vec<u8>>>, strokes: &[VStroke], w: u32, h: u32) -> Vec<u8> {
    let n = (w * h) as usize;
    let mut px = match base {
        Some(b) if b.len() == n * 4 => (**b).clone(),
        _ => vec![0u8; n * 4],
    };
    let mut mask = vec![0u8; n];
    let gaps = gaps_of(strokes);
    for s in strokes.iter() {
        if s.kind == StrokeKind::Fill {
            render_fill(&mut px, w, h, s, &gaps);
            continue;
        }
        let r = stroke_mask(&mut mask, w, h, s);
        if r.is_empty() {
            continue;
        }
        apply_inplace(&mut px, &mask, w, r, s);
        for y in r.y0..r.y1 {
            let a = (y as u32 * w + r.x0 as u32) as usize;
            mask[a..a + r.w() as usize].iter_mut().for_each(|v| *v = 0);
        }
    }
    px
}

// ------------------------------------------------------------ geometry for the Contour Editor

/// Distance from (x, y) to the line's centre.
pub fn distance(s: &VStroke, x: f32, y: f32) -> f32 {
    let pts = flatten(s);
    if pts.len() == 1 {
        return dist((x, y), (pts[0].0, pts[0].1));
    }
    let mut best = f32::MAX;
    for k in 1..pts.len() {
        best = best.min(seg_dist((x, y), (pts[k - 1].0, pts[k - 1].1), (pts[k].0, pts[k].1)));
    }
    best
}

fn seg_dist(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l2 = dx * dx + dy * dy;
    let t = if l2 < 1e-6 { 0.0 } else { (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / l2).clamp(0.0, 1.0) };
    dist(p, (a.0 + dx * t, a.1 + dy * t))
}

/// Closest segment and position along it: (segment, t, distance).
pub fn nearest_on(s: &VStroke, x: f32, y: f32) -> Option<(usize, f32, f32)> {
    let mut best: Option<(usize, f32, f32)> = None;
    for i in 0..seg_count(s) {
        let c = seg_ctrl(s, i);
        let steps = 40;
        for k in 0..=steps {
            let t = k as f32 / steps as f32;
            let q = bez(&c, t);
            let d = dist(q, (x, y));
            if best.map(|b| d < b.2).unwrap_or(true) {
                best = Some((i, t, d));
            }
        }
    }
    best
}

/// Add a point on segment `i` at `t` without changing the curve's shape. Returns its index.
pub fn split(s: &mut VStroke, i: usize, t: f32) -> usize {
    let n = s.points.len();
    let c = seg_ctrl(s, i);
    let p01 = lerp(c[0], c[1], t);
    let p12 = lerp(c[1], c[2], t);
    let p23 = lerp(c[2], c[3], t);
    let p012 = lerp(p01, p12, t);
    let p123 = lerp(p12, p23, t);
    let m = lerp(p012, p123, t);
    let j = (i + 1) % n;
    let pa = s.points[i].p;
    let pb = s.points[j].p;
    let straight = s.points[i].hout == (0.0, 0.0) && s.points[j].hin == (0.0, 0.0);
    let np = VPoint {
        x: m.0,
        y: m.1,
        p: pa + (pb - pa) * t,
        hin: if straight { (0.0, 0.0) } else { (p012.0 - m.0, p012.1 - m.1) },
        hout: if straight { (0.0, 0.0) } else { (p123.0 - m.0, p123.1 - m.1) },
    };
    if !straight {
        s.points[i].hout = (p01.0 - c[0].0, p01.1 - c[0].1);
        s.points[j].hin = (p23.0 - c[3].0, p23.1 - c[3].1);
    }
    s.points.insert(i + 1, np);
    i + 1
}

/// Bend segment `i` so the curve at `t` moves by (dx, dy).
pub fn bend(s: &mut VStroke, i: usize, t: f32, dx: f32, dy: f32) {
    let n = s.points.len();
    let t = t.clamp(0.15, 0.85);
    let k = 1.0 / (3.0 * t * (1.0 - t));
    let j = (i + 1) % n;
    s.points[i].hout.0 += dx * k;
    s.points[i].hout.1 += dy * k;
    s.points[j].hin.0 += dx * k;
    s.points[j].hin.1 += dy * k;
}

fn rdp(pts: &[VPoint], tol: f32, keep: &mut Vec<bool>, a: usize, b: usize) {
    if b <= a + 1 {
        return;
    }
    let (pa, pb) = ((pts[a].x, pts[a].y), (pts[b].x, pts[b].y));
    let mut best = (0.0, a);
    for i in a + 1..b {
        let d = seg_dist((pts[i].x, pts[i].y), pa, pb);
        if d > best.0 {
            best = (d, i);
        }
    }
    if best.0 > tol {
        keep[best.1] = true;
        rdp(pts, tol, keep, a, best.1);
        rdp(pts, tol, keep, best.1, b);
    }
}

/// Smooth Selection: remove extra points and give the rest smooth curve handles.
pub fn smooth(s: &mut VStroke) {
    let n = s.points.len();
    if n < 2 {
        return;
    }
    if !s.closed && n > 3 {
        let mut keep = vec![false; n];
        keep[0] = true;
        keep[n - 1] = true;
        let tol = 1.2 + s.size * 0.04;
        rdp(&s.points, tol, &mut keep, 0, n - 1);
        s.points = s.points.iter().zip(keep.iter()).filter(|(_, k)| **k).map(|(p, _)| *p).collect();
    }
    let n = s.points.len();
    let src = s.points.clone();
    for i in 0..n {
        let prev = if i > 0 { src[i - 1] } else if s.closed { src[n - 1] } else { src[i] };
        let next = if i + 1 < n { src[i + 1] } else if s.closed { src[0] } else { src[i] };
        let tx = (next.x - prev.x) / 6.0;
        let ty = (next.y - prev.y) / 6.0;
        s.points[i].hout = if !s.closed && i + 1 == n { (0.0, 0.0) } else { (tx, ty) };
        s.points[i].hin = if !s.closed && i == 0 { (0.0, 0.0) } else { (-tx, -ty) };
    }
}

/// Remove points. Removing points from the middle of an open line splits it in two,
/// and the new ends get the chosen tip style. Returns the new list of lines.
pub fn delete_points(strokes: &[VStroke], sel: &[(Id, usize)], whole: &[Id], tip: Cap) -> Vec<VStroke> {
    let mut out = vec![];
    for s in strokes {
        let mine: Vec<usize> = sel.iter().filter(|(id, _)| *id == s.id).map(|(_, i)| *i).collect();
        if mine.is_empty() {
            if !whole.contains(&s.id) {
                out.push(s.clone());
            }
            continue;
        }
        let n = s.points.len();
        if s.closed {
            let pts: Vec<VPoint> = s.points.iter().enumerate().filter(|(i, _)| !mine.contains(i)).map(|(_, p)| *p).collect();
            if pts.len() >= 2 {
                let mut ns = s.clone();
                ns.closed = pts.len() >= 3;
                ns.points = pts;
                out.push(ns);
            }
            continue;
        }
        let mut run: Vec<VPoint> = vec![];
        let mut run_start = 0usize;
        let mut pieces: Vec<(Vec<VPoint>, usize, usize)> = vec![];
        for i in 0..n {
            if mine.contains(&i) {
                // a lone point inside the line is just removed and the line reconnects;
                // a removed run of points cuts the line in two
                let lone = i > 0 && i + 1 < n && !mine.contains(&(i - 1)) && !mine.contains(&(i + 1));
                if lone {
                    continue;
                }
                if !run.is_empty() {
                    pieces.push((std::mem::take(&mut run), run_start, i - 1));
                }
            } else {
                if run.is_empty() {
                    run_start = i;
                }
                run.push(s.points[i]);
            }
        }
        if !run.is_empty() {
            pieces.push((run, run_start, n - 1));
        }
        for (pts, a, b) in pieces {
            if pts.len() < 2 && n > 1 {
                continue;
            }
            let mut ns = s.clone();
            ns.id = new_id();
            ns.cap_start = if a == 0 { s.cap_start } else { tip };
            ns.cap_end = if b == n - 1 { s.cap_end } else { tip };
            let mut pts = pts;
            if let Some(f) = pts.first_mut() {
                if a != 0 {
                    f.hin = (0.0, 0.0);
                }
            }
            if let Some(l) = pts.last_mut() {
                if b != n - 1 {
                    l.hout = (0.0, 0.0);
                }
            }
            ns.points = pts;
            out.push(ns);
        }
    }
    out
}

/// Ellipse as four points with circle-like handles.
pub fn ellipse_points(a: (f32, f32), b: (f32, f32)) -> Vec<VPoint> {
    let cx = (a.0 + b.0) / 2.0;
    let cy = (a.1 + b.1) / 2.0;
    let rx = (b.0 - a.0).abs() / 2.0;
    let ry = (b.1 - a.1).abs() / 2.0;
    let k = 0.552_284_8;
    vec![
        VPoint { x: cx, y: cy - ry, p: 1.0, hin: (-rx * k, 0.0), hout: (rx * k, 0.0) },
        VPoint { x: cx + rx, y: cy, p: 1.0, hin: (0.0, -ry * k), hout: (0.0, ry * k) },
        VPoint { x: cx, y: cy + ry, p: 1.0, hin: (rx * k, 0.0), hout: (-rx * k, 0.0) },
        VPoint { x: cx - rx, y: cy, p: 1.0, hin: (0.0, ry * k), hout: (0.0, -ry * k) },
    ]
}

pub fn plain(x: f32, y: f32) -> VPoint {
    VPoint { x, y, p: 1.0, hin: (0.0, 0.0), hout: (0.0, 0.0) }
}
