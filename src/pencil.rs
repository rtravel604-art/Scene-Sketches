//! The Pencil tool: simple contour lines defined by a centre line and a thickness.
//!
//! - Pencil settings: maximum / minimum size, centerline and contour smoothing, the start, end
//!   and join shape, maximum / minimum opacity, size and opacity dynamics (pressure, tilt, speed,
//!   tapers, fade), and the drawing options (Draw Behind, Auto Fill, Trim Extra Lines, Align
//!   Handles After Trim, Auto Flatten, Auto-Close Gap, Snapping).
//! - Pencil presets: the list in Tool Properties, made, deleted, renamed, imported and exported.
//! - How a pencil line is turned into pixels (`pen_mask`), live while drawing and when done.
//! - What happens when a line is finished (`finish_pencil`).

use crate::app::*;
use crate::model::*;
use crate::raster::{self, IRect, Tip};
use crate::vector;
use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------- settings and presets

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PencilPreset {
    pub name: String,
    pub size: f32,
    pub opacity: f32,
    pub center: f32,
    pub contour: f32,
    pub flat_start: bool,
    pub flat_end: bool,
    pub join: Join,
    pub size_dyn: Dynamics,
    pub op_dyn: Dynamics,
    pub texture: u8,
    pub texture_scale: f32,
    pub texture_strength: f32,
}

impl PencilPreset {
    fn basic(name: &str, size: f32, pressure: bool) -> PencilPreset {
        PencilPreset {
            name: name.into(),
            size,
            opacity: 1.0,
            center: CENTER_DEFAULT,
            contour: CONTOUR_DEFAULT,
            flat_start: false,
            flat_end: false,
            join: Join::Round,
            size_dyn: Dynamics::new(if pressure { MIN_SIZE_DEFAULT } else { 1.0 }, pressure),
            op_dyn: Dynamics::new(1.0, false),
            texture: 0,
            texture_scale: 1.0,
            texture_strength: 0.65,
        }
    }
}

/// Centerline Smoothing of the default presets (picture-23 shows 5).
pub const CENTER_DEFAULT: f32 = 5.0;
/// Contour Smoothing of the default presets (picture-30 shows 5).
pub const CONTOUR_DEFAULT: f32 = 5.0;
/// Minimum Size of the pressure presets, as a part of the maximum (picture-30 shows 20 %).
pub const MIN_SIZE_DEFAULT: f32 = 0.20;
/// Gaps the Auto-Close Gap option closes: up to the line's size plus this many pixels (estimated).
pub const AUTO_GAP_EXTRA: f32 = 6.0;
/// A line whose ends come this close (plus its size) counts as a closed shape (estimated).
pub const CLOSE_ENDS_EXTRA: f32 = 6.0;
/// Mitre corners longer than this many times the half width become bevels (estimated).
pub const MITRE_LIMIT: f32 = 4.0;
/// Corners sharper than this turn (degrees) keep a corner instead of a smooth curve (estimated).
pub const CORNER_DEG: f32 = 50.0;

/// The presets a new install starts with (picture-23: Pencil 1/2/3, Fixed Thickness 2 and 10).
pub fn default_presets() -> Vec<PencilPreset> {
    vec![
        PencilPreset::basic("Pencil 1", 5.0, true),
        PencilPreset::basic("Pencil 2", 10.0, true),
        PencilPreset::basic("Pencil 3", 20.0, true),
        PencilPreset::basic("Fixed Thickness", 2.0, false),
        PencilPreset::basic("Fixed Thickness", 10.0, false),
    ]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PresetView {
    Small,
    Large,
    Stroke,
}

/// Menu and pop-up actions of the pencil settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PencilAct {
    StartCap(bool),
    EndCap(bool),
    Join(Join),
    NewPreset,
    DeletePreset,
    RenamePreset,
    ImportPresets,
    ExportPresets,
    View(PresetView),
    SnapGuides,
    NewTexture,
    DeleteTexture,
    RenameTexture,
    DefaultTextures,
}

pub struct PencilSettings {
    /// Centerline Smoothing (0..100) and Contour Smoothing (0..100)
    pub center: f32,
    pub contour: f32,
    pub max_opacity: f32,
    pub flat_start: bool,
    pub flat_end: bool,
    pub join: Join,
    pub size_dyn: Dynamics,
    pub op_dyn: Dynamics,
    pub draw_behind: bool,
    pub auto_fill: bool,
    pub trim: bool,
    pub align: bool,
    pub auto_flatten: bool,
    pub auto_gap: bool,
    pub snapping: bool,
    pub snap_guides: bool,
    pub presets: Vec<PencilPreset>,
    /// the preset picked last (None after it was changed or deleted)
    pub preset: Option<usize>,
    pub view: PresetView,
    pub presets_open: bool,
    /// Pencil Properties dialog: 0 Size and Smoothness, 1 Texture
    pub tab: u8,
    /// the Size Properties (false) or Opacity Properties (true) pop-up
    pub popup: Option<bool>,
    /// names shown for the built-in textures (they can be renamed)
    pub tex_names: Vec<String>,
    /// presets and textures are saved for the next start (normal runs only)
    pub persist: bool,
}

