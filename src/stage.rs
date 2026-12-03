//! The stage: the drawing canvas, its tools and the view (zoom, pan, rotate).

use crate::app::*;
use crate::model::*;
use crate::raster::{self, Affine, FillMode, IRect, StrokeMode, Tip};
use crate::ui::*;
use crate::vector;
use macroquad::models::{Mesh, Vertex};
use macroquad::prelude::*;
use std::cell::RefCell;

thread_local! {
    static PREVIEW_FONT: RefCell<Option<Option<Font>>> = const { RefCell::new(None) };
}

fn preview_font() -> Option<Font> {
    PREVIEW_FONT.with(|f| {
        let mut f = f.borrow_mut();
        if f.is_none() {
           let loaded = ["C:/Windows/Fonts/arial.ttf", "C:/Windows/Fonts/segoeui.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", "/System/Library/Fonts/Supplemental/Arial.ttf"]
                .iter()
                .find_map(|p| std::fs::read(p).ok())
                .and_then(|b| load_ttf_font_from_bytes(&b).ok());
            *f = Some(loaded);
        }
        f.clone().unwrap()
    })
}

pub fn quad(tex: Option<&Texture2D>, p: [Vec2; 4], col: Color) {
    let v = |q: Vec2, u: f32, w: f32| Vertex::new(q.x, q.y, 0.0, u, w, col);
    draw_mesh(&Mesh { vertices: vec![v(p[0], 0.0, 0.0), v(p[1], 1.0, 0.0), v(p[2], 1.0, 1.0), v(p[3], 0.0, 1.0)], indices: vec![0, 1, 2, 0, 2, 3], texture: tex.cloned() });
}

fn dashed(a: Vec2, b: Vec2, col: Color, th: f32) {
    let len = a.distance(b);
    let n = (len / 6.0).floor() as i32;
    for i in (0..n).step_by(2) {
        let t0 = i as f32 / n as f32;
        let t1 = ((i + 1) as f32 / n as f32).min(1.0);
        let p0 = a.lerp(b, t0);
        let p1 = a.lerp(b, t1);
        draw_line(p0.x, p0.y, p1.x, p1.y, th, col);
    }
}

fn poly_contains(p: Vec2, poly: &[Vec2]) -> bool {
    let mut inside = false;
    let n = poly.len();
    let mut j = n - 1;
    for i in 0..n {
        let (a, b) = (poly[i], poly[j]);
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            inside = !inside;
        }
        j = i;
    }
    inside
}

impl App {
    pub fn canvas_pt(&self, c: Vec2) -> Vec2 {
        self.view.to_screen(c)
    }
    fn corners_of(&self, m: &Affine, w: f32, h: f32) -> [Vec2; 4] {
        let f = |x: f32, y: f32| {
            let (a, b) = m.apply(x, y);
            self.view.to_screen(vec2(a, b))
        };
        [f(0.0, 0.0), f(w, 0.0), f(w, h), f(0.0, h)]
    }
    pub fn canvas_corners(&self) -> [Vec2; 4] {
        let (w, h) = (self.proj.width as f32, self.proj.height as f32);
        self.corners_of(&Affine::IDENTITY, w, h)
    }

    pub fn fit_view(&mut self, area: Rect) {
        let (w, h) = (self.proj.width as f32, self.proj.height as f32);
        self.view.zoom = ((area.w - 60.0) / w).min((area.h - 60.0) / h).max(0.05);
        self.view.pan = vec2(w / 2.0, h / 2.0);
        self.view.rot = 0.0;
    }

    fn onion_texture(&mut self, id: Id, prev: bool) -> Option<Texture2D> {
        let p = self.proj.panel(id)?;
        let key = p.look_key();
        if let Some((k, t, pv)) = self.onion_tex.get(&id) {
            if *k == key && *pv == prev {
                return Some(t.clone());
            }
        }
        let comp = raster::composite(p, self.proj.width, self.proj.height, None);
        let tint = if prev { [215, 50, 50] } else { [40, 150, 80] };
        let px = raster::onion_tint(&comp, tint, 0.45);
        let t = Texture2D::from_rgba8(self.proj.width as u16, self.proj.height as u16, &px);
        self.onion_tex.insert(id, (key, t.clone(), prev));
        Some(t)
    }

    // ------------------------------------------------------------ drawing the stage
    pub fn stage_ui(&mut self, ui: &mut Ui, r: Rect) {
        ui.drawn.insert("stage");
        let status_h = 22.0;
        let area = Rect::new(r.x, r.y, r.w, r.h - status_h);
        self.stage = area;
        draw_rectangle(area.x, area.y, area.w, area.h, C_STAGE);
        let new_center = vec2(area.x + area.w / 2.0, area.y + area.h / 2.0);
        if self.fit_pending {
            self.view.center = new_center;
            self.fit_view(area);
            self.fit_pending = false;
        }
        self.view.center = new_center;
        let (w, h) = (self.proj.width, self.proj.height);
        // during playback the stage shows what the camera sees
        let mut saved_view: Option<(f32, Vec2, f32)> = None;
        let mut cam_fit = 0.0;
        let camera_view = self.docking.layout.camera_view;
        if self.playing || camera_view {
            let cam = self.current_camera();
            if !cam.is_home(w, h) || camera_view {
                cam_fit = ((area.w - 60.0) / w as f32).min((area.h - 60.0) / h as f32).max(0.05);
                saved_view = Some((self.view.zoom, self.view.pan, self.view.rot));
                self.view.zoom = cam_fit * cam.zoom;
                self.view.pan = vec2(cam.x, cam.y);
                self.view.rot = -cam.rotation;
            }
        }
        ui.clip(Some(area));
        let cc = self.canvas_corners();
        // paper with a soft shadow
        let sh = [cc[0] + vec2(3.0, 3.0), cc[1] + vec2(3.0, 3.0), cc[2] + vec2(3.0, 3.0), cc[3] + vec2(3.0, 3.0)];
        quad(None, sh, Color::new(0.0, 0.0, 0.0, 0.12));
        quad(None, cc, WHITE);

        // onion skin: previous panels in red, next panels in green
        if self.onion && !self.playing {
            let refs = self.proj.refs();
            let i = self.proj.flat_index(self.sel);
            for k in 1..=self.onion_count as usize {
                if i >= k {
                    if let Some(t) = self.onion_texture(refs[i - k].id, true) {
                        quad(Some(&t), cc, Color::new(1.0, 1.0, 1.0, 1.0 / k as f32));
                    }
                }
                if i + k < refs.len() {
                    if let Some(t) = self.onion_texture(refs[i + k].id, false) {
                        quad(Some(&t), cc, Color::new(1.0, 1.0, 1.0, 1.0 / k as f32));
                    }
                }
            }
        }

        // layers bottom to top
        let stack = self.panel().render_stack();
        let sel = self.sel;
        for (li, op) in stack {
            let l = self.proj.panel(sel).unwrap().layers[li].clone();
            if let Some(t) = self.tex.get(&l, w, h) {
                quad(Some(&t), cc, Color::new(1.0, 1.0, 1.0, op));
            }
            if let Some(f) = &self.floating {
                if f.layer == l.id && f.panel == sel {
                    let fc = self.corners_of(&f.m, f.w as f32, f.h as f32);
                    quad(Some(&f.tex), fc, Color::new(1.0, 1.0, 1.0, op));
                }
            }
        }
        // a floating selection on a hidden or empty layer still shows
        if let Some(f) = &self.floating {
            let shown = self.panel().render_stack().iter().any(|(li, _)| self.panel().layers[*li].id == f.layer);
            if !shown {
                let fc = self.corners_of(&f.m, f.w as f32, f.h as f32);
                quad(Some(&f.tex), fc, WHITE);
            }
        }

        // camera frame and safe areas
        for i in 0..4 {
            let (a, b) = (cc[i], cc[(i + 1) % 4]);
            draw_line(a.x, a.y, b.x, b.y, 1.0, Color::new(0.55, 0.55, 0.55, 1.0));
        }
        if self.safe_area {
            for f in [0.9f32, 0.8] {
                let m = Affine::translate(w as f32 * (1.0 - f) / 2.0, h as f32 * (1.0 - f) / 2.0);
                let c = self.corners_of(&m, w as f32 * f, h as f32 * f);
                for i in 0..4 {
                    dashed(c[i], c[(i + 1) % 4], Color::new(0.35, 0.35, 0.35, 0.8), 1.0);
                }
            }
        }

        if let Some((z, p, r)) = saved_view {
            // hide what lies outside the camera frame
            let fw = w as f32 * cam_fit;
            let fh = h as f32 * cam_fit;
            let (cx, cy) = (self.view.center.x, self.view.center.y);
            let bg = Color::new(0.16, 0.16, 0.16, 1.0);
            draw_rectangle(area.x, area.y, area.w, cy - fh / 2.0 - area.y, bg);
            draw_rectangle(area.x, cy + fh / 2.0, area.w, area.y + area.h - (cy + fh / 2.0), bg);
            draw_rectangle(area.x, cy - fh / 2.0, cx - fw / 2.0 - area.x, fh, bg);
            draw_rectangle(cx + fw / 2.0, cy - fh / 2.0, area.x + area.w - (cx + fw / 2.0), fh, bg);
            if !camera_view {
                self.view.zoom = z;
                self.view.pan = p;
                self.view.rot = r;
            }
        }
        self.stage_overlays(ui);
        ui.clip(None);
        self.stage_input(ui, area);
        self.stage_status(ui, Rect::new(r.x, r.y + r.h - status_h, r.w, status_h));
    }

