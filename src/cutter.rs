//! Cutter tool: cut out part of a drawing with a lasso or a marquee (Alt: the other one) to move,
//! copy or delete it; Shift+Alt takes an area out of the cut; Easy Drag; and the Mouse Gesture:
//! a quick straight stroke over lines on a vector layer deletes the line segment(s) it crosses,
//! up to where they meet other lines (trimming overshoots). Tip Style decides the new ends.

use crate::app::*;
use crate::model::*;
use crate::raster::IRect;
use crate::ui::*;
use crate::vector;
use macroquad::prelude::*;

/// A Cutter press, waiting to become a cut, a deselection or a gesture.
#[derive(Clone, Debug)]
pub struct CutPress {
    pub start: Vec2,
    pub screen: Vec2,
    pub t0: f64,
    pub remove: bool,
    /// Shift: this area is added to the cut (while it hasn't been moved)
    pub add: bool,
    /// Ctrl: cut from all visible layers, not only the current one
    pub all: bool,
    pub lasso: bool,
    /// the cut being changed by Shift+Alt (its mask)
    pub prev: Option<(Vec<u8>, IRect)>,
    /// the outlines of that cut (they stay on screen around it)
    pub outlines: Vec<Vec<Vec2>>,
}

pub const TIP_STYLES: [&str; 3] = ["Bevel", "Flat", "Round"];

/// Mouse Gesture: shortest sweep (screen px), longest time (s), sideways drift allowed
/// (px, or this share of the sweep's length when larger).
pub const GESTURE_MIN_PX: f32 = 10.0;
pub const GESTURE_MAX_S: f64 = 1.5;
pub const GESTURE_DRIFT_PX: f32 = 12.0;
pub const GESTURE_DRIFT_FRAC: f32 = 0.15;

/// Points along a line with their place on it (segment index + t).
fn samples(s: &VStroke) -> Vec<(f32, f32, f32)> {
    let n = vector::seg_count(s);
    let mut out = vec![];
    for i in 0..n {
        let c = vector::seg_ctrl(s, i);
        for k in 0..24 {
            let t = k as f32 / 24.0;
            let p = vector::bez(&c, t);
            out.push((i as f32 + t, p.0, p.1));
        }
    }
    if let Some(c) = (n > 0).then(|| vector::seg_ctrl(s, n - 1)) {
        let p = vector::bez(&c, 1.0);
        out.push((n as f32, p.0, p.1));
    }
    out
}

/// Where segments a-b and c-d cross: (along a-b, along c-d), both 0..1.
fn cross(a: (f32, f32), b: (f32, f32), c: (f32, f32), d: (f32, f32)) -> Option<(f32, f32)> {
    let r = (b.0 - a.0, b.1 - a.1);
    let s = (d.0 - c.0, d.1 - c.1);
    let den = r.0 * s.1 - r.1 * s.0;
    if den.abs() < 1e-9 {
        return None;
    }
    let q = (c.0 - a.0, c.1 - a.1);
    let t = (q.0 * s.1 - q.1 * s.0) / den;
    let u = (q.0 * r.1 - q.1 * r.0) / den;
    ((0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)).then_some((t, u))
}

/// Places along line `s` where the segment a-b crosses it (with the distance from a, 0..1).
fn crossings_with_segment(sm: &[(f32, f32, f32)], a: (f32, f32), b: (f32, f32)) -> Vec<(f32, f32)> {
    let mut out = vec![];
    for k in 1..sm.len() {
        let (u0, x0, y0) = sm[k - 1];
        let (u1, x1, y1) = sm[k];
        if let Some((t, g)) = cross((x0, y0), (x1, y1), a, b) {
            out.push((u0 + (u1 - u0) * t, g));
        }
    }
    out
}

/// Places along `sm` where it meets the line `other`.
fn crossings_with_line(sm: &[(f32, f32, f32)], other: &[(f32, f32, f32)]) -> Vec<f32> {
    let mut out = vec![];
    for k in 1..other.len() {
        let a = (other[k - 1].1, other[k - 1].2);
        let b = (other[k].1, other[k].2);
        for (u, _) in crossings_with_segment(sm, a, b) {
            out.push(u);
        }
    }
    out
}

/// Split a point index position `u` (segment + t) into the line, returning the point index there.
fn point_at(s: &mut VStroke, u: f32) -> usize {
    let i = u.floor() as usize;
    let t = u - i as f32;
    if t < 0.02 {
        return i;
    }
    if t > 0.98 {
        return i + 1;
    }
    vector::split(s, i, t)
}