impl PencilSettings {
    pub fn new(persist: bool) -> PencilSettings {
        let presets = if persist { load_presets().unwrap_or_else(default_presets) } else { default_presets() };
        let mut tex_names: Vec<String> = raster::TEXTURE_NAMES.iter().map(|s| s.to_string()).collect();
        if persist {
            load_texture_palette(&mut tex_names);
        }
        PencilSettings {
            center: CENTER_DEFAULT,
            contour: CONTOUR_DEFAULT,
            max_opacity: 1.0,
            flat_start: false,
            flat_end: false,
            join: Join::Round,
            size_dyn: Dynamics::new(MIN_SIZE_DEFAULT, true),
            op_dyn: Dynamics::new(1.0, false),
            draw_behind: false,
            auto_fill: false,
            trim: false,
            align: false,
            auto_flatten: false,
            auto_gap: false,
            snapping: false,
            snap_guides: true,
            presets,
            preset: Some(0),
            view: PresetView::Large,
            presets_open: true,
            tab: 0,
            popup: None,
            tex_names,
            persist,
        }
    }
    pub fn pen(&self) -> PenDyn {
        PenDyn { size: self.size_dyn, opacity: self.op_dyn, contour: self.contour }
    }
    /// Every texture in the palette: (index used by lines, name).
    pub fn textures(&self) -> Vec<(u8, String)> {
        let mut v: Vec<(u8, String)> = self.tex_names.iter().enumerate().map(|(i, n)| (i as u8, n.clone())).collect();
        if let Ok(c) = raster::CUSTOM_TEX.read() {
            for (i, t) in c.iter().enumerate() {
                v.push((raster::BUILTIN_TEXTURES + i as u8, t.name.clone()));
            }
        }
        v
    }
}

fn presets_path() -> std::path::PathBuf {
    crate::io::app_dir().join("pencil_presets.json")
}
fn load_presets() -> Option<Vec<PencilPreset>> {
    let s = std::fs::read_to_string(presets_path()).ok()?;
    serde_json::from_str(&s).ok()
}
fn textures_dir() -> std::path::PathBuf {
    crate::io::app_dir().join("pencil_textures")
}

#[derive(Serialize, Deserialize)]
struct PaletteFile {
    builtin: Vec<String>,
    custom: Vec<String>,
}

fn load_texture_palette(names: &mut Vec<String>) {
    let dir = textures_dir();
    let Ok(s) = std::fs::read_to_string(dir.join("palette.json")) else { return };
    let Ok(p) = serde_json::from_str::<PaletteFile>(&s) else { return };
    for (i, n) in p.builtin.into_iter().enumerate().take(names.len()) {
        names[i] = n;
    }
    let mut out = vec![];
    for (i, n) in p.custom.into_iter().enumerate() {
        if let Ok(bytes) = std::fs::read(dir.join(format!("texture_{i}.png"))) {
            if let Ok(img) = macroquad::prelude::Image::from_file_with_format(&bytes, None) {
                out.push(tex_from_image(n, &img));
            }
        }
    }
    if let Ok(mut c) = raster::CUSTOM_TEX.write() {
        *c = out;
    }
}

fn tex_from_image(name: String, img: &macroquad::prelude::Image) -> raster::CustomTex {
    let (w, h) = (img.width as u32, img.height as u32);
    let opaque = img.bytes.chunks_exact(4).all(|c| c[3] == 255);
    // a picture without transparency: dark parts become the texture
    let alpha = img.bytes.chunks_exact(4).map(|c| if opaque { 255 - ((c[0] as u32 + c[1] as u32 + c[2] as u32) / 3) as u8 } else { c[3] }).collect();
    raster::CustomTex { name, w, h, alpha }
}

// ---------------------------------------------------------------- the line's look

/// Speed (pixels per second) at which a line with this sensitivity reaches the minimum.
pub fn speed_full(d: &Dynamics) -> f32 {
    4000.0 - 3700.0 * d.speed_sens.clamp(0.0, 1.0)
}

/// A property's value along a line, as a part (0..1) of its maximum. `total` is the line's
/// length when it is finished (end tapers and % tapers need it).
pub fn factor(d: &Dynamics, p: f32, v: f32, arc: f32, total: Option<f32>) -> f32 {
    let mut k = 1.0;
    if d.pressure {
        let p = p.clamp(0.0, 1.0);
        k *= if d.pressure_inv { 1.0 - p } else { p };
    }
    // tilt: this pen input doesn't report tilt, so the pen counts as upright (no change)
    if d.speed {
        let s = (v / speed_full(d)).clamp(0.0, 1.0);
        k *= if d.speed_inv { s } else { 1.0 - s };
    }
    let mn = d.min.clamp(0.0, 1.0);
    let mut val = mn + (1.0 - mn) * k;
    let len_of = |l: f32| if d.taper_pct { total.map(|t| t * l.clamp(0.0, 100.0) / 100.0) } else { Some(l) };
    if d.start_taper {
        if let Some(l) = len_of(d.start_len) {
            if l > 0.0 {
                val *= (arc / l).clamp(0.0, 1.0);
            }
        }
    }
    if d.end_taper {
        if let (Some(t), Some(l)) = (total, len_of(d.end_len)) {
            if l > 0.0 {
                val *= ((t - arc) / l).clamp(0.0, 1.0);
            }
        }
    }
    if d.fade && d.fade_len > 0.0 {
        val *= (1.0 - arc / d.fade_len).clamp(0.0, 1.0);
    }
    val
}

