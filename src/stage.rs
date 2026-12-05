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

thread_local! {
    static PREMUL: RefCell<Option<Option<Material>>> = const { RefCell::new(None) };
}

/// Drawings uploaded with premultiplied alpha are drawn with this material.
fn premul_material() -> Option<Material> {
    PREMUL.with(|m| {
        let mut m = m.borrow_mut();
        if m.is_none() {
            let vertex = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
varying lowp vec2 uv;
varying lowp vec4 color;
uniform mat4 Model;
uniform mat4 Projection;
void main() {
    gl_Position = Projection * Model * vec4(position, 1);
    color = color0 / 255.0;
    uv = texcoord;
}"#;
            let fragment = r#"#version 100
varying lowp vec4 color;
varying lowp vec2 uv;
uniform sampler2D Texture;
void main() {
    // red below 1 washes the colours toward white (Light Table)
    lowp vec4 t = texture2D(Texture, uv);
    lowp float w = 1.0 - color.r;
    gl_FragColor = vec4(mix(t.rgb, vec3(t.a), w), t.a) * color.a;
}"#;
            use miniquad::{BlendFactor, BlendState, BlendValue, Equation};
            let blend = BlendState::new(Equation::Add, BlendFactor::One, BlendFactor::OneMinusValue(BlendValue::SourceAlpha));
            let mat = load_material(
                ShaderSource::Glsl { vertex, fragment },
                MaterialParams { pipeline_params: PipelineParams { color_blend: Some(blend), alpha_blend: Some(blend), ..Default::default() }, ..Default::default() },
            )
            .ok();
            *m = Some(mat);
        }
        m.clone().unwrap()
    })
}

thread_local! {
    static WASH: RefCell<Option<Option<Material>>> = const { RefCell::new(None) };
}

/// Straight-alpha drawings shown washed out (Light Table): red below 1 mixes toward white.
fn wash_material() -> Option<Material> {
    WASH.with(|m| {
        let mut m = m.borrow_mut();
        if m.is_none() {
            let vertex = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
varying lowp vec2 uv;
varying lowp vec4 color;
uniform mat4 Model;
uniform mat4 Projection;
void main() {
    gl_Position = Projection * Model * vec4(position, 1);
    color = color0 / 255.0;
    uv = texcoord;
}"#;
            let fragment = r#"#version 100
varying lowp vec4 color;
varying lowp vec2 uv;
uniform sampler2D Texture;
void main() {
    lowp vec4 t = texture2D(Texture, uv);
    gl_FragColor = vec4(mix(t.rgb, vec3(1.0), 1.0 - color.r), t.a * color.a);
}"#;
            use miniquad::{BlendFactor, BlendState, BlendValue, Equation};
            let blend = BlendState::new(Equation::Add, BlendFactor::Value(BlendValue::SourceAlpha), BlendFactor::OneMinusValue(BlendValue::SourceAlpha));
            let mat = load_material(
                ShaderSource::Glsl { vertex, fragment },
                MaterialParams { pipeline_params: PipelineParams { color_blend: Some(blend), alpha_blend: Some(blend), ..Default::default() }, ..Default::default() },
            )
            .ok();
            *m = Some(mat);
        }
        m.clone().unwrap()
    })
}

/// How much the Light Table washes other layers toward white, and how much of them still shows.
pub const LIGHT_TABLE_WASH: f32 = 0.7;
pub const LIGHT_TABLE_ALPHA: f32 = 0.8;

/// Material for a washed-out drawing (premultiplied or straight alpha).
pub fn wash_layer_material(premultiplied: bool) {
    let m = if premultiplied { premul_material() } else { wash_material() };
    if let Some(m) = m {
        gl_use_material(&m);
    }
}