    fn stage_overlays(&mut self, ui: &mut Ui) {
        let m = ui.inp.mouse;
        let col = Color::new(0.1, 0.5, 0.9, 1.0);
        // brush outline
        if self.tool.draws() && self.stage.contains(m) && self.pan_drag.is_none() {
            let r = self.props.size_of(self.tool) / 2.0 * self.view.zoom;
            draw_circle_lines(m.x, m.y, r.max(1.5), 1.0, Color::new(0.2, 0.2, 0.2, 0.7));
            draw_circle_lines(m.x, m.y, r.max(1.5) + 1.0, 1.0, Color::new(1.0, 1.0, 1.0, 0.6));
        }
        // shape preview
        if let Some((a, b)) = self.shape {
            let (a, b) = self.constrain(a, b, ui.inp.shift);
            let pts: Vec<Vec2> = match self.tool {
                Tool::Line | Tool::CloseGap => vec![a, b],
                Tool::Rect => raster::rect_points((a.x, a.y), (b.x, b.y)).into_iter().map(|p| vec2(p.0, p.1)).collect(),
                _ => raster::ellipse_points((a.x, a.y), (b.x, b.y)).into_iter().map(|p| vec2(p.0, p.1)).collect(),
            };
            let c = Color::from_rgba(self.color[0], self.color[1], self.color[2], 255);
            let th = (self.props.size_of(self.tool) * self.view.zoom).max(1.0);
            let n = pts.len();
            for i in 0..n {
                if matches!(self.tool, Tool::Line | Tool::CloseGap) && i == 1 {
                    break;
                }
                let p0 = self.view.to_screen(pts[i]);
                let p1 = self.view.to_screen(pts[(i + 1) % n]);
                draw_line(p0.x, p0.y, p1.x, p1.y, th, c);
            }
        }
        // polyline in progress
        if !self.poly.is_empty() {
            let c = Color::from_rgba(self.color[0], self.color[1], self.color[2], 255);
            let th = (self.props.size_of(Tool::Polyline) * self.view.zoom).max(1.0);
            for i in 0..self.poly.len() {
                let p0 = self.view.to_screen(self.poly[i]);
                let p1 = if i + 1 < self.poly.len() { self.view.to_screen(self.poly[i + 1]) } else { m };
                draw_line(p0.x, p0.y, p1.x, p1.y, th, c);
                draw_circle(p0.x, p0.y, 3.0, col);
            }
        }
        // marquee / lasso
        if let Some((a, b)) = self.marquee {
            let pts = [a, vec2(b.x, a.y), b, vec2(a.x, b.y)].map(|p| self.view.to_screen(p));
            for i in 0..4 {
                dashed(pts[i], pts[(i + 1) % 4], col, 1.5);
            }
        }
        if self.lasso.len() > 1 {
            for i in 0..self.lasso.len() {
                let p0 = self.view.to_screen(self.lasso[i]);
                let p1 = self.view.to_screen(self.lasso[(i + 1) % self.lasso.len()]);
                draw_line(p0.x, p0.y, p1.x, p1.y, 1.5, col);
            }
        }
        if self.tool == Tool::Contour {
            self.contour_overlay(ui);
        }
        self.camera_overlay(ui);
        // invisible gap lines show while painting
        if self.tool.paints() || matches!(self.tool, Tool::CloseGap | Tool::Contour) {
            for g in self.layer_strokes().iter().filter(|s| s.kind == StrokeKind::Gap) {
                let pts = vector::flatten(g);
                for k in 1..pts.len() {
                    let a = self.view.to_screen(vec2(pts[k - 1].0, pts[k - 1].1));
                    let b = self.view.to_screen(vec2(pts[k].0, pts[k].1));
                    dashed(a, b, Color::new(0.1, 0.75, 0.85, 1.0), 1.5);
                }
            }
        }
        if self.tool == Tool::EditGradient {
            if let Some((sid, _)) = self.grad_edit {
                if let Some(g) = self.layer_strokes().iter().find(|s| s.id == sid).and_then(|s| s.fill).and_then(|f| f.grad) {
                    let a = self.view.to_screen(vec2(g.a.0, g.a.1));
                    let b = self.view.to_screen(vec2(g.b.0, g.b.1));
                    draw_line(a.x, a.y, b.x, b.y, 1.5, Color::new(0.1, 0.45, 0.95, 1.0));
                    for (p, fill) in [(a, true), (b, false)] {
                        draw_circle(p.x, p.y, 6.0, if fill { Color::new(0.1, 0.45, 0.95, 1.0) } else { WHITE });
                        draw_circle_lines(p.x, p.y, 6.0, 1.5, Color::new(0.1, 0.45, 0.95, 1.0));
                    }
                }
            }
        }
        // transform box
        if let Some(f) = &self.floating {
            let c = self.corners_of(&f.m, f.w as f32, f.h as f32);
            for i in 0..4 {
                dashed(c[i], c[(i + 1) % 4], col, 1.5);
            }
            for p in c.iter() {
                draw_rectangle(p.x - 4.0, p.y - 4.0, 8.0, 8.0, WHITE);
                draw_rectangle_lines(p.x - 4.0, p.y - 4.0, 8.0, 8.0, 1.5, col);
            }
            for i in 0..4 {
                let p = (c[i] + c[(i + 1) % 4]) / 2.0;
                draw_rectangle(p.x - 3.0, p.y - 3.0, 6.0, 6.0, col);
            }
            let (rh, top) = self.rotate_handle(&c);
            draw_line(top.x, top.y, rh.x, rh.y, 1.0, col);
            draw_circle(rh.x, rh.y, 5.0, WHITE);
            draw_circle_lines(rh.x, rh.y, 5.0, 1.5, col);
        }
        // text being typed
        if let Some((pos, text)) = &self.text_edit {
            let size = self.props.text_size;
            let font = preview_font();
            let c = Color::from_rgba(self.color[0], self.color[1], self.color[2], 255);
            let lines: Vec<&str> = text.split('\n').collect();
            for (i, line) in lines.iter().enumerate() {
                let base = self.view.to_screen(vec2(pos.x, pos.y + size + i as f32 * size * 1.25));
                draw_text_ex(line, base.x, base.y, TextParams { font: font.as_ref(), font_size: (size * self.view.zoom).max(1.0) as u16, color: c, rotation: self.view.rot, ..Default::default() });
            }
            let tl = self.view.to_screen(*pos);
            let caret_line = lines.len() as f32 - 1.0;
            let last = lines.last().copied().unwrap_or("");
            let tw = measure_text(last, font.as_ref(), (size * self.view.zoom).max(1.0) as u16, 1.0).width;
            let cy = tl.y + caret_line * size * 1.25 * self.view.zoom;
            if (ui.inp.time * 2.0) as i64 % 2 == 0 {
                draw_line(tl.x + tw + 1.0, cy, tl.x + tw + 1.0, cy + size * 1.2 * self.view.zoom, 1.5, col);
            }
            draw_rectangle_lines(tl.x - 3.0, tl.y - 3.0, tw.max(20.0) + 8.0, (caret_line + 1.0) * size * 1.25 * self.view.zoom + 6.0, 1.0, col);
        }
    }