/// The line as a dense list of (x, y, pressure, speed).
pub fn flatten_sv(s: &VStroke) -> Vec<(f32, f32, f32, f32)> {
    let n = s.points.len();
    let sp = |i: usize| s.speeds.get(i).copied().unwrap_or(0.0);
    let mut out = vec![];
    if n == 0 {
        return out;
    }
    if n == 1 {
        let p = s.points[0];
        return vec![(p.x, p.y, p.p, sp(0))];
    }
    for i in 0..vector::seg_count(s) {
        let j = (i + 1) % n;
        let (a, b) = (s.points[i], s.points[j]);
        let c = vector::seg_ctrl(s, i);
        if a.hout == (0.0, 0.0) && b.hin == (0.0, 0.0) {
            out.push((a.x, a.y, a.p, sp(i)));
        } else {
            let d = |u: (f32, f32), v: (f32, f32)| ((u.0 - v.0).powi(2) + (u.1 - v.1).powi(2)).sqrt();
            let est = d(c[0], c[1]) + d(c[1], c[2]) + d(c[2], c[3]);
            let steps = (est / 2.0).ceil().clamp(2.0, 300.0) as usize;
            for k in 0..steps {
                let t = k as f32 / steps as f32;
                let q = vector::bez(&c, t);
                out.push((q.0, q.1, a.p + (b.p - a.p) * t, sp(i) + (sp(j) - sp(i)) * t));
            }
        }
    }
    let li = if s.closed { 0 } else { n - 1 };
    let last = s.points[li];
    out.push((last.x, last.y, last.p, sp(li)));
    out
}

/// Contour Smoothing: evens out how the thickness and opacity change along the line.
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

/// Coverage of a pencil line in `mask` (`done`: the line is finished, so end tapers show).
pub fn pen_mask(mask: &mut [u8], w: u32, h: u32, s: &VStroke, done: bool) -> IRect {
    let Some(pen) = s.pen else { return IRect::EMPTY };
    let mut pts = flatten_sv(s);
    if pts.is_empty() {
        return IRect::EMPTY;
    }
    smooth_profile(&mut pts, pen.contour);
    let mut total = 0.0;
    for k in 1..pts.len() {
        total += ((pts[k].0 - pts[k - 1].0).powi(2) + (pts[k].1 - pts[k - 1].1).powi(2)).sqrt();
    }
    let tot = if done { Some(total) } else { None };
    let half = s.size / 2.0;
    let r_of = |p: f32, v: f32, arc: f32| half * factor(&pen.size, p, v, arc, tot);
    let a_of = |p: f32, v: f32, arc: f32| factor(&pen.opacity, p, v, arc, tot).clamp(0.0, 1.0);
    let (tex, ts, tst) = (s.texture, s.texture_scale, s.texture_strength);
    let textured = tex > 0;
    let mut rect = IRect::EMPTY;
    let p0 = pts[0];
    let dir0 = if pts.len() >= 2 {
        let (dx, dy) = (pts[1].0 - p0.0, pts[1].1 - p0.1);
        let l = (dx * dx + dy * dy).sqrt();
        if l > 1e-4 { (dx / l, dy / l) } else { (1.0, 0.0) }
    } else {
        (1.0, 0.0)
    };
    let r0 = r_of(p0.2, p0.3, 0.0);
    if r0 >= 0.25 {
        let ad = if textured { Some((0.0, dir0.0, dir0.1)) } else { None };
        rect = rect.union(&raster::dab_tex(mask, w, h, p0.0, p0.1, r0.max(0.5), a_of(p0.2, p0.3, 0.0), Tip::Pencil, 0.0, tex, ts, tst, ad));
    }
    let mut carry = 0.0f32;
    let mut arc_s = 0.0f32;
    for k in 1..pts.len() {
        let (ax, ay, ap, av) = pts[k - 1];
        let (bx, by, bp, bv) = pts[k];
        let (dx, dy) = (bx - ax, by - ay);
        let len = (dx * dx + dy * dy).sqrt();
        if len < 0.01 {
            continue;
        }
        let (ux, uy) = (dx / len, dy / len);
        let mut t = carry;
        while t <= len {
            let kk = t / len;
            let (pr, vv, arc) = (ap + (bp - ap) * kk, av + (bv - av) * kk, arc_s + t);
            let r = r_of(pr, vv, arc);
            if r >= 0.25 {
                let ad = if textured { Some((arc, ux, uy)) } else { None };
                rect = rect.union(&raster::dab_tex(mask, w, h, ax + ux * t, ay + uy * t, r.max(0.5), a_of(pr, vv, arc), Tip::Pencil, 0.0, tex, ts, tst, ad));
            }
            t += (r * 0.3).max(0.35);
        }
        carry = t - len;
        arc_s += len;
    }
    let p3: Vec<(f32, f32, f32)> = pts.iter().map(|p| (p.0, p.1, p.2)).collect();
    let rr = |_p: f32| half + 2.0;
    vector::cut_caps(mask, w, h, s, &p3, &rr);
    if s.join != Join::Round {
        rect = rect.union(&add_joins(mask, w, h, s));
    }
    rect.clamp(w, h)
}

