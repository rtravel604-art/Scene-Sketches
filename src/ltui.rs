//! Layer Transform tool properties (picture-66 to 71):
//! - Layer Transform: Easy Drag, show or hide the translate, rotate and scale controls, 3D bones
//!   (phase 4), Snapping (Snap to Contour, Alignment Guides, Snap and Align), Snap to 3D Surface.
//! - Animated Layer Operations on the selected layer: flip, rotate 90, reset or centre the pivot,
//!   snap to ground (phase 4), Offset X / Y, Width / Height with a ratio lock, Angle.
//! - Keyframes of the layer's animation: add, reset, remove, previous / next, Function Editor,
//!   Ease In / Ease Out, Offset, Scale and Rotation at the playhead.
//! - Scene / Panel Duration.

use crate::animatic;
use crate::app::*;
use crate::commands::Cmd;
use crate::model::*;
use crate::raster::{self, Affine};
use crate::ui::*;
use macroquad::prelude::*;

pub struct LtSettings {
    pub easy_drag: bool,
    pub show_translate: bool,
    pub show_rotate: bool,
    pub show_scale: bool,
    pub show_bones: bool,
    pub snapping: bool,
    pub snap_contour: bool,
    pub snap_guides: bool,
    pub snap_align: bool,
    pub ratio_lock: bool,
    /// other layers' boxes and points while a move is snapping (made when the drag starts)
    pub snap_cache: Option<(Vec<[f32; 4]>, Vec<Vec2>)>,
}