    fn rotate_handle(&self, c: &[Vec2; 4]) -> (Vec2, Vec2) {
        let top = (c[0] + c[1]) / 2.0;
        let center = (c[0] + c[2]) / 2.0;
        let dir = (top - center).normalize_or_zero();
        let dir = if dir == Vec2::ZERO { vec2(0.0, -1.0) } else { dir };
        (top + dir * 24.0, top)
    }

    fn constrain(&self, a: Vec2, b: Vec2, shift: bool) -> (Vec2, Vec2) {
        if !shift {
            return (a, b);
        }
        let d = b - a;
        if self.tool == Tool::Line || self.tool == Tool::Polyline {
            let ang = d.y.atan2(d.x);
            let snap = (ang / (std::f32::consts::PI / 4.0)).round() * std::f32::consts::PI / 4.0;
            let len = d.length();
            return (a, a + vec2(snap.cos(), snap.sin()) * len);
        }
        let s = d.x.abs().max(d.y.abs());
        (a, a + vec2(s * d.x.signum(), s * d.y.signum()))
    }

    // ------------------------------------------------------------ input
    fn stage_input(&mut self, ui: &mut Ui, area: Rect) {
        let id = hid("stage");
        let inp = ui.inp.clone();
        let over = ui.over(area) && (ui.active == 0 || ui.active == id);
        let cm = self.view.to_canvas(inp.mouse);

        // typing into a text box on the canvas
        if self.text_edit.is_some() && ui.focus == 0 {
            if let Some((_, t)) = &mut self.text_edit {
                for c in &inp.chars {
                    t.push(*c);
                }
                for k in &inp.keys {
                    match k {
                        KeyCode::Backspace => {
                            t.pop();
                        }
                        KeyCode::Enter | KeyCode::KpEnter => {
                            if inp.ctrl {
                                self.commit_text();
                                return;
                            }
                            t.push('\n');
                        }
                        KeyCode::Escape => {
                            self.text_edit = None;
                            return;
                        }
                        _ => {}
                    }
                }
            }
        }

        // zoom with the wheel
        if over && inp.wheel.y != 0.0 && ui.active == 0 {
            let f = 1.15f32.powf(inp.wheel.y.clamp(-3.0, 3.0));
            self.zoom_by(f, inp.mouse);
        }
        if over {
            match self.tool {
                Tool::Hand => ui.want_cursor = miniquad::CursorIcon::Move,
                Tool::Text => ui.want_cursor = miniquad::CursorIcon::Text,
                Tool::Brush | Tool::Pencil | Tool::Eraser | Tool::Stencil | Tool::Stamp | Tool::Line | Tool::Rect | Tool::Ellipse | Tool::Polyline | Tool::Paint | Tool::PaintUnpainted | Tool::Unpaint | Tool::CloseGap | Tool::EditGradient | Tool::Dropper => {
                    ui.want_cursor = miniquad::CursorIcon::Crosshair
                }
                _ => {}
            }
        }

        // panning: middle mouse, space + drag, or the Hand tool
        let pan_start = over && ui.active == 0 && (inp.pressed[2] || (inp.pressed[0] && (self.space_down || self.tool == Tool::Hand)));
        if pan_start {
            ui.active = id;
            self.pan_drag = Some((inp.mouse, self.view.pan, 0.0, 0.0));
            if self.space_down {
                self.space_used = true;
            }
            ui.inp.pressed[0] = false;
            return;
        }
        if let Some((start, pan0, _, _)) = self.pan_drag {
            if inp.down[0] || inp.down[2] {
                let d = inp.mouse - start;
                let (s, c) = (-self.view.rot).sin_cos();
                let dc = vec2(d.x * c - d.y * s, d.x * s + d.y * c) / self.view.zoom;
                self.view.pan = pan0 - dc;
                ui.want_cursor = miniquad::CursorIcon::Move;
            } else {
                self.pan_drag = None;
            }
            return;
        }

        // zoom tool: click to zoom in (Alt: out), drag sideways for smooth zoom
        if self.tool == Tool::Zoom {
            if over && inp.pressed[0] && ui.active == 0 {
                ui.active = id;
                self.zoom_drag = Some((inp.mouse, self.view.zoom, cm));
            }
            if let Some((start, z0, _)) = self.zoom_drag {
                if inp.down[0] {
                    let dx = inp.mouse.x - start.x;
                    if dx.abs() > 4.0 {
                        let target = (z0 * 1.01f32.powf(dx)).clamp(0.05, 16.0);
                        let f = target / self.view.zoom;
                        self.zoom_by(f, start);
                    }
                } else {
                    if (inp.mouse - start).length() <= 4.0 {
                        self.zoom_by(if inp.alt { 0.8 } else { 1.25 }, start);
                    }
                    self.zoom_drag = None;
                }
            }
            return;
        }
        if self.tool == Tool::RotateView {
            if over && inp.pressed[0] && ui.active == 0 {
                ui.active = id;
                if inp.double {
                    self.view.rot = 0.0;
                } else {
                    let a = (inp.mouse - self.view.center).to_angle();
                    self.rot_drag = Some((a, self.view.rot));
                }
            }
            if let Some((a0, r0)) = self.rot_drag {
                if inp.down[0] {
                    let a = (inp.mouse - self.view.center).to_angle();
                    let mut r = r0 + a - a0;
                    if inp.shift {
                        r = (r / (std::f32::consts::PI / 12.0)).round() * std::f32::consts::PI / 12.0;
                    }
                    self.view.rot = r;
                } else {
                    self.rot_drag = None;
                }
            }
            return;
        }

        if self.playing && over && inp.pressed[0] {
            self.pause();
        }

        // colour picking: Dropper, or Alt+click with a painting tool
        if over && inp.pressed[0] && ui.active == 0 && (self.tool == Tool::Dropper || (inp.alt && self.tool.draws())) {
            ui.active = id;
            self.pick_colour(cm);
            return;
        }
        if self.tool == Tool::Dropper && ui.active == id && inp.down[0] {
            self.pick_colour(cm);
            return;
        }

        if over && inp.pressed[0] && ui.active == 0 && !self.tool_available(self.tool) {
            ui.active = id;
            let m = self.unavailable_message(self.tool);
            self.say(m);
            return;
        }
        let bitmap = self.active_is_bitmap();
        let hidden = self.panel().layer(self.layer).map(|l| !l.visible).unwrap_or(false);
        let wants_pixels = self.tool.draws() || matches!(self.tool, Tool::Contour | Tool::Paint | Tool::PaintUnpainted | Tool::Unpaint | Tool::CloseGap | Tool::EditGradient | Tool::Line | Tool::Rect | Tool::Ellipse | Tool::Polyline | Tool::Text) || self.tool.selects();
        if over && inp.pressed[0] && ui.active == 0 && wants_pixels && (!bitmap || hidden) && self.floating.is_none() {
            ui.active = id;
            self.say(if !bitmap { "Pick a drawing layer first (groups hold layers, they can't be drawn on)" } else { "This layer is hidden - show it to draw on it" });
            return;
        }

        if self.tool == Tool::Contour {
            self.contour_input(ui, over, cm);
            return;
        }
        if self.tool == Tool::Camera {
            self.camera_input(ui, over, cm);
            return;
        }

        // ---- brush-like tools
        if self.tool.draws() {
            if over && inp.pressed[0] && ui.active == 0 {
                ui.active = id;
                self.begin_stroke(cm, inp.pressure);
            }
            if self.stroke.is_some() {
                let mut pts: Vec<(Vec2, f32)> = inp.samples.iter().map(|s| (self.view.to_canvas(vec2(s.x, s.y)), s.pressure)).collect();
                if pts.is_empty() || !inp.down[0] {
                    pts.push((cm, inp.pressure));
                }
                for (p, pr) in pts {
                    self.stroke_to(p, pr);
                }
                self.flush_stroke();
                if !inp.down[0] {
                    self.end_stroke();
                }
            }
            return;
        }

        match self.tool {
            Tool::Paint | Tool::PaintUnpainted | Tool::Unpaint => {
                // click: paint one zone; drag a lasso or marquee: paint every zone inside it
                if over && inp.pressed[0] && ui.active == 0 {
                    ui.active = id;
                    self.lasso = vec![cm];
                    self.marquee = None;
                }
                if ui.active == id && !self.lasso.is_empty() {
                    let start = self.lasso[0];
                    let moved = self.view.to_screen(start).distance(inp.mouse) > 4.0 || self.lasso.len() > 1 || self.marquee.is_some();
                    // Alt switches to the other selection mode while held
                    let marquee = self.props.paint_marquee != inp.alt;
                    if inp.down[0] {
                        if moved {
                            if marquee {
                                self.lasso.truncate(1);
                                self.marquee = Some((start, cm));
                            } else {
                                self.marquee = None;
                                if self.lasso.last().map(|l| l.distance(cm) > 2.0 / self.view.zoom).unwrap_or(true) {
                                    self.lasso.push(cm);
                                }
                            }
                        }
                    } else {
                        let (w, h) = (self.proj.width, self.proj.height);
                        let lasso = std::mem::take(&mut self.lasso);
                        let mq = self.marquee.take();
                        if !moved {
                            self.fill_at(start);
                        } else {
                            let mut mask = vec![0u8; (w * h) as usize];
                            let rect = if let Some((a, b)) = mq {
                                let pts = raster::rect_points((a.x, a.y), (b.x, b.y));
                                raster::fill_polygon(&mut mask, w, h, &pts, 1.0)
                            } else if lasso.len() >= 3 {
                                let pts: Vec<(f32, f32)> = lasso.iter().map(|p| (p.x, p.y)).collect();
                                raster::fill_polygon(&mut mask, w, h, &pts, 1.0)
                            } else {
                                IRect::EMPTY
                            };
                            self.paint_region(&mask, rect);
                        }
                    }
                }
            }
            Tool::EditGradient => self.gradient_input(ui, over, cm),
            Tool::CloseGap => {
                if over && inp.pressed[0] && ui.active == 0 {
                    ui.active = id;
                    self.shape = Some((cm, cm));
                }
                if let Some((a, _)) = self.shape {
                    if inp.down[0] {
                        self.shape = Some((a, cm));
                    } else {
                        self.shape = None;
                        self.close_gap(a, cm);
                    }
                }
            }
            Tool::Line | Tool::Rect | Tool::Ellipse => {
                if over && inp.pressed[0] && ui.active == 0 {
                    ui.active = id;
                    self.shape = Some((cm, cm));
                }
                if let Some((a, _)) = self.shape {
                    if inp.down[0] {
                        self.shape = Some((a, cm));
                    } else {
                        let (a, b) = self.constrain(a, cm, inp.shift);
                        self.shape = None;
                        self.draw_shape(a, b);
                    }
                }
            }
            Tool::Polyline => {
                if over && inp.pressed[0] && ui.active == 0 {
                    ui.active = id;
                    if inp.double && self.poly.len() >= 2 {
                        self.finish_polyline(false);
                        self.poly.clear();
                    } else if self.poly.len() >= 3 && self.view.to_screen(self.poly[0]).distance(inp.mouse) < 9.0 {
                        self.finish_polyline(true);
                        self.poly.clear();
                    } else {
                        let p = if let Some(last) = self.poly.last() { self.constrain(*last, cm, inp.shift).1 } else { cm };
                        self.poly.push(p);
                    }
                }
            }
            Tool::Text => {
                if over && inp.pressed[0] && ui.active == 0 {
                    ui.active = id;
                    self.commit_text();
                    ui.focus = 0;
                    self.text_edit = Some((cm, String::new()));
                }
            }
            Tool::Select | Tool::Cutter | Tool::SelectColour | Tool::LayerTransform => self.selection_input(ui, over, cm),
            _ => {}
        }
    }