/// Mitre and Bevel corners where the line turns sharply (Round needs nothing: the round tip
/// already makes round corners).
pub fn add_joins(mask: &mut [u8], w: u32, h: u32, s: &VStroke) -> IRect {
    let n = s.points.len();
    let mut rect = IRect::EMPTY;
    if n < 3 || s.join == Join::Round {
        return rect;
    }
    let half = s.size / 2.0;
    let range: Vec<usize> = if s.closed { (0..n).collect() } else { (1..n - 1).collect() };
    let mut arc = 0.0;
    for i in range {
        let v = s.points[i];
        let prev = s.points[(i + n - 1) % n];
        let next = s.points[(i + 1) % n];
        if i > 0 {
            arc += ((v.x - prev.x).powi(2) + (v.y - prev.y).powi(2)).sqrt();
        }
        let d1 = if v.hin != (0.0, 0.0) { (-v.hin.0, -v.hin.1) } else { (v.x - prev.x, v.y - prev.y) };
        let d2 = if v.hout != (0.0, 0.0) { v.hout } else { (next.x - v.x, next.y - v.y) };
        let (l1, l2) = ((d1.0 * d1.0 + d1.1 * d1.1).sqrt(), (d2.0 * d2.0 + d2.1 * d2.1).sqrt());
        if l1 < 1e-3 || l2 < 1e-3 {
            continue;
        }
        let (d1, d2) = ((d1.0 / l1, d1.1 / l1), (d2.0 / l2, d2.1 / l2));
        let cos_t = d1.0 * d2.0 + d1.1 * d2.1;
        if cos_t > (15.0f32).to_radians().cos() {
            continue;
        }
        let cross = d1.0 * d2.1 - d1.1 * d2.0;
        let sg = if cross > 0.0 { -1.0 } else { 1.0 };
        let n1 = (-d1.1 * sg, d1.0 * sg);
        let n2 = (-d2.1 * sg, d2.0 * sg);
        let (bx, by) = (n1.0 + n2.0, n1.1 + n2.1);
        let bl = (bx * bx + by * by).sqrt();
        let half_cos = ((1.0 + cos_t) / 2.0).max(0.0).sqrt();
        let r = half * s.pen.map(|p| factor(&p.size, v.p, s.speeds.get(i).copied().unwrap_or(0.0), arc, None)).unwrap_or(1.0);
        if r < 0.5 {
            continue;
        }
        let alpha = s.pen.map(|p| factor(&p.opacity, v.p, 0.0, arc, None)).unwrap_or(1.0);
        let mitre_ok = s.join == Join::Mitre && bl > 1e-3 && half_cos > 1.0 / MITRE_LIMIT;
        if mitre_ok {
            let b = (bx / bl, by / bl);
            let m = r / half_cos;
            let poly = [(v.x + n1.0 * r, v.y + n1.1 * r), (v.x + b.0 * m, v.y + b.1 * m), (v.x + n2.0 * r, v.y + n2.1 * r), (v.x, v.y)];
            rect = rect.union(&raster::fill_polygon(mask, w, h, &poly, alpha));
        } else {
            // bevel: cut the round outside of the corner along the line joining the outer edges
            let b = if bl > 1e-3 { (bx / bl, by / bl) } else { (-d1.0 * -1.0, -d1.1 * -1.0) };
            let cut = r * half_cos;
            let rr = r + 2.0;
            let x0 = ((v.x - rr).floor() as i32).max(0);
            let x1 = ((v.x + rr).ceil() as i32).min(w as i32);
            let y0 = ((v.y - rr).floor() as i32).max(0);
            let y1 = ((v.y + rr).ceil() as i32).min(h as i32);
            for y in y0..y1 {
                for x in x0..x1 {
                    let (px, py) = (x as f32 + 0.5 - v.x, y as f32 + 0.5 - v.y);
                    let d = px * b.0 + py * b.1 - cut;
                    if d > -0.5 {
                        let k = (y as u32 * w + x as u32) as usize;
                        let keep = (0.5 - d).clamp(0.0, 1.0);
                        mask[k] = (mask[k] as f32 * keep) as u8;
                    }
                }
            }
        }
    }
    rect
}

impl VStroke {
    /// A new line from the Pencil tool gets the pencil's look (size and opacity behaviour,
    /// tips, corners, maximum opacity).
    pub fn with_pencil(mut self, app: &App) -> VStroke {
        if self.kind == StrokeKind::Pencil && app.tool == Tool::Pencil {
            let p = &app.pencil;
            self.pen = Some(p.pen());
            self.opacity = p.max_opacity;
            self.cap_start = if p.flat_start { Cap::Flat } else { Cap::Round };
            self.cap_end = if p.flat_end { Cap::Flat } else { Cap::Round };
            self.join = p.join;
            self.pressure_size = p.size_dyn.pressure;
            self.pressure_opacity = p.op_dyn.pressure;
        }
        self
    }
}

// ---------------------------------------------------------------- finishing a line

/// What Auto Flatten does: nothing, cut crossing pencil lines apart, or merge into the artwork.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Flatten {
    Off,
    CutPencil,
    Merge,
}

