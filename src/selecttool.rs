//! Select tool on vector layers: click a line to select it, draw a lasso (or a marquee) around
//! lines, Ctrl+click to add, Shift+Alt to take lines out, Ctrl+A for everything. Selected lines
//! stay editable lines: moving, scaling, rotating, skewing and flipping change their points.
//! Tool Properties: Selection Mode, Easy Drag, Select All in Scene, Scale Pencil Line Thickness,
//! Select by Colour, operations (flip, rotate 90, smooth, flatten) and Width / Height / Angle /
//! Offset X / Offset Y. Bitmap layers keep the pixel selection (stage.rs).

use crate::app::*;
use crate::model::*;
use crate::raster::{self, Affine, IRect};
use crate::ui::*;
use crate::vector;
use macroquad::prelude::*;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SelMode {
    Replace,
    Add,
    Remove,
}

/// A press of the Select tool, waiting to become a click or a lasso / marquee.
#[derive(Clone, Debug)]
pub struct SelPress {
    pub start: Vec2,
    pub screen: Vec2,
    pub mode: SelMode,
    pub prev: Vec<Id>,
    pub lasso: bool,
}

fn inside_poly(p: (f32, f32), poly: &[(f32, f32)]) -> bool {
    let mut inside = false;
    let n = poly.len();
    if n < 3 {
        return false;
    }
    let mut j = n - 1;
    for i in 0..n {
        let (a, b) = (poly[i], poly[j]);
        if (a.1 > p.1) != (b.1 > p.1) && p.0 < (b.0 - a.0) * (p.1 - a.1) / (b.1 - a.1) + a.0 {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// Is this a line (something you can click), rather than a paint fill or an invisible gap line?
fn is_line(s: &VStroke) -> bool {
    !matches!(s.kind, StrokeKind::Fill | StrokeKind::Gap)
}

/// A selected line moved by a canvas-to-canvas transform.
pub fn transform_stroke(s: &mut VStroke, t: &Affine, scale_pencil: bool) {
    let lin = |x: f32, y: f32| (t.a * x + t.c * y, t.b * x + t.d * y);
    for p in s.points.iter_mut() {
        let (x, y) = t.apply(p.x, p.y);
        p.x = x;
        p.y = y;
        p.hin = lin(p.hin.0, p.hin.1);
        p.hout = lin(p.hout.0, p.hout.1);
    }
    if let Some(f) = s.fill.as_mut() {
        if let Some(g) = f.grad.as_mut() {
            g.a = t.apply(g.a.0, g.a.1);
            g.b = t.apply(g.b.0, g.b.1);
        }
    }
    let k = t.det().abs().sqrt();
    // pencil lines (and shape outlines) keep their width unless Scale Pencil Line Thickness is on
    let pencil = matches!(s.kind, StrokeKind::Pencil | StrokeKind::Shape);
    if !(pencil && !scale_pencil) && (k - 1.0).abs() > 1e-4 {
        s.size = (s.size * k).max(0.5);
    }
}

impl App {
    pub fn active_is_vector(&self) -> bool {
        self.active_kind() == LayerKind::Vector
    }

    /// Ids of the lines in the current selection (a selection of editable lines).
    pub fn selected_ids(&self) -> Vec<Id> {
        self.floating.as_ref().map(|f| f.strokes.iter().map(|(_, s)| s.id).collect()).unwrap_or_default()
    }

    /// The line under a point (within a few screen pixels).
    pub fn stroke_at(&self, p: Vec2) -> Option<Id> {
        let tol = 6.0 / self.view.zoom.max(0.01);
        let strokes = self.layer_strokes();
        // top-most first
        strokes.iter().rev().filter(|s| is_line(s)).map(|s| (s.id, vector::distance(s, p.x, p.y) - s.size / 2.0)).filter(|(_, d)| *d <= tol).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(id, _)| id)
    }

    /// Lines picked by a marquee (whole lines it touches, or only those wholly inside -
    /// Preferences > Display > Selection), and paint whose click point is inside.
    pub fn strokes_in_rect(&self, r: IRect) -> Vec<Id> {
        let touches = self.prefs.on(crate::prefs::Pref::MarqueeTouches);
        let inside = |x: f32, y: f32, pad: f32| x >= r.x0 as f32 + pad && x <= r.x1 as f32 - pad && y >= r.y0 as f32 + pad && y <= r.y1 as f32 - pad;
        let mut out = vec![];
        for s in self.layer_strokes().iter() {
            let pts = vector::flatten(s);
            if pts.is_empty() {
                continue;
            }
            let rad = if is_line(s) { s.size / 2.0 } else { 0.0 };
            let hit = if !is_line(s) {
                inside(pts[0].0, pts[0].1, 0.0)
            } else if touches {
                let mut hit = pts.iter().any(|p| inside(p.0, p.1, -rad));
                for k in 1..pts.len() {
                    if hit {
                        break;
                    }
                    let (a, b) = (pts[k - 1], pts[k]);
                    let len = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
                    let steps = (len / 2.0).ceil().max(1.0) as usize;
                    hit = (0..=steps).any(|i| {
                        let t = i as f32 / steps as f32;
                        inside(a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t, -rad)
                    });
                }
                hit
            } else {
                pts.iter().all(|p| inside(p.0, p.1, rad))
            };
            if hit {
                out.push(s.id);
            }
        }
        out
    }

    /// Lines inside a lasso (any part inside when the marquee takes touching lines, else wholly inside).
    pub fn strokes_in_lasso(&self, poly: &[(f32, f32)]) -> Vec<Id> {
        let touches = self.prefs.on(crate::prefs::Pref::MarqueeTouches);
        let mut out = vec![];
        for s in self.layer_strokes().iter() {
            let pts = vector::flatten(s);
            if pts.is_empty() {
                continue;
            }
            let hit = if !is_line(s) {
                inside_poly((pts[0].0, pts[0].1), poly)
            } else if touches {
                pts.iter().any(|p| inside_poly((p.0, p.1), poly))
            } else {
                pts.iter().all(|p| inside_poly((p.0, p.1), poly))
            };
            if hit {
                out.push(s.id);
            }
        }
        out
    }

    /// Select by Colour on a vector layer: every line and paint area of the clicked colour.
    pub fn strokes_of_colour(&self, p: Vec2) -> Vec<Id> {
        let (w, h) = (self.proj.width, self.proj.height);
        let Some(px) = self.panel().layer(self.layer).and_then(|l| l.pixels.clone()) else { return vec![] };
        let (x, y) = (p.x.floor() as i32, p.y.floor() as i32);
        if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 {
            return vec![];
        }
        let i = ((y as u32 * w + x as u32) * 4) as usize;
        if px[i + 3] == 0 {
            return vec![];
        }
        let c = [px[i], px[i + 1], px[i + 2]];
        let tol = self.props.tolerance as i32;
        self.layer_strokes()
            .iter()
            .filter(|s| s.kind != StrokeKind::Gap && s.kind != StrokeKind::Eraser)
            .filter(|s| (0..3).all(|k| (s.color[k] as i32 - c[k] as i32).abs() <= tol.max(8)))
            .map(|s| s.id)
            .collect()
    }

    /// Lift these lines of the active layer into a selection you can transform.
    pub fn lift_strokes(&mut self, ids: &[Id], scene_wide: bool) -> bool {
        let (w, h) = (self.proj.width, self.proj.height);
        let (sel, layer) = (self.sel, self.layer);
        let Some(l) = self.panel().layer(layer).cloned() else { return false };
        if l.kind != LayerKind::Vector {
            return false;
        }
        let mut picked = vec![];
        let mut rest = vec![];
        for (i, s) in l.strokes.iter().enumerate() {
            if ids.contains(&s.id) {
                picked.push((i, s.clone()));
            } else {
                rest.push(s.clone());
            }
        }
        if picked.is_empty() {
            return false;
        }
        self.checkpoint();
        let full = l.pixels.clone().unwrap_or_else(|| Arc::new(vector::render_pixels(l.base.as_ref(), &l.strokes, w, h)));
        let rest_px = vector::render_pixels(l.base.as_ref(), &rest, w, h);
        // what the picked lines add to the picture
        let mut diff = vec![0u8; (w * h * 4) as usize];
        for i in 0..(w * h) as usize {
            if full[i * 4..i * 4 + 4] != rest_px[i * 4..i * 4 + 4] {
                diff[i * 4..i * 4 + 4].copy_from_slice(&full[i * 4..i * 4 + 4]);
            }
        }
        let mut b = raster::content_bounds(&diff, w, h);
        if b.is_empty() {
            // e.g. a line hidden under paint: use its points
            let mut r = IRect::EMPTY;
            for (_, s) in &picked {
                for p in vector::flatten(s) {
                    r = r.union(&IRect::new(p.0 as i32 - 2, p.1 as i32 - 2, p.0 as i32 + 3, p.1 as i32 + 3));
                }
            }
            b = r.clamp(w, h);
            if b.is_empty() {
                return false;
            }
        }
        let bw = b.w() as u32;
        let bh = b.h() as u32;
        let mut fpx = vec![0u8; (bw * bh * 4) as usize];
        for y in 0..bh {
            for x in 0..bw {
                let si = (((b.y0 as u32 + y) * w + b.x0 as u32 + x) * 4) as usize;
                let di = ((y * bw + x) * 4) as usize;
                fpx[di..di + 4].copy_from_slice(&diff[si..si + 4]);
            }
        }
        if let Some(lm) = self.proj.panel_mut(sel).and_then(|p| p.layer_mut(layer)) {
            lm.strokes = Arc::new(rest);
            lm.pixels = Some(Arc::new(rest_px));
            lm.version = new_version();
        }
        let tex = Texture2D::from_rgba8(bw as u16, bh as u16, &fpx);
        let m = Affine::translate(b.x0 as f32, b.y0 as f32);
        let n = picked.len();
        self.floating = Some(Floating { px: fpx, w: bw, h: bh, m, orig_m: m, tex, panel: sel, layer, strokes: picked, scene_wide, others: vec![], pivot: None, multi: self.multi_targets() });
        self.kept_sel = Some((sel, layer, ids.to_vec()));
        self.touch();
        self.say(format!("{n} line{} selected", if n == 1 { "" } else { "s" }));
        true
    }

    /// Put selected lines back, moved by the selection's transform.
    pub fn commit_vector_floating(&mut self, f: Floating) {
        let (w, h) = (self.proj.width, self.proj.height);
        let t = f.orig_m.inverse().map(|i| i.then(&f.m)).unwrap_or(Affine::IDENTITY);
        let scale_pencil = self.props.scale_pencil;
        let mut picked = f.strokes.clone();
        for (_, s) in picked.iter_mut() {
            transform_stroke(s, &t, scale_pencil);
        }
        if let Some(l) = self.proj.panel_mut(f.panel).and_then(|p| p.layer_mut(f.layer)) {
            let mut v: Vec<VStroke> = (*l.strokes).clone();
            picked.sort_by_key(|(i, _)| *i);
            for (i, s) in picked {
                let at = i.min(v.len());
                v.insert(at, s);
            }
            l.strokes = Arc::new(v);
            vector::rerender(l, w, h);
            l.version = new_version();
        }
    }

    /// Select All in Scene: the selection's transform also moves the same layer in the scene's other panels.
    pub fn apply_scene_wide(&mut self, f: &Floating) {
        let (w, h) = (self.proj.width, self.proj.height);
        let t = f.orig_m.inverse().map(|i| i.then(&f.m)).unwrap_or(Affine::IDENTITY);
        if t == Affine::IDENTITY {
            return;
        }
        let Some(name) = self.proj.panel(f.panel).and_then(|p| p.layer(f.layer)).map(|l| l.name.clone()) else { return };
        let Some(r) = self.proj.find(f.panel) else { return };
        let scale_pencil = self.props.scale_pencil;
        let mut count = 0;
        for p in self.proj.sequences[r.seq].scenes[r.scene].panels.iter_mut() {
            if p.id == f.panel {
                continue;
            }
            for l in p.layers.iter_mut().filter(|l| l.name == name && l.kind.drawable()) {
                let move_px = |src: &Arc<Vec<u8>>| {
                    let mut out = vec![0u8; (w * h * 4) as usize];
                    raster::draw_affine(&mut out, w, h, src, w, h, &t);
                    Arc::new(out)
                };
                if l.kind == LayerKind::Vector {
                    let mut v: Vec<VStroke> = (*l.strokes).clone();
                    for s in v.iter_mut() {
                        transform_stroke(s, &t, scale_pencil);
                    }
                    l.strokes = Arc::new(v);
                    l.base = l.base.as_ref().map(move_px);
                    vector::rerender(l, w, h);
                } else if let Some(px) = l.pixels.clone() {
                    l.pixels = Some(move_px(&px));
                }
                l.version = new_version();
                count += 1;
            }
        }
        if count > 0 {
            self.say(format!("Applied to {count} other drawing{} in the scene", if count == 1 { "" } else { "s" }));
        }
    }

    /// Replace the selection, add to it or take lines out of it.
    pub fn apply_selection(&mut self, ids: Vec<Id>, mode: SelMode, prev: &[Id], click: bool) {
        let mut out: Vec<Id> = match mode {
            SelMode::Replace => ids,
            SelMode::Add => {
                let mut v = prev.to_vec();
                for id in ids {
                    if let Some(i) = v.iter().position(|x| *x == id) {
                        // Ctrl+click on a selected line takes it out
                        if click {
                            v.remove(i);
                        }
                    } else {
                        v.push(id);
                    }
                }
                v
            }
            SelMode::Remove => prev.iter().copied().filter(|p| !ids.contains(p)).collect(),
        };
        out.dedup();
        // grouped lines (Edit > Group Drawing Selection) come along
        if mode != SelMode::Remove {
            out = self.expand_groups(out);
        }
        if out.is_empty() {
            self.kept_sel = None;
            if mode != SelMode::Replace || !click {
                self.say("Nothing selected");
            }
            return;
        }
        self.lift_strokes(&out, false);
    }

    /// Ctrl+A: every line of the layer. Select All in Scene (`scene`): the same layer in every
    /// panel of the scene moves with it.
    pub fn select_all(&mut self, scene: bool) {
        self.commit_pending();
        if !self.tool.selects() {
            self.tool = Tool::Select;
        }
        if self.active_is_vector() && !self.layer_strokes().is_empty() {
            let ids: Vec<Id> = self.layer_strokes().iter().map(|s| s.id).collect();
            self.lift_strokes(&ids, scene);
        } else {
            self.lift_all();
            if let Some(f) = self.floating.as_mut() {
                f.scene_wide = scene;
            }
        }
        if scene && self.floating.is_some() {
            self.say("All drawings of this layer in the scene are selected: transforms apply to every panel");
        }
    }

    /// Change the selection's transform (flip, rotate 90...) around its centre.
    fn around_centre(&mut self, t: Affine) {
        let Some(f) = self.floating.as_mut() else { return };
        // around the pivot point (the centre unless it was moved)
        let pv = f.pivot.unwrap_or((f.w as f32 / 2.0, f.h as f32 / 2.0));
        let (cx, cy) = f.m.apply(pv.0, pv.1);
        f.m = f.m.then(&Affine::translate(-cx, -cy)).then(&t).then(&Affine::translate(cx, cy));
        self.touch();
    }

    /// Rotate 180 (Tools > Transform).
    pub fn sel_rotate180(&mut self) {
        self.around_centre(Affine::rotate(std::f32::consts::PI));
    }

    /// Where the selection's pivot point is on screen (Select, Select by Colour and Cutter).
    pub fn sel_pivot_screen(&self) -> Option<Vec2> {
        if !matches!(self.tool, Tool::Select | Tool::SelectColour | Tool::Cutter) {
            return None;
        }
        let f = self.floating.as_ref()?;
        let pv = f.pivot.unwrap_or((f.w as f32 / 2.0, f.h as f32 / 2.0));
        let (x, y) = f.m.apply(pv.0, pv.1);
        Some(self.view.to_screen(vec2(x, y)))
    }

    /// Arrow keys: nudge the selection (1 px, Shift: 10 px).
    pub fn sel_nudge(&mut self, dx: f32, dy: f32) {
        let Some(f) = self.floating.as_mut() else { return };
        f.m = f.m.then(&Affine::translate(dx, dy));
        self.touch();
    }

    pub fn sel_flip(&mut self, horizontal: bool) {
        self.around_centre(if horizontal { Affine::scale(-1.0, 1.0) } else { Affine::scale(1.0, -1.0) });
    }

    pub fn sel_rotate90(&mut self, clockwise: bool) {
        let a = std::f32::consts::FRAC_PI_2;
        self.around_centre(Affine::rotate(if clockwise { a } else { -a }));
    }

    /// Smooth: fewer points and softer curves on the selected lines.
    pub fn sel_smooth(&mut self) {
        let ids = self.selected_ids();
        if ids.is_empty() {
            self.say("Select lines on a vector layer to smooth them");
            return;
        }
        let scene = self.floating.as_ref().map(|f| f.scene_wide).unwrap_or(false);
        self.commit_floating();
        let mut v = (*self.layer_strokes()).clone();
        for s in v.iter_mut().filter(|s| ids.contains(&s.id) && is_line(s)) {
            vector::smooth(s);
        }
        self.set_layer_strokes(v);
        self.lift_strokes(&ids, scene);
        self.say("Smoothed the selected lines");
    }

    /// Flatten: the selected lines (and anything under them) become one flat drawing.
    pub fn sel_flatten(&mut self) {
        let ids = self.selected_ids();
        if ids.is_empty() {
            self.say("Select lines on a vector layer to flatten them");
            return;
        }
        self.commit_floating();
        let (w, h) = (self.proj.width, self.proj.height);
        let (sel, layer) = (self.sel, self.layer);
        let Some(l) = self.proj.panel_mut(sel).and_then(|p| p.layer_mut(layer)) else { return };
        let top = l.strokes.iter().rposition(|s| ids.contains(&s.id)).unwrap_or(0);
        let under: Vec<VStroke> = l.strokes[..=top].to_vec();
        // Textured brush strokes of different colours cannot be flattened together.
        let mut tex_brush_col: Option<[u8; 3]> = None;
        for s in under.iter().filter(|s| ids.contains(&s.id) && s.kind == StrokeKind::Brush && s.texture > 0) {
            if let Some(c0) = tex_brush_col {
                if s.color != c0 {
                    self.lift_strokes(&ids, false);
                    self.say("Cannot flatten textured brush strokes of different colours");
                    return;
                }
            } else {
                tex_brush_col = Some(s.color);
            }
        }
        let above: Vec<VStroke> = l.strokes[top + 1..].to_vec();
        // keep the look: everything up to the top-most selected line is merged into the flat picture
        let flat = vector::render_pixels(l.base.as_ref(), &under, w, h);
        l.base = Some(Arc::new(flat));
        l.strokes = Arc::new(above);
        vector::rerender(l, w, h);
        l.version = new_version();
        self.kept_sel = None;
        self.touch();
        self.say(format!("Flattened {} line{} into one drawing", under.len(), if under.len() == 1 { "" } else { "s" }));
    }

    /// Width, height, angle (degrees, positive = counter-clockwise), offset X, offset Y
    /// (centre from the middle of the frame, Y up) of the selection.
    pub fn sel_geometry(&self) -> Option<[f32; 5]> {
        let f = self.floating.as_ref()?;
        let m = f.m;
        let sx = (m.a * m.a + m.b * m.b).sqrt();
        let ang = m.b.atan2(m.a);
        let sy = m.det() / sx.max(1e-6);
        let (cx, cy) = m.apply(f.w as f32 / 2.0, f.h as f32 / 2.0);
        // (+ 0.0 turns -0 into 0 for the fields)
        Some([f.w as f32 * sx, f.h as f32 * sy.abs(), -ang.to_degrees() + 0.0, cx - self.proj.width as f32 / 2.0 + 0.0, self.proj.height as f32 / 2.0 - cy + 0.0])
    }

    pub fn set_sel_geometry(&mut self, g: [f32; 5]) {
        let (pw, ph) = (self.proj.width as f32, self.proj.height as f32);
        let Some(f) = self.floating.as_mut() else { return };
        let m = f.m;
        let sy_sign = if m.det() < 0.0 { -1.0 } else { 1.0 };
        let sx = (g[0] / f.w.max(1) as f32).max(0.01);
        let sy = (g[1] / f.h.max(1) as f32).max(0.01) * sy_sign;
        let ang = -g[2].to_radians();
        let (cx, cy) = (pw / 2.0 + g[3], ph / 2.0 - g[4]);
        f.m = Affine::translate(-(f.w as f32) / 2.0, -(f.h as f32) / 2.0).then(&Affine::scale(sx, sy)).then(&Affine::rotate(ang)).then(&Affine::translate(cx, cy));
        self.touch();
    }

    /// Is there artwork of the selection under this screen point? (Easy Drag off)
    pub fn on_selected_art(&self, m: Vec2) -> bool {
        let Some(f) = &self.floating else { return false };
        let c = self.view.to_canvas(m);
        let Some(inv) = f.m.inverse() else { return false };
        let (lx, ly) = inv.apply(c.x, c.y);
        let r = (4.0 / self.view.zoom.max(0.01)).ceil() as i32;
        for dy in -r..=r {
            for dx in -r..=r {
                let (x, y) = (lx as i32 + dx, ly as i32 + dy);
                if x >= 0 && y >= 0 && (x as u32) < f.w && (y as u32) < f.h && f.px[((y as u32 * f.w + x as u32) * 4 + 3) as usize] > 0 {
                    return true;
                }
            }
        }
        false
    }

    /// The end of a Select tool press: a click picks the line under it, a lasso / marquee the
    /// lines inside. Returns false when the pixel selection should handle it (bitmap layers).
    pub fn finish_select(&mut self, sp: SelPress, end: Vec2, rect: Option<IRect>, poly: Option<Vec<(f32, f32)>>) -> bool {
        // a click unless the pointer went somewhere (a lasso ends where it started)
        let mut travel = sp.screen.distance(end);
        if let Some(p) = &poly {
            for q in p {
                travel = travel.max(self.view.to_screen(vec2(q.0, q.1)).distance(sp.screen));
            }
        }
        let click = travel < 4.0;
        let vector = self.active_is_vector() && (!self.layer_strokes().is_empty() || !sp.prev.is_empty());
        if vector {
            let ids: Vec<Id> = if click {
                self.stroke_at(sp.start).into_iter().collect()
            } else if let Some(r) = rect {
                self.strokes_in_rect(r)
            } else {
                self.strokes_in_lasso(poly.as_deref().unwrap_or(&[]))
            };
            if ids.is_empty() && !click && sp.mode == SelMode::Replace {
                // no lines there: older flat drawing on the layer is cut out as pixels
                let has_base = self.panel().layer(self.layer).map(|l| l.base.is_some()).unwrap_or(false);
                if has_base {
                    return false;
                }
            }
            self.apply_selection(ids, sp.mode, &sp.prev, click);
            return true;
        }
        if click {
            // a click on a bitmap layer clears the selection
            self.kept_sel = None;
            return true;
        }
        false
    }

    /// Change the selected lines (width, colour): they are put back, changed and selected again.
    pub(crate) fn sel_edit_lines(&mut self, f: impl Fn(&mut VStroke)) {
        let ids = self.selected_ids();
        if ids.is_empty() {
            return;
        }
        self.commit_floating();
        let mut v = (*self.layer_strokes()).clone();
        for s in v.iter_mut().filter(|s| ids.contains(&s.id) && is_line(s)) {
            f(s);
        }
        self.set_layer_strokes(v);
        self.lift_strokes(&ids, false);
    }

    /// Select / Select by Colour options in Tool Properties. Returns where the next row starts.
    pub fn select_options(&mut self, ui: &mut Ui, r: Rect, y0: f32) -> f32 {
        let mut y = y0;
        let lw = 110.0;
        let cx = r.x + lw;
        let label = |ui: &mut Ui, t: &str, y: f32| ui.text(t, r.x, y + 15.0, 12.0, C_DIM);
        // Selection Mode
        label(ui, "Selection Mode", y);
        let mut x = cx;
        for (k, name, marquee) in [("sp_lasso", "Lasso", false), ("sp_marquee", "Marquee", true)] {
            let w = ui.measure(name, 12.0) + 20.0;
            if ui.button(k, Rect::new(x, y + 2.0, w, 20.0), name, self.props.select_marquee == marquee) {
                self.props.select_marquee = marquee;
            }
            x += w + 3.0;
        }
        y += 28.0;
        // options
        let cw = r.w;
        let mut v = self.props.easy_drag;
        if ui.checkbox("sp_easy", Rect::new(r.x, y + 2.0, cw, 20.0), "Easy Drag (drag from anywhere inside the box)", &mut v) {
            self.props.easy_drag = v;
        }
        y += 24.0;
        let mut v = self.props.scale_pencil;
        if ui.checkbox("sp_scale_pencil", Rect::new(r.x, y + 2.0, cw, 20.0), "Scale Pencil Line Thickness", &mut v) {
            self.props.scale_pencil = v;
        }
        y += 24.0;
        let mut v = self.snap_guides;
        if ui.checkbox("sp_snap_guides", Rect::new(r.x, y + 2.0, cw, 20.0), "Snap to Alignment Guides (all tools)", &mut v) {
            self.snap_guides = v;
        }
        y += 24.0;
        let mut v = self.tool == Tool::SelectColour;
        if ui.checkbox("sp_by_colour", Rect::new(r.x, y + 2.0, cw, 20.0), "Select by Colour", &mut v) {
            self.run(crate::commands::Cmd::PickTool(if v { Tool::SelectColour } else { Tool::Select }));
        }
        y += 26.0;
        if self.tool == Tool::SelectColour {
            label(ui, "Tolerance", y);
            let mut t = self.props.tolerance;
            if ui.number("pb_tol", Rect::new(cx, y + 2.0, 80.0, 20.0), &mut t, 0.0, 255.0, 4.0, 0) {
                self.props.tolerance = t;
            }
            y += 28.0;
        }
        let w = ui.measure("Select All in Scene", 12.0) + 20.0;
        if ui.button("sp_all_scene", Rect::new(r.x, y + 2.0, w, 20.0), "Select All in Scene", false) {
            self.select_all(true);
        }
        ui.tip(hid("sp_all_scene"), "Select All in Drawings Scene: this layer in every panel of the scene moves, scales and rotates together");
        y += 30.0;
        // Operations
        draw_line(r.x, y, r.x + r.w, y, 1.0, C_BORDER);
        ui.text_bold("Operations", r.x, y + 17.0, 13.0, WHITE);
        y += 24.0;
        let has = self.floating.is_some();
        let lines = self.floating.as_ref().map(|f| !f.strokes.is_empty()).unwrap_or(false);
        let mut x = r.x;
        for (k, name, on) in [
            ("sp_flip_h", "Flip Horizontal", has),
            ("sp_flip_v", "Flip Vertical", has),
            ("sp_rot_cw", "Rotate 90 CW", has),
            ("sp_rot_ccw", "Rotate 90 CCW", has),
            ("sp_rot_180", "Rotate 180", has),
            ("sp_smooth", "Smooth", lines),
            ("sp_flatten", "Flatten", lines),
        ] {
            let w = ui.measure(name, 12.0) + 16.0;
            if x + w > r.x + r.w {
                x = r.x;
                y += 24.0;
            }
            let br = Rect::new(x, y + 2.0, w, 20.0);
            if on {
                if ui.button(k, br, name, false) {
                    match k {
                        "sp_flip_h" => self.sel_flip(true),
                        "sp_flip_v" => self.sel_flip(false),
                        "sp_rot_cw" => self.sel_rotate90(true),
                        "sp_rot_ccw" => self.sel_rotate90(false),
                        "sp_rot_180" => self.sel_rotate180(),
                        "sp_smooth" => self.sel_smooth(),
                        _ => self.sel_flatten(),
                    }
                }
            } else {
                draw_rectangle(br.x, br.y, br.w, br.h, Color::new(0.2, 0.2, 0.2, 1.0));
                draw_rectangle_lines(br.x, br.y, br.w, br.h, 1.0, C_BORDER);
                let tw = ui.measure(name, 12.0);
                ui.text(name, br.x + (br.w - tw) / 2.0, br.y + 14.5, 12.0, Color::new(0.45, 0.45, 0.45, 1.0));
                ui.rects.insert(k.to_string(), br);
            }
            x += w + 3.0;
        }
        y += 30.0;
        // Width / Height / Angle / Offset X / Offset Y
        let g = self.sel_geometry();
        let names = ["Width", "Height", "Angle", "Offset X", "Offset Y"];
        let keys = ["sp_w", "sp_h", "sp_angle", "sp_ox", "sp_oy"];
        let mut newg = g;
        for i in 0..5 {
            label(ui, names[i], y);
            let fr = Rect::new(cx, y + 2.0, 90.0, 20.0);
            match g {
                Some(gv) => {
                    let mut v = gv[i];
                    let (lo, hi, step) = match i {
                        0 | 1 => (1.0, 20000.0, 1.0),
                        2 => (-360.0, 360.0, 1.0),
                        _ => (-20000.0, 20000.0, 1.0),
                    };
                    if ui.number(keys[i], fr, &mut v, lo, hi, step, 0) {
                        if let Some(ng) = newg.as_mut() {
                            ng[i] = v;
                        }
                    }
                }
                None => {
                    draw_rectangle(fr.x, fr.y, fr.w, fr.h, Color::new(0.2, 0.2, 0.2, 1.0));
                    draw_rectangle_lines(fr.x, fr.y, fr.w, fr.h, 1.0, C_BORDER);
                    ui.rects.insert(keys[i].to_string(), fr);
                }
            }
            let unit = if i == 2 { "degrees" } else { "px" };
            ui.text(unit, fr.x + fr.w + 6.0, y + 16.0, 11.0, C_DIM);
            y += 26.0;
        }
        if let (Some(a), Some(b)) = (g, newg) {
            if a.iter().zip(b.iter()).any(|(p, q)| (p - q).abs() > 1e-3) {
                self.set_sel_geometry(b);
            }
        }
        // the selected lines' own settings (pencil lines and other lines)
        if lines {
            let line_info = self.floating.as_ref().and_then(|f| {
                let ls: Vec<&VStroke> = f.strokes.iter().map(|(_, s)| s).filter(|s| is_line(s)).collect();
                ls.first().map(|s0| (ls.len(), s0.size, s0.color, s0.texture))
            });
            if let Some((line_len, cur, col, cur_tex)) = line_info {
                y += 4.0;
                draw_line(r.x, y, r.x + r.w, y, 1.0, C_BORDER);
                ui.text_bold(&format!("Selected Lines ({})", line_len), r.x, y + 17.0, 13.0, WHITE);
                y += 24.0;
                label(ui, "Line Width", y);
                let mut v = cur;
                if ui.number("sp_line_w", Rect::new(cx, y + 2.0, 80.0, 20.0), &mut v, 0.5, 300.0, 0.5, 1) && (v - cur).abs() > 1e-3 {
                    self.sel_edit_lines(|s| s.size = v);
                }
                y += 26.0;
                label(ui, "Colour", y);
                draw_rectangle(cx, y + 3.0, 24.0, 18.0, Color::from_rgba(col[0], col[1], col[2], 255));
                draw_rectangle_lines(cx, y + 3.0, 24.0, 18.0, 1.0, C_TEXT);
                let bw = ui.measure("Use Current Colour", 12.0) + 16.0;
                if ui.button("sp_line_colour", Rect::new(cx + 30.0, y + 2.0, bw, 20.0), "Use Current Colour", false) {
                    let c = self.color;
                    self.sel_edit_lines(|s| s.color = c);
                }
                y += 28.0;
                // Texture selector for existing vector pencil/brush lines
                label(ui, "Texture", y);
                let mut tx = cx;
                let mut pick_tex: Option<u8> = None;
                for (ti, tname) in raster::TEXTURE_NAMES.iter().enumerate() {
                    let tw = ui.measure(tname, 11.0) + 12.0;
                    if tx + tw > r.x + r.w {
                        tx = cx;
                        y += 22.0;
                    }
                    let key = format!("sp_ltex_{ti}");
                    if ui.button(&key, Rect::new(tx, y + 2.0, tw, 18.0), tname, cur_tex == ti as u8) {
                        pick_tex = Some(ti as u8);
                    }
                    tx += tw + 3.0;
                }
                if let Some(ti) = pick_tex {
                    let scale = self.props.texture_scale;
                    let strn = self.props.texture_strength;
                    self.sel_edit_lines(|s| {
                        s.texture = ti;
                        s.texture_scale = scale;
                        s.texture_strength = strn;
                    });
                }
                y += 24.0;
            }
        }
        // Apply / Cancel / Delete
        if self.floating.is_some() {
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

    /// Selection preserved between panels: back on its panel, the same lines are selected again.
    pub fn restore_kept_selection(&mut self) {
        if !matches!(self.tool, Tool::Select | Tool::SelectColour) || self.floating.is_some() {
            return;
        }
        let Some((panel, layer, ids)) = self.kept_sel.clone() else { return };
        if panel != self.sel || layer != self.layer {
            return;
        }
        let have: Vec<Id> = self.layer_strokes().iter().map(|s| s.id).filter(|id| ids.contains(id)).collect();
        if !have.is_empty() {
            self.lift_strokes(&have, false);
        }
    }
}