impl Default for LtSettings {
    fn default() -> LtSettings {
        // controls shown by default (picture-67); Easy Drag off by default
        LtSettings { easy_drag: false, show_translate: true, show_rotate: true, show_scale: true, show_bones: false, snapping: false, snap_contour: true, snap_guides: false, snap_align: true, ratio_lock: true, snap_cache: None }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LtAct {
    SnapContour,
    SnapGuides,
    SnapAlign,
}

/// A field of the Keyframes section.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum KeyField {
    X,
    Y,
    ScaleX,
    ScaleY,
    Rotation,
}

/// Snapping distance on screen, in pixels (estimated).
pub const SNAP_PX: f32 = 8.0;

pub fn glyph(kind: &str, r: Rect, c: Color) {
    let ox = r.x + (r.w - 16.0) / 2.0;
    let oy = r.y + (r.h - 16.0) / 2.0;
    let l = |a: (f32, f32), b: (f32, f32), t: f32, col: Color| draw_line(ox + a.0, oy + a.1, ox + b.0, oy + b.1, t, col);
    let tri = |a: (f32, f32), b: (f32, f32), cc: (f32, f32), col: Color| draw_triangle(vec2(ox + a.0, oy + a.1), vec2(ox + b.0, oy + b.1), vec2(ox + cc.0, oy + cc.1), col);
    let blue = C_ACCENT_HI;
    match kind {
        "easy_drag" => {
            for (a, b) in [((1.0, 1.0), (11.0, 1.0)), ((11.0, 1.0), (11.0, 9.0)), ((1.0, 1.0), (1.0, 11.0)), ((1.0, 11.0), (8.0, 11.0))] {
                l(a, b, 1.0, c);
            }
            tri((7.0, 6.0), (15.0, 12.0), (10.0, 13.0), c);
            l((10.5, 12.0), (12.5, 16.0), 1.6, c);
        }
        "translate" => {
            l((2.0, 8.0), (14.0, 8.0), 1.2, blue);
            l((8.0, 2.0), (8.0, 14.0), 1.2, blue);
            tri((0.5, 8.0), (3.5, 6.0), (3.5, 10.0), blue);
            tri((15.5, 8.0), (12.5, 6.0), (12.5, 10.0), blue);
            tri((8.0, 0.5), (6.0, 3.5), (10.0, 3.5), blue);
            tri((8.0, 15.5), (6.0, 12.5), (10.0, 12.5), blue);
        }
        "rotate" => {
            draw_circle_lines(ox + 8.0, oy + 8.0, 6.0, 1.4, blue);
            draw_circle(ox + 8.0, oy + 8.0, 2.0, blue);
            tri((12.0, 1.0), (15.5, 3.5), (12.0, 5.5), blue);
        }
        "scale" => {
            draw_rectangle_lines(ox + 1.0, oy + 6.0, 9.0, 9.0, 1.2, blue);
            draw_rectangle_lines(ox + 6.0, oy + 1.0, 9.0, 9.0, 1.2, blue);
        }
        "bone" => {
            l((3.0, 13.0), (13.0, 3.0), 2.2, blue);
            draw_circle(ox + 3.0, oy + 13.0, 2.0, blue);
            draw_circle(ox + 13.0, oy + 3.0, 2.0, blue);
        }
        "snap3d" => {
            draw_rectangle_lines(ox + 2.0, oy + 5.0, 9.0, 9.0, 1.2, blue);
            l((2.0, 5.0), (6.0, 1.0), 1.2, blue);
            l((11.0, 5.0), (15.0, 1.0), 1.2, blue);
            l((6.0, 1.0), (15.0, 1.0), 1.2, blue);
            l((15.0, 1.0), (15.0, 10.0), 1.2, blue);
            l((11.0, 14.0), (15.0, 10.0), 1.2, blue);
        }
        "flip_v" | "flip_h" => {
            if kind == "flip_v" {
                l((8.0, 1.0), (8.0, 15.0), 1.0, c);
                tri((2.0, 4.0), (6.0, 2.0), (6.0, 6.0), blue);
                tri((14.0, 12.0), (10.0, 10.0), (10.0, 14.0), blue);
            } else {
                l((1.0, 8.0), (15.0, 8.0), 1.0, c);
                tri((4.0, 2.0), (2.0, 6.0), (6.0, 6.0), blue);
                tri((12.0, 14.0), (10.0, 10.0), (14.0, 10.0), blue);
            }
        }
        "rot_cw" | "rot_ccw" => {
            draw_circle_lines(ox + 8.0, oy + 8.0, 7.0, 1.2, c);
            draw_text("90", ox + 2.5, oy + 11.0, 11.0, c);
            if kind == "rot_cw" {
                tri((13.0, 2.0), (16.0, 6.0), (11.0, 6.0), c);
            } else {
                tri((3.0, 2.0), (0.0, 6.0), (5.0, 6.0), c);
            }
        }
        "pivot_reset" => {
            l((8.0, 2.0), (8.0, 14.0), 1.0, blue);
            l((2.0, 8.0), (14.0, 8.0), 1.0, blue);
            draw_circle_lines(ox + 8.0, oy + 8.0, 3.0, 1.2, blue);
            tri((12.0, 1.0), (15.0, 4.0), (12.0, 5.0), c);
        }
        "pivot_center" => {
            draw_rectangle_lines(ox + 1.0, oy + 1.0, 14.0, 14.0, 1.0, blue);
            l((8.0, 3.0), (8.0, 13.0), 1.2, blue);
            l((3.0, 8.0), (13.0, 8.0), 1.2, blue);
        }
        "ground" => {
            draw_rectangle(ox + 4.0, oy + 1.0, 8.0, 7.0, blue);
            l((8.0, 8.0), (8.0, 13.0), 1.6, C_RED);
            l((1.0, 15.0), (15.0, 15.0), 1.6, C_RED);
        }
        "kf_add" | "kf_reset" | "kf_del" | "kf_prev" | "kf_next" => {
            draw_text("KF", ox + 1.5, oy + 15.5, 11.0, c);
            match kind {
                "kf_add" => {
                    draw_circle(ox + 8.0, oy + 3.5, 3.0, blue);
                    l((6.0, 3.5), (10.0, 3.5), 1.0, WHITE);
                    l((8.0, 1.5), (8.0, 5.5), 1.0, WHITE);
                }
                "kf_del" => {
                    draw_circle(ox + 8.0, oy + 3.5, 3.0, blue);
                    l((6.0, 3.5), (10.0, 3.5), 1.0, WHITE);
                }
                "kf_reset" => draw_circle_lines(ox + 8.0, oy + 4.0, 3.5, 1.0, c),
                "kf_prev" => tri((4.0, 3.5), (11.0, 0.5), (11.0, 6.5), blue),
                _ => tri((12.0, 3.5), (5.0, 0.5), (5.0, 6.5), blue),
            }
        }
        "fcurve" => {
            let mut p = (1.0, 14.0);
            for i in 1..=12 {
                let t = i as f32 / 12.0;
                let q = (1.0 + t * 14.0, 14.0 - (t * t * (3.0 - 2.0 * t)) * 12.0);
                l(p, q, 1.3, blue);
                p = q;
            }
        }
        "lock" | "unlock" => {
            draw_rectangle(ox + 4.0, oy + 8.0, 8.0, 7.0, c);
            let lift = if kind == "unlock" { 2.0 } else { 0.0 };
            l((5.5, 8.0), (5.5, 4.5 - lift), 1.2, c);
            l((10.5, 8.0 - lift * 2.0), (10.5, 4.5 - lift), 1.2, c);
            l((5.5, 4.5 - lift), (10.5, 4.5 - lift), 1.2, c);
        }
        _ => {}
    }
}

/// Offset (x right, y up), width and height (parts of the original), angle (degrees,
/// counter-clockwise) of a floating selection, and whether it is flipped.
pub fn decompose(m: &Affine, orig: &Affine, w: f32, h: f32) -> (f32, f32, f32, f32, f32, bool) {
    let c0 = orig.apply(w / 2.0, h / 2.0);
    let c1 = m.apply(w / 2.0, h / 2.0);
    let vec = |a: &Affine, x: f32, y: f32| {
        let (p, q) = (a.apply(0.0, 0.0), a.apply(x, y));
        vec2(q.0 - p.0, q.1 - p.1)
    };
    let flipped = m.det() * orig.det() < 0.0;
    let mx = vec(m, w, 0.0) * if flipped { -1.0 } else { 1.0 };
    let (ox_, oy_) = (vec(orig, w, 0.0), vec(orig, 0.0, h));
    let sw = mx.length() / ox_.length().max(1e-3);
    let sh = vec(m, 0.0, h).length() / oy_.length().max(1e-3);
    let mut ang = -(mx.y.atan2(mx.x) - ox_.y.atan2(ox_.x)).to_degrees();
    while ang > 180.0 {
        ang -= 360.0;
    }
    while ang <= -180.0 {
        ang += 360.0;
    }
    (c1.0 - c0.0, -(c1.1 - c0.1), sw, sh, ang, flipped)
}

/// The matrix for these values (the inverse of `decompose`).
#[allow(clippy::too_many_arguments)]
pub fn compose(orig: &Affine, w: f32, h: f32, ox: f32, oy: f32, sw: f32, sh: f32, ang: f32, flipped: bool) -> Affine {
    let c0 = orig.apply(w / 2.0, h / 2.0);
    let nz = |v: f32| if v.abs() < 0.01 { 0.01 } else { v };
    orig.then(&Affine::translate(-c0.0, -c0.1))
        .then(&Affine::scale(if flipped { -1.0 } else { 1.0 }, 1.0))
        .then(&Affine::scale(nz(sw), nz(sh)))
        .then(&Affine::rotate(-ang.to_radians()))
        .then(&Affine::translate(c0.0 + ox, c0.1 - oy))
}

impl App {
    /// Which of the translate, rotate and scale controls show (Layer Transform can hide them).
    pub fn lt_shows(&self) -> (bool, bool, bool) {
        if self.tool == Tool::LayerTransform {
            (self.lt.show_translate, self.lt.show_rotate, self.lt.show_scale)
        } else {
            (true, true, true)
        }
    }

