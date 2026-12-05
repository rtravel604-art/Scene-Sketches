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
    /// moving the selected points; `lead` is the point grabbed (it snaps), with where it started
    Points { start: Vec2, orig: Arc<Vec<VStroke>>, lead: Option<(Id, usize, Vec2)> },
    Handle { stroke: Id, idx: usize, out: bool, orig: Arc<Vec<VStroke>> },
    Bend { stroke: Id, seg: usize, t: f32, start: Vec2, orig: Arc<Vec<VStroke>> },
    /// lasso or marquee (Alt: the other one for this selection); Shift+Alt takes points out
    Region { start: Vec2, marquee: bool, remove: bool },
}

/// Snapping grid spacing (canvas px) for Snap to Grid. Estimated.
pub const GRID_STEP: f32 = 40.0;
/// How close (screen px) a dragged point must come to snap. Estimated.
pub const SNAP_PX: f32 = 10.0;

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
    /// Snapping on/off, and which kinds are on (kept while snapping is off)
    pub snap: bool,
    pub snap_contour: bool,
    pub snap_align: bool,
    pub snap_grid: bool,
    /// while dragging: where the point snapped, and the alignment guides shown (vertical?, at)
    pub snap_mark: Option<Vec2>,
    pub guides: Vec<(bool, f32)>,
}