fn seg_hit(a: (f32, f32), b: (f32, f32), c: (f32, f32), d: (f32, f32)) -> Option<(f32, f32)> {
    let r = (b.0 - a.0, b.1 - a.1);
    let s = (d.0 - c.0, d.1 - c.1);
    let den = r.0 * s.1 - r.1 * s.0;
    if den.abs() < 1e-9 {
        return None;
    }
    let q = (c.0 - a.0, c.1 - a.1);
    let t = (q.0 * s.1 - q.1 * s.0) / den;
    let u = (q.0 * r.1 - q.1 * r.0) / den;
    if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u) { Some((t, u)) } else { None }
}

/// Where a drawn line crosses itself near its two ends: (segment near the start, t, segment
/// near the end, u). The loop between is the closed shape.
pub fn find_loop(pts: &[VPoint]) -> Option<(usize, f32, usize, f32)> {
    let n = pts.len();
    if n < 4 {
        return None;
    }
    let mut arcs = vec![0.0f32; n];
    for i in 1..n {
        arcs[i] = arcs[i - 1] + ((pts[i].x - pts[i - 1].x).powi(2) + (pts[i].y - pts[i - 1].y).powi(2)).sqrt();
    }
    let total = arcs[n - 1];
    if total < 10.0 {
        return None;
    }
    let mut best: Option<(usize, f32, usize, f32)> = None;
    for i in 0..n - 1 {
        if arcs[i] > total * 0.35 {
            break;
        }
        for j in (i + 2..n - 1).rev() {
            if arcs[j + 1] < total * 0.65 {
                break;
            }
            let p = |k: usize| (pts[k].x, pts[k].y);
            if let Some((t, u)) = seg_hit(p(i), p(i + 1), p(j), p(j + 1)) {
                // the first crossing from the start, with the last one from the end
                if best.map(|b| j > b.2).unwrap_or(true) {
                    best = Some((i, t, j, u));
                }
            }
        }
        if best.is_some() {
            break;
        }
    }
    best
}

/// Centerline Smoothing: fewer points (more smoothing) give a smoother but less faithful line.
/// Sharp corners keep a corner (so the Join style shows there).
pub fn simplify(s: &mut VStroke, center: f32) {
    let n = s.points.len();
    if n < 3 {
        return;
    }
    let tol = 0.25 + center.clamp(0.0, 100.0) * 0.06;
    let mut keep = vec![false; n];
    keep[0] = true;
    keep[n - 1] = true;
    rdp(&s.points, tol, &mut keep, 0, n - 1);
    let speeds = s.speeds.clone();
    let mut np = vec![];
    let mut ns = vec![];
    for i in 0..n {
        if keep[i] {
            np.push(s.points[i]);
            ns.push(speeds.get(i).copied().unwrap_or(0.0));
        }
    }
    if s.closed && np.len() > 3 {
        let (a, b) = (np[0], np[np.len() - 1]);
        if (a.x - b.x).abs() < 0.5 && (a.y - b.y).abs() < 0.5 {
            np.pop();
            ns.pop();
        }
    }
    s.points = np;
    s.speeds = ns;
    let n = s.points.len();
    let src = s.points.clone();
    for i in 0..n {
        let has_prev = i > 0 || s.closed;
        let has_next = i + 1 < n || s.closed;
        let prev = src[(i + n - 1) % n];
        let next = src[(i + 1) % n];
        let cur = src[i];
        let corner = if has_prev && has_next {
            let (a, b) = ((cur.x - prev.x, cur.y - prev.y), (next.x - cur.x, next.y - cur.y));
            let (la, lb) = ((a.0 * a.0 + a.1 * a.1).sqrt(), (b.0 * b.0 + b.1 * b.1).sqrt());
            la > 1e-3 && lb > 1e-3 && (a.0 * b.0 + a.1 * b.1) / (la * lb) < CORNER_DEG.to_radians().cos()
        } else {
            false
        };
        let (tx, ty) = if corner || n < 3 { (0.0, 0.0) } else { ((next.x - prev.x) / 6.0, (next.y - prev.y) / 6.0) };
        s.points[i].hout = if has_next { (tx, ty) } else { (0.0, 0.0) };
        s.points[i].hin = if has_prev { (-tx, -ty) } else { (0.0, 0.0) };
    }
}