    /// The selected layer, lifted as a whole for the Animated Layer Operations.
    pub fn lt_floating(&mut self) -> bool {
        let ok = self.floating.as_ref().map(|f| f.layer == self.layer && f.panel == self.sel).unwrap_or(false);
        if !ok {
            self.commit_floating();
            self.lift_all();
        }
        self.floating.is_some()
    }

    fn lt_about_centre(&mut self, t: Affine) {
        if !self.lt_floating() {
            self.say("This layer is empty: nothing to transform");
            return;
        }
        if let Some(f) = &mut self.floating {
            let c = f.m.apply(f.w as f32 / 2.0, f.h as f32 / 2.0);
            f.m = f.m.then(&Affine::translate(-c.0, -c.1)).then(&t).then(&Affine::translate(c.0, c.1));
        }
    }

    pub fn lt_flip(&mut self, vertical: bool) {
        self.lt_about_centre(if vertical { Affine::scale(1.0, -1.0) } else { Affine::scale(-1.0, 1.0) });
    }

    /// Rotate 90 degrees: clockwise (true) or counter-clockwise.
    pub fn lt_rot90(&mut self, cw: bool) {
        let a = std::f32::consts::FRAC_PI_2;
        self.lt_about_centre(Affine::rotate(if cw { a } else { -a }));
    }

    /// The current values of the selection (offset x / y, width, height, angle, flipped).
    pub fn lt_values(&self) -> (f32, f32, f32, f32, f32, bool) {
        match &self.floating {
            Some(f) => decompose(&f.m, &f.orig_m, f.w as f32, f.h as f32),
            None => (0.0, 0.0, 1.0, 1.0, 0.0, false),
        }
    }

    /// Set the selection's offset, size (parts of the original) and angle.
    pub fn lt_set(&mut self, ox: f32, oy: f32, sw: f32, sh: f32, ang: f32) {
        if !self.lt_floating() {
            return;
        }
        let flipped = self.lt_values().5;
        if let Some(f) = &mut self.floating {
            f.m = compose(&f.orig_m, f.w as f32, f.h as f32, ox, oy, sw, sh, ang, flipped);
        }
    }