/// Use the premultiplied-alpha material while drawing cached drawings (Preferences > Advanced).
pub fn layer_material(on: bool) {
    if on {
        if let Some(m) = premul_material() {
            gl_use_material(&m);
        }
    } else {
        gl_use_default_material();
    }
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

pub fn poly_contains(p: Vec2, poly: &[Vec2]) -> bool {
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
    pub(crate) fn corners_of(&self, m: &Affine, w: f32, h: f32) -> [Vec2; 4] {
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

    // ------------------------------------------------------------ drawing the stage
    pub fn stage_ui(&mut self, ui: &mut Ui, r: Rect) {
        ui.drawn.insert("stage");
        let status_h = 22.0;
        let area = Rect::new(r.x, r.y, r.w, r.h - status_h);
        self.stage = area;
        let g = (self.prefs.get(crate::prefs::Pref::StageGrey) / 100.0).clamp(0.0, 1.0);
        draw_rectangle(area.x, area.y, area.w, area.h, Color::new(g, g, g, 1.0));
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
        if (self.playing && self.prefs.on(crate::prefs::Pref::CameraPlayback)) || camera_view {
            let cam = self.current_camera();
            if !cam.is_home(w, h) || camera_view {
                cam_fit = ((area.w - 60.0) / w as f32).min((area.h - 60.0) / h as f32).max(0.05);
                saved_view = Some((self.view.zoom, self.view.pan, self.view.rot));
                self.view.zoom = cam_fit * cam.eff_zoom();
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

        // onion skin: previous panels in red, next panels in green (onion.rs)
        let flipping = self.draw_onion(cc);

        // layers bottom to top
        // while flipping through the Onion Skin, the neighbouring panel shows instead
        let stack = if flipping { vec![] } else { self.panel().render_stack() };
        let sel = self.sel;
        // Renderer: the CPU reference renderer composites the whole panel on the processor
        // Light Table: layers other than the selected one (and its group's layers) show washed out;
        // each layer is drawn on its own then, even with the CPU renderer
        let light = self.light_table && !self.playing;
        let cpu = self.prefs.get(crate::prefs::Pref::Renderer) >= 0.5 && !light;
        if cpu {
            if let Some(t) = self.cpu_stage_texture() {
                quad(Some(&t), cc, WHITE);
            }
        }
        for (li, op) in stack {
            let washed = light && !self.is_selected_layer_or_child(li);
            if !cpu && self.view.zoom > 1.05 {
                // bitmap layers above 100 % catch up with changes before showing their full density
                if let Some(x) = self.proj.panel_mut(sel).map(|p| &mut p.layers[li]) {
                    if crate::hires::has_density(x) && self.stroke.as_ref().map(|s| s.layer != x.id).unwrap_or(true) {
                        crate::hires::sync(x, w, h);
                    }
                }
            }
            let l = self.proj.panel(sel).unwrap().layers[li].clone();
            let detail = if cpu { None } else { self.detail_texture(&l) };
            let gpu_tex = if cpu { None } else { detail.or_else(|| self.tex.get(&l, w, h)) };
            // layer animation: the layer moves, scales, turns and fades with the playhead
            let (cc, op) = match crate::animatic::layer_key_at(&l, self.cam_local_frame() as f32) {
                Some(k) => (self.corners_of(&crate::animatic::layer_affine(&k, w, h, l.pivot), w as f32, h as f32), op * k.opacity.clamp(0.0, 1.0)),
                None => (cc, op),
            };
            if let Some(t) = gpu_tex {
                // Smooth Textures on Vector Layers decides how zoomed-in drawings look
                let smooth = l.kind != LayerKind::Vector || self.prefs.on(crate::prefs::Pref::SmoothTextures);
                let tid = t.raw_miniquad_id();
                unsafe { get_internal_gl() }.quad_context.texture_set_mag_filter(tid, if smooth { miniquad::FilterMode::Linear } else { miniquad::FilterMode::Nearest });
                let pm = self.tex.premultiply;
                if washed {
                    wash_layer_material(pm);
                    quad(Some(&t), cc, Color::new(1.0 - LIGHT_TABLE_WASH, 1.0, 1.0, op * LIGHT_TABLE_ALPHA));
                    layer_material(false);
                } else {
                    layer_material(pm);
                    quad(Some(&t), cc, Color::new(1.0, 1.0, 1.0, op));
                    if pm {
                        layer_material(false);
                    }
                }
            }
            if let Some(f) = &self.floating {
                if f.layer == l.id && f.panel == sel {
                    let fc = self.corners_of(&f.m, f.w as f32, f.h as f32);
                    quad(Some(&f.tex), fc, Color::new(1.0, 1.0, 1.0, op));
                }
                // Cutter with Ctrl: the parts cut from other layers show on their own layers
                if f.panel == sel {
                    for (id, _, t) in &f.others {
                        if *id == l.id {
                            let fc = self.corners_of(&f.m, f.w as f32, f.h as f32);
                            quad(Some(t), fc, Color::new(1.0, 1.0, 1.0, op));
                        }
                    }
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
        // the animatic while it plays: transitions and pictures of the video track (timeline.rs)
        self.stage_animatic(cc);

        // camera frame and safe areas
        for i in 0..4 {
            let (a, b) = (cc[i], cc[(i + 1) % 4]);
            draw_line(a.x, a.y, b.x, b.y, 1.0, Color::new(0.55, 0.55, 0.55, 1.0));
        }
        // grid, safe areas, 4:3 areas, proportion grid (the Stage view bar, stagebar.rs)
        self.stage_guides();
        if saved_view.is_none() && !self.playing {
            self.stage_camera_extras(area);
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
        // lines still being redrawn in the background show as an outline
        self.outline_preview();
        self.stage_overlays(ui);
        ui.clip(None);
        self.stage_input(ui, area);
        self.stage_bar(ui, Rect::new(r.x, r.y + r.h - status_h, r.w, status_h));
    }

    fn stage_overlays(&mut self, ui: &mut Ui) {
        let m = ui.inp.mouse;
        let col = Color::new(0.1, 0.5, 0.9, 1.0);
        // brush outline / O+drag resize preview / Alt snap indicator
        if self.o_drag.is_none() && self.tool.draws() && self.stage.contains(m) && self.pan_drag.is_none() {
            let r = self.props.size_of(self.tool) / 2.0 * self.view.zoom;
            if self.prefs.on(crate::prefs::Pref::RealisticPreview) && self.tool != Tool::Eraser {
                // Realistic Preview: the tip shows in the real colour and opacity
                let c = self.color;
                draw_circle(m.x, m.y, r.max(1.5), Color::from_rgba(c[0], c[1], c[2], (self.props.opacity * 160.0) as u8));
            }
            draw_circle_lines(m.x, m.y, r.max(1.5), 1.0, Color::new(0.2, 0.2, 0.2, 0.7));
            draw_circle_lines(m.x, m.y, r.max(1.5) + 1.0, 1.0, Color::new(1.0, 1.0, 1.0, 0.6));
            if ui.inp.alt && !ui.inp.shift {
                let cm = self.view.to_canvas(m);
                if let Some(sp) = self.snap_to_artwork(cm, None) {
                    let s = self.view.to_screen(sp);
                    draw_circle_lines(s.x, s.y, 5.5, 1.5, C_ACCENT_HI);
                }
            }
        }
        if let Some((p0, _, t)) = self.o_drag {
            let sz = self.props.size_of(t);
            let r = (sz / 2.0 * self.view.zoom).max(1.5);
            draw_circle_lines(p0.x, p0.y, r, 1.5, C_ACCENT_HI);
            draw_circle_lines(p0.x, p0.y, r + 1.0, 1.0, Color::new(0.1, 0.1, 0.1, 0.8));
            let txt = format!("Size: {:.0} px", sz);
            draw_rectangle(p0.x + 12.0, p0.y - 24.0, 82.0, 20.0, Color::new(0.12, 0.12, 0.14, 0.85));
            ui.text(&txt, p0.x + 18.0, p0.y - 9.0, 12.0, WHITE);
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
        // alignment guides
        self.draw_guides();
        // marquee / lasso
        if let Some((a, b)) = self.marquee {
            let pts = [a, vec2(b.x, a.y), b, vec2(a.x, b.y)].map(|p| self.view.to_screen(p));
            for i in 0..4 {
                dashed(pts[i], pts[(i + 1) % 4], col, 1.5);
            }
        }
        if !self.lasso.is_empty() {
            // the freehand path only, up to the pointer: no straight line back to the start
            let mut pts: Vec<Vec2> = self.lasso.iter().map(|p| self.view.to_screen(*p)).collect();
            if ui.inp.down[0] {
                pts.push(m);
            }
            for k in 1..pts.len() {
                draw_line(pts[k - 1].x, pts[k - 1].y, pts[k].x, pts[k].y, 1.5, col);
            }
        }
        if self.tool == Tool::Contour {
            self.contour_grid();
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
            let (show_t, show_r, show_s) = self.lt_shows();
            let c = self.corners_of(&f.m, f.w as f32, f.h as f32);
            for i in 0..4 {
                dashed(c[i], c[(i + 1) % 4], col, 1.5);
            }
            if show_s {
                for p in c.iter() {
                    draw_rectangle(p.x - 4.0, p.y - 4.0, 8.0, 8.0, WHITE);
                    draw_rectangle_lines(p.x - 4.0, p.y - 4.0, 8.0, 8.0, 1.5, col);
                }
                for i in 0..4 {
                    let p = (c[i] + c[(i + 1) % 4]) / 2.0;
                    draw_rectangle(p.x - 3.0, p.y - 3.0, 6.0, 6.0, col);
                }
            }
            // Cutter: the outline that was drawn stays around the cut and moves with it
            if self.tool == Tool::Cutter && !self.cut_outlines.is_empty() {
                if let Some(inv) = f.orig_m.inverse() {
                    let green = Color::new(0.35, 0.8, 0.35, 1.0);
                    for o in &self.cut_outlines {
                        let pts: Vec<Vec2> = o.iter().map(|p| {
                            let q = inv.apply(p.x, p.y);
                            let r = f.m.apply(q.0, q.1);
                            self.view.to_screen(vec2(r.0, r.1))
                        }).collect();
                        for i in 0..pts.len() {
                            let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
                            draw_line(a.x, a.y, b.x, b.y, 1.2, green);
                        }
                    }
                }
            }
            // Select tools: the pivot point (drag it; rotation and flips turn around it)
            if let Some(p) = self.sel_pivot_screen() {
                draw_circle(p.x, p.y, 4.5, WHITE);
                draw_circle_lines(p.x, p.y, 4.5, 1.5, col);
                draw_line(p.x - 7.0, p.y, p.x - 4.5, p.y, 1.0, col);
                draw_line(p.x + 4.5, p.y, p.x + 7.0, p.y, 1.0, col);
            }
            if show_r && !matches!(self.tool, Tool::Select | Tool::SelectColour | Tool::Cutter) {
                let (rh, top) = self.rotate_handle(&c);
                draw_line(top.x, top.y, rh.x, rh.y, 1.0, col);
                draw_circle(rh.x, rh.y, 5.0, WHITE);
                draw_circle_lines(rh.x, rh.y, 5.0, 1.5, col);
            }
            if show_t && self.tool == Tool::LayerTransform {
                let mid = (c[0] + c[2]) / 2.0;
                draw_line(mid.x - 7.0, mid.y, mid.x + 7.0, mid.y, 1.2, col);
                draw_line(mid.x, mid.y - 7.0, mid.x, mid.y + 7.0, 1.2, col);
            }
        }
        // layer pivot marker when Layer Transform is active
        if self.tool == Tool::LayerTransform && !self.playing {
            let (w, h) = (self.proj.width as f32, self.proj.height as f32);
            let pv = self.panel().layer(self.layer).and_then(|l| l.pivot).unwrap_or((w / 2.0, h / 2.0));
            let s = self.view.to_screen(vec2(pv.0, pv.1));
            draw_circle_lines(s.x, s.y, 6.0, 1.5, C_ACCENT_HI);
            draw_line(s.x - 9.0, s.y, s.x + 9.0, s.y, 1.2, C_ACCENT_HI);
            draw_line(s.x, s.y - 9.0, s.x, s.y + 9.0, 1.2, C_ACCENT_HI);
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
                Tool::Brush | Tool::Pencil | Tool::Eraser | Tool::Stencil | Tool::Line | Tool::Rect | Tool::Ellipse | Tool::Polyline | Tool::Paint | Tool::PaintUnpainted | Tool::Unpaint | Tool::CloseGap | Tool::EditGradient | Tool::Dropper => {
                    ui.want_cursor = miniquad::CursorIcon::Crosshair
                }
                _ => {}
            }
        }

        // Space + middle-mouse drag up/down: smooth zoom in/out
        if over && ui.active == 0 && self.space_down && inp.pressed[2] {
            ui.active = id;
            self.space_zoom = Some((inp.mouse, self.view.zoom));
            self.space_used = true;
            return;
        }
        if let Some((start, z0)) = self.space_zoom {
            if inp.down[2] {
                let dy = start.y - inp.mouse.y;
                let target = (z0 * 1.01f32.powf(dy)).clamp(0.05, 16.0);
                let f = target / self.view.zoom;
                self.zoom_by(f, start);
                ui.want_cursor = miniquad::CursorIcon::NSResize;
            } else {
                self.space_zoom = None;
            }
            return;
        }

        // Ctrl + Alt + left drag: rotate the view with the rotating disc
        if over && ui.active == 0 && inp.ctrl && inp.alt && inp.pressed[0] {
            ui.active = id;
            let a = (inp.mouse - self.view.center).to_angle();
            self.rot_drag = Some((a, self.view.rot));
            ui.inp.pressed[0] = false;
            return;
        }
        if let Some((a0, r0)) = self.rot_drag {
            if self.tool != Tool::RotateView {
                if inp.down[0] {
                    let a = (inp.mouse - self.view.center).to_angle();
                    let mut r = r0 + a - a0;
                    if inp.shift {
                        r = (r / (std::f32::consts::PI / 12.0)).round() * std::f32::consts::PI / 12.0;
                    }
                    self.view.rot = r;
                    let rad = (area.w.min(area.h) * 0.32).max(60.0);
                    draw_circle_lines(self.view.center.x, self.view.center.y, rad, 1.5, Color::new(0.25, 0.75, 0.95, 0.7));
                } else {
                    self.rot_drag = None;
                }
                return;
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

        // O + click & drag in drawing space: quickly adjust selected drawing tool size
        if over && ui.active == 0 && self.o_down && inp.pressed[0] {
            let t = if self.tool.draws() { self.tool } else { Tool::Brush };
            ui.active = id;
            self.o_drag = Some((inp.mouse, self.props.size_of(t), t));
            self.o_used = true;
            return;
        }
        if let Some((p0, s0, t)) = self.o_drag {
            if inp.down[0] {
                let ns = (s0 + (inp.mouse.x - p0.x) * 0.35).clamp(1.0, 300.0).round();
                self.props.size.insert(t, ns);
            } else {
                self.o_drag = None;
            }
            return;
        }

        // colour picking: Dropper tool (Alt+click with a drawing tool is handled inside the brush block
        // so Alt+drag can also snap stroke endpoints to nearby artwork)
        if over && inp.pressed[0] && ui.active == 0 && self.tool == Tool::Dropper {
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
                let mut start_cm = cm;
                if inp.alt && !inp.shift {
                    self.alt_dropper = Some((inp.mouse, cm));
                    if let Some(sp) = self.snap_to_artwork(cm, None) {
                        start_cm = sp;
                    }
                } else {
                    self.alt_dropper = None;
                }
                self.begin_stroke(start_cm, inp.pressure);
            }
            if self.stroke.is_some() {
                if let Some((m0, _)) = self.alt_dropper {
                    if inp.mouse.distance(m0) > 3.5 {
                        self.alt_dropper = None;
                    }
                }
                if !inp.down[0] {
                    if let Some((_, click_cm)) = self.alt_dropper.take() {
                        self.cancel_stroke();
                        self.pick_colour(click_cm);
                        return;
                    }
                    let mut end_cm = cm;
                    if inp.alt && !inp.shift {
                        let orig_ref = self.stroke.as_ref().map(|s| s.orig.clone());
                        if let Some(sp) = self.snap_to_artwork(cm, orig_ref.as_ref().map(|a| a.as_slice())) {
                            end_cm = sp;
                        }
                    }
                    if inp.shift {
                        self.stroke_straight_to(end_cm, inp.pressure, inp.alt);
                    } else if !self.stroke.as_ref().map(|s| s.straight).unwrap_or(false) {
                        self.stroke_to(end_cm, inp.pressure);
                    }
                    self.flush_stroke();
                    self.end_stroke(inp.ctrl);
                } else if inp.shift {
                    self.stroke_straight_to(cm, inp.pressure, inp.alt);
                    self.flush_stroke();
                } else {
                    let mut pts: Vec<(Vec2, f32)> = inp.samples.iter().map(|s| (self.view.to_canvas(vec2(s.x, s.y)), s.pressure)).collect();
                    if pts.is_empty() {
                        pts.push((cm, inp.pressure));
                    }
                    // each sample of this frame stands for a share of the frame's time (Pencil speed)
                    let dt = get_frame_time().max(1e-3) / pts.len() as f32;
                    if let Some(st) = self.stroke.as_mut() {
                        st.dt = dt;
                    }
                    for (p, pr) in pts {
                        self.stroke_to(p, pr);
                    }
                    self.flush_stroke();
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
                // shape corners snap to alignment guides
                let cm = self.snap_point_to_guides(cm);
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
        // drawing near an alignment guide follows it
        let c = if self.tool.draws() { self.snap_point_to_guides(c) } else { c };
        self.commit_pending();
        let (sel, layer) = (self.sel, self.layer);
        let (w, h) = (self.proj.width, self.proj.height);
        // a bitmap layer above 100 % density catches up with earlier changes first
        if let Some(l) = self.proj.panel_mut(sel).and_then(|p| p.layer_mut(layer)) {
            crate::hires::sync(l, w, h);
        }
        self.checkpoint();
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
            arc_s: 0.0,
            straight: false,
            speeds: vec![0.0],
            dt: 1.0 / 60.0,
            live: IRect::EMPTY,
            id: new_id(),
            brush_live: if self.tool == Tool::Brush {
                let dual = self.brush.look.dual_on && (self.brush.look.textured || self.active_kind() == LayerKind::Bitmap);
                Some(Box::new(crate::brush::LiveBrush::new(w, h, dual)))
            } else {
                None
            },
        });
        // the first dab makes a dot on a simple click
        self.dab_at(c, pressure, 0.0, if self.tool == Tool::Pencil && self.props.texture > 0 { Some((0.0, 1.0, 0.0)) } else { None });
    }

    fn tip(&self) -> Tip {
        match self.tool {
            Tool::Pencil => Tip::Pencil,
            Tool::Eraser => Tip::Round { hardness: 0.85 },
            _ => Tip::Round { hardness: self.props.hardness },
        }
    }

    fn radius_for(&self, pressure: f32) -> f32 {
        let size = self.props.size_of(self.tool);
        let p = pressure.clamp(0.0, 1.0);
        let f = if self.props.pressure_size {
            let mn = self.props.min_size.clamp(0.05, 1.0);
            match self.tool {
                Tool::Pencil => mn.max(0.45) + (1.0 - mn.max(0.45)) * p,
                _ => mn + (1.0 - mn) * p,
            }
        } else {
            1.0
        };
        (size / 2.0 * f).max(0.5)
    }

    fn dab_at(&mut self, c: Vec2, pressure: f32, angle: f32, arc_dir: Option<(f32, f32, f32)>) {
        // the Pencil redraws its whole line each frame (pencil_live); the Brush stamps (brush_live)
        if matches!(self.tool, Tool::Pencil | Tool::Brush) {
            return;
        }
        let r = self.radius_for(pressure);
        let alpha = if self.props.pressure_opacity || self.tool == Tool::Pencil { (0.25 + 0.75 * pressure).min(1.0) } else { 1.0 };
        let tip = self.tip();
        let tex = self.props.texture;
        let ts = self.props.texture_scale;
        let tst = self.props.texture_strength;
        let (w, h) = (self.proj.width, self.proj.height);
        if let Some(st) = &mut self.stroke {
            let rect = raster::dab_tex(&mut st.mask, w, h, c.x, c.y, r, alpha, tip, angle, tex, ts, tst, arc_dir);
            st.dirty = st.dirty.union(&rect);
        }
    }

    /// Snap `c` to nearby existing artwork (vector endpoints/vertices or non-transparent pixels).
    fn snap_to_artwork(&self, c: Vec2, orig_px: Option<&[u8]>) -> Option<Vec2> {
        let tol = (16.0 / self.view.zoom.max(0.1)).max(8.0);
        let tol2 = tol * tol;
        let mut best: Option<(f32, Vec2)> = None;
        for s in self.layer_strokes().iter() {
            if matches!(s.kind, StrokeKind::Fill | StrokeKind::Gap) {
                continue;
            }
            for p in &s.points {
                let v = vec2(p.x, p.y);
                let d2 = v.distance_squared(c);
                if d2 <= tol2 && best.map(|b| d2 < b.0).unwrap_or(true) {
                    best = Some((d2, v));
                }
            }
            for (x, y, _) in vector::flatten(s) {
                let v = vec2(x, y);
                let d2 = v.distance_squared(c);
                if d2 <= tol2 && best.map(|b| d2 < b.0).unwrap_or(true) {
                    best = Some((d2, v));
                }
            }
        }
        if best.is_some() {
            return best.map(|b| b.1);
        }
        let (w, h) = (self.proj.width as i32, self.proj.height as i32);
        let px_opt = orig_px.or_else(|| self.panel().layer(self.layer).and_then(|l| l.pixels.as_deref().map(|v| v.as_slice())));
        if let Some(px) = px_opt {
            let r = tol.ceil() as i32;
            let cx = c.x.round() as i32;
            let cy = c.y.round() as i32;
            for y in (cy - r).max(0)..=(cy + r).min(h - 1) {
                for x in (cx - r).max(0)..=(cx + r).min(w - 1) {
                    let a = px[((y * w + x) * 4 + 3) as usize];
                    if a > 24 {
                        let v = vec2(x as f32 + 0.5, y as f32 + 0.5);
                        let d2 = v.distance_squared(c);
                        if d2 <= tol2 && best.map(|b| d2 < b.0).unwrap_or(true) {
                            best = Some((d2, v));
                        }
                    }
                }
            }
        }
        best.map(|b| b.1)
    }

    fn clear_stroke_preview(&mut self) {
        let (w, h) = (self.proj.width, self.proj.height);
        let Some(st) = self.stroke.as_mut() else { return };
        st.mask.fill(0);
        if let Some(l) = self.proj.panel_mut(st.panel).and_then(|p| p.layer_mut(st.layer)) {
            l.pixels = Some(std::sync::Arc::new((*st.orig).clone()));
            if let Some(t) = self.tex.get(l, w, h) {
                let bytes = self.tex.upload_bytes(&st.orig);
                t.update_from_bytes(w, h, &bytes);
                if self.tex.mipmaps {
                    self.tex.refresh_mipmaps(&t);
                }
            }
        }
    }

    fn cancel_stroke(&mut self) {
        self.clear_stroke_preview();
        self.stroke = None;
    }

    fn stroke_straight_to(&mut self, p: Vec2, pressure: f32, hv: bool) {
        self.clear_stroke_preview();
        if let Some(lb) = self.stroke.as_mut().and_then(|s| s.brush_live.as_mut()) {
            lb.reset();
        }
        let Some(st) = &mut self.stroke else { return };
        let p0 = st.pts[0];
        let a = vec2(p0.x, p0.y);
        let end = if hv {
            if (p.x - a.x).abs() >= (p.y - a.y).abs() { vec2(p.x, a.y) } else { vec2(a.x, p.y) }
        } else {
            p
        };
        st.pts.truncate(1);
        st.pts.push(VPoint { x: end.x, y: end.y, p: pressure, hin: (0.0, 0.0), hout: (0.0, 0.0) });
        st.speeds.truncate(1);
        st.speeds.push(0.0);
        st.last = end;
        st.smooth = end;
        st.last_p = pressure;
        st.carry = 0.0;
        st.arc_s = 0.0;
        st.straight = true;
        let d = end - a;
        let len = d.length();
        let pencil_tex = self.tool == Tool::Pencil && self.props.texture > 0;
        if len < 0.01 {
            self.dab_at(a, p0.p, 0.0, if pencil_tex { Some((0.0, 1.0, 0.0)) } else { None });
            return;
        }
        let dir = d / len;
        let mut t = 0.0f32;
        let mut dabs = vec![];
        while t <= len {
            let k = t / len;
            let pr = p0.p + (pressure - p0.p) * k;
            dabs.push((a + dir * t, pr, t));
            let r = self.radius_for(pr);
            let spacing = match self.tool {
                Tool::Pencil => (r * 0.3).max(0.35),
                _ => (r * 0.15).max(0.35),
            };
            t += spacing;
        }
        dabs.push((end, pressure, len));
        for (q, pr, s) in dabs {
            let ad = if pencil_tex { Some((s, dir.x, dir.y)) } else { None };
            self.dab_at(q, pr, 0.0, ad);
        }
    }

    fn stroke_to(&mut self, p: Vec2, pressure: f32) {
        let p = if self.tool.draws() { self.snap_point_to_guides(p) } else { p };
        // the Pencil's Centerline Smoothing (0..100) works like the other tools' smoothing
        let smoothing = match self.tool {
            Tool::Pencil => self.pencil.center / 100.0,
            Tool::Brush => self.brush.look.center / 100.0,
            _ => self.props.smoothing,
        };
        let Some(st) = &mut self.stroke else { return };
        if st.straight {
            // transitioned out of Shift mid-stroke: continue from the current endpoint
            st.straight = false;
        }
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
        let arc0 = st.arc_s;
        let mut t = st.carry;
        let mut dabs = vec![];
        while t <= len {
            let k = t / len;
            let pr = p0 + (pressure - p0) * k;
            dabs.push((from + dir * t, pr, arc0 + t));
            let r = self.radius_for(pr);
            let spacing = match self.tool {
                Tool::Pencil => (r * 0.3).max(0.35),
                _ => (r * 0.15).max(0.35),
            };
            t += spacing;
        }
        if let Some(st) = &mut self.stroke {
            st.carry = t - len;
            st.arc_s = arc0 + len;
            st.last = target;
            st.last_p = pressure;
            st.angle = angle;
            st.pts.push(VPoint { x: target.x, y: target.y, p: pressure, hin: (0.0, 0.0), hout: (0.0, 0.0) });
            let v = len / st.dt.max(1e-4);
            st.speeds.push(v);
        }
        let pencil_tex = self.tool == Tool::Pencil && self.props.texture > 0;
        for (q, pr, s) in dabs {
            let ad = if pencil_tex { Some((s, dir.x, dir.y)) } else { None };
            self.dab_at(q, pr, 0.0, ad);
        }
    }

    /// Recompose the touched area of the layer and upload just that part to the GPU.
    fn flush_stroke(&mut self) {
        if self.tool == Tool::Pencil {
            self.pencil_live();
        }
        if self.tool == Tool::Brush {
            self.brush_live();
        }
        let (w, h) = (self.proj.width, self.proj.height);
        let mode = match self.tool {
            Tool::Eraser => StrokeMode::Erase,
            Tool::Stencil => StrokeMode::Stencil,
            Tool::Brush if self.brush.stencil => StrokeMode::Stencil,
            _ => StrokeMode::Paint,
        };
        let (color, opacity) = (self.color, if self.tool == Tool::Pencil { self.pencil.max_opacity } else { self.props.opacity });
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
                    let bytes = self.tex.upload_bytes(&bytes);
                    let img = Image { bytes, width: rect.w() as u16, height: rect.h() as u16 };
                    t.update_part(&img, rect.x0, rect.y0, rect.w(), rect.h());
                    if self.tex.mipmaps {
                        self.tex.refresh_mipmaps(&t);
                    }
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
            texture: self.props.texture,
            texture_scale: self.props.texture_scale,
            texture_strength: self.props.texture_strength,
            pen: None,
            speeds: vec![],
            join: Join::Round,
            brush: None,
            repaint: false,
        }
        .with_pencil(self)
        .with_brush(self)
    }

    fn end_stroke(&mut self, close: bool) {
        if close && self.stroke.as_ref().map(|s| s.pts.len() >= 3).unwrap_or(false) {
            let p0 = self.stroke.as_ref().unwrap().pts[0];
            self.stroke_to(vec2(p0.x, p0.y), p0.p);
            self.flush_stroke();
        }
        if self.tool == Tool::Pencil {
            if let Some(st) = self.stroke.take() {
                self.finish_pencil(st, close);
            }
            return;
        }
        if self.tool == Tool::Brush {
            if let Some(st) = self.stroke.take() {
                self.finish_brush(st, close);
            }
            return;
        }
        if let Some(st) = self.stroke.take() {
            let mut rec = self.new_vstroke(st.pts.clone());
            if close && rec.points.len() >= 3 {
                rec.closed = true;
            }
            let (w, h) = (self.proj.width, self.proj.height);
            if let Some(l) = self.proj.panel_mut(st.panel).and_then(|p| p.layer_mut(st.layer)) {
                // on vector layers the line stays editable; bitmap layers keep only the pixels
                if l.kind == LayerKind::Vector {
                    if l.strokes.is_empty() {
                        l.base = if st.orig.chunks_exact(4).any(|c| c[3] != 0) { Some(st.orig.clone()) } else { None };
                    }
                    std::sync::Arc::make_mut(&mut l.strokes).push(rec);
                } else {
                    // bitmap layers above 100 % also get the stroke at full density
                    crate::hires::add_stroke(l, w, h, &rec);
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
        let tol = if kind == LayerKind::Bitmap { self.props.paint_tol } else { self.props.tolerance as u8 };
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
        let opts = raster::BitmapFillOpts { alpha: self.props.paint_alpha, tolerance: self.props.paint_tol, overlap: self.props.paint_overlap, antialiasing: self.props.paint_aa };
        let Some(px) = self.layer_pixels_mut(sel, layer) else { return Err("") };
        match raster::fill_bitmap(px, &reference, w, h, sx, sy, &shade, opacity, opts, spec.gap, fmode) {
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
        let tol = if kind == LayerKind::Bitmap { self.props.paint_tol } else { self.props.tolerance as u8 };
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
        if !vector_layer {
            crate::hires::sync(l, w, h);
        }
        if vector_layer && l.strokes.is_empty() {
            l.base = l.pixels.clone();
        }
        let gaps = vector::gaps_of(&l.strokes);
        let px = std::sync::Arc::make_mut(l.pixels.get_or_insert_with(|| std::sync::Arc::new(vec![0u8; (w * h * 4) as usize])));
        vector::draw_onto(px, w, h, &rec, &gaps);
        // bitmap layers keep only the pixels
        if vector_layer {
            std::sync::Arc::make_mut(&mut l.strokes).push(rec);
        } else {
            crate::hires::add_stroke(l, w, h, &rec);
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
        // alignment guides move with the Select and Layer Transform tools
        if matches!(self.tool, Tool::Select | Tool::SelectColour | Tool::LayerTransform) && self.guide_input(ui, over, cm) {
            return;
        }
        // right-click: Convert, Flatten, Group and Transform for the selection
        if over && ui.inp.pressed[1] && ui.active == 0 && matches!(self.tool, Tool::Select | Tool::SelectColour | Tool::Cutter) {
            use crate::commands::Cmd;
            ui.inp.pressed[1] = false;
            self.ctx_menu = Some((
                ui.inp.mouse,
                vec![
                    ("Convert > Pencil Lines to Brush Strokes".into(), Cmd::ConvertStrokes(true)),
                    ("Convert > Brush Strokes to Pencil Lines".into(), Cmd::ConvertStrokes(false)),
                    ("Flatten (Alt+Shift+F)".into(), Cmd::Flatten),
                    ("Group Drawing Selection".into(), Cmd::GroupDrawing),
                    ("Ungroup Drawings".into(), Cmd::UngroupDrawing),
                    ("Rotate 90 CW".into(), Cmd::TransformSel(0)),
                    ("Rotate 90 CCW".into(), Cmd::TransformSel(1)),
                    ("Rotate 180".into(), Cmd::TransformSel(2)),
                    ("Flip Horizontal (Alt+H)".into(), Cmd::TransformSel(3)),
                    ("Flip Vertical (Alt+V)".into(), Cmd::TransformSel(4)),
                ],
            ));
            return;
        }
        let inp = ui.inp.clone();
        let id = hid("stage");
        if over && inp.pressed[0] && ui.active == 0 {
            ui.active = id;
            let mut prev_ids: Vec<Id> = vec![];
            let mut prev_cut: Option<(Vec<u8>, IRect)> = None;
            let mut prev_all = false;
            let mut prev_outlines: Vec<Vec<Vec2>> = vec![];
            // existing floating selection: transform it
            if let Some(f) = &self.floating {
                let (show_t, show_r, show_s) = self.lt_shows();
                let c = self.corners_of(&f.m, f.w as f32, f.h as f32);
                let (rh, _) = self.rotate_handle(&c);
                let m = inp.mouse;
                let mut handle = None;
                let mut skew_drag = false;
                let sel_tools = matches!(self.tool, Tool::Select | Tool::SelectColour | Tool::Cutter);
                // the pivot point (Select tools): drag it to turn and flip around another place
                if sel_tools && self.sel_pivot_screen().map(|p| p.distance(m) < 7.0).unwrap_or(false) {
                    handle = Some(Handle::Pivot);
                }
                if handle.is_none() && show_r && !sel_tools && rh.distance(m) < 9.0 {
                    handle = Some(Handle::Rotate);
                }
                // Select tools: rotate by dragging just outside a corner of the box (no circle handle)
                if handle.is_none() && show_r && sel_tools && !poly_contains(m, &c) && c.iter().any(|p| (9.0..24.0).contains(&p.distance(m))) {
                    handle = Some(Handle::Rotate);
                }
                if show_s && handle.is_none() {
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
                    // Select tools: drag a side of the box (away from its handles) to skew
                    if sel_tools && handle.is_none() {
                        for i in 0..4 {
                            let (a, b) = (c[i], c[(i + 1) % 4]);
                            let ab = b - a;
                            let t = ((m - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
                            let near = (a + ab * t).distance(m) < 5.0;
                            if handle.is_none() && near && t > 0.12 && t < 0.88 && (t - 0.5).abs() > 0.08 {
                                handle = Some(Handle::Side(i));
                                skew_drag = true;
                            }
                        }
                    }
                }
                let select_tool = matches!(self.tool, Tool::Select | Tool::SelectColour | Tool::Cutter);
                let lt_tool = self.tool == Tool::LayerTransform;
                // Ctrl adds to the selection and Shift+Alt takes out of it: those clicks don't drag
                // (Cutter: Shift adds another part to the cut, Ctrl cuts all visible layers)
                let modifier = select_tool && ((inp.ctrl && self.tool != Tool::Cutter) || (inp.shift && inp.alt) || (self.tool == Tool::Cutter && (inp.shift || inp.ctrl)));
                if handle.is_none() && poly_contains(m, &c) && !modifier && show_t {
                    // Easy Drag off: only the selected artwork itself drags the selection
                    let easy = if lt_tool { self.lt.easy_drag } else if select_tool { self.props.easy_drag } else { true };
                    if easy || self.on_selected_art(m) {
                        handle = Some(Handle::Move);
                    }
                }
                if let Some(hd) = handle {
                    self.xform = Some(XformDrag { handle: hd, m0: f.m, start: cm, skew: skew_drag || (inp.ctrl && matches!(hd, Handle::Side(_))), from_pivot: inp.alt });
                    return;
                }
                prev_ids = self.selected_ids();
                // the cut being taken from with Shift+Alt (only while it hasn't moved)
                if self.tool == Tool::Cutter && f.m == f.orig_m {
                    prev_cut = self.cut_mask.clone();
                    prev_all = !f.others.is_empty();
                    prev_outlines = self.cut_outlines.clone();
                }
                self.commit_floating();
            }
            let mode = if inp.shift && inp.alt {
                crate::selecttool::SelMode::Remove
            } else if inp.ctrl {
                crate::selecttool::SelMode::Add
            } else {
                crate::selecttool::SelMode::Replace
            };
            match self.tool {
                Tool::Select => {
                    // Selection Mode; Alt uses the other one for this selection
                    let lasso = !self.props.select_marquee ^ (inp.alt && !inp.shift);
                    self.sel_press = Some(crate::selecttool::SelPress { start: cm, screen: inp.mouse, mode, prev: prev_ids, lasso });
                    if lasso {
                        self.lasso = vec![cm];
                    } else {
                        self.marquee = Some((cm, cm));
                    }
                }
                Tool::Cutter => {
                    // Selection Mode; Alt uses the other one; Shift+Alt takes an area out of the cut
                    // Shift adds another part to the cut; Ctrl cuts from all visible layers
                    let remove = inp.shift && inp.alt;
                    let add = inp.shift && !inp.alt;
                    let lasso = !self.props.cutter_marquee ^ (inp.alt && !inp.shift);
                    self.cut_press = Some(crate::cutter::CutPress { start: cm, screen: inp.mouse, t0: get_time(), remove, add, all: inp.ctrl || ((add || remove) && prev_all), lasso, prev: prev_cut, outlines: prev_outlines });
                    if lasso {
                        self.lasso = vec![cm];
                    } else {
                        self.marquee = Some((cm, cm));
                    }
                }
                Tool::SelectColour => {
                    if self.active_is_vector() && !self.layer_strokes().is_empty() {
                        // every line and paint area of the clicked colour
                        let ids = self.strokes_of_colour(cm);
                        self.apply_selection(ids, mode, &prev_ids, true);
                    } else {
                        let (w, h) = (self.proj.width, self.proj.height);
                        let px = self.panel().layer(self.layer).and_then(|l| l.pixels.clone());
                        if let Some(px) = px {
                            let (mask, rect) = raster::colour_mask(&px, w, h, cm.x.floor() as i32, cm.y.floor() as i32, self.props.tolerance as u8);
                            self.lift(&mask, rect);
                        }
                    }
                }
                Tool::LayerTransform => {
                    self.lift_all();
                    if self.floating.is_some() && self.lt.show_translate && (self.lt.easy_drag || self.on_selected_art(inp.mouse)) {
                        if let Some(f) = &self.floating {
                            self.xform = Some(XformDrag { handle: Handle::Move, m0: f.m, start: cm, skew: false, from_pivot: false });
                        }
                    }
                }
                _ => {}
            }
            return;
        }
        if ui.active != id {
            return;
        }
        if let Some(xf) = self.xform.clone() {
            if inp.down[0] {
                if xf.handle == Handle::Pivot {
                    // the pivot point moves (kept in the selection's own pixels)
                    if let Some(f) = &mut self.floating {
                        if let Some(inv) = f.m.inverse() {
                            f.pivot = Some(inv.apply(cm.x, cm.y));
                        }
                    }
                    return;
                }
                let mut nm = self.xform_matrix(&xf, cm, inp.shift);
                if self.tool == Tool::LayerTransform && self.lt.snapping && xf.handle == Handle::Move {
                    nm = self.lt_snap(nm);
                }
                // moving: the selection's sides or centre snap to nearby alignment guides
                if xf.handle == Handle::Move && matches!(self.tool, Tool::Select | Tool::SelectColour | Tool::Cutter | Tool::LayerTransform) {
                    nm = self.snap_box_to_guides(nm);
                }
                if let Some(f) = &mut self.floating {
                    f.m = nm;
                }
            } else {
                self.xform = None;
                self.lt.snap_cache = None;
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
                if let Some(cp) = self.cut_press.take() {
                    self.finish_cut(cp, Some(r), None);
                    return;
                }
                if let Some(sp) = self.sel_press.take() {
                    if self.finish_select(sp, inp.mouse, Some(r), None) {
                        return;
                    }
                }
                if r.w() > 1 && r.h() > 1 {
                    // editable lines: whole lines the box touches (or only those inside)
                    if let Some((mask, b)) = self.marquee_mask(r) {
                        self.lift(&mask, b);
                        return;
                    }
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
                let mut pts: Vec<(f32, f32)> = self.lasso.iter().map(|p| (p.x, p.y)).collect();
                self.lasso.clear();
                if let Some(cp) = self.cut_press.take() {
                    if pts.last().map(|l| vec2(l.0, l.1).distance(cm) > 0.5).unwrap_or(true) {
                        pts.push((cm.x, cm.y));
                    }
                    self.finish_cut(cp, None, Some(pts));
                    return;
                }
                if let Some(sp) = self.sel_press.take() {
                    if self.finish_select(sp, inp.mouse, None, Some(pts.clone())) {
                        return;
                    }
                }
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
        // the pivot point (Alt scales from it; rotation turns around it)
        let pv = f.pivot.unwrap_or((w / 2.0, h / 2.0));
        let nz = |v: f32| if v.abs() < 0.02 { 0.02f32.copysign(if v == 0.0 { 1.0 } else { v }) } else { v };
        match xf.handle {
            Handle::Pivot => m0,
            Handle::Move => m0.then(&Affine::translate(cur.x - xf.start.x, cur.y - xf.start.y)),
            Handle::Corner(i) => {
                let o = if xf.from_pivot { pv } else { corners[(i + 2) % 4] };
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
                    let oy = if xf.from_pivot { pv.1 } else if i == 0 { h } else { 0.0 };
                    let sy = if i == 0 { 0.0 } else { h };
                    let s = nz((lc.1 - oy) / (sy - oy));
                    Affine::translate(0.0, -oy).then(&Affine::scale(1.0, s)).then(&Affine::translate(0.0, oy)).then(&m0)
                } else {
                    let ox = if xf.from_pivot { pv.0 } else if i == 3 { w } else { 0.0 };
                    let sx = if i == 3 { 0.0 } else { w };
                    let s = nz((lc.0 - ox) / (sx - ox));
                    Affine::translate(-ox, 0.0).then(&Affine::scale(s, 1.0)).then(&Affine::translate(ox, 0.0)).then(&m0)
                }
            }
            Handle::Rotate => {
                let (cx, cy) = m0.apply(pv.0, pv.1);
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
        self.floating = Some(Floating { px: fpx, w: rect.w() as u32, h: rect.h() as u32, m, orig_m: m, tex, panel: sel, layer, strokes: vec![], scene_wide: false, others: vec![], pivot: None, multi: self.multi_targets() });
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
        self.cut_outlines.clear();
        let restore = self.cut_restore.take();
        let Some(f) = self.floating.take() else { return };
        // a vector cut put back where it was: the lines it split become whole lines again
        if let Some((panel, layer, before, ids)) = restore {
            let same: Vec<Id> = f.strokes.iter().map(|x| x.1.id).collect();
            if f.m == f.orig_m && panel == f.panel && layer == f.layer && same == ids && !f.scene_wide {
                if let Some(l) = self.proj.panel_mut(panel).and_then(|p| p.layer_mut(layer)) {
                    l.strokes = before;
                }
                self.redraw_layer(panel, layer);
                self.touch();
                return;
            }
        }
        let (w, h) = (self.proj.width, self.proj.height);
        if f.scene_wide {
            self.apply_scene_wide(&f);
        }
        // several panels selected: the same change on their same-named layer
        if !f.multi.is_empty() {
            self.apply_multi(&f, false);
        }
        if !f.strokes.is_empty() {
            // selected lines go back as editable lines, moved by the transform
            self.commit_vector_floating(f);
            self.touch();
            return;
        }
        if let Some(px) = self.layer_pixels_mut(f.panel, f.layer) {
            raster::draw_affine(px, w, h, &f.px, f.w, f.h, &f.m);
        }
        for (id, opx, _) in &f.others {
            if let Some(px) = self.layer_pixels_mut(f.panel, *id) {
                raster::draw_affine(px, w, h, opx, f.w, f.h, &f.m);
            }
        }
        self.touch();
    }

    /// Cutter with Ctrl: cut the masked artwork out of every visible, unlocked layer of the panel
    /// (the current layer leads; the others move with it). Returns how many layers were cut.
    pub fn lift_visible(&mut self, mask: &[u8], rect: IRect) -> usize {
        let (w, h) = (self.proj.width, self.proj.height);
        let rect = rect.clamp(w, h);
        if rect.is_empty() {
            return 0;
        }
        let p = self.panel();
        let has_art = |l: &Layer| {
            let Some(px) = &l.pixels else { return false };
            for y in rect.y0..rect.y1 {
                for x in rect.x0..rect.x1 {
                    let i = (y as u32 * w + x as u32) as usize;
                    if mask[i] > 0 && px[i * 4 + 3] > 0 {
                        return true;
                    }
                }
            }
            false
        };
        let mut ids: Vec<Id> = p.render_stack().iter().map(|(li, _)| &p.layers[*li]).filter(|l| !l.locked && has_art(l)).map(|l| l.id).collect();
        if ids.is_empty() {
            self.say("Nothing to cut there on the visible layers");
            return 0;
        }
        // the current layer leads when it has artwork there
        if let Some(k) = ids.iter().position(|i| *i == self.layer) {
            let id = ids.remove(k);
            ids.insert(0, id);
        }
        self.checkpoint();
        let sel = self.sel;
        let mut lifted: Vec<(Id, Vec<u8>)> = vec![];
        for id in &ids {
            if let Some(lp) = self.layer_pixels_mut(sel, *id) {
                lifted.push((*id, raster::lift(lp, w, mask, rect)));
            }
        }
        if lifted.is_empty() {
            return 0;
        }
        let (fw, fh) = (rect.w() as u32, rect.h() as u32);
        let (layer, fpx) = lifted.remove(0);
        let tex = Texture2D::from_rgba8(fw as u16, fh as u16, &fpx);
        let others = lifted.into_iter().map(|(id, px)| {
            let t = Texture2D::from_rgba8(fw as u16, fh as u16, &px);
            (id, px, t)
        }).collect::<Vec<_>>();
        let n = others.len() + 1;
        let m = Affine::translate(rect.x0 as f32, rect.y0 as f32);
        self.floating = Some(Floating { px: fpx, w: fw, h: fh, m, orig_m: m, tex, panel: sel, layer, strokes: vec![], scene_wide: false, others, pivot: None, multi: vec![] });
        self.touch();
        self.say(format!("Cut from {n} visible layer{}", if n == 1 { "" } else { "s" }));
        n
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
        if ui.icon_button("st_light", b(x), Icon::LightTable, "Light Table: show the other layers washed out (Shift+L)", self.light_table) {
            self.run(crate::commands::Cmd::ToggleLightTable);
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
        if self.prefs.on(crate::prefs::Pref::ZoomSlider) {
            // zoom slider (Preferences > Camera and Stage)
            let mut lz = self.view.zoom.ln();
            if ui.slider("st_zoom_slider", Rect::new(x, r.y + 2.0, 120.0, 18.0), &mut lz, (0.05f32).ln(), (16.0f32).ln()) {
                let c = self.view.center;
                let f = lz.exp() / self.view.zoom;
                self.zoom_by(f, c);
            }
            x += 130.0;
        }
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