    fn pick_colour(&mut self, c: Vec2) {
        let (w, h) = (self.proj.width, self.proj.height);
        let (x, y) = (c.x.floor() as i32, c.y.floor() as i32);
        if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 {
            return;
        }
        let comp = raster::composite(self.panel(), w, h, Some([255, 255, 255]));
        let i = ((y as u32 * w + x as u32) * 4) as usize;
        self.color = [comp[i], comp[i + 1], comp[i + 2]];
    }

    // ------------------------------------------------------------ strokes
    fn begin_stroke(&mut self, c: Vec2, pressure: f32) {
        self.commit_pending();
        self.checkpoint();
        let (sel, layer) = (self.sel, self.layer);
        let (w, h) = (self.proj.width, self.proj.height);
        let Some(l) = self.proj.panel_mut(sel).and_then(|p| p.layer_mut(layer)) else { return };
        let orig = l.pixels.clone().unwrap_or_else(|| std::sync::Arc::new(vec![0u8; (w * h * 4) as usize]));
        l.pixels = Some(std::sync::Arc::new((*orig).clone()));
        l.version = new_version();
        self.stroke = Some(Stroke {
            panel: sel,
            layer,
            orig,
            mask: vec![0u8; (w * h) as usize],
            last: c,
            last_p: pressure,
            smooth: c,
            carry: 0.0,
            dirty: IRect::EMPTY,
            angle: 0.0,
            pts: vec![VPoint { x: c.x, y: c.y, p: pressure, hin: (0.0, 0.0), hout: (0.0, 0.0) }],
        });
        // the first dab makes a dot on a simple click
        self.dab_at(c, pressure, 0.0);
    }

    fn tip(&self) -> Tip {
        match self.tool {
            Tool::Pencil => Tip::Pencil,
            Tool::Stamp => Tip::Stamp(self.props.stamp),
            Tool::Eraser => Tip::Round { hardness: 0.85 },
            _ => Tip::Round { hardness: self.props.hardness },
        }
    }

    fn radius_for(&self, pressure: f32) -> f32 {
        let size = self.props.size_of(self.tool);
        let p = pressure.clamp(0.0, 1.0);
        let f = if self.props.pressure_size {
            match self.tool {
                Tool::Pencil => 0.55 + 0.45 * p,
                Tool::Stamp => 0.6 + 0.4 * p,
                _ => 0.12 + 0.88 * p,
            }
        } else {
            1.0
        };
        (size / 2.0 * f).max(0.5)
    }

    fn dab_at(&mut self, c: Vec2, pressure: f32, angle: f32) {
        let r = self.radius_for(pressure);
        let alpha = if self.props.pressure_opacity || self.tool == Tool::Pencil { (0.25 + 0.75 * pressure).min(1.0) } else { 1.0 };
        let tip = self.tip();
        let (w, h) = (self.proj.width, self.proj.height);
        if let Some(st) = &mut self.stroke {
            let rect = raster::dab(&mut st.mask, w, h, c.x, c.y, r, alpha, tip, angle);
            st.dirty = st.dirty.union(&rect);
        }
    }

