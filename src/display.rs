//! Preferences > Display: how and where drawing happens.
//! - Rendering: Auto / Immediate / Background (heavy redraws on a worker thread with an outline preview)
//! - Renderer: graphics card or the CPU reference renderer (the one exports use)
//! - Selection: whether the marquee takes lines it touches or only lines wholly inside
//! - Window graphics: Automatic / OpenGL, with a start-up fallback and a start-up log

use crate::app::*;
use crate::model::*;
use crate::prefs::{self, Kind, Pref};
use crate::raster::{self, IRect};
use crate::ui::*;
use crate::vector;
use macroquad::prelude::*;
use std::sync::{mpsc, Arc};

pub struct LayerJob {
    pub panel: Id,
    pub layer: Id,
    pub strokes: Arc<Vec<VStroke>>,
    pub rx: mpsc::Receiver<Vec<u8>>,
    /// the lines changed again while this job ran: run once more when it ends
    pub again: bool,
}

pub struct ThumbJob {
    pub panel: Id,
    pub key: u64,
    pub rx: mpsc::Receiver<(Vec<u8>, u32, u32)>,
}

#[derive(Default)]
pub struct BgRender {
    pub layers: Vec<LayerJob>,
    pub thumbs: Vec<ThumbJob>,
    pub cpu_tex: Option<(u64, Texture2D)>,
    pub gpu: String,
}

/// Roughly how much work redrawing these lines is.
fn heavy(strokes: &[VStroke]) -> bool {
    let fills = strokes.iter().filter(|s| s.kind == StrokeKind::Fill).count();
    let points: usize = strokes.iter().map(|s| s.points.len()).sum();
    let big: f32 = strokes.iter().map(|s| s.size * s.points.len() as f32).sum();
    fills >= 2 || points > 4000 || big > 60000.0
}

impl App {
    /// 0 Auto, 1 Immediate, 2 Background
    pub fn render_mode(&self) -> u8 {
        self.prefs.get(Pref::RenderMode) as u8
    }

    /// Redraw a layer from its lines: right now, or on a worker thread.
    pub fn redraw_layer(&mut self, panel: Id, layer: Id) {
        let (w, h) = (self.proj.width, self.proj.height);
        let mode = self.render_mode();
        let Some(l) = self.proj.panel(panel).and_then(|p| p.layer(layer)) else { return };
        let background = match mode {
            1 => false,
            2 => true,
            _ => heavy(&l.strokes),
        };
        if !background {
            if let Some(l) = self.proj.panel_mut(panel).and_then(|p| p.layer_mut(layer)) {
                vector::rerender(l, w, h);
            }
            return;
        }
        if let Some(j) = self.bg.layers.iter_mut().find(|j| j.layer == layer) {
            j.again = true;
            return;
        }
        self.spawn_layer_job(panel, layer);
    }