/// Remove the part of a line between `lo` and `hi`; what is left gets new tips.
pub fn cut_out(s: &VStroke, lo: f32, hi: f32, tip: Cap) -> Vec<VStroke> {
    let end = vector::seg_count(s) as f32;
    let mut w = s.clone();
    let mut out = vec![];
    let keep_after = hi < end - 0.02;
    let keep_before = lo > 0.02;
    // where the upper place is on the drawing (splitting can change the line's inner timing)
    let at = |s: &VStroke, u: f32| {
        let i = (u.floor() as usize).min(vector::seg_count(s).saturating_sub(1));
        vector::bez(&vector::seg_ctrl(s, i), u - i as f32)
    };
    let hi_pos = at(s, hi.min(end));
    // split at the lower place first, then find the upper place again on the split line
    let mut hi = hi;
    let k_lo = if keep_before {
        let before = w.points.len();
        let k = point_at(&mut w, lo);
        if w.points.len() > before {
            let n = vector::seg_count(&w);
            let mut best = (f32::MAX, hi + 1.0);
            for i in k..n {
                let c = vector::seg_ctrl(&w, i);
                for q in 0..=96 {
                    let t = q as f32 / 96.0;
                    let p = vector::bez(&c, t);
                    let d = (p.0 - hi_pos.0).powi(2) + (p.1 - hi_pos.1).powi(2);
                    if d < best.0 {
                        best = (d, i as f32 + t);
                    }
                }
            }
            hi = best.1;
        }
        k
    } else {
        0
    };
    let k_hi = if keep_after { point_at(&mut w, hi) } else { w.points.len() };
    if keep_before && k_lo >= 1 {
        let mut a = w.clone();
        a.points = w.points[..=k_lo].to_vec();
        a.cap_end = tip;
        out.push(a);
    }
    if keep_after && k_hi + 1 < w.points.len() {
        let mut b = w.clone();
        b.id = new_id();
        b.points = w.points[k_hi..].to_vec();
        b.cap_start = tip;
        out.push(b);
    }
    out
}

impl App {
    /// The Mouse Gesture: delete the line segment(s) a quick straight stroke from a to b crosses.
    /// Returns how many lines were cut.
    pub fn cut_gesture(&mut self, a: Vec2, b: Vec2) -> usize {
        if !self.active_is_vector() {
            return 0;
        }
        let strokes = (*self.layer_strokes()).clone();
        let lines: Vec<usize> = (0..strokes.len()).filter(|i| !matches!(strokes[*i].kind, StrokeKind::Fill | StrokeKind::Gap) && !strokes[*i].closed).collect();
        let sm: Vec<Vec<(f32, f32, f32)>> = strokes.iter().map(samples).collect();
        // lines the gesture crosses, nearest to where it started first
        let mut hits: Vec<(f32, usize, f32)> = vec![];
        for &i in &lines {
            for (u, g) in crossings_with_segment(&sm[i], (a.x, a.y), (b.x, b.y)) {
                hits.push((g, i, u));
            }
        }
        if hits.is_empty() {
            return 0;
        }
        hits.sort_by(|x, y| x.0.total_cmp(&y.0));
        if !self.props.cutter_multi {
            hits.truncate(1);
        }
        let d = (b - a).normalize_or_zero();
        let tip = match self.props.cutter_tip {
            0 => Cap::Bevel(-d.y, d.x),
            1 => Cap::Flat,
            _ => Cap::Round,
        };
        // what replaces each cut line
        let mut replace: Vec<(usize, Vec<VStroke>)> = vec![];
        for (_, i, u) in hits {
            if replace.iter().any(|r| r.0 == i) {
                continue;
            }
            let end = vector::seg_count(&strokes[i]) as f32;
            let mut lo = 0.0f32;
            let mut hi = end;
            for &j in &lines {
                if j == i {
                    continue;
                }
                for x in crossings_with_line(&sm[i], &sm[j]) {
                    if x < u - 1e-3 {
                        lo = lo.max(x);
                    } else if x > u + 1e-3 {
                        hi = hi.min(x);
                    }
                }
            }
            replace.push((i, cut_out(&strokes[i], lo, hi, tip)));
        }
        let n = replace.len();
        self.checkpoint();
        let mut v = vec![];
        for (i, s) in strokes.into_iter().enumerate() {
            match replace.iter().find(|r| r.0 == i) {
                Some((_, pieces)) => v.extend(pieces.iter().cloned()),
                None => v.push(s),
            }
        }
        self.set_layer_strokes(v);
        self.touch();
        self.say(format!("Cut {n} line segment{}", if n == 1 { "" } else { "s" }));
        n
    }