    /// Reset Pivot (false) or Center Pivot on Selection (true).
    pub fn lt_pivot(&mut self, centre: bool) {
        self.commit_floating();
        let (w, h) = (self.proj.width, self.proj.height);
        let px = self.panel().layer(self.layer).and_then(|l| l.pixels.clone());
        let p = if centre {
            let Some(px) = px else { return };
            let r = raster::content_bounds(&px, w, h);
            if r.is_empty() {
                self.say("This layer is empty: the pivot stays where it is");
                return;
            }
            Some(((r.x0 + r.x1) as f32 / 2.0, (r.y0 + r.y1) as f32 / 2.0))
        } else {
            None
        };
        self.checkpoint();
        let id = self.layer;
        if let Some(l) = self.panel_mut().layer_mut(id) {
            l.pivot = p;
        }
        self.touch();
        self.say(if centre { "Pivot centred on the layer's artwork" } else { "Pivot back at the centre of the camera frame" });
    }

    /// The layer's animation values at the playhead.
    pub fn lt_key_now(&self) -> LayerKey {
        let lf = self.cam_local_frame();
        self.panel().layer(self.layer).and_then(|l| animatic::layer_key_at(&Layer { animate: true, ..l.clone() }, lf as f32)).unwrap_or_else(|| animatic::rest_key(lf))
    }

    pub fn lt_key_set(&mut self, field: KeyField, v: f32) {
        self.layer_key_edit(|k| match field {
            KeyField::X => k.x = v,
            KeyField::Y => k.y = v,
            KeyField::ScaleX => {
                k.sy = Some(k.sy.unwrap_or(k.scale));
                k.scale = v;
            }
            KeyField::ScaleY => k.sy = Some(v),
            KeyField::Rotation => k.rotation = v,
        });
    }

    pub fn lt_key_reset(&mut self) {
        self.checkpoint();
        self.layer_key_edit(|k| {
            k.x = 0.0;
            k.y = 0.0;
            k.scale = 1.0;
            k.sy = None;
            k.rotation = 0.0;
        });
        self.say("Keyframe reset: no offset, scale 1, no rotation");
    }

    pub fn lt_key_remove(&mut self) {
        let lf = self.cam_local_frame();
        let id = self.layer;
        let has = self.panel().layer(id).map(|l| l.keys.iter().any(|k| k.frame == lf)).unwrap_or(false);
        if !has {
            self.say("No keyframe at the playhead on this layer");
            return;
        }
        self.checkpoint();
        if let Some(l) = self.panel_mut().layer_mut(id) {
            l.keys.retain(|k| k.frame != lf);
        }
        self.touch();
        self.say(format!("Keyframe at frame {} removed", lf + 1));
    }

    pub fn lt_act(&mut self, a: LtAct) {
        match a {
            LtAct::SnapContour => self.lt.snap_contour = !self.lt.snap_contour,
            LtAct::SnapGuides => self.snap_guides = !self.snap_guides,
            LtAct::SnapAlign => self.lt.snap_align = !self.lt.snap_align,
        }
        self.lt.snapping = self.lt.snap_contour || self.lt.snap_guides || self.lt.snap_align;
    }