fn rdp(pts: &[VPoint], tol: f32, keep: &mut Vec<bool>, a: usize, b: usize) {
    if b <= a + 1 {
        return;
    }
    let (pa, pb) = ((pts[a].x, pts[a].y), (pts[b].x, pts[b].y));
    let mut best = (0.0, a);
    for i in a + 1..b {
        let p = (pts[i].x, pts[i].y);
        let (dx, dy) = (pb.0 - pa.0, pb.1 - pa.1);
        let l2 = dx * dx + dy * dy;
        let t = if l2 < 1e-9 { 0.0 } else { (((p.0 - pa.0) * dx + (p.1 - pa.1) * dy) / l2).clamp(0.0, 1.0) };
        let d = ((p.0 - pa.0 - dx * t).powi(2) + (p.1 - pa.1 - dy * t).powi(2)).sqrt();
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

/// A point inside a closed outline (for Auto Fill).
pub fn inside_point(poly: &[(f32, f32)]) -> Option<(f32, f32)> {
    if poly.len() < 3 {
        return None;
    }
    let (y0, y1) = poly.iter().fold((f32::MAX, f32::MIN), |a, p| (a.0.min(p.1), a.1.max(p.1)));
    for f in [0.5, 0.4, 0.6, 0.3, 0.7, 0.2, 0.8] {
        let y = y0 + (y1 - y0) * f + 0.013;
        let mut xs = vec![];
        for i in 0..poly.len() {
            let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
            if (a.1 <= y) != (b.1 <= y) {
                xs.push(a.0 + (y - a.1) / (b.1 - a.1) * (b.0 - a.0));
            }
        }
        xs.sort_by(|a, b| a.partial_cmp(b).unwrap());
        for pair in xs.chunks_exact(2) {
            if pair[1] - pair[0] > 3.0 {
                return Some(((pair[0] + pair[1]) / 2.0, y));
            }
        }
    }
    None
}

/// Sampled points of a line with their (segment, t), for finding crossings.
fn samples(s: &VStroke) -> Vec<(f32, f32, usize, f32)> {
    let mut v = vec![];
    let n = s.points.len();
    for i in 0..vector::seg_count(s) {
        let c = vector::seg_ctrl(s, i);
        for k in 0..12 {
            let t = k as f32 / 12.0;
            let q = vector::bez(&c, t);
            v.push((q.0, q.1, i, t));
        }
    }
    if n > 0 {
        let last = if s.closed { s.points[0] } else { s.points[n - 1] };
        let seg = vector::seg_count(s).saturating_sub(1);
        v.push((last.x, last.y, seg, 1.0));
    }
    v
}

/// Where two lines cross: positions (segment, t) on each.
fn crossings(a: &VStroke, b: &VStroke) -> (Vec<(usize, f32)>, Vec<(usize, f32)>) {
    let (sa, sb) = (samples(a), samples(b));
    let (mut ca, mut cb) = (vec![], vec![]);
    for i in 0..sa.len().saturating_sub(1) {
        for j in 0..sb.len().saturating_sub(1) {
            let (p, q, r, s) = ((sa[i].0, sa[i].1), (sa[i + 1].0, sa[i + 1].1), (sb[j].0, sb[j].1), (sb[j + 1].0, sb[j + 1].1));
            if let Some((t, u)) = seg_hit(p, q, r, s) {
                let pos = |sm: &[(f32, f32, usize, f32)], k: usize, f: f32| {
                    let (s0, s1) = (sm[k], sm[k + 1]);
                    let t1 = if s1.2 != s0.2 { 1.0 } else { s1.3 };
                    (s0.2, s0.3 + (t1 - s0.3) * f)
                };
                ca.push(pos(&sa, i, t));
                cb.push(pos(&sb, j, u));
            }
        }
    }
    (ca, cb)
}

/// Cut an open line into separate lines at these positions (Auto Flatten).
pub(crate) fn cut_at(s: &VStroke, cuts: &[(usize, f32)]) -> Vec<VStroke> {
    if s.closed || cuts.is_empty() {
        return vec![s.clone()];
    }
    let mut c = s.clone();
    if c.speeds.len() != c.points.len() {
        c.speeds = vec![0.0; c.points.len()];
    }
    let mut cuts: Vec<(usize, f32)> = cuts.iter().copied().filter(|x| x.1 > 0.02 && x.1 < 0.98).collect();
    cuts.sort_by(|a, b| b.partial_cmp(a).unwrap());
    cuts.dedup_by(|a, b| a.0 == b.0 && (a.1 - b.1).abs() < 0.02);
    let mut at = vec![];
    for (seg, t) in cuts.iter() {
        let sp = c.speeds[*seg] + (c.speeds[(*seg + 1).min(c.speeds.len() - 1)] - c.speeds[*seg]) * t;
        let k = vector::split(&mut c, *seg, *t);
        c.speeds.insert(k, sp);
        // the indices of later cuts move up by one
        for a in at.iter_mut() {
            *a += 1;
        }
        at.push(k);
    }
    at.sort();
    let mut out = vec![];
    let mut start = 0;
    for k in at.into_iter().chain(std::iter::once(c.points.len() - 1)) {
        if k <= start {
            continue;
        }
        let mut piece = c.clone();
        piece.id = if start == 0 { s.id } else { new_id() };
        piece.points = c.points[start..=k].to_vec();
        piece.speeds = c.speeds[start..=k].to_vec();
        if let Some(p) = piece.points.first_mut() {
            p.hin = (0.0, 0.0);
        }
        if let Some(p) = piece.points.last_mut() {
            p.hout = (0.0, 0.0);
        }
        out.push(piece);
        start = k;
    }
    out
}

impl App {
    /// The pencil line drawn so far, redrawn whole (so tapers and fades show while drawing).
    pub fn pencil_live(&mut self) {
        let Some(st) = &self.stroke else { return };
        let mut rec = self.new_vstroke(st.pts.clone());
        rec.speeds = st.speeds.clone();
        rec.id = st.id;
        let (w, h) = (self.proj.width, self.proj.height);
        let Some(st) = self.stroke.as_mut() else { return };
        let old = st.live.clamp(w, h);
        for y in old.y0.max(0)..old.y1 {
            let a = (y as u32 * w) as usize;
            st.mask[a + old.x0.max(0) as usize..a + old.x1 as usize].fill(0);
        }
        let r = pen_mask(&mut st.mask, w, h, &rec, false);
        st.dirty = st.dirty.union(&old).union(&r);
        st.live = r;
    }

    /// A pencil line is finished: smoothing, then the drawing options, then the layer's picture.
    pub fn finish_pencil(&mut self, st: Stroke, close: bool) {
        let mut rec = self.new_vstroke(st.pts.clone());
        rec.id = st.id;
        rec.speeds = st.speeds.clone();
        if close && rec.points.len() >= 3 {
            rec.closed = true;
        }
        let ps = &self.pencil;
        let (trim, align, auto_fill, auto_gap, behind, flatten_on) = (ps.trim, ps.align, ps.auto_fill, ps.auto_gap, ps.draw_behind, ps.auto_flatten);
        // closed shapes: the line crosses itself near its ends, or its ends meet
        let mut shape: Option<Vec<(f32, f32)>> = None;
        let mut ends_gap = false;
        if !rec.closed && rec.points.len() >= 4 {
            let pts = rec.points.clone();
            if let Some((i, t, j, u)) = find_loop(&pts) {
                let x = (pts[i].x + (pts[i + 1].x - pts[i].x) * t, pts[i].y + (pts[i + 1].y - pts[i].y) * t);
                let _ = u;
                let mut poly = vec![x];
                poly.extend(pts[i + 1..=j].iter().map(|p| (p.x, p.y)));
                if trim {
                    let pr = pts[i].p + (pts[i + 1].p - pts[i].p) * t;
                    let mut np = vec![VPoint { x: x.0, y: x.1, p: pr, hin: (0.0, 0.0), hout: (0.0, 0.0) }];
                    np.extend_from_slice(&pts[i + 1..=j]);
                    let sp = rec.speeds.clone();
                    let mut ns = vec![sp.get(i).copied().unwrap_or(0.0)];
                    ns.extend((i + 1..=j).map(|k| sp.get(k).copied().unwrap_or(0.0)));
                    rec.points = np;
                    rec.speeds = ns;
                    rec.closed = true;
                }
                shape = Some(poly);
            } else {
                let (a, b) = (pts[0], pts[pts.len() - 1]);
                let d = ((a.x - b.x).powi(2) + (a.y - b.y).powi(2)).sqrt();
                if d <= rec.size + CLOSE_ENDS_EXTRA && pts.len() >= 6 {
                    shape = Some(pts.iter().map(|p| (p.x, p.y)).collect());
                    if trim {
                        rec.closed = true;
                    } else {
                        ends_gap = true;
                    }
                }
            }
        } else if rec.closed {
            shape = Some(rec.points.iter().map(|p| (p.x, p.y)).collect());
        }
        let trimmed = trim && rec.closed && !close;
        simplify(&mut rec, self.pencil.center);
        if trimmed && !align && !rec.points.is_empty() {
            // Align Handles After Trim off: the meeting point stays a corner
            rec.points[0].hin = (0.0, 0.0);
            rec.points[0].hout = (0.0, 0.0);
        }
        let layer_strokes: Vec<VStroke> = self.proj.panel(st.panel).and_then(|p| p.layer(st.layer)).map(|l| (*l.strokes).clone()).unwrap_or_default();
        let mut extra: Vec<VStroke> = vec![];
        let gap_rec = |a: (f32, f32), b: (f32, f32), base: &VStroke| {
            let mut g = base.clone();
            g.id = new_id();
            g.kind = StrokeKind::Gap;
            g.pen = None;
            g.speeds = vec![];
            g.closed = false;
            g.points = vec![vector::plain(a.0, a.1), vector::plain(b.0, b.1)];
            g
        };
        // Auto-Close Gap: an invisible line closes small gaps at the line's ends
        if auto_gap && !rec.closed && rec.points.len() >= 2 {
            let thr = rec.size + AUTO_GAP_EXTRA;
            let n = rec.points.len();
            let ends = [(rec.points[0].x, rec.points[0].y), (rec.points[n - 1].x, rec.points[n - 1].y)];
            for e in ends {
                let mut best: Option<(f32, (f32, f32))> = None;
                for s in layer_strokes.iter().filter(|s| !matches!(s.kind, StrokeKind::Fill | StrokeKind::Gap)) {
                    if let Some((i, t, d)) = vector::nearest_on(s, e.0, e.1) {
                        let c = vector::seg_ctrl(s, i.min(vector::seg_count(s).saturating_sub(1)));
                        let q = if vector::seg_count(s) == 0 { (s.points[0].x, s.points[0].y) } else { vector::bez(&c, t) };
                        if best.map(|b| d < b.0).unwrap_or(true) {
                            best = Some((d, q));
                        }
                    }
                }
                if let Some((d, q)) = best {
                    if d > 0.3 && d <= thr {
                        extra.push(gap_rec(e, q, &rec));
                    }
                }
            }
            let d = ((ends[0].0 - ends[1].0).powi(2) + (ends[0].1 - ends[1].1).powi(2)).sqrt();
            if d > 0.3 && d <= thr && n >= 3 && !ends_gap {
                extra.push(gap_rec(ends[1], ends[0], &rec));
            }
        }
        if ends_gap && (auto_fill || auto_gap) && rec.points.len() >= 2 {
            let n = rec.points.len();
            extra.push(gap_rec((rec.points[n - 1].x, rec.points[n - 1].y), (rec.points[0].x, rec.points[0].y), &rec));
        }
        // Auto Fill: a closed shape is painted with the current colour
        if auto_fill {
            let poly: Option<Vec<(f32, f32)>> = if rec.closed { Some(vector::flatten(&rec).iter().map(|p| (p.0, p.1)).collect()) } else { shape.clone() };
            if let Some(seed) = poly.as_deref().and_then(inside_point) {
                let mut f = self.new_vstroke(vec![vector::plain(seed.0, seed.1)]);
                f.kind = StrokeKind::Fill;
                f.pen = None;
                f.size = 0.0;
                f.opacity = 1.0;
                f.fill = Some(FillSpec { mode: 0, tolerance: self.props.tolerance as u8, gap: self.props.gap as u32, grad: None });
                extra.push(f);
            }
        }
        self.commit_new(&st, &rec, extra, behind, if flatten_on { Flatten::CutPencil } else { Flatten::Off });
    }

    /// Put a finished line (and its gap and fill records) on the layer and update its picture.
    pub fn commit_new(&mut self, st: &Stroke, rec: &VStroke, extra: Vec<VStroke>, behind: bool, flatten: Flatten) {
        let (w, h) = (self.proj.width, self.proj.height);
        let flatten_on = flatten == Flatten::CutPencil;
        let mut lines = vec![rec.clone()];
        let mut changed_others: Option<Vec<VStroke>> = None;
        let Some(l) = self.proj.panel_mut(st.panel).and_then(|p| p.layer_mut(st.layer)) else { return };
        if l.kind == LayerKind::Vector {
            if l.strokes.is_empty() {
                l.base = if st.orig.chunks_exact(4).any(|c| c[3] != 0) { Some(st.orig.clone()) } else { None };
            }
            // Auto Flatten: the new line and the pencil lines it crosses are cut where they cross
            if flatten_on {
                let mut others: Vec<VStroke> = vec![];
                let mut cuts_new: Vec<(usize, f32)> = vec![];
                for s in l.strokes.iter() {
                    if s.kind == StrokeKind::Pencil {
                        let (cn, co) = crossings(&rec, s);
                        cuts_new.extend(cn);
                        others.extend(cut_at(s, &co));
                    } else {
                        others.push(s.clone());
                    }
                }
                lines = cut_at(&rec, &cuts_new);
                changed_others = Some(others);
            }
            let mut list: Vec<VStroke> = changed_others.clone().unwrap_or_else(|| (*l.strokes).clone());
            let mut new_recs = lines.clone();
            new_recs.extend(extra.iter().filter(|e| e.kind == StrokeKind::Gap).cloned());
            let fills: Vec<VStroke> = extra.iter().filter(|e| e.kind == StrokeKind::Fill).cloned().collect();
            if behind {
                // Draw Behind: under the existing artwork (the fill goes just above the new line)
                let mut v = new_recs.clone();
                v.extend(fills.iter().cloned());
                v.extend(list);
                list = v;
            } else {
                list.extend(new_recs.iter().cloned());
                list.extend(fills.iter().cloned());
            }
            if flatten == Flatten::Merge {
                // Auto-Flatten (Brush): the line merges into the artwork under it
                let px = vector::render_pixels(l.base.as_ref(), &list, w, h);
                l.base = Some(std::sync::Arc::new(px.clone()));
                l.strokes = std::sync::Arc::new(vec![]);
                l.pixels = Some(std::sync::Arc::new(px));
            } else if behind || changed_others.is_some() {
                l.strokes = std::sync::Arc::new(list);
                vector::rerender(l, w, h);
            } else {
                let gaps = vector::gaps_of(&list);
                let mut px = (*st.orig).clone();
                for r in new_recs.iter().chain(fills.iter()) {
                    vector::draw_onto(&mut px, w, h, r, &gaps);
                }
                l.strokes = std::sync::Arc::new(list);
                l.pixels = Some(std::sync::Arc::new(px));
            }
        } else {
            // bitmap layers keep only the pixels
            let gaps: Vec<VStroke> = extra.iter().filter(|e| e.kind == StrokeKind::Gap).cloned().collect();
            let mut px = if behind { vec![0u8; (w * h * 4) as usize] } else { (*st.orig).clone() };
            vector::draw_onto(&mut px, w, h, &rec, &gaps);
            for f in extra.iter().filter(|e| e.kind == StrokeKind::Fill) {
                if behind {
                    vector::draw_onto(&mut px, w, h, f, &gaps);
                } else {
                    // the fill looks at this layer's own lines
                    vector::render_fill(&mut px, w, h, f, &gaps);
                }
            }
            if behind {
                for (d, s) in px.chunks_exact_mut(4).zip(st.orig.chunks_exact(4)) {
                    let a = s[3] as f32 / 255.0;
                    if a > 0.0 {
                        raster::over(d, [s[0], s[1], s[2]], a);
                    }
                }
            } else {
                crate::hires::add_stroke(l, w, h, &rec);
            }
            l.pixels = Some(std::sync::Arc::new(px));
        }
        l.version = new_version();
        self.touch();
    }
}