    /// Was this lasso a quick straight stroke (a gesture)?
    pub fn is_gesture(&self, cp: &CutPress, pts: &[(f32, f32)]) -> bool {
        if pts.len() < 2 {
            return false;
        }
        let a = self.view.to_screen(vec2(pts[0].0, pts[0].1));
        let b = self.view.to_screen(vec2(pts[pts.len() - 1].0, pts[pts.len() - 1].1));
        let len = a.distance(b);
        if len < GESTURE_MIN_PX || get_time() - cp.t0 > GESTURE_MAX_S {
            return false;
        }
        // a hand sweep wobbles: allow a little sideways drift, and it must not double back
        let d = (b - a) / len;
        let tol = GESTURE_DRIFT_PX.max(len * GESTURE_DRIFT_FRAC);
        let scr: Vec<Vec2> = pts.iter().map(|p| self.view.to_screen(vec2(p.0, p.1))).collect();
        let mut ahead = 0.0f32;
        scr.iter().all(|p| {
            let q = *p - a;
            let along = q.dot(d);
            ahead = ahead.max(along);
            (q.x * d.y - q.y * d.x).abs() < tol && along > ahead - tol && along > -tol && along < len + tol
        })
    }

    /// The end of a Cutter press: a gesture, a cut, or (Shift+Alt) part of the cut put back.
    pub fn finish_cut(&mut self, cp: CutPress, rect: Option<IRect>, poly: Option<Vec<(f32, f32)>>) {
        let (w, h) = (self.proj.width, self.proj.height);
        if let Some(p) = &poly {
            if cp.lasso && self.props.cutter_gesture && !cp.remove && !cp.add && !cp.all && self.active_is_vector() && self.is_gesture(&cp, p) {
                let (a, b) = (p[0], p[p.len() - 1]);
                if self.cut_gesture(vec2(a.0, a.1), vec2(b.0, b.1)) == 0 {
                    self.say("The gesture didn't cross a line");
                }
                return;
            }
        }
        let mut mask = vec![0u8; (w * h) as usize];
        let r = match (&rect, &poly) {
            (Some(r), _) => {
                let r = r.clamp(w, h);
                for y in r.y0..r.y1 {
                    for x in r.x0..r.x1 {
                        mask[(y as u32 * w + x as u32) as usize] = 255;
                    }
                }
                r
            }
            (None, Some(p)) if p.len() >= 3 => {
                let r = crate::raster::fill_polygon(&mut mask, w, h, p, 1.0).clamp(w, h);
                // Antialiasing (bitmap layers): soft edges; otherwise hard edges
                if !(self.props.cutter_aa && self.active_kind() == LayerKind::Bitmap) {
                    for v in mask.iter_mut() {
                        *v = if *v >= 128 { 255 } else { 0 };
                    }
                }
                r
            }
            _ => return,
        };
        if r.w() < 1 || r.h() < 1 {
            return;
        }
        // the outline of this cut (where lines on a vector layer get split)
        let edge: Vec<(f32, f32)> = match (&rect, &poly) {
            (Some(b), _) => vec![(b.x0 as f32, b.y0 as f32), (b.x1 as f32, b.y0 as f32), (b.x1 as f32, b.y1 as f32), (b.x0 as f32, b.y1 as f32)],
            (None, Some(p)) => p.clone(),
            _ => vec![],
        };
        if cp.remove {
            // Shift+Alt: this area goes back out of the cut
            let Some((mut pm, pr)) = cp.prev else {
                self.say("Nothing is cut out to take that area from");
                return;
            };
            for (a, b) in pm.iter_mut().zip(mask.iter()) {
                *a = ((*a as u16 * (255 - *b as u16)) / 255) as u8;
            }
            let keep = cp.outlines.clone();
            let mut rings: Vec<Vec<(f32, f32)>> = keep.iter().map(|o| o.iter().map(|p| (p.x, p.y)).collect()).collect();
            rings.push(edge.clone());
            self.lift_cut(&pm, pr, cp.all, &rings);
            if self.floating.is_some() {
                self.cut_outlines = keep;
                self.cut_outlines.push(edge.iter().map(|p| vec2(p.0, p.1)).collect());
            }
            return;
        }
        // the outline drawn stays on screen around the cut (Shift adds to the earlier ones)
        let mut outlines = if cp.add && cp.prev.is_some() { cp.outlines.clone() } else { vec![] };
        outlines.push(edge.iter().map(|p| vec2(p.0, p.1)).collect());
        let (mask, r) = match (cp.add, cp.prev) {
            // Shift: the new area joins the cut that is still in place
            (true, Some((mut pm, pr))) => {
                for (a, b) in pm.iter_mut().zip(mask.iter()) {
                    *a = (*a).max(*b);
                }
                let u = IRect::new(pr.x0.min(r.x0), pr.y0.min(r.y0), pr.x1.max(r.x1), pr.y1.max(r.y1));
                (pm, u)
            }
            _ => (mask, r),
        };
        let rings: Vec<Vec<(f32, f32)>> = outlines.iter().map(|o| o.iter().map(|p| (p.x, p.y)).collect()).collect();
        self.lift_cut(&mask, r, cp.all, &rings);
        self.cut_outlines = if self.floating.is_some() { outlines } else { vec![] };
    }