    /// Snapping while moving a layer: its box lines up with the other layers' boxes (Snap and
    /// Align); its corners and centre snap to nearby points of other artwork (Snap to Contour).
    pub fn lt_snap(&mut self, m: Affine) -> Affine {
        if self.tool != Tool::LayerTransform || !self.lt.snapping {
            return m;
        }
        let Some(f) = &self.floating else { return m };
        let (fw, fh) = (f.w as f32, f.h as f32);
        if self.lt.snap_cache.is_none() {
            let (w, h) = (self.proj.width, self.proj.height);
            let mut boxes = vec![];
            let mut pts = vec![];
            for l in self.panel().layers.iter().filter(|l| l.id != self.layer && l.visible && l.kind.drawable()) {
                if let Some(px) = &l.pixels {
                    let r = raster::content_bounds(px, w, h);
                    if !r.is_empty() {
                        boxes.push([r.x0 as f32, r.y0 as f32, r.x1 as f32, r.y1 as f32]);
                    }
                }
                for s in l.strokes.iter().filter(|s| !matches!(s.kind, StrokeKind::Fill | StrokeKind::Gap)) {
                    pts.extend(crate::vector::flatten(s).iter().step_by(3).map(|p| vec2(p.0, p.1)));
                    if pts.len() > 6000 {
                        break;
                    }
                }
            }
            self.lt.snap_cache = Some((boxes, pts));
        }
        let Some((boxes, pts)) = &self.lt.snap_cache else { return m };
        let tol = SNAP_PX / self.view.zoom.max(0.01);
        let cs: Vec<Vec2> = [(0.0, 0.0), (fw, 0.0), (fw, fh), (0.0, fh), (fw / 2.0, fh / 2.0)]
            .iter()
            .map(|c| {
                let p = m.apply(c.0, c.1);
                vec2(p.0, p.1)
            })
            .collect();
        let (x0, x1) = cs[..4].iter().fold((f32::MAX, f32::MIN), |a, p| (a.0.min(p.x), a.1.max(p.x)));
        let (y0, y1) = cs[..4].iter().fold((f32::MAX, f32::MIN), |a, p| (a.0.min(p.y), a.1.max(p.y)));
        let mut best_x: Option<f32> = None;
        let mut best_y: Option<f32> = None;
        let take = |best: &mut Option<f32>, d: f32| {
            if d.abs() <= tol && best.map(|b| d.abs() < b.abs()).unwrap_or(true) {
                *best = Some(d);
            }
        };
        if self.lt.snap_align {
            for b in boxes {
                for (mine, theirs) in [(x0, b[0]), (x1, b[2]), ((x0 + x1) / 2.0, (b[0] + b[2]) / 2.0), (x0, b[2]), (x1, b[0])] {
                    take(&mut best_x, theirs - mine);
                }
                for (mine, theirs) in [(y0, b[1]), (y1, b[3]), ((y0 + y1) / 2.0, (b[1] + b[3]) / 2.0), (y0, b[3]), (y1, b[1])] {
                    take(&mut best_y, theirs - mine);
                }
            }
        }
        if self.lt.snap_contour && best_x.is_none() && best_y.is_none() {
            let mut best: Option<Vec2> = None;
            for c in &cs {
                for p in pts {
                    let d = *p - *c;
                    if d.length() <= tol && best.map(|b| d.length() < b.length()).unwrap_or(true) {
                        best = Some(d);
                    }
                }
            }
            if let Some(d) = best {
                best_x = Some(d.x);
                best_y = Some(d.y);
            }
        }
        m.then(&Affine::translate(best_x.unwrap_or(0.0), best_y.unwrap_or(0.0)))
    }

    fn lt_group(&self, ui: &mut Ui, r: Rect, y0: f32, y1: f32, title: &str) {
        draw_rectangle_lines(r.x, y0 + 7.0, r.w, y1 - y0 - 7.0, 1.0, Color::new(0.38, 0.38, 0.38, 1.0));
        let tw = ui.measure(title, 12.0);
        draw_rectangle(r.x + 6.0, y0, tw + 8.0, 14.0, C_PANEL);
        ui.text(title, r.x + 10.0, y0 + 11.0, 12.0, C_DIM);
    }

    fn lt_sep(x: f32, y: f32) {
        draw_line(x, y + 4.0, x, y + 22.0, 1.0, C_BORDER);
    }

    #[allow(clippy::too_many_arguments)]
    fn lt_num(&mut self, ui: &mut Ui, key: &str, r: Rect, v: f32, min: f32, max: f32, step: f32, decimals: usize, on: bool) -> Option<f32> {
        if !on {
            draw_rectangle(r.x, r.y, r.w, r.h, Color::new(0.22, 0.22, 0.22, 1.0));
            draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.0, C_BORDER);
            ui.text(&format!("{:.*}", decimals, v), r.x + 5.0, r.y + 14.0, 12.0, C_DISABLED);
            ui.rects.insert(key.to_string(), r);
            return None;
        }
        let mut x = v;
        if ui.number(key, r, &mut x, min, max, step, decimals) && x != v {
            Some(x)
        } else {
            None
        }
    }