    fn stroke_to(&mut self, p: Vec2, pressure: f32) {
        let smoothing = if self.tool == Tool::Stamp { 0.0 } else { self.props.smoothing };
        let Some(st) = &mut self.stroke else { return };
        st.smooth += (p - st.smooth) * (1.0 - smoothing * 0.85);
        let target = st.smooth;
        let from = st.last;
        let p0 = st.last_p;
        let d = target - from;
        let len = d.length();
        if len < 0.01 {
            st.last_p = pressure;
            return;
        }
        let dir = d / len;
        let angle = dir.y.atan2(dir.x) + std::f32::consts::FRAC_PI_2;
        let mut t = st.carry;
        let mut dabs = vec![];
        while t <= len {
            let k = t / len;
            let pr = p0 + (pressure - p0) * k;
            dabs.push((from + dir * t, pr));
            let r = self.radius_for(pr);
            let spacing = match self.tool {
                Tool::Stamp => (r * 2.0 * self.props.stamp_spacing).max(2.0),
                Tool::Pencil => (r * 0.3).max(0.35),
                _ => (r * 0.15).max(0.35),
            };
            t += spacing;
        }
        if let Some(st) = &mut self.stroke {
            st.carry = t - len;
            st.last = target;
            st.last_p = pressure;
            st.angle = angle;
            st.pts.push(VPoint { x: target.x, y: target.y, p: pressure, hin: (0.0, 0.0), hout: (0.0, 0.0) });
        }
        for (q, pr) in dabs {
            self.dab_at(q, pr, if self.tool == Tool::Stamp { angle } else { 0.0 });
        }
    }

    /// Recompose the touched area of the layer and upload just that part to the GPU.
    fn flush_stroke(&mut self) {
        let (w, h) = (self.proj.width, self.proj.height);
        let mode = match self.tool {
            Tool::Eraser => StrokeMode::Erase,
            Tool::Stencil => StrokeMode::Stencil,
            _ => StrokeMode::Paint,
        };
        let (color, opacity) = (self.color, self.props.opacity);
        let Some(st) = self.stroke.take() else { return };
        let rect = st.dirty.clamp(w, h);
        if !rect.is_empty() {
            if let Some(l) = self.proj.panel_mut(st.panel).and_then(|p| p.layer_mut(st.layer)) {
                if let Some(px) = &mut l.pixels {
                    let px = std::sync::Arc::make_mut(px);
                    raster::apply_stroke(px, &st.orig, &st.mask, w, rect, mode, color, opacity);
                }
                let l = l.clone();
                if let Some(t) = self.tex.get(&l, w, h) {
                    let px = l.pixels.as_ref().unwrap();
                    let mut bytes = Vec::with_capacity((rect.w() * rect.h() * 4) as usize);
                    for y in rect.y0..rect.y1 {
                        let s = ((y as u32 * w + rect.x0 as u32) * 4) as usize;
                        bytes.extend_from_slice(&px[s..s + rect.w() as usize * 4]);
                    }
                    let img = Image { bytes, width: rect.w() as u16, height: rect.h() as u16 };
                    t.update_part(&img, rect.x0, rect.y0, rect.w(), rect.h());
                }
            }
        }
        let mut st = st;
        st.dirty = IRect::EMPTY;
        self.stroke = Some(st);
    }

    /// The look of a new editable line, from the current tool settings.
    pub fn new_vstroke(&self, points: Vec<VPoint>) -> VStroke {
        let kind = match self.tool {
            Tool::Brush => StrokeKind::Brush,
            Tool::Pencil => StrokeKind::Pencil,
            Tool::Eraser => StrokeKind::Eraser,
            Tool::Stencil => StrokeKind::Stencil,
            Tool::Stamp => StrokeKind::Stamp(crate::raster::StampShape::ALL.iter().position(|s| *s == self.props.stamp).unwrap_or(0) as u8),
            _ => StrokeKind::Shape,
        };
        VStroke {
            id: new_id(),
            kind,
            color: self.color,
            opacity: if self.tool == Tool::Eraser { 1.0 } else { self.props.opacity },
            size: self.props.size_of(self.tool),
            hardness: self.props.hardness,
            pressure_size: self.props.pressure_size,
            pressure_opacity: self.props.pressure_opacity,
            spacing: self.props.stamp_spacing,
            closed: false,
            filled: false,
            cap_start: Cap::Round,
            cap_end: Cap::Round,
            points,
            fill: None,
        }
    }

    fn end_stroke(&mut self) {
        if let Some(st) = self.stroke.take() {
            let rec = self.new_vstroke(st.pts.clone());
            if let Some(l) = self.proj.panel_mut(st.panel).and_then(|p| p.layer_mut(st.layer)) {
                // on vector layers the line stays editable; bitmap layers keep only the pixels
                if l.kind == LayerKind::Vector {
                    if l.strokes.is_empty() {
                        l.base = if st.orig.chunks_exact(4).any(|c| c[3] != 0) { Some(st.orig.clone()) } else { None };
                    }
                    std::sync::Arc::make_mut(&mut l.strokes).push(rec);
                }
                // a new version so thumbnails, onion skin and saving see the finished stroke
                let nv = new_version();
                let old = l.version;
                l.version = nv;
                if let Some(e) = self.tex.map.get_mut(&l.id) {
                    if e.0 == old {
                        e.0 = nv;
                    }
                }
            }
        }
        self.touch();
    }