    /// A cut on a vector layer keeps the lines editable: each line is split where the lasso (or box)
    /// edge crosses it, and the pieces inside the cut area (`mask`) are lifted as lines. Returns false
    /// when the layer has no lines there, or has flattened artwork under the cut (pixels are cut then).
    fn cut_vector(&mut self, mask: &[u8], edges: &[Vec<(f32, f32)>]) -> bool {
        let (w, h) = (self.proj.width, self.proj.height);
        let Some(l) = self.panel().layer(self.layer) else { return false };
        if l.kind != LayerKind::Vector || l.strokes.is_empty() {
            return false;
        }
        let inside = |x: f32, y: f32| {
            let (xi, yi) = (x.floor() as i64, y.floor() as i64);
            xi >= 0 && yi >= 0 && xi < w as i64 && yi < h as i64 && mask[(yi as u32 * w + xi as u32) as usize] >= 128
        };
        // flattened artwork (a base picture) under the cut: that has to be cut as pixels
        if let Some(b) = &l.base {
            if (0..(w * h) as usize).any(|i| mask[i] >= 128 && b[i * 4 + 3] > 0) {
                return false;
            }
        }
        let before = l.strokes.clone();
        let strokes = (*l.strokes).clone();
        // every outline of the cut, closed (Shift adds outlines; all of them split the lines)
        let rings: Vec<Vec<(f32, f32)>> = edges.iter().map(|e| {
            let mut ring = e.clone();
            if let (Some(a), Some(b)) = (ring.first().copied(), ring.last().copied()) {
                if a != b {
                    ring.push(a);
                }
            }
            ring
        }).collect();
        let tip_of = |tip: u8, a: (f32, f32), b: (f32, f32)| {
            let d = vec2(b.0 - a.0, b.1 - a.1).normalize_or_zero();
            match tip {
                0 => Cap::Bevel(-d.y, d.x),
                1 => Cap::Flat,
                _ => Cap::Round,
            }
        };
        let tip = self.props.cutter_tip;
        let mut out: Vec<VStroke> = vec![];
        let mut picked: Vec<Id> = vec![];
        for s in strokes {
            let line = !matches!(s.kind, StrokeKind::Fill | StrokeKind::Gap) && !s.closed;
            if !line {
                // paint areas and closed shapes go with the cut when they lie wholly inside it
                let pts = vector::flatten(&s);
                if !pts.is_empty() && pts.iter().all(|p| inside(p.0, p.1)) {
                    picked.push(s.id);
                }
                out.push(s);
                continue;
            }
            let sm = samples(&s);
            // where the cut's edge crosses this line, with the edge's direction there
            let mut hits: Vec<(f32, (f32, f32), Cap)> = vec![];
            for ring in &rings {
                for k in 1..ring.len() {
                    for (u, _) in crossings_with_segment(&sm, ring[k - 1], ring[k]) {
                        let i = u.floor() as usize;
                        let c = vector::seg_ctrl(&s, i.min(vector::seg_count(&s).saturating_sub(1)));
                        let p = vector::bez(&c, u - i as f32);
                        hits.push((u, p, tip_of(tip, ring[k - 1], ring[k])));
                    }
                }
            }
            let cuts: Vec<(usize, f32)> = hits.iter().map(|(u, _, _)| (u.floor() as usize, u - u.floor())).collect();
            let pieces = if cuts.is_empty() { vec![s.clone()] } else { crate::pencil::cut_at(&s, &cuts) };
            let near_cap = |q: (f32, f32)| hits.iter().find(|(_, p, _)| (p.0 - q.0).powi(2) + (p.1 - q.1).powi(2) < 2.0).map(|h| h.2);
            for mut piece in pieces {
                if let Some(c) = piece.points.first().and_then(|p| near_cap((p.x, p.y))) {
                    piece.cap_start = c;
                }
                if let Some(c) = piece.points.last().and_then(|p| near_cap((p.x, p.y))) {
                    piece.cap_end = c;
                }
                // is the piece inside the cut? look at the middle of it
                let fl: Vec<(f32, f32)> = samples(&piece).iter().map(|q| (q.1, q.2)).collect();
                if let Some(m) = fl.get(fl.len() / 2) {
                    if inside(m.0, m.1) {
                        picked.push(piece.id);
                    }
                }
                out.push(piece);
            }
        }
        if picked.is_empty() {
            self.say("Nothing to cut there on this layer");
            return true;
        }
        self.checkpoint();
        self.set_layer_strokes(out);
        self.lift_strokes(&picked, false);
        // put back unmoved, the split lines join up again (see commit_floating)
        let ids: Vec<Id> = self.floating.as_ref().map(|f| f.strokes.iter().map(|x| x.1.id).collect()).unwrap_or_default();
        self.cut_restore = Some((self.sel, self.layer, before, ids));
        self.touch();
        true
    }