    /// The Layer Transform tool's properties (picture-66).
    pub fn lt_options(&mut self, ui: &mut Ui, r: Rect, y0: f32) -> f32 {
        ui.drawn.insert("lt_props");
        let x0 = r.x + 10.0;
        let bw = 28.0;
        let later = "This comes with 3D scenes in a later version";
        // ---------------- Layer Transform
        let mut y = y0;
        let gy = y;
        y += 18.0;
        let mut x = x0;
        let items: [(&str, &str, &str, bool, bool); 8] = [
            ("lt_easy_drag", "easy_drag", "Easy Drag: drag the layer by clicking anywhere inside its box (off: click on the artwork)", self.lt.easy_drag, true),
            ("|", "", "", false, true),
            ("lt_show_translate", "translate", "Show Translate Controls", self.lt.show_translate, true),
            ("lt_show_rotate", "rotate", "Show Rotate Controls", self.lt.show_rotate, true),
            ("lt_show_scale", "scale", "Show Scale Controls", self.lt.show_scale, true),
            ("lt_show_bones", "bone", "Show 3D Bone Controls", self.lt.show_bones, false),
            ("|", "", "", false, true),
            ("lt_snap", "snap", "Snapping: click to turn on or off; right-click or double-click for Snap to Contour, Alignment Guides and Snap and Align", self.lt.snapping, true),
        ];
        for (key, kind, tip, on, enabled) in items {
            if key == "|" {
                Self::lt_sep(x + 2.0, y);
                x += 6.0;
                continue;
            }
            let br = Rect::new(x, y, bw, 26.0);
            let clicked = self.glyph_button(ui, key, br, kind, if enabled { tip } else { later }, on);
            if !enabled {
                draw_rectangle(br.x, br.y, br.w, br.h, Color::new(0.16, 0.16, 0.16, 0.55));
            }
            if clicked && enabled {
                match key {
                    "lt_easy_drag" => self.lt.easy_drag = !on,
                    "lt_show_translate" => self.lt.show_translate = !on,
                    "lt_show_rotate" => self.lt.show_rotate = !on,
                    "lt_show_scale" => self.lt.show_scale = !on,
                    _ => {
                        if ui.inp.double {
                            self.lt_snap_menu(vec2(br.x, br.y + br.h + 2.0));
                        } else {
                            self.lt.snapping = !on;
                        }
                    }
                }
            }
            if key == "lt_snap" {
                draw_triangle(vec2(br.x + br.w - 7.0, br.y + br.h - 2.0), vec2(br.x + br.w - 2.0, br.y + br.h - 2.0), vec2(br.x + br.w - 2.0, br.y + br.h - 7.0), C_DIM);
                if ui.over(br) && ui.inp.pressed[1] {
                    ui.inp.pressed[1] = false;
                    self.lt_snap_menu(vec2(br.x, br.y + br.h + 2.0));
                }
            }
            x += bw + 2.0;
        }
        let br = Rect::new(x, y, bw, 26.0);
        self.glyph_button(ui, "lt_snap_3d", br, "snap3d", "Snap to 3D Surface (3D scenes come in a later version)", false);
        draw_rectangle(br.x, br.y, br.w, br.h, Color::new(0.16, 0.16, 0.16, 0.55));
        y += 34.0;
        self.lt_group(ui, r, gy, y, "Layer Transform");
        y += 8.0;
        // ---------------- Animated Layer Operations
        let gy = y;
        y += 18.0;
        let mut x = x0;
        let ops: [(&str, &str, &str); 8] = [
            ("lt_flip_v", "flip_v", "Flip Vertical"),
            ("lt_flip_h", "flip_h", "Flip Horizontal"),
            ("lt_rot_cw", "rot_cw", "Rotate 90 CW"),
            ("lt_rot_ccw", "rot_ccw", "Rotate 90 CCW"),
            ("|", "", ""),
            ("lt_pivot_reset", "pivot_reset", "Reset Pivot: back to the centre of the camera frame"),
            ("lt_pivot_center", "pivot_center", "Center Pivot on Selection: the pivot goes to the centre of the layer's artwork"),
            ("lt_ground", "ground", "Snap to Ground (3D scenes come in a later version)"),
        ];
        let mut act = None;
        for (key, kind, tip) in ops {
            if key == "|" {
                Self::lt_sep(x + 2.0, y);
                x += 6.0;
                continue;
            }
            let br = Rect::new(x, y, bw, 26.0);
            if self.glyph_button(ui, key, br, kind, tip, false) {
                act = Some(key);
            }
            if key == "lt_ground" {
                draw_rectangle(br.x, br.y, br.w, br.h, Color::new(0.16, 0.16, 0.16, 0.55));
            }
            x += bw + 2.0;
        }
        match act {
            Some("lt_flip_v") => self.lt_flip(true),
            Some("lt_flip_h") => self.lt_flip(false),
            Some("lt_rot_cw") => self.lt_rot90(true),
            Some("lt_rot_ccw") => self.lt_rot90(false),
            Some("lt_pivot_reset") => self.lt_pivot(false),
            Some("lt_pivot_center") => self.lt_pivot(true),
            _ => {}
        }
        y += 32.0;
        let (ox, oy, sw, sh, ang, _) = self.lt_values();
        let lab = |ui: &mut Ui, t: &str, x: f32, y: f32| ui.text(t, x, y + 14.0, 12.0, C_DIM);
        lab(ui, "X", x0, y);
        let nx = self.lt_num(ui, "lt_off_x", Rect::new(x0 + 16.0, y, 64.0, 20.0), ox.round(), -99999.0, 99999.0, 1.0, 0, true);
        lab(ui, "W", x0 + 92.0, y);
        let nw = self.lt_num(ui, "lt_width", Rect::new(x0 + 110.0, y, 64.0, 20.0), (sw * 100.0).round(), 1.0, 10000.0, 1.0, 0, true);
        ui.text("%", x0 + 178.0, y + 14.0, 11.0, C_DIM);
        lab(ui, "Y", x0, y + 26.0);
        let ny = self.lt_num(ui, "lt_off_y", Rect::new(x0 + 16.0, y + 26.0, 64.0, 20.0), oy.round(), -99999.0, 99999.0, 1.0, 0, true);
        lab(ui, "H", x0 + 92.0, y + 26.0);
        let nh = self.lt_num(ui, "lt_height", Rect::new(x0 + 110.0, y + 26.0, 64.0, 20.0), (sh * 100.0).round(), 1.0, 10000.0, 1.0, 0, true);
        ui.text("%", x0 + 178.0, y + 40.0, 11.0, C_DIM);
        let lk = Rect::new(x0 + 190.0, y + 13.0, 20.0, 20.0);
        if self.glyph_button(ui, "lt_ratio_lock", lk, if self.lt.ratio_lock { "lock" } else { "unlock" }, "Lock: keep the ratio between Width and Height", false) {
            self.lt.ratio_lock = !self.lt.ratio_lock;
        }
        draw_circle_lines(x0 + 226.0, y + 23.0, 6.0, 1.2, C_ACCENT_HI);
        draw_circle(x0 + 226.0, y + 23.0, 2.0, C_ACCENT_HI);
        let na = self.lt_num(ui, "lt_angle", Rect::new(x0 + 238.0, y + 13.0, 64.0, 20.0), (ang * 10.0).round() / 10.0, -360.0, 360.0, 1.0, 1, true);
        ui.tip(hid("lt_angle"), "Angle: a positive value turns the layer counter-clockwise");
        if nx.is_some() || ny.is_some() || nw.is_some() || nh.is_some() || na.is_some() {
            let (mut w2, mut h2) = (nw.map(|v| v / 100.0).unwrap_or(sw), nh.map(|v| v / 100.0).unwrap_or(sh));
            if self.lt.ratio_lock {
                if let Some(v) = nw {
                    h2 = sh * (v / 100.0) / sw.max(1e-3);
                }
                if let Some(v) = nh {
                    w2 = sw * (v / 100.0) / sh.max(1e-3);
                }
            }
            self.lt_set(nx.unwrap_or(ox), ny.unwrap_or(oy), w2, h2, na.unwrap_or(ang));
        }
        y += 56.0;
        self.lt_group(ui, r, gy, y, "Animated Layer Operations");
        y += 8.0;
        // ---------------- Keyframes
        let gy = y;
        y += 18.0;
        let mut x = x0;
        let kfs: [(&str, &str, &str); 8] = [
            ("lt_kf_add", "kf_add", "Add Keyframe to the selected layer at the playhead"),
            ("lt_kf_reset", "kf_reset", "Reset Keyframe: position, scale and rotation back to their defaults"),
            ("lt_kf_del", "kf_del", "Remove the keyframe at the playhead"),
            ("|", "", ""),
            ("lt_kf_prev", "kf_prev", "Previous Keyframe"),
            ("lt_kf_next", "kf_next", "Next Keyframe"),
            ("|", "", ""),
            ("lt_fe", "fcurve", "Function Editor: edit the animation curves"),
        ];
        let mut act = None;
        for (key, kind, tip) in kfs {
            if key == "|" {
                Self::lt_sep(x + 2.0, y);
                x += 6.0;
                continue;
            }
            if self.glyph_button(ui, key, Rect::new(x, y, bw, 26.0), kind, tip, false) {
                act = Some(key);
            }
            x += bw + 2.0;
        }
        match act {
            Some("lt_kf_add") => self.layer_key_add(),
            Some("lt_kf_reset") => self.lt_key_reset(),
            Some("lt_kf_del") => self.lt_key_remove(),
            Some("lt_kf_prev") => self.jump_key(false, false),
            Some("lt_kf_next") => self.jump_key(false, true),
            Some("lt_fe") => self.run(Cmd::FunctionEditor),
            _ => {}
        }
        y += 32.0;
        let fps = self.proj.fps;
        let (ei, eo) = self.panel().layer(self.layer).map(|l| (l.ease_in, l.ease_out)).unwrap_or((0, 0));
        for (i, (key, label, v)) in [("lt_ease_in", "Ease In (frames):", ei), ("lt_ease_out", "Ease Out (frames):", eo)].into_iter().enumerate() {
            let yy = y + i as f32 * 24.0;
            ui.text(label, x0, yy + 14.0, 12.0, C_DIM);
            if let Some(n) = self.lt_num(ui, key, Rect::new(x0 + 112.0, yy, 64.0, 20.0), v as f32, 0.0, 9999.0, 1.0, 0, true) {
                let id = self.layer;
                if let Some(l) = self.panel_mut().layer_mut(id) {
                    if i == 0 {
                        l.ease_in = n.max(0.0) as u32;
                    } else {
                        l.ease_out = n.max(0.0) as u32;
                    }
                }
                self.touch();
            }
            ui.text(&timecode(v, fps), x0 + 184.0, yy + 14.0, 12.0, C_TEXT);
        }
        y += 54.0;
        draw_line(x0, y, r.x + r.w - 10.0, y, 1.0, C_BORDER);
        y += 8.0;
        let k = self.lt_key_now();
        let cw = ((r.w - 50.0) / 3.0).min(96.0);
        let rows: [(&str, [(Option<KeyField>, f32, usize); 3]); 3] = [
            ("translate", [(Some(KeyField::X), k.x, 0), (Some(KeyField::Y), k.y, 0), (None, 0.0, 0)]),
            ("scale", [(Some(KeyField::ScaleX), k.scale, 2), (Some(KeyField::ScaleY), k.sy.unwrap_or(k.scale), 2), (None, 1.0, 0)]),
            ("rotate", [(None, 0.0, 0), (None, 0.0, 0), (Some(KeyField::Rotation), k.rotation, 1)]),
        ];
        for (ri, (kind, cells)) in rows.iter().enumerate() {
            let yy = y + ri as f32 * 26.0;
            glyph(kind, Rect::new(x0 - 4.0, yy, 24.0, 22.0), C_TEXT);
            for (ci, (field, v, dec)) in cells.iter().enumerate() {
                let key = format!("lt_key_{ri}_{ci}");
                let rr = Rect::new(x0 + 24.0 + ci as f32 * (cw + 4.0), yy, cw, 20.0);
                let (min, max, step) = if matches!(field, Some(KeyField::ScaleX | KeyField::ScaleY)) { (-100.0, 100.0, 0.05) } else { (-99999.0, 99999.0, 1.0) };
                if let Some(n) = self.lt_num(ui, &key, rr, *v, min, max, step, *dec, field.is_some()) {
                    if let Some(f) = field {
                        self.lt_key_set(*f, n);
                    }
                }
            }
        }
        ui.tip(hid("lt_key_0_0"), "Offset X of the layer at the playhead (adds a keyframe)");
        ui.tip(hid("lt_key_1_0"), "Scale X of the layer at the playhead (adds a keyframe)");
        ui.tip(hid("lt_key_2_2"), "Rotation of the layer at the playhead, counter-clockwise (adds a keyframe)");
        y += 84.0;
        self.lt_group(ui, r, gy, y, "Keyframes");
        y += 8.0;
        // ---------------- Scene / Panel Duration
        let gy = y;
        y += 20.0;
        let scene_frames: u32 = self.proj.scene_of(self.sel).map(|s| s.panels.iter().map(|p| p.duration).sum()).unwrap_or(0);
        ui.text("Scene Duration :", x0 + 4.0, y + 12.0, 12.0, C_DIM);
        ui.text(&timecode(scene_frames, fps), x0 + 110.0, y + 12.0, 12.0, C_TEXT);
        ui.text("Panel Duration :", x0 + 4.0, y + 32.0, 12.0, C_DIM);
        ui.text(&timecode(self.panel().duration, fps), x0 + 110.0, y + 32.0, 12.0, C_TEXT);
        ui.rects.insert("lt_durations".into(), Rect::new(x0, y, r.w - 20.0, 40.0));
        y += 46.0;
        self.lt_group(ui, r, gy, y, "Scene/Panel Duration");
        y + 8.0
    }

    fn lt_snap_menu(&mut self, at: Vec2) {
        let t = |on: bool| if on { "[x] " } else { "[ ] " };
        self.ctx_menu = Some((
            at,
            vec![
                (format!("{}Snap to Contour", t(self.lt.snap_contour)), Cmd::Lt(LtAct::SnapContour)),
                (format!("{}Snap to Alignment Guides (all tools)", t(self.snap_guides)), Cmd::Lt(LtAct::SnapGuides)),
                (format!("{}Snap and Align", t(self.lt.snap_align)), Cmd::Lt(LtAct::SnapAlign)),
            ],
        ));
    }
}