    fn spawn_layer_job(&mut self, panel: Id, layer: Id) {
        let (w, h) = (self.proj.width, self.proj.height);
        let Some(l) = self.proj.panel(panel).and_then(|p| p.layer(layer)) else { return };
        let strokes = l.strokes.clone();
        let base = l.base.clone();
        let s2 = strokes.clone();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let px = vector::render_pixels(base.as_ref(), &s2, w, h);
            let _ = tx.send(px);
        });
        self.bg.layers.push(LayerJob { panel, layer, strokes, rx, again: false });
    }

    /// Apply finished background work (called every frame).
    pub fn poll_background(&mut self) {
        let mut i = 0;
        while i < self.bg.layers.len() {
            let done = self.bg.layers[i].rx.try_recv();
            match done {
                Ok(px) => {
                    let j = self.bg.layers.remove(i);
                    let mut rerun = j.again;
                    if let Some(l) = self.proj.panel_mut(j.panel).and_then(|p| p.layer_mut(j.layer)) {
                        if Arc::ptr_eq(&l.strokes, &j.strokes) {
                            l.pixels = Some(Arc::new(px));
                            l.version = new_version();
                        } else {
                            rerun = true;
                        }
                    }
                    if rerun {
                        self.spawn_layer_job(j.panel, j.layer);
                    }
                }
                Err(mpsc::TryRecvError::Empty) => i += 1,
                Err(_) => {
                    self.bg.layers.remove(i);
                }
            }
        }
        let mut k = 0;
        while k < self.bg.thumbs.len() {
            match self.bg.thumbs[k].rx.try_recv() {
                Ok((px, tw, th)) => {
                    let j = self.bg.thumbs.remove(k);
                    let t = Texture2D::from_rgba8(tw as u16, th as u16, &px);
                    t.set_filter(FilterMode::Linear);
                    self.thumbs.insert(j.panel, (j.key, t));
                }
                Err(mpsc::TryRecvError::Empty) => k += 1,
                Err(_) => {
                    self.bg.thumbs.remove(k);
                }
            }
        }
    }

    pub fn layer_pending(&self, layer: Id) -> bool {
        self.bg.layers.iter().any(|j| j.layer == layer)
    }

    /// While a layer redraws in the background, its lines show as a thin outline.
    pub fn outline_preview(&self) {
        let sel = self.sel;
        for j in self.bg.layers.iter().filter(|j| j.panel == sel) {
            let Some(l) = self.panel().layer(j.layer) else { continue };
            for s in l.strokes.iter().filter(|s| s.kind != StrokeKind::Fill && s.kind != StrokeKind::Gap) {
                let pts = vector::flatten(s);
                for k in 1..pts.len() {
                    let a = self.view.to_screen(vec2(pts[k - 1].0, pts[k - 1].1));
                    let b = self.view.to_screen(vec2(pts[k].0, pts[k].1));
                    draw_line(a.x, a.y, b.x, b.y, 1.0, Color::new(0.1, 0.45, 0.95, 0.9));
                }
            }
        }
    }

    /// Background thumbnails: the old picture stays until the new one is ready.
    pub fn thumb_background(&mut self, id: Id) -> Option<Texture2D> {
        let p = self.proj.panel(id)?.clone();
        let key = p.look_key();
        let current = self.thumbs.get(&id).cloned();
        if current.as_ref().map(|(k, _)| *k == key).unwrap_or(false) {
            return current.map(|c| c.1);
        }
        if !self.bg.thumbs.iter().any(|j| j.panel == id && j.key == key) {
            let (w, h) = (self.proj.width, self.proj.height);
            let tw: u32 = if self.prefs.on(Pref::OptimizedDrawings) { 96 } else { 192 };
            let (tx, rx) = mpsc::channel();
            std::thread::spawn(move || {
                let th = (tw * h / w).max(1);
                let comp = raster::composite(&p, w, h, Some([255, 255, 255]));
                let _ = tx.send((raster::downscale(&comp, w, h, tw, th), tw, th));
            });
            self.bg.thumbs.push(ThumbJob { panel: id, key, rx });
        }
        current.map(|c| c.1)
    }

    /// CPU reference renderer: the panel is composited by the processor (as exports are).
    pub fn cpu_stage_texture(&mut self) -> Option<Texture2D> {
        let (w, h) = (self.proj.width, self.proj.height);
        let p = self.panel().clone();
        let mut key = p.look_key() ^ p.id;
        if self.stroke.is_some() {
            key ^= self.tex.frame.wrapping_mul(0x9E37_79B9); // pixels change during a stroke
        }
        if let Some((k, t)) = &self.bg.cpu_tex {
            if *k == key {
                return Some(t.clone());
            }
        }
        let comp = raster::composite(&p, w, h, None);
        let t = match self.bg.cpu_tex.take() {
            Some((_, t)) if t.width() as u32 == w && t.height() as u32 == h => {
                t.update_from_bytes(w, h, &comp);
                t
            }
            _ => {
                let t = Texture2D::from_rgba8(w as u16, h as u16, &comp);
                t.set_filter(FilterMode::Linear);
                t
            }
        };
        self.bg.cpu_tex = Some((key, t.clone()));
        Some(t)
    }

    /// What a marquee selects on a layer with editable lines: whole lines it touches
    /// (or only lines wholly inside), plus anything else cut at the box's edges.
    pub fn marquee_mask(&self, r: IRect) -> Option<(Vec<u8>, IRect)> {
        let (w, h) = (self.proj.width, self.proj.height);
        let l = self.panel().layer(self.layer)?;
        let lines: Vec<&VStroke> = l.strokes.iter().filter(|s| s.kind != StrokeKind::Fill && s.kind != StrokeKind::Gap).collect();
        if lines.is_empty() {
            return None;
        }
        let px = l.pixels.as_ref()?;
        let touches = self.prefs.on(Pref::MarqueeTouches);
        let n = (w * h) as usize;
        let mut mask = vec![0u8; n];
        let mut all = vec![0u8; n];
        let mut tmp = vec![0u8; n];
        let inside = |x: f32, y: f32, pad: f32| x >= r.x0 as f32 + pad && x <= r.x1 as f32 - pad && y >= r.y0 as f32 + pad && y <= r.y1 as f32 - pad;
        for s in lines {
            let pts = vector::flatten(s);
            let rad = s.size / 2.0;
            let picked = if touches {
                // any part of the line within the box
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
            let sr = vector::stroke_mask(&mut tmp, w, h, s);
            for y in sr.y0..sr.y1 {
                for x in sr.x0..sr.x1 {
                    let i = (y as u32 * w + x as u32) as usize;
                    let v = tmp[i];
                    if v > all[i] {
                        all[i] = v;
                    }
                    if picked && v > 0 {
                        // take the whole pixel, soft edges included, so nothing is left behind
                        mask[i] = 255;
                    }
                    tmp[i] = 0;
                }
            }
        }
        // drawing that isn't an editable line (paint, older pixels) is cut at the box edges
        let rr = r.clamp(w, h);
        for y in rr.y0..rr.y1 {
            for x in rr.x0..rr.x1 {
                let i = (y as u32 * w + x as u32) as usize;
                if px[i * 4 + 3] > 0 && all[i] == 0 {
                    mask[i] = 255;
                }
            }
        }
        let mut b = IRect::EMPTY;
        for y in 0..h {
            let row = &mask[(y * w) as usize..((y + 1) * w) as usize];
            if let (Some(a), Some(c)) = (row.iter().position(|v| *v > 0), row.iter().rposition(|v| *v > 0)) {
                b = b.union(&IRect::new(a as i32, y as i32, c as i32 + 1, y as i32 + 1));
            }
        }
        if b.is_empty() {
            return None;
        }
        Some((mask, b))
    }

    /// The Display page of Preferences, laid out like the person's picture.
    pub fn prefs_display_page(&mut self, ui: &mut Ui, page: Rect) -> bool {
        let mut changed = false;
        let sid = hid("pref_display_scroll");
        let mut scroll = *ui.scroll.get(&sid).unwrap_or(&0.0);
        if ui.over(page) && ui.inp.wheel.y != 0.0 {
            scroll -= ui.inp.wheel.y * 40.0;
        }
        ui.clip(Some(page));
        let ox = page.x + 190.0;
        let ow = page.w - 210.0;
        let mut y = page.y + 14.0 - scroll;
        let dim = Color::new(0.68, 0.68, 0.68, 1.0);
        for (tab, group, p, label, kind, _) in prefs::rows() {
            if tab != prefs::DISPLAY_TAB {
                continue;
            }
            ui.text(group, page.x + 16.0, y + 14.0, 13.0, C_TEXT);
            let v = self.prefs.get(p) as usize;
            match kind {
                Kind::Radio(opts) => {
                    for (i, (title, desc, enabled)) in opts.iter().enumerate() {
                        let key = format!("pref_{:?}_{}", p, i);
                        let row = Rect::new(ox, y, ow, 22.0);
                        let on = v == i;
                        let col = if *enabled { C_TEXT } else { Color::new(0.45, 0.45, 0.45, 1.0) };
                        draw_circle_lines(ox + 9.0, y + 11.0, 7.0, 1.3, col);
                        if on {
                            draw_circle(ox + 9.0, y + 11.0, 4.0, WHITE);
                        }
                        ui.text(title, ox + 24.0, y + 16.0, 14.0, col);
                        ui.rects.insert(key.clone(), row);
                        if ui.clicked(hid(&key), row) && *enabled && !on {
                            self.prefs.set_value(p, i as f32);
                            changed = true;
                        }
                        y += 28.0;
                        for (a, b) in ui.wrap_lines(desc, ow - 24.0, 12.0) {
                            ui.text(&desc[a..b], ox + 24.0, y + 10.0, 12.0, if *enabled { dim } else { Color::new(0.42, 0.42, 0.42, 1.0) });
                            y += 16.0;
                        }
                        y += 12.0;
                    }
                }
                Kind::Check(desc) => {
                    let key = format!("pref_{:?}", p);
                    let mut b = v >= 1;
                    if ui.checkbox(&key, Rect::new(ox, y + 1.0, ow, 20.0), label, &mut b) {
                        self.prefs.set_value(p, if b { 1.0 } else { 0.0 });
                        changed = true;
                    }
                    y += 28.0;
                    for (a, b) in ui.wrap_lines(desc, ow - 24.0, 12.0) {
                        ui.text(&desc[a..b], ox + 24.0, y + 10.0, 12.0, dim);
                        y += 16.0;
                    }
                    y += 12.0;
                }
                _ => {}
            }
            // notes under some groups, as in the picture
            let note = match p {
                Pref::Renderer => Some(if self.prefs.get(Pref::Renderer) >= 0.5 {
                    format!("Drawing with the processor (reference renderer), shown on {}.", self.gpu_label())
                } else {
                    format!("Drawing on {}, straight into the window.", self.gpu_label())
                }),
                Pref::WindowGraphics => Some(
                    "A change takes effect the next time Scene Sketches starts. If a way doesn't work, Scene Sketches starts with the next one.".to_string(),
                ),
                _ => None,
            };
            if let Some(n) = note {
                for (a, b) in ui.wrap_lines(&n, ow, 12.0) {
                    ui.text(&n[a..b], ox, y + 10.0, 12.0, dim);
                    y += 16.0;
                }
                y += 10.0;
            }
            if p == Pref::WindowGraphics {
                let t = "If Scene Sketches has trouble starting, this start-up log says why (attach it to a bug report):";
                for (a, b) in ui.wrap_lines(t, ow, 12.0) {
                    ui.text(&t[a..b], ox, y + 10.0, 12.0, dim);
                    y += 16.0;
                }
                let path = startup_log_path().display().to_string();
                let pr = Rect::new(ox, y + 2.0, ow - 110.0, 22.0);
                draw_rectangle(pr.x, pr.y, pr.w, pr.h, Color::new(0.12, 0.12, 0.12, 1.0));
                let pt = ui.fit(&path, 12.0, pr.w - 10.0);
                ui.text(&pt, pr.x + 5.0, pr.y + 15.0, 12.0, C_TEXT);
                if ui.button("pref_copy_log", Rect::new(pr.x + pr.w + 8.0, pr.y, 100.0, 22.0), "Copy path", false) {
                    miniquad::window::clipboard_set(&path);
                    self.say("Start-up log path copied");
                }
                y += 34.0;
            }
            y += 8.0;
        }
        let content = y + scroll - page.y;
        ui.clip(None);
        scroll = scroll.clamp(0.0, (content - page.h + 20.0).max(0.0));
        ui.scroll.insert(sid, scroll);
        if content > page.h {
            let th = (page.h / content * page.h).max(30.0);
            let ty = page.y + scroll / (content - page.h + 20.0).max(1.0) * (page.h - th);
            draw_rectangle(page.x + page.w - 6.0, ty, 4.0, th, C_HOVER);
        }
        changed
    }

    pub fn gpu_label(&self) -> String {
        if self.bg.gpu.is_empty() { "the graphics card (OpenGL)".to_string() } else { self.bg.gpu.clone() }
    }
}