    /// Lift a cut from the current layer (or, with Ctrl, every visible layer) and remember its mask.
    fn lift_cut(&mut self, mask: &[u8], r: IRect, all: bool, edge: &[Vec<(f32, f32)>]) {
        if !all && self.cut_vector(mask, edge) {
            if self.floating.is_some() {
                self.cut_mask = Some((mask.to_vec(), r));
            }
            return;
        }
        if all {
            self.lift_visible(mask, r);
        } else {
            self.lift(mask, r);
        }
        if self.floating.is_some() {
            self.cut_mask = Some((mask.to_vec(), r));
        }
    }

    /// Cutter options in Tool Properties. Returns where the next row starts.
    pub fn cutter_options(&mut self, ui: &mut Ui, r: Rect, y0: f32) -> f32 {
        let mut y = y0;
        let cx = r.x + 110.0;
        let label = |ui: &mut Ui, t: &str, y: f32, on: bool| ui.text(t, r.x, y + 15.0, 12.0, if on { C_DIM } else { Color::new(0.42, 0.42, 0.42, 1.0) });
        let grey = Color::new(0.45, 0.45, 0.45, 1.0);
        let off_button = |ui: &mut Ui, key: &str, br: Rect, name: &str| {
            draw_rectangle(br.x, br.y, br.w, br.h, Color::new(0.2, 0.2, 0.2, 1.0));
            draw_rectangle_lines(br.x, br.y, br.w, br.h, 1.0, C_BORDER);
            let tw = ui.measure(name, 12.0);
            ui.text(name, br.x + (br.w - tw) / 2.0, br.y + 14.5, 12.0, grey);
            ui.rects.insert(key.to_string(), br);
        };
        label(ui, "Selection Mode", y, true);
        let mut x = cx;
        for (k, name, marquee) in [("cp_lasso", "Lasso", false), ("cp_marquee", "Marquee", true)] {
            let w = ui.measure(name, 12.0) + 20.0;
            if ui.button(k, Rect::new(x, y + 2.0, w, 20.0), name, self.props.cutter_marquee == marquee) {
                self.props.cutter_marquee = marquee;
            }
            x += w + 3.0;
        }
        y += 28.0;
        let mut v = self.props.easy_drag;
        if ui.checkbox("cp_easy", Rect::new(r.x, y + 2.0, r.w, 20.0), "Easy Drag (drag from anywhere inside the box)", &mut v) {
            self.props.easy_drag = v;
        }
        y += 24.0;
        // Use Mouse Gesture (vector layers, Lasso mode)
        let vector = self.active_is_vector();
        let mut v = self.props.cutter_gesture;
        if ui.checkbox("cp_gesture", Rect::new(r.x, y + 2.0, r.w, 20.0), "Use Mouse Gesture", &mut v) {
            self.props.cutter_gesture = v;
        }
        y += 24.0;
        let gesture_on = self.props.cutter_gesture && !self.props.cutter_marquee;
        let mut x = r.x + 18.0;
        for (k, name, multi) in [("cp_single", "Single Line", false), ("cp_multi", "Multiple Lines", true)] {
            let w = ui.measure(name, 12.0) + 20.0;
            let br = Rect::new(x, y + 2.0, w, 20.0);
            if gesture_on {
                if ui.button(k, br, name, self.props.cutter_multi == multi) {
                    self.props.cutter_multi = multi;
                }
            } else {
                off_button(ui, k, br, name);
            }
            x += w + 3.0;
        }
        y += 28.0;
        if !vector {
            ui.text("Gestures only cut separate lines on vector layers.", r.x + 18.0, y + 10.0, 11.0, grey);
            y += 16.0;
        }
        label(ui, "Tip Style", y, true);
        let mut x = cx;
        for (i, name) in TIP_STYLES.iter().enumerate() {
            let w = ui.measure(name, 12.0) + 20.0;
            if ui.button(&format!("cp_tip_{}", name.to_lowercase()), Rect::new(x, y + 2.0, w, 20.0), name, self.props.cutter_tip as usize == i) {
                self.props.cutter_tip = i as u8;
            }
            x += w + 3.0;
        }
        y += 28.0;
        // Antialiasing: bitmap layers only
        let bitmap = self.active_kind() == LayerKind::Bitmap;
        if bitmap {
            let mut v = self.props.cutter_aa;
            if ui.checkbox("cp_aa", Rect::new(r.x, y + 2.0, r.w, 20.0), "Antialiasing (smooth edges of the cut)", &mut v) {
                self.props.cutter_aa = v;
            }
        } else {
            let b = Rect::new(r.x, y + 2.0 + 3.5, 13.0, 13.0);
            draw_rectangle_lines(b.x, b.y, b.w, b.h, 1.0, C_BORDER);
            ui.text("Antialiasing (bitmap layers only)", r.x + 18.0, y + 17.0, 13.0, grey);
            ui.rects.insert("cp_aa".into(), Rect::new(r.x, y + 2.0, r.w, 20.0));
        }
        y += 28.0;
        // Operations
        draw_line(r.x, y, r.x + r.w, y, 1.0, C_BORDER);
        ui.text_bold("Operations", r.x, y + 17.0, 13.0, WHITE);
        y += 24.0;
        let has = self.floating.is_some();
        let mut x = r.x;
        for (k, name) in [("cp_flip_h", "Flip Horizontal"), ("cp_flip_v", "Flip Vertical"), ("cp_rot_cw", "Rotate 90 CW"), ("cp_rot_ccw", "Rotate 90 CCW")] {
            let w = ui.measure(name, 12.0) + 16.0;
            if x + w > r.x + r.w {
                x = r.x;
                y += 24.0;
            }
            let br = Rect::new(x, y + 2.0, w, 20.0);
            if has {
                if ui.button(k, br, name, false) {
                    match k {
                        "cp_flip_h" => self.sel_flip(true),
                        "cp_flip_v" => self.sel_flip(false),
                        "cp_rot_cw" => self.sel_rotate90(true),
                        _ => self.sel_rotate90(false),
                    }
                }
            } else {
                off_button(ui, k, br, name);
            }
            x += w + 3.0;
        }
        y += 30.0;
        if has {
            let mut x = r.x;
            let mut act = None;
            for (k, name, a) in [("pb_apply", "Apply", 0), ("pb_cancel", "Cancel", 1), ("pb_delsel", "Delete", 2)] {
                let w = ui.measure(name, 12.0) + 18.0;
                if ui.button(k, Rect::new(x, y + 2.0, w, 20.0), name, false) {
                    act = Some(a);
                }
                x += w + 3.0;
            }
            match act {
                Some(0) => self.commit_floating(),
                Some(1) => {
                    if let Some(f) = &mut self.floating {
                        f.m = f.orig_m;
                    }
                    self.commit_floating();
                }
                Some(2) => self.run(crate::commands::Cmd::Delete),
                _ => {}
            }
            y += 28.0;
        }
        y
    }
}