impl Default for Contour {
    fn default() -> Self {
        Contour {
            panel: Id::default(),
            layer: Id::default(),
            strokes: vec![],
            points: vec![],
            marquee: false,
            tip_flat: false,
            drag: None,
            region: vec![],
            moved: false,
            snap: true,
            snap_contour: true,
            snap_align: false,
            snap_grid: false,
            snap_mark: None,
            guides: vec![],
        }
    }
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
        let (sel, layer) = (self.sel, self.layer);
        if let Some(l) = self.proj.panel_mut(sel).and_then(|p| p.layer_mut(layer)) {
            l.strokes = Arc::new(v);
        }
        // right away or in the background (Preferences > Display > Rendering)
        self.redraw_layer(sel, layer);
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
                    let lead = Some((sid, i, vec2(s.points[i].x, s.points[i].y)));
                    self.contour.drag = Some(CDrag::Points { start: cm, orig: strokes.clone(), lead });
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
                            let lead = self.layer_strokes().iter().find(|x| x.id == sid).and_then(|x| x.points.get(ni)).map(|p| (sid, ni, vec2(p.x, p.y)));
                            self.contour.drag = Some(CDrag::Points { start: cm, orig: self.layer_strokes(), lead });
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
            // 5. empty space: lasso or marquee (Alt: the other one; Shift adds; Shift+Alt takes out)
            let remove = inp.shift && inp.alt;
            if !inp.shift {
                self.contour.strokes.clear();
                self.contour.points.clear();
            }
            let marquee = self.contour.marquee ^ (inp.alt && !inp.shift);
            self.contour.region = vec![cm];
            self.contour.drag = Some(CDrag::Region { start: cm, marquee, remove });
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
                CDrag::Points { start, orig, lead } => {
                    let (start, orig, lead) = (*start, orig.clone(), *lead);
                    let mut d = cm - start;
                    // Snapping: the grabbed point snaps; the other selected points move with it
                    self.contour.snap_mark = None;
                    self.contour.guides.clear();
                    if let Some((lsid, li, p0)) = lead {
                        let target = p0 + d;
                        let snapped = self.contour_snap(target, &orig, lsid, li);
                        d = snapped - p0;
                    }
                    if d.length() > 0.0 {
                        let mut v = (*orig).clone();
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
                CDrag::Region { start, marquee, .. } => {
                    if *marquee {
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
        self.contour.snap_mark = None;
        self.contour.guides.clear();
        match drag {
            CDrag::Region { marquee, remove, .. } => {
                let region = std::mem::take(&mut self.contour.region);
                let inside = |p: Vec2| -> bool {
                    if marquee {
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
                    if remove {
                        // Shift+Alt: the points inside leave the selection
                        self.contour.points.retain(|(sid, i)| *sid != s.id || !s.points.get(*i).map(|p| inside(vec2(p.x, p.y))).unwrap_or(false));
                        continue;
                    }
                    let mut any = false;
                    for (i, p) in s.points.iter().enumerate() {
                        if inside(vec2(p.x, p.y)) {
                            any = true;
                            if !self.contour.points.contains(&(s.id, i)) {
                                self.contour.points.push((s.id, i));
                            }
                        }
                    }
                    // a line the shape takes in (or passes through) is selected even without a point inside
                    if !any {
                        any = vector::flatten(s).iter().any(|q| inside(vec2(q.0, q.1)));
                    }
                    if any && !self.contour.strokes.contains(&s.id) {
                        self.contour.strokes.push(s.id);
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
        let marquee = matches!(self.contour.drag, Some(CDrag::Region { marquee: true, .. }));
        if marquee && r.len() == 2 {
            let (a, b) = (self.view.to_screen(r[0]), self.view.to_screen(r[1]));
            draw_rectangle_lines(a.x.min(b.x), a.y.min(b.y), (a.x - b.x).abs(), (a.y - b.y).abs(), 1.0, blue);
        } else if !marquee && !r.is_empty() {
            // the freehand lasso path, up to the pointer (no straight line back to the start)
            let mut pts: Vec<Vec2> = r.iter().map(|p| self.view.to_screen(*p)).collect();
            if ui.inp.down[0] {
                pts.push(ui.inp.mouse);
            }
            for k in 1..pts.len() {
                draw_line(pts[k - 1].x, pts[k - 1].y, pts[k].x, pts[k].y, 1.5, blue);
            }
        }
        // snapping: where the point snapped, and the temporary alignment rulers
        let st = self.stage;
        let orange = Color::new(0.95, 0.55, 0.1, 0.9);
        for (vertical, at) in &self.contour.guides {
            let p = self.view.to_screen(if *vertical { vec2(*at, 0.0) } else { vec2(0.0, *at) });
            if *vertical {
                draw_line(p.x, st.y, p.x, st.y + st.h, 1.0, orange);
            } else {
                draw_line(st.x, p.y, st.x + st.w, p.y, 1.0, orange);
            }
        }
        if let Some(m) = self.contour.snap_mark {
            let q = self.view.to_screen(m);
            draw_circle_lines(q.x, q.y, 6.0, 1.5, Color::new(0.2, 0.75, 0.3, 1.0));
        }
    }

    /// Snap to Grid: the grid shows on the stage while it is on.
    pub fn contour_grid(&self) {
        if !(self.contour.snap && self.contour.snap_grid) {
            return;
        }
        let (w, h) = (self.proj.width as f32, self.proj.height as f32);
        let col = Color::new(0.3, 0.55, 0.9, 0.25);
        let mut x = 0.0;
        while x <= w {
            let (a, b) = (self.view.to_screen(vec2(x, 0.0)), self.view.to_screen(vec2(x, h)));
            draw_line(a.x, a.y, b.x, b.y, 1.0, col);
            x += GRID_STEP;
        }
        let mut y = 0.0;
        while y <= h {
            let (a, b) = (self.view.to_screen(vec2(0.0, y)), self.view.to_screen(vec2(w, y)));
            draw_line(a.x, a.y, b.x, b.y, 1.0, col);
            y += GRID_STEP;
        }
    }

    /// Snapping for a dragged point: Snap to Contour (another point, then any line), Snap and Align
    /// (line up with other points, with temporary guides), Snap to Grid. Returns where it goes.
    pub fn contour_snap(&mut self, target: Vec2, strokes: &[VStroke], lead_sid: Id, lead_i: usize) -> Vec2 {
        if !self.contour.snap {
            return target;
        }
        let tol = SNAP_PX / self.view.zoom.max(0.05);
        // points that move with the drag don't snap to themselves
        let moving = |sid: Id, i: usize| (sid == lead_sid && i == lead_i) || self.contour.points.contains(&(sid, i));
        let lines = || strokes.iter().filter(|s| !matches!(s.kind, StrokeKind::Fill | StrokeKind::Gap));
        if self.contour.snap_contour {
            // another control point first (joins lines end to end)
            let mut best: Option<(f32, Vec2)> = None;
            for s in lines() {
                for (i, p) in s.points.iter().enumerate() {
                    if moving(s.id, i) {
                        continue;
                    }
                    let d = vec2(p.x, p.y).distance(target);
                    if d < tol && best.map(|b| d < b.0).unwrap_or(true) {
                        best = Some((d, vec2(p.x, p.y)));
                    }
                }
            }
            // then the nearest place on another line's contour
            if best.is_none() {
                for s in lines().filter(|s| s.id != lead_sid) {
                    if let Some((seg, t, d)) = vector::nearest_on(s, target.x, target.y) {
                        if d < tol && best.map(|b| d < b.0).unwrap_or(true) {
                            let p = vector::bez(&vector::seg_ctrl(s, seg), t);
                            best = Some((d, vec2(p.0, p.1)));
                        }
                    }
                }
            }
            if let Some((_, p)) = best {
                self.contour.snap_mark = Some(p);
                return p;
            }
        }
        let mut out = target;
        let mut done = (false, false);
        // Snap to Alignment Guides (shared by every tool that snaps)
        if self.guides_snap() {
            let g = self.snap_point_to_guides(target);
            if g != target {
                done = (g.x != target.x, g.y != target.y);
                out = g;
            }
        }
        if self.contour.snap_align {
            // line up with other points: vertical and horizontal guides
            let (mut bx, mut by): (Option<(f32, f32)>, Option<(f32, f32)>) = (None, None);
            for s in lines() {
                for (i, p) in s.points.iter().enumerate() {
                    if moving(s.id, i) {
                        continue;
                    }
                    let (dx, dy) = ((p.x - target.x).abs(), (p.y - target.y).abs());
                    if dx < tol && bx.map(|b| dx < b.0).unwrap_or(true) {
                        bx = Some((dx, p.x));
                    }
                    if dy < tol && by.map(|b| dy < b.0).unwrap_or(true) {
                        by = Some((dy, p.y));
                    }
                }
            }
            if let Some((_, x)) = bx {
                out.x = x;
                done.0 = true;
                self.contour.guides.push((true, x));
            }
            if let Some((_, y)) = by {
                out.y = y;
                done.1 = true;
                self.contour.guides.push((false, y));
            }
        }
        if self.contour.snap_grid {
            if !done.0 {
                out.x = (out.x / GRID_STEP).round() * GRID_STEP;
            }
            if !done.1 {
                out.y = (out.y / GRID_STEP).round() * GRID_STEP;
            }
        }
        if out != target {
            self.contour.snap_mark = Some(out);
        }
        out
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