// ---------------------------------------------------------------- start-up (Window graphics)

pub fn startup_log_path() -> std::path::PathBuf {
    crate::io::app_dir().join("startup.log")
}

fn state_path() -> std::path::PathBuf {
    crate::io::app_dir().join("startup-state.txt")
}

/// The graphics card's name and OpenGL version, once the window exists.
pub fn gl_renderer() -> String {
    let get = |name: u32| -> String {
        let p = unsafe { miniquad::gl::glGetString(name) };
        if p.is_null() {
            return String::new();
        }
        unsafe { std::ffi::CStr::from_ptr(p as *const std::os::raw::c_char) }.to_string_lossy().to_string()
    };
    let renderer = get(0x1F01);
    let version = get(miniquad::gl::GL_VERSION);
    let short: String = version.split_whitespace().next().unwrap_or("").to_string();
    if renderer.is_empty() { String::new() } else { format!("{renderer} (OpenGL {short})") }
}

/// Pick how to open the window. Returns the antialiasing samples to ask for.
/// If the last start never finished, the next, safer way is used.
pub fn startup_plan(p: &prefs::Prefs) -> i32 {
    let fsaa = if p.on(Pref::Fsaa) { p.get(Pref::FsaaSamples).clamp(1.0, 8.0) as i32 } else { 1 };
    let last = std::fs::read_to_string(state_path()).unwrap_or_default();
    let failed_before = last.starts_with("starting");
    let prev_attempt: u32 = last.split_whitespace().nth(1).and_then(|n| n.parse().ok()).unwrap_or(0);
    let attempt = if failed_before { (prev_attempt + 1).min(1) } else { 0 };
    let choice = match p.get(Pref::WindowGraphics) as usize {
        3 => "OpenGL",
        _ => "Automatic",
    };
    let (samples, way) = if attempt == 0 && fsaa > 1 { (fsaa, format!("OpenGL with {fsaa}x antialiasing")) } else { (1, "OpenGL, safe settings (no antialiasing)".to_string()) };
    let _ = std::fs::write(state_path(), format!("starting {attempt}\n"));
    let mut log = String::new();
    log += "Scene Sketches start-up log\n";
    log += &format!("Started at {} (seconds since 1970)\n", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0));
    log += &format!("Window graphics preference: {choice}\n");
    if failed_before {
        log += &format!("The previous start did not finish (way {prev_attempt}); trying the next way.\n");
    }
    log += &format!("Trying: {way}\n");
    let _ = std::fs::write(startup_log_path(), log);
    samples
}

/// Called once the window has drawn: remember that this way works.
pub fn startup_ok(gpu: &str) {
    let last = std::fs::read_to_string(state_path()).unwrap_or_default();
    let attempt = last.split_whitespace().nth(1).unwrap_or("0").to_string();
    let _ = std::fs::write(state_path(), format!("ok {attempt}\n"));
    let mut log = std::fs::read_to_string(startup_log_path()).unwrap_or_default();
    log += &format!("Started fine: drawing on {}\n", if gpu.is_empty() { "an OpenGL graphics card" } else { gpu });
    let _ = std::fs::write(startup_log_path(), log);
}