    // ------------------------------------------------------------ fill, shapes, text
    /// One Paint click (no undo step of its own).
    fn fill_one(&mut self, c: Vec2) -> Result<(), &'static str> {
        let (w, h) = (self.proj.width, self.proj.height);
        let (sx, sy) = (c.x.floor() as i32, c.y.floor() as i32);
        if sx < 0 || sy < 0 || sx >= w as i32 || sy >= h as i32 {
            return Err("");
        }
        let mode: u8 = match self.tool {
            Tool::PaintUnpainted => 1,
            Tool::Unpaint => 2,
            _ => 0,
        };
        let (sel, layer) = (self.sel, self.layer);
        let kind = self.active_kind();
        let own = self.panel().layer(layer).and_then(|l| l.pixels.as_ref().map(|p| (**p).clone())).unwrap_or_else(|| vec![0; (w * h * 4) as usize]);
        let gaps = self.panel().layer(layer).map(|l| vector::gaps_of(&l.strokes)).unwrap_or_default();
        // what decides the zone: the layer's own lines (always on vector layers), or every visible layer
        let reference = if kind == LayerKind::Bitmap && self.props.sample_all && mode == 0 { raster::composite(self.panel(), w, h, None) } else { vector::with_gaps(&own, w, h, &gaps) };
        let tol = self.props.tolerance as u8;
        let grad = if self.swatch > 0 && mode != 2 {
            raster::zone(&reference, w, h, sx, sy, tol).map(|(_, r)| {
                let cy = (r.y0 + r.y1) as f32 / 2.0;
                let cx = (r.x0 + r.x1) as f32 / 2.0;
                if self.swatch == 2 {
                    Gradient { radial: true, a: (cx, cy), b: (r.x1 as f32, cy), c2: self.color2 }
                } else {
                    Gradient { radial: false, a: (r.x0 as f32, cy), b: (r.x1 as f32, cy), c2: self.color2 }
                }
            })
        } else {
            None
        };
        let spec = FillSpec { mode, tolerance: tol, gap: self.props.gap as u32, grad };
        if kind == LayerKind::Vector && mode == 2 {
            // remove the paint itself, never the lines
            let hit = self.fills_at(c, false);
            if hit.is_empty() {
                return Err("Nothing painted there");
            }
            let v: Vec<VStroke> = self.layer_strokes().iter().filter(|s| !hit.contains(&s.id)).cloned().collect();
            self.set_layer_strokes(v);
            return Ok(());
        }
        if kind == LayerKind::Vector {
            // recorded, so the paint follows the lines when they are reshaped
            let mut rec = self.new_vstroke(vec![vector::plain(c.x, c.y)]);
            rec.kind = StrokeKind::Fill;
            rec.size = 0.0;
            rec.fill = Some(spec);
            let mut test = own.clone();
            if !vector::render_fill(&mut test, w, h, &rec, &gaps) {
                return Err(match mode {
                    1 => "That area is already painted",
                    2 => "Nothing painted there",
                    _ => "Nothing to paint there",
                });
            }
            self.add_vstroke(sel, layer, rec);
            return Ok(());
        }
        let c1 = self.color;
        let shade = move |x: usize, y: usize| vector::shade_at(c1, &grad, x, y);
        let fmode = match mode {
            1 => FillMode::PaintUnpainted,
            2 => FillMode::Unpaint,
            _ => FillMode::Paint,
        };
        let opacity = self.props.opacity;
        let Some(px) = self.layer_pixels_mut(sel, layer) else { return Err("") };
        match raster::fill(px, &reference, w, h, sx, sy, &shade, opacity, tol, spec.gap, fmode) {
            Some(_) => Ok(()),
            None => Err(if mode == 1 { "That area is already painted" } else { "Nothing to paint there" }),
        }
    }

    fn fill_at(&mut self, c: Vec2) {
        self.checkpoint();
        match self.fill_one(c) {
            Ok(()) => self.touch(),
            Err(m) => {
                self.undo.pop();
                if !m.is_empty() {
                    self.say(m);
                }
            }
        }
    }

    /// Lasso / Marquee painting: every closed zone that lies completely inside the region.
    fn paint_region(&mut self, region: &[u8], rect: IRect) {
        let (w, h) = (self.proj.width, self.proj.height);
        let rect = rect.clamp(w, h);
        if rect.is_empty() {
            return;
        }
        let kind = self.active_kind();
        let strokes = self.layer_strokes();
        let reference = if kind == LayerKind::Vector {
            // zones are bounded by the lines (paint inside them doesn't matter)
            let Some(mut lines) = self.panel().layer(self.layer).cloned() else { return };
            lines.strokes = std::sync::Arc::new(strokes.iter().filter(|s| s.kind != StrokeKind::Fill).cloned().collect());
            vector::rerender(&mut lines, w, h);
            vector::with_gaps(lines.pixels.as_ref().unwrap(), w, h, &vector::gaps_of(&strokes))
        } else if self.props.sample_all && self.tool == Tool::Paint {
            raster::composite(self.panel(), w, h, None)
        } else {
            self.panel().layer(self.layer).and_then(|l| l.pixels.as_ref().map(|p| (**p).clone())).unwrap_or_else(|| vec![0; (w * h * 4) as usize])
        };
        let tol = self.props.tolerance as u8;
        let mut covered = vec![false; (w * h) as usize];
        let mut seeds = vec![];
        let step = 3;
        for y in (rect.y0..rect.y1).step_by(step) {
            for x in (rect.x0..rect.x1).step_by(step) {
                let i = (y as u32 * w + x as u32) as usize;
                if region[i] == 0 || covered[i] {
                    continue;
                }
                // lines themselves are not zones to fill
                if reference[i * 4 + 3] > 128 && kind == LayerKind::Vector {
                    covered[i] = true;
                    continue;
                }
                let Some((zone, zr)) = raster::zone(&reference, w, h, x, y, tol) else { continue };
                let mut inside = true;
                let mut size = 0;
                for zy in zr.y0..zr.y1 {
                    for zx in zr.x0..zr.x1 {
                        let j = (zy as u32 * w + zx as u32) as usize;
                        if zone[j] {
                            covered[j] = true;
                            size += 1;
                            if region[j] == 0 {
                                inside = false;
                            }
                        }
                    }
                }
                if inside && size >= 4 {
                    seeds.push(vec2(x as f32 + 0.5, y as f32 + 0.5));
                }
            }
        }
        if seeds.is_empty() {
            self.say("No closed zone lies completely inside the selection");
            return;
        }
        self.checkpoint();
        let mut n = 0;
        for c in seeds {
            if self.fill_one(c).is_ok() {
                n += 1;
            }
        }
        if n == 0 {
            self.undo.pop();
            self.say("Nothing to change inside the selection");
        } else {
            self.touch();
            self.say(format!("{} {n} zone{}", if self.tool == Tool::Unpaint { "Unpainted" } else { "Painted" }, if n == 1 { "" } else { "s" }));
        }
    }

    /// Recorded paint clicks on this vector layer whose zone covers `c` (newest first).
    fn fills_at(&self, c: Vec2, gradients_only: bool) -> Vec<Id> {
        let (w, h) = (self.proj.width, self.proj.height);
        let strokes = self.layer_strokes();
        let Some(mut lines) = self.panel().layer(self.layer).cloned() else { return vec![] };
        lines.strokes = std::sync::Arc::new(strokes.iter().filter(|s| s.kind != StrokeKind::Fill).cloned().collect());
        vector::rerender(&mut lines, w, h);
        let reference = vector::with_gaps(lines.pixels.as_ref().unwrap(), w, h, &vector::gaps_of(&strokes));
        let (x, y) = (c.x as i32, c.y as i32);
        if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 {
            return vec![];
        }
        let mut out = vec![];
        for s in strokes.iter().rev() {
            let Some(f) = s.fill else { continue };
            if f.mode == 2 || (gradients_only && f.grad.is_none()) {
                continue;
            }
            let seed = s.points[0];
            if let Some((zone, _)) = raster::zone(&reference, w, h, seed.x as i32, seed.y as i32, f.tolerance) {
                if zone[(y as u32 * w + x as u32) as usize] {
                    out.push(s.id);
                }
            }
        }
        out
    }

    /// Close Gap: an invisible line that closes a zone so it can be painted.
    fn close_gap(&mut self, a: Vec2, b: Vec2) {
        let (w, h) = (self.proj.width, self.proj.height);
        let px = self.panel().layer(self.layer).and_then(|l| l.pixels.clone());
        // snap each end onto the nearest drawn pixel close by
        let snap = |p: Vec2| -> Vec2 {
            let Some(px) = &px else { return p };
            let r = (14.0 / self.view.zoom).max(4.0) as i32;
            let mut best: Option<(f32, Vec2)> = None;
            for dy in -r..=r {
                for dx in -r..=r {
                    let (x, y) = (p.x as i32 + dx, p.y as i32 + dy);
                    if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 {
                        continue;
                    }
                    if px[((y as u32 * w + x as u32) * 4 + 3) as usize] > 100 {
                        let d = (dx * dx + dy * dy) as f32;
                        if best.map(|b| d < b.0).unwrap_or(true) {
                            best = Some((d, vec2(x as f32 + 0.5, y as f32 + 0.5)));
                        }
                    }
                }
            }
            best.map(|b| b.1).unwrap_or(p)
        };
        let (a, b) = (snap(a), snap(b));
        if a.distance(b) < 1.0 {
            return;
        }
        let mut rec = self.new_vstroke(vec![vector::plain(a.x, a.y), vector::plain(b.x, b.y)]);
        rec.kind = StrokeKind::Gap;
        rec.size = 2.0;
        self.checkpoint();
        let (sel, layer) = (self.sel, self.layer);
        self.add_vstroke(sel, layer, rec);
        self.touch();
        self.say("Gap closed - the zone can now be painted");
    }

    /// Edit Gradient/Texture: pick a gradient fill and move its start and end handles.
    fn gradient_input(&mut self, ui: &mut Ui, over: bool, cm: Vec2) {
        let inp = ui.inp.clone();
        let id = hid("stage");
        let (w, h) = (self.proj.width, self.proj.height);
        if over && inp.pressed[0] && ui.active == 0 {
            ui.active = id;
            if let Some((sid, _)) = self.grad_edit {
                if let Some(g) = self.layer_strokes().iter().find(|s| s.id == sid).and_then(|s| s.fill).and_then(|f| f.grad) {
                    for (k, p) in [(0u8, g.a), (1u8, g.b)] {
                        if self.view.to_screen(vec2(p.0, p.1)).distance(inp.mouse) < 9.0 {
                            self.checkpoint();
                            self.grad_edit = Some((sid, Some(k)));
                            return;
                        }
                    }
                }
            }
            self.grad_edit = None;
            if self.active_kind() != LayerKind::Vector {
                self.say("Gradients on bitmap layers are flattened when painted. Paint on a vector layer to keep them editable.");
                return;
            }
            if let Some(id) = self.fills_at(cm, true).first() {
                self.grad_edit = Some((*id, None));
                self.say("Drag the round handles to move the gradient");
                return;
            }
            self.say("Click inside an area painted with a gradient");
            return;
        }
        if ui.active != id {
            return;
        }
        if let Some((sid, Some(k))) = self.grad_edit {
            if inp.down[0] {
                let mut v = (*self.layer_strokes()).clone();
                if let Some(g) = v.iter_mut().find(|s| s.id == sid).and_then(|s| s.fill.as_mut()).and_then(|f| f.grad.as_mut()) {
                    if k == 0 {
                        g.a = (cm.x, cm.y);
                    } else {
                        g.b = (cm.x, cm.y);
                    }
                }
                self.set_layer_strokes(v);
            } else {
                self.grad_edit = Some((sid, None));
                self.touch();
            }
        }
    }

    fn draw_shape(&mut self, a: Vec2, b: Vec2) {
        if a.distance(b) < 0.5 {
            return;
        }
        let pts: Vec<VPoint> = match self.tool {
            Tool::Line => vec![vector::plain(a.x, a.y), vector::plain(b.x, b.y)],
            Tool::Rect => raster::rect_points((a.x, a.y), (b.x, b.y)).into_iter().map(|p| vector::plain(p.0, p.1)).collect(),
            _ => vector::ellipse_points((a.x, a.y), (b.x, b.y)),
        };
        let closed = self.tool != Tool::Line;
        self.paint_path(pts, closed);
    }

    /// Draw a shape outline as an editable line.
    fn paint_path(&mut self, pts: Vec<VPoint>, closed: bool) {
        let mut rec = self.new_vstroke(pts);
        rec.kind = StrokeKind::Shape;
        rec.closed = closed;
        rec.filled = closed && self.props.shape_fill;
        self.checkpoint();
        let (sel, layer) = (self.sel, self.layer);
        self.add_vstroke(sel, layer, rec);
        self.touch();
    }

    /// Add an editable line on top of a layer and draw it.
    pub fn add_vstroke(&mut self, panel: Id, layer: Id, rec: VStroke) {
        let (w, h) = (self.proj.width, self.proj.height);
        let Some(l) = self.proj.panel_mut(panel).and_then(|p| p.layer_mut(layer)) else { return };
        if !l.kind.drawable() {
            return;
        }
        let vector_layer = l.kind == LayerKind::Vector;
        if vector_layer && l.strokes.is_empty() {
            l.base = l.pixels.clone();
        }
        let gaps = vector::gaps_of(&l.strokes);
        let px = std::sync::Arc::make_mut(l.pixels.get_or_insert_with(|| std::sync::Arc::new(vec![0u8; (w * h * 4) as usize])));
        vector::draw_onto(px, w, h, &rec, &gaps);
        // bitmap layers keep only the pixels
        if vector_layer {
            std::sync::Arc::make_mut(&mut l.strokes).push(rec);
        }
        l.version = new_version();
    }

    pub fn finish_polyline(&mut self, closed: bool) {
        let pts: Vec<VPoint> = self.poly.iter().map(|p| vector::plain(p.x, p.y)).collect();
        if pts.len() >= 2 {
            let t = self.tool;
            self.tool = Tool::Polyline;
            self.paint_path(pts, closed);
            self.tool = t;
        }
    }

    pub fn commit_text(&mut self) {
        let Some((pos, text)) = self.text_edit.take() else { return };
        if text.trim().is_empty() {
            return;
        }
        let Some(font) = self.text_font.clone() else {
            self.say("No font found for the Text tool");
            return;
        };
        let (w, h) = (self.proj.width, self.proj.height);
        let mut mask = vec![0u8; (w * h) as usize];
        let rect = raster::text_mask(&mut mask, w, h, &font, &text, pos.x, pos.y, self.props.text_size);
        if rect.is_empty() {
            return;
        }
        self.checkpoint();
        let (sel, layer, color, op) = (self.sel, self.layer, self.color, self.props.opacity);
        if let Some(px) = self.layer_pixels_mut(sel, layer) {
            raster::paint_mask(px, w, &mask, rect, color, op);
        }
        self.touch();
    }

    // ------------------------------------------------------------ selections
    fn selection_input(&mut self, ui: &mut Ui, over: bool, cm: Vec2) {
        let inp = ui.inp.clone();
        let id = hid("stage");
        if over && inp.pressed[0] && ui.active == 0 {
            ui.active = id;
            // existing floating selection: transform it
            if let Some(f) = &self.floating {
                let c = self.corners_of(&f.m, f.w as f32, f.h as f32);
                let (rh, _) = self.rotate_handle(&c);
                let m = inp.mouse;
                let mut handle = None;
                if rh.distance(m) < 9.0 {
                    handle = Some(Handle::Rotate);
                }
                for i in 0..4 {
                    if handle.is_none() && c[i].distance(m) < 8.0 {
                        handle = Some(Handle::Corner(i));
                    }
                }
                for i in 0..4 {
                    if handle.is_none() && ((c[i] + c[(i + 1) % 4]) / 2.0).distance(m) < 7.0 {
                        handle = Some(Handle::Side(i));
                    }
                }
                if handle.is_none() && poly_contains(m, &c) {
                    handle = Some(Handle::Move);
                }
                if let Some(hd) = handle {
                    self.xform = Some(XformDrag { handle: hd, m0: f.m, start: cm, skew: inp.ctrl });
                    return;
                }
                self.commit_floating();
            }
            match self.tool {
                Tool::Select => self.marquee = Some((cm, cm)),
                Tool::Cutter => self.lasso = vec![cm],
                Tool::SelectColour => {
                    let (w, h) = (self.proj.width, self.proj.height);
                    let px = self.panel().layer(self.layer).and_then(|l| l.pixels.clone());
                    if let Some(px) = px {
                        let (mask, rect) = raster::colour_mask(&px, w, h, cm.x.floor() as i32, cm.y.floor() as i32, self.props.tolerance as u8);
                        self.lift(&mask, rect);
                    }
                }
                Tool::LayerTransform => {
                    self.lift_all();
                    if let Some(f) = &self.floating {
                        self.xform = Some(XformDrag { handle: Handle::Move, m0: f.m, start: cm, skew: false });
                    }
                }
                _ => {}
            }
            return;
        }
        if ui.active != id {
            return;
        }
        if let Some(xf) = &self.xform {
            if inp.down[0] {
                let nm = self.xform_matrix(xf, cm, inp.shift);
                if let Some(f) = &mut self.floating {
                    f.m = nm;
                }
            } else {
                self.xform = None;
                self.touch();
            }
            return;
        }
        if let Some((a, _)) = self.marquee {
            if inp.down[0] {
                self.marquee = Some((a, cm));
            } else {
                self.marquee = None;
                let (w, h) = (self.proj.width, self.proj.height);
                let r = IRect::new(a.x.min(cm.x).floor() as i32, a.y.min(cm.y).floor() as i32, a.x.max(cm.x).ceil() as i32, a.y.max(cm.y).ceil() as i32).clamp(w, h);
                if r.w() > 1 && r.h() > 1 {
                    let mut mask = vec![0u8; (w * h) as usize];
                    for y in r.y0..r.y1 {
                        for x in r.x0..r.x1 {
                            mask[(y as u32 * w + x as u32) as usize] = 255;
                        }
                    }
                    self.lift(&mask, r);
                }
            }
            return;
        }
        if !self.lasso.is_empty() {
            if inp.down[0] {
                if self.lasso.last().map(|l| l.distance(cm) > 2.0 / self.view.zoom).unwrap_or(true) {
                    self.lasso.push(cm);
                }
            } else {
                let pts: Vec<(f32, f32)> = self.lasso.iter().map(|p| (p.x, p.y)).collect();
                self.lasso.clear();
                if pts.len() >= 3 {
                    let (w, h) = (self.proj.width, self.proj.height);
                    let mut mask = vec![0u8; (w * h) as usize];
                    let r = raster::fill_polygon(&mut mask, w, h, &pts, 1.0).clamp(w, h);
                    self.lift(&mask, r);
                }
            }
        }
    }

    fn xform_matrix(&self, xf: &XformDrag, cur: Vec2, shift: bool) -> Affine {
        let Some(f) = &self.floating else { return xf.m0 };
        let (w, h) = (f.w as f32, f.h as f32);
        let m0 = xf.m0;
        let Some(inv) = m0.inverse() else { return m0 };
        let lc = inv.apply(cur.x, cur.y);
        let ls = inv.apply(xf.start.x, xf.start.y);
        let corners = [(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)];
        let nz = |v: f32| if v.abs() < 0.02 { 0.02f32.copysign(if v == 0.0 { 1.0 } else { v }) } else { v };
        match xf.handle {
            Handle::Move => m0.then(&Affine::translate(cur.x - xf.start.x, cur.y - xf.start.y)),
            Handle::Corner(i) => {
                let o = corners[(i + 2) % 4];
                let c = corners[i];
                let mut sx = nz((lc.0 - o.0) / (c.0 - o.0));
                let mut sy = nz((lc.1 - o.1) / (c.1 - o.1));
                if shift {
                    let s = sx.abs().max(sy.abs());
                    sx = s * sx.signum();
                    sy = s * sy.signum();
                }
                Affine::translate(-o.0, -o.1).then(&Affine::scale(sx, sy)).then(&Affine::translate(o.0, o.1)).then(&m0)
            }
            Handle::Side(i) => {
                // 0 top, 1 right, 2 bottom, 3 left
                let horizontal_side = i == 0 || i == 2;
                if xf.skew {
                    if horizontal_side {
                        let oy = if i == 0 { h } else { 0.0 };
                        let sy = if i == 0 { 0.0 } else { h };
                        let kx = (lc.0 - ls.0) / (sy - oy);
                        Affine::translate(0.0, -oy).then(&Affine::skew(kx, 0.0)).then(&Affine::translate(0.0, oy)).then(&m0)
                    } else {
                        let ox = if i == 3 { w } else { 0.0 };
                        let sx = if i == 3 { 0.0 } else { w };
                        let ky = (lc.1 - ls.1) / (sx - ox);
                        Affine::translate(-ox, 0.0).then(&Affine::skew(0.0, ky)).then(&Affine::translate(ox, 0.0)).then(&m0)
                    }
                } else if horizontal_side {
                    let oy = if i == 0 { h } else { 0.0 };
                    let sy = if i == 0 { 0.0 } else { h };
                    let s = nz((lc.1 - oy) / (sy - oy));
                    Affine::translate(0.0, -oy).then(&Affine::scale(1.0, s)).then(&Affine::translate(0.0, oy)).then(&m0)
                } else {
                    let ox = if i == 3 { w } else { 0.0 };
                    let sx = if i == 3 { 0.0 } else { w };
                    let s = nz((lc.0 - ox) / (sx - ox));
                    Affine::translate(-ox, 0.0).then(&Affine::scale(s, 1.0)).then(&Affine::translate(ox, 0.0)).then(&m0)
                }
            }
            Handle::Rotate => {
                let (cx, cy) = m0.apply(w / 2.0, h / 2.0);
                let c = vec2(cx, cy);
                let mut a = (cur - c).to_angle() - (xf.start - c).to_angle();
                if shift {
                    let step = std::f32::consts::PI / 12.0;
                    a = (a / step).round() * step;
                }
                m0.then(&Affine::translate(-cx, -cy)).then(&Affine::rotate(a)).then(&Affine::translate(cx, cy))
            }
        }
    }

    /// Cut the masked pixels out of the active layer into a floating selection.
    pub fn lift(&mut self, mask: &[u8], rect: IRect) {
        let (w, h) = (self.proj.width, self.proj.height);
        let rect = rect.clamp(w, h);
        if rect.is_empty() {
            return;
        }
        let Some(px) = self.panel().layer(self.layer).and_then(|l| l.pixels.clone()) else { return };
        let mut any = false;
        'o: for y in rect.y0..rect.y1 {
            for x in rect.x0..rect.x1 {
                let i = (y as u32 * w + x as u32) as usize;
                if mask[i] > 0 && px[i * 4 + 3] > 0 {
                    any = true;
                    break 'o;
                }
            }
        }
        if !any {
            self.say("Nothing to select there on this layer");
            return;
        }
        self.checkpoint();
        let (sel, layer) = (self.sel, self.layer);
        let Some(lp) = self.layer_pixels_mut(sel, layer) else { return };
        let fpx = raster::lift(lp, w, mask, rect);
        let tex = Texture2D::from_rgba8(rect.w() as u16, rect.h() as u16, &fpx);
        let m = Affine::translate(rect.x0 as f32, rect.y0 as f32);
        self.floating = Some(Floating { px: fpx, w: rect.w() as u32, h: rect.h() as u32, m, orig_m: m, tex, panel: sel, layer });
        self.touch();
    }

    pub fn lift_all(&mut self) {
        let (w, h) = (self.proj.width, self.proj.height);
        let Some(px) = self.panel().layer(self.layer).and_then(|l| l.pixels.clone()) else { return };
        let r = raster::content_bounds(&px, w, h);
        if r.is_empty() {
            return;
        }
        let mask = vec![255u8; (w * h) as usize];
        self.lift(&mask, r);
    }

    pub fn commit_floating(&mut self) {
        self.xform = None;
        let Some(f) = self.floating.take() else { return };
        let (w, h) = (self.proj.width, self.proj.height);
        if let Some(px) = self.layer_pixels_mut(f.panel, f.layer) {
            raster::draw_affine(px, w, h, &f.px, f.w, f.h, &f.m);
        }
        self.touch();
    }

    // ------------------------------------------------------------ status bar
    fn stage_status(&mut self, ui: &mut Ui, r: Rect) {
        draw_rectangle(r.x, r.y, r.w, r.h, C_BAR);
        draw_line(r.x, r.y, r.x + r.w, r.y, 1.0, C_BORDER);
        let mut x = r.x + 4.0;
        let b = |x: f32| Rect::new(x, r.y + 1.0, 22.0, 20.0);
        if ui.icon_button("st_safe", b(x), Icon::Safe, "Show safe areas", self.safe_area) {
            self.safe_area = !self.safe_area;
        }
        x += 24.0;
        if ui.icon_button("st_onion", b(x), Icon::Onion, "Onion skin: see the panels before (red) and after (green)", self.onion) {
            self.run(crate::commands::Cmd::ToggleOnion);
        }
        x += 24.0;
        if ui.icon_button("st_fit", b(x), Icon::Fit, "Fit the panel in the window (Ctrl+0)", false) {
            self.fit_pending = true;
        }
        x += 24.0;
        if ui.icon_button("st_zout", b(x), Icon::ZoomOut, "Zoom out", false) {
            self.run(crate::commands::Cmd::ZoomOut);
        }
        x += 24.0;
        let mut z = self.view.zoom * 100.0;
        if ui.number("st_zoom", Rect::new(x, r.y + 2.0, 62.0, 18.0), &mut z, 5.0, 1600.0, 5.0, 0) {
            let c = self.view.center;
            let f = (z / 100.0) / self.view.zoom;
            self.zoom_by(f, c);
        }
        ui.text("%", x + 64.0, r.y + 15.0, 12.0, C_DIM);
        x += 76.0;
        if ui.icon_button("st_zin", b(x), Icon::ZoomIn, "Zoom in", false) {
            self.run(crate::commands::Cmd::ZoomIn);
        }
        x += 30.0;
        if self.view.rot.abs() > 0.001 {
            if ui.button("st_rot", Rect::new(x, r.y + 2.0, 70.0, 18.0), &format!("{:.0}° reset", self.view.rot.to_degrees()), false) {
                self.view.rot = 0.0;
            }
            x += 76.0;
        }
        let lname = self.panel().layer(self.layer).map(|l| l.name.clone()).unwrap_or_default();
        let mid = format!("Layer: {}    Tool: {}", lname, self.tool.name());
        ui.text(&mid, x + 6.0, r.y + 15.0, 12.0, C_TEXT);
        // right side: pen pressure and messages
        let mut right = String::new();
        if ui.inp.pen {
            right = format!("Pen pressure {:.0}%", ui.inp.pressure * 100.0);
        }
        if get_time() - self.status.1 < 4.0 && !self.status.0.is_empty() {
            right = self.status.0.clone();
        }
        if !right.is_empty() {
            let max_w = (r.x + r.w - x - 260.0).max(60.0);
            let t = ui.fit(&right, 12.0, max_w);
            let tw = ui.measure(&t, 12.0);
            ui.text(&t, r.x + r.w - tw - 8.0, r.y + 15.0, 12.0, C_YELLOW);
        }
    }
}
