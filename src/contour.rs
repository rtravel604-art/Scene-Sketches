//! Contour Editor: reshape editable lines (brush, pencil, eraser, stamp and shape outlines)
//! by moving points, turning and stretching Bezier handles, bending the line between points,
//! adding and removing points, and smoothing.

use crate::app::*;
use crate::model::*;
use crate::ui::*;
use crate::vector;
use macroquad::prelude::*;
use std::sync::Arc;

pub enum CDrag {
    Points { start: Vec2, orig: Arc<Vec<VStroke>> },
    Handle { stroke: Id, idx: usize, out: bool, orig: Arc<Vec<VStroke>> },
    Bend { stroke: Id, seg: usize, t: f32, start: Vec2, orig: Arc<Vec<VStroke>> },
    Region { start: Vec2 },
}

#[derive(Default)]
pub struct Contour {
    pub panel: Id,
    pub layer: Id,
    pub strokes: Vec<Id>,
    pub points: Vec<(Id, usize)>,
    /// false = Lasso, true = Marquee
    pub marquee: bool,
    /// Tip style left where part of a line is removed: false = Round, true = Flat
    pub tip_flat: bool,
    pub drag: Option<CDrag>,
    pub region: Vec<Vec2>,
    pub moved: bool,
}

impl Contour {
    pub fn has_selection(&self) -> bool {
        !self.strokes.is_empty() || !self.points.is_empty()
    }
    pub fn clear(&mut self) {
        self.strokes.clear();
        self.points.clear();
        self.region.clear();
        self.drag = None;
    }
}

fn hp(p: &VPoint, h: (f32, f32)) -> Vec2 {
    vec2(p.x + h.0, p.y + h.1)
}

impl App {
    fn contour_sync(&mut self) {
        if self.contour.panel != self.sel || self.contour.layer != self.layer {
            self.contour.clear();
            self.contour.panel = self.sel;
            self.contour.layer = self.layer;
        }
    }

    pub fn layer_strokes(&self) -> Arc<Vec<VStroke>> {
        self.panel().layer(self.layer).map(|l| l.strokes.clone()).unwrap_or_default()
    }

    /// Replace the active layer's lines and redraw it.
    pub fn set_layer_strokes(&mut self, v: Vec<VStroke>) {
        let (w, h) = (self.proj.width, self.proj.height);
        let (sel, layer) = (self.sel, self.layer);
        if let Some(l) = self.proj.panel_mut(sel).and_then(|p| p.layer_mut(layer)) {
            l.strokes = Arc::new(v);
            vector::rerender(l, w, h);
        }
    }

    pub fn contour_input(&mut self, ui: &mut Ui, over: bool, cm: Vec2) {
        self.contour_sync();
        let inp = ui.inp.clone();
        let id = hid("stage");
        let tol = 7.0 / self.view.zoom;
        let strokes = self.layer_strokes();
        if over && inp.pressed[0] && ui.active == 0 {
            ui.active = id;
            self.contour.moved = false;
            let find = |sid: Id| strokes.iter().find(|s| s.id == sid);
            // 1. a handle of a selected point
            for &(sid, i) in &self.contour.points {
                if let Some(p) = find(sid).and_then(|s| s.points.get(i)) {
                    for (out, h) in [(false, p.hin), (true, p.hout)] {
                        if h != (0.0, 0.0) && hp(p, h).distance(cm) < tol {
                            self.checkpoint();
                            self.contour.drag = Some(CDrag::Handle { stroke: sid, idx: i, out, orig: strokes.clone() });
                            return;
                        }
                    }
                }
            }
            // 2. a point of a selected line
            for &sid in &self.contour.strokes.clone() {
                let Some(s) = find(sid) else { continue };
                if let Some(i) = s.points.iter().position(|p| vec2(p.x, p.y).distance(cm) < tol) {
                    if !self.contour.points.contains(&(sid, i)) {
                        if !inp.shift {
                            self.contour.points.clear();
                        }
                        self.contour.points.push((sid, i));
                    }
                    self.checkpoint();
                    self.contour.drag = Some(CDrag::Points { start: cm, orig: strokes.clone() });
                    return;
                }
            }
            // 3. the contour of a selected line: bend it, or double-click to add a point
            for &sid in &self.contour.strokes.clone() {
                let Some(s) = find(sid) else { continue };
                if let Some((seg, t, d)) = vector::nearest_on(s, cm.x, cm.y) {
                    if d < tol.max(s.size / 2.0) {
                        self.checkpoint();
                        if inp.double || inp.ctrl {
                            let mut v = (*strokes).clone();
                            let k = v.iter().position(|x| x.id == sid).unwrap();
                            let ni = vector::split(&mut v[k], seg, t);
                            self.set_layer_strokes(v);
                            self.contour.points = vec![(sid, ni)];
                            self.contour.moved = true;
                            self.contour.drag = Some(CDrag::Points { start: cm, orig: self.layer_strokes() });
                            self.say("Point added");
                        } else {
                            self.contour.drag = Some(CDrag::Bend { stroke: sid, seg, t, start: cm, orig: strokes.clone() });
                        }
                        return;
                    }
                }
            }
            // 4. any line on the layer (topmost first)
            for s in strokes.iter().rev().filter(|s| s.kind != StrokeKind::Fill) {
                if vector::distance(s, cm.x, cm.y) < tol.max(s.size / 2.0) {
                    if !inp.shift {
                        self.contour.strokes.clear();
                        self.contour.points.clear();
                    }
                    if !self.contour.strokes.contains(&s.id) {
                        self.contour.strokes.push(s.id);
                    }
                    return;
                }
            }
            // 5. empty space: lasso or marquee
            if !inp.shift {
                self.contour.strokes.clear();
                self.contour.points.clear();
            }
            self.contour.region = vec![cm];
            self.contour.drag = Some(CDrag::Region { start: cm });
            if strokes.is_empty() {
                self.say("No editable lines on this layer. Lines drawn with the brush, pencil, eraser, stamp and shape tools can be reshaped here.");
            }
            return;
        }
        if ui.active != id || self.contour.drag.is_none() {
            return;
        }
        if inp.down[0] {
            match self.contour.drag.as_ref().unwrap() {
                CDrag::Points { start, orig } => {
                    let d = cm - *start;
                    if d.length() > 0.0 {
                        let mut v = (**orig).clone();
                        for &(sid, i) in &self.contour.points {
                            if let Some(p) = v.iter_mut().find(|s| s.id == sid).and_then(|s| s.points.get_mut(i)) {
                                p.x += d.x;
                                p.y += d.y;
                            }
                        }
                        self.contour.moved = true;
                        self.set_layer_strokes(v);
                    }
                }
                CDrag::Handle { stroke, idx, out, orig } => {
                    let mut v = (**orig).clone();
                    if let Some(p) = v.iter_mut().find(|s| s.id == *stroke).and_then(|s| s.points.get_mut(*idx)) {
                        let h = (cm.x - p.x, cm.y - p.y);
                        let other = if *out { p.hin } else { p.hout };
                        let ol = (other.0 * other.0 + other.1 * other.1).sqrt();
                        let hl = (h.0 * h.0 + h.1 * h.1).sqrt().max(1e-4);
                        // handles stay in line (smooth point) unless Alt is held
                        let mirrored = if inp.alt { other } else { (-h.0 / hl * ol, -h.1 / hl * ol) };
                        if *out {
                            p.hout = h;
                            p.hin = mirrored;
                        } else {
                            p.hin = h;
                            p.hout = mirrored;
                        }
                    }
                    self.contour.moved = true;
                    self.set_layer_strokes(v);
                }
                CDrag::Bend { stroke, seg, t, start, orig } => {
                    let d = cm - *start;
                    if d.length() > 0.0 {
                        let mut v = (**orig).clone();
                        if let Some(s) = v.iter_mut().find(|s| s.id == *stroke) {
                            vector::bend(s, *seg, *t, d.x, d.y);
                        }
                        self.contour.moved = true;
                        self.set_layer_strokes(v);
                    }
                }
                CDrag::Region { start } => {
                    if self.contour.marquee {
                        self.contour.region = vec![*start, cm];
                    } else if self.contour.region.last().map(|l| l.distance(cm) > 2.0 / self.view.zoom).unwrap_or(true) {
                        self.contour.region.push(cm);
                    }
                }
            }
            return;
        }
        // released
        let drag = self.contour.drag.take().unwrap();
        match drag {
            CDrag::Region { .. } => {
                let region = std::mem::take(&mut self.contour.region);
                let inside = |p: Vec2| -> bool {
                    if self.contour.marquee {
                        if region.len() < 2 {
                            return false;
                        }
                        let (a, b) = (region[0], region[1]);
                        p.x >= a.x.min(b.x) && p.x <= a.x.max(b.x) && p.y >= a.y.min(b.y) && p.y <= a.y.max(b.y)
                    } else {
                        if region.len() < 3 {
                            return false;
                        }
                        let mut c = false;
                        let n = region.len();
                        let mut j = n - 1;
                        for i in 0..n {
                            let (a, b) = (region[i], region[j]);
                            if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
                                c = !c;
                            }
                            j = i;
                        }
                        c
                    }
                };
                for s in strokes.iter().filter(|s| s.kind != StrokeKind::Fill) {
                    for (i, p) in s.points.iter().enumerate() {
                        if inside(vec2(p.x, p.y)) && !self.contour.points.contains(&(s.id, i)) {
                            self.contour.points.push((s.id, i));
                            if !self.contour.strokes.contains(&s.id) {
                                self.contour.strokes.push(s.id);
                            }
                        }
                    }
                }
            }
            _ => {
                if self.contour.moved {
                    self.touch();
                } else {
                    self.undo.pop();
                }
            }
        }
    }

    pub fn contour_overlay(&mut self, ui: &mut Ui) {
        self.contour_sync();
        let strokes = self.layer_strokes();
        let blue = Color::new(0.1, 0.45, 0.95, 1.0);
        let mouse_c = self.view.to_canvas(ui.inp.mouse);
        let tol = 7.0 / self.view.zoom;
        for s in strokes.iter().filter(|s| s.kind != StrokeKind::Fill) {
            let selected = self.contour.strokes.contains(&s.id);
            let hovered = !selected && self.stage.contains(ui.inp.mouse) && vector::distance(s, mouse_c.x, mouse_c.y) < tol.max(s.size / 2.0);
            if !selected && !hovered {
                continue;
            }
            let col = if s.kind == StrokeKind::Eraser { Color::new(0.9, 0.3, 0.6, 1.0) } else { blue };
            let pts = vector::flatten(s);
            for k in 1..pts.len() {
                let a = self.view.to_screen(vec2(pts[k - 1].0, pts[k - 1].1));
                let b = self.view.to_screen(vec2(pts[k].0, pts[k].1));
                draw_line(a.x, a.y, b.x, b.y, if selected { 1.5 } else { 1.0 }, Color::new(col.r, col.g, col.b, if selected { 1.0 } else { 0.6 }));
            }
            if !selected {
                continue;
            }
            for (i, p) in s.points.iter().enumerate() {
                let q = self.view.to_screen(vec2(p.x, p.y));
                let on = self.contour.points.contains(&(s.id, i));
                if on {
                    for h in [p.hin, p.hout] {
                        if h != (0.0, 0.0) {
                            let e = self.view.to_screen(hp(p, h));
                            draw_line(q.x, q.y, e.x, e.y, 1.0, Color::new(0.95, 0.55, 0.1, 1.0));
                            draw_circle(e.x, e.y, 4.0, Color::new(0.95, 0.55, 0.1, 1.0));
                        }
                    }
                }
                draw_rectangle(q.x - 3.5, q.y - 3.5, 7.0, 7.0, if on { col } else { WHITE });
                draw_rectangle_lines(q.x - 3.5, q.y - 3.5, 7.0, 7.0, 1.0, col);
            }
        }
        let r = &self.contour.region;
        if self.contour.marquee && r.len() == 2 {
            let (a, b) = (self.view.to_screen(r[0]), self.view.to_screen(r[1]));
            draw_rectangle_lines(a.x.min(b.x), a.y.min(b.y), (a.x - b.x).abs(), (a.y - b.y).abs(), 1.0, blue);
        } else if r.len() > 1 {
            for i in 0..r.len() {
                let a = self.view.to_screen(r[i]);
                let b = self.view.to_screen(r[(i + 1) % r.len()]);
                draw_line(a.x, a.y, b.x, b.y, 1.0, blue);
            }
        }
    }

    /// Remove selected points (or whole selected lines when no point is picked).
    pub fn contour_delete(&mut self) {
        self.contour_sync();
        if !self.contour.has_selection() {
            return;
        }
        self.checkpoint();
        let strokes = self.layer_strokes();
        let whole: Vec<Id> = if self.contour.points.is_empty() { self.contour.strokes.clone() } else { vec![] };
        let tip = if self.contour.tip_flat { Cap::Flat } else { Cap::Round };
        let v = vector::delete_points(&strokes, &self.contour.points, &whole, tip);
        self.set_layer_strokes(v);
        self.contour.clear();
        self.touch();
        self.say("Removed from the line");
    }

    /// Smooth Selection: smooth the selected lines and remove extra points.
    pub fn contour_smooth(&mut self) {
        self.contour_sync();
        let mut ids = self.contour.strokes.clone();
        for (sid, _) in &self.contour.points {
            if !ids.contains(sid) {
                ids.push(*sid);
            }
        }
        if ids.is_empty() {
            self.say("Select a line first");
            return;
        }
        self.checkpoint();
        let mut v = (*self.layer_strokes()).clone();
        let before: usize = v.iter().filter(|s| ids.contains(&s.id)).map(|s| s.points.len()).sum();
        for s in v.iter_mut() {
            if ids.contains(&s.id) {
                vector::smooth(s);
            }
        }
        let after: usize = v.iter().filter(|s| ids.contains(&s.id)).map(|s| s.points.len()).sum();
        self.set_layer_strokes(v);
        self.contour.points.clear();
        self.touch();
        self.say(format!("Smoothed: {before} points down to {after}"));
    }

    /// Selection mode, Smooth Selection and Tip Style buttons (tool options bar and Tool Properties).
    pub fn contour_options(&mut self, ui: &mut Ui, x: f32, y: f32, key: &str) -> f32 {
        let mut x = x;
        let fh = 20.0;
        ui.text("Select with", x, y + 14.5, 12.0, C_DIM);
        x += 70.0;
        if ui.button(&format!("{key}_lasso"), Rect::new(x, y, 54.0, fh), "Lasso", !self.contour.marquee) {
            self.contour.marquee = false;
        }
        x += 56.0;
        if ui.button(&format!("{key}_marquee"), Rect::new(x, y, 64.0, fh), "Marquee", self.contour.marquee) {
            self.contour.marquee = true;
        }
        x += 74.0;
        if ui.button(&format!("{key}_smooth_sel"), Rect::new(x, y, 116.0, fh), "Smooth Selection", false) {
            self.contour_smooth();
        }
        x += 126.0;
        ui.text("Tip Style", x, y + 14.5, 12.0, C_DIM);
        x += 56.0;
        if ui.button(&format!("{key}_tip_round"), Rect::new(x, y, 54.0, fh), "Round", !self.contour.tip_flat) {
            self.contour.tip_flat = false;
        }
        x += 56.0;
        if ui.button(&format!("{key}_tip_flat"), Rect::new(x, y, 44.0, fh), "Flat", self.contour.tip_flat) {
            self.contour.tip_flat = true;
        }
        x += 54.0;
        if ui.button(&format!("{key}_delpts"), Rect::new(x, y, 92.0, fh), "Delete Points", false) {
            self.contour_delete();
        }
        x + 100.0
    }
}
