//! Brush tool screens: the Brush Properties area of the Tool Properties view (preview, Maximum
//! Size, Flow and Opacity on bitmap layers, Presets, drawing options) and the Brush Properties
//! dialog (Tip, Smoothing, Transparency, Dual Tip and Paper Texture tabs). Also what happens
//! when a brush line is drawn and finished.

use crate::app::*;
use crate::brush::*;
use crate::commands::Cmd;
use crate::model::*;
use crate::pencil::{find_loop, inside_point, simplify, Flatten, PresetView};
use crate::pencilui::dyn_editor;
use crate::raster;
use crate::ui::*;
use crate::vector;
use macroquad::prelude::*;
use std::cell::RefCell;
use std::collections::HashMap;

/// Menu actions of the brush settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BrushAct {
    NewPreset,
    DeletePreset,
    RenamePreset,
    ImportPresets,
    ExportPresets,
    View(PresetView),
    SnapGuides,
    Stencil(Option<bool>),
    Textured(bool),
    AngleFn(u8),
    Blend(u8),
    ImportTip(bool),
    ExportTip,
    DeleteTip(bool),
    ImportPaper,
    DeletePaper,
}

thread_local! {
    static PREVIEWS: RefCell<HashMap<u64, Texture2D>> = RefCell::new(HashMap::new());
}

fn key_of(v: &impl std::hash::Hash) -> u64 {
    use std::hash::Hasher;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    v.hash(&mut h);
    h.finish()
}

fn tri(a: (f32, f32), b: (f32, f32), c: (f32, f32), col: Color) {
    draw_triangle(vec2(a.0, a.1), vec2(b.0, b.1), vec2(c.0, c.1), col);
}

/// A brush stroke (or tip) picture, made with the real brush engine and kept until it changes.
fn preview_tex(look: &BrushLook, size: f32, opacity: f32, color: [u8; 3], w: u32, h: u32, tip_only: bool) -> Texture2D {
    let k = key_of(&(serde_json::to_string(look).unwrap_or_default(), size.to_bits(), opacity.to_bits(), color, w, h, tip_only));
    if let Some(t) = PREVIEWS.with(|p| p.borrow().get(&k).cloned()) {
        return t;
    }
    let mut mask = vec![0u8; (w * h) as usize];
    let fit = ((h as f32 * 0.55) / size.max(1.0)).min(1.0);
    let mut look2 = *look;
    if tip_only {
        // one stamp of the tip, as large as fits
        let r = (h as f32 * 0.38).max(2.0);
        ensure_tips();
        let tips = TIPS.read().map(|t| t.clone()).unwrap_or_default();
        let (sa, ca) = (-look.angle.to_radians()).sin_cos();
        for y in 0..h {
            for x in 0..w {
                let (dx, dy) = (x as f32 + 0.5 - w as f32 / 2.0, y as f32 + 0.5 - h as f32 / 2.0);
                let u = (dx * ca - dy * sa) / r;
                let v = (dx * sa + dy * ca) / (r * look.roundness.max(0.01));
                mask[(y * w + x) as usize] = (tip_value(if look.textured { look.tip } else { look.tip.min(2) }, u, v, if look.textured { look.hardness } else { 1.0 }, &tips) * 255.0) as u8;
            }
        }
    } else {
        look2.size_dyn.start_len *= fit;
        look2.size_dyn.end_len *= fit;
        let n = 60;
        let pts: Vec<VPoint> = (0..=n)
            .map(|i| {
                let t = i as f32 / n as f32;
                VPoint { x: 10.0 + t * (w as f32 - 20.0), y: h as f32 * 0.5 - (t * std::f32::consts::TAU).sin() * h as f32 * 0.2, p: (t * std::f32::consts::PI).sin() * 0.8 + 0.2, hin: (0.0, 0.0), hout: (0.0, 0.0) }
            })
            .collect();
        let s = VStroke {
            id: 77,
            kind: StrokeKind::Brush,
            color,
            opacity,
            size: (size * fit).max(1.0),
            hardness: 1.0,
            pressure_size: true,
            pressure_opacity: false,
            spacing: 1.0,
            closed: false,
            filled: false,
            cap_start: Cap::Round,
            cap_end: Cap::Round,
            points: pts,
            fill: None,
            texture: 0,
            texture_scale: 1.0,
            texture_strength: 0.65,
            pen: None,
            speeds: vec![],
            join: Join::Round,
            brush: Some(Box::new(look2)),
            repaint: false,
        };
        brush_mask(&mut mask, w, h, &s, true);
    }
    let bytes: Vec<u8> = mask.iter().flat_map(|m| [color[0], color[1], color[2], (*m as f32 * if tip_only { 1.0 } else { opacity }) as u8]).collect();
    let t = Texture2D::from_rgba8(w as u16, h as u16, &bytes);
    PREVIEWS.with(|p| {
        let mut p = p.borrow_mut();
        if p.len() > 120 {
            p.clear();
        }
        p.insert(k, t.clone());
    });
    t
}

impl App {
    fn brush_textured(&self) -> bool {
        self.brush.look.textured || self.active_kind() == LayerKind::Bitmap
    }

    fn save_brush_presets(&self) {
        if self.brush.persist {
            if let Ok(s) = serde_json::to_string_pretty(&self.brush.presets) {
                let _ = std::fs::write(presets_path(), s);
            }
        }
    }

    pub fn brush_name(&self) -> String {
        self.brush.preset.and_then(|i| self.brush.presets.get(i)).map(|p| p.name.clone()).unwrap_or_else(|| "Brush".into())
    }

    pub fn apply_brush_preset_new(&mut self, i: usize) {
        let Some(p) = self.brush.presets.get(i).cloned() else { return };
        self.props.size.insert(Tool::Brush, p.size);
        self.props.opacity = p.opacity;
        self.brush.look = p.look;
        self.brush.preset = Some(i);
        self.props.min_size = p.look.size_dyn.min;
        self.props.hardness = p.look.hardness;
    }

    pub fn rename_brush_preset(&mut self, name: &str) {
        if let Some(p) = self.brush.preset.and_then(|i| self.brush.presets.get_mut(i)) {
            p.name = name.to_string();
        }
        self.save_brush_presets();
    }

    pub fn brush_act(&mut self, a: BrushAct) {
        match a {
            BrushAct::NewPreset => {
                let name = format!("Brush {}", self.brush.presets.len() + 1);
                self.brush.presets.push(BrushPreset { name: name.clone(), size: self.props.size_of(Tool::Brush), opacity: self.props.opacity, look: self.brush.look });
                self.brush.preset = Some(self.brush.presets.len() - 1);
                self.save_brush_presets();
                self.say(format!("New brush preset: {name}"));
            }
            BrushAct::DeletePreset => {
                let Some(i) = self.brush.preset.filter(|i| *i < self.brush.presets.len()) else {
                    self.say("Pick a preset to delete");
                    return;
                };
                let name = self.brush.presets.remove(i).name;
                self.brush.preset = if self.brush.presets.is_empty() { None } else { Some(i.min(self.brush.presets.len() - 1)) };
                self.save_brush_presets();
                self.say(format!("Preset {name} deleted"));
            }
            BrushAct::RenamePreset => {
                if self.brush.preset.is_none() {
                    self.say("Pick a preset to rename");
                    return;
                }
                self.modal = Some(Modal::Prompt { title: "Rename Brush".into(), value: self.brush_name() });
            }
            BrushAct::ExportPresets => {
                if let Some(f) = rfd::FileDialog::new().add_filter("Brush presets", &["xml"]).set_file_name("Brush presets.xml").save_file() {
                    let mut x = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<BrushPresets app=\"Scene Sketches\" version=\"1\">\n");
                    for p in &self.brush.presets {
                        let data = serde_json::to_string(p).unwrap_or_default().replace('&', "&amp;").replace('"', "&quot;").replace('<', "&lt;").replace('>', "&gt;");
                        x.push_str(&format!("  <preset name=\"{}\" data=\"{}\"/>\n", p.name.replace('"', "&quot;"), data));
                    }
                    x.push_str("</BrushPresets>\n");
                    match std::fs::write(&f, x) {
                        Ok(_) => self.say(format!("{} brush presets exported", self.brush.presets.len())),
                        Err(e) => self.say(format!("Could not export the presets: {e}")),
                    }
                }
            }
            BrushAct::ImportPresets => {
                if let Some(f) = rfd::FileDialog::new().add_filter("Brush presets", &["xml"]).add_filter("Photoshop brushes", &["abr"]).pick_file() {
                    if f.extension().map(|e| e.eq_ignore_ascii_case("abr")).unwrap_or(false) {
                        self.say("Photoshop brushes (.abr) can't be read yet: brush import comes in a later version");
                        return;
                    }
                    let s = std::fs::read_to_string(&f).unwrap_or_default();
                    let mut got = vec![];
                    for part in s.split("<preset ").skip(1) {
                        let Some(a) = part.find("data=\"") else { continue };
                        let rest = &part[a + 6..];
                        let Some(e) = rest.find('"') else { continue };
                        let un = rest[..e].replace("&quot;", "\"").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&");
                        if let Ok(p) = serde_json::from_str::<BrushPreset>(&un) {
                            got.push(p);
                        }
                    }
                    if got.is_empty() {
                        self.say("No brush presets found in that file");
                    } else {
                        let n = got.len();
                        self.brush.presets.extend(got);
                        self.save_brush_presets();
                        self.say(format!("{n} brush presets imported"));
                    }
                }
            }
            BrushAct::View(v) => self.brush.view = v,
            BrushAct::SnapGuides => self.snap_guides = !self.snap_guides,
            BrushAct::Stencil(m) => match m {
                None => self.brush.stencil = !self.brush.stencil,
                Some(r) => {
                    self.brush.stencil = true;
                    self.brush.repaint = r;
                }
            },
            BrushAct::Textured(t) => {
                self.brush.look.textured = t;
                if !t {
                    self.brush.look.tip = self.brush.look.tip.min(2);
                }
            }
            BrushAct::AngleFn(f) => self.brush.look.angle_fn = f,
            BrushAct::Blend(b) => self.brush.look.dual.blend = b,
            BrushAct::ImportTip(dual) => {
                if let Some(f) = rfd::FileDialog::new().add_filter("Picture", &["png", "jpg", "jpeg", "bmp", "tga"]).pick_file() {
                    let name = f.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "Tip".into());
                    match std::fs::read(&f).ok().and_then(|b| Image::from_file_with_format(&b, None).ok()) {
                        Some(img) => {
                            let i = import_tip(&name, img.width as u32, img.height as u32, &img.bytes);
                            if dual {
                                self.brush.look.dual.tip = i;
                            } else {
                                self.brush.look.tip = i;
                                self.brush.look.textured = true;
                            }
                            self.say(format!("Brush tip {name} imported"));
                        }
                        None => self.say("That picture couldn't be read (PNG, JPEG, BMP and TGA work)"),
                    }
                }
            }
            BrushAct::ExportTip => {
                let tip = self.brush.look.tip;
                if tip < 3 {
                    self.say("Circle, Diamond and Square are built in: pick a textured tip to export");
                    return;
                }
                let t = TIPS.read().ok().and_then(|v| v.get((tip - 3) as usize).cloned());
                if let Some(t) = t {
                    if let Some(f) = rfd::FileDialog::new().add_filter("PNG picture", &["png"]).set_file_name(format!("{}.png", t.name)).save_file() {
                        let bytes: Vec<u8> = t
                            .a
                            .iter()
                            .flat_map(|a| {
                                let g = 255 - *a;
                                [g, g, g, 255]
                            })
                            .collect();
                        Image { bytes, width: t.w as u16, height: t.h as u16 }.export_png(f.to_str().unwrap_or(""));
                        self.say(format!("Brush tip {} exported", t.name));
                    }
                }
            }
            BrushAct::DeleteTip(dual) => {
                let tip = if dual { self.brush.look.dual.tip } else { self.brush.look.tip };
                let builtin = 3 + TEXTURED_TIPS.len() as u16;
                if tip < builtin {
                    self.say("The tips that come with the app stay in the library; pick an imported tip to delete");
                    return;
                }
                if let Ok(mut t) = TIPS.write() {
                    let k = (tip - 3) as usize;
                    if k < t.len() {
                        t.remove(k);
                    }
                }
                if dual {
                    self.brush.look.dual.tip = 0;
                } else {
                    self.brush.look.tip = 0;
                }
                self.say("Brush tip deleted");
            }
            BrushAct::ImportPaper => {
                let before = self.props.texture;
                self.pencil_act(crate::pencil::PencilAct::NewTexture);
                if self.props.texture != before {
                    self.brush.look.paper.tex = self.props.texture;
                    self.brush.look.paper_on = true;
                    self.props.texture = before;
                }
            }
            BrushAct::DeletePaper => {
                let keep = self.props.texture;
                let paper = self.brush.look.paper.tex;
                self.props.texture = paper;
                self.pencil_act(crate::pencil::PencilAct::DeleteTexture);
                if self.props.texture == 0 && paper >= raster::BUILTIN_TEXTURES {
                    self.brush.look.paper.tex = 0;
                }
                self.props.texture = if keep == paper { 0 } else { keep };
            }
        }
    }

    // ------------------------------------------------------------ drawing

    /// The brush line drawn so far: the new stamps of this frame.
    pub fn brush_live(&mut self) {
        let Some(st) = &self.stroke else { return };
        let mut rec = self.new_vstroke(st.pts.clone());
        rec.speeds = st.speeds.clone();
        rec.id = st.id;
        let (w, h) = (self.proj.width, self.proj.height);
        let Some(st) = self.stroke.as_mut() else { return };
        let Some(lb) = st.brush_live.as_mut() else { return };
        let r = lb.advance(&mut st.mask, w, h, &rec);
        st.dirty = st.dirty.union(&r);
    }

    /// A brush line is finished: smoothing, Auto Fill, Draw Behind, Auto-Flatten, then the picture.
    pub fn finish_brush(&mut self, st: Stroke, close: bool) {
        let mut rec = self.new_vstroke(st.pts.clone());
        rec.speeds = st.speeds.clone();
        rec.id = st.id;
        if close && rec.points.len() >= 3 {
            rec.closed = true;
        }
        let vector_layer = self.proj.panel(st.panel).and_then(|p| p.layer(st.layer)).map(|l| l.kind == LayerKind::Vector).unwrap_or(false);
        // closed shape (for Auto Fill): the line crosses itself near its ends, or its ends meet
        let mut shape: Option<Vec<(f32, f32)>> = None;
        if rec.closed {
            shape = Some(rec.points.iter().map(|p| (p.x, p.y)).collect());
        } else if rec.points.len() >= 6 {
            let pts = rec.points.clone();
            if let Some((i, t, j, _)) = find_loop(&pts) {
                let x = (pts[i].x + (pts[i + 1].x - pts[i].x) * t, pts[i].y + (pts[i + 1].y - pts[i].y) * t);
                let mut poly = vec![x];
                poly.extend(pts[i + 1..=j].iter().map(|p| (p.x, p.y)));
                shape = Some(poly);
            } else {
                let (a, b) = (pts[0], pts[pts.len() - 1]);
                if ((a.x - b.x).powi(2) + (a.y - b.y).powi(2)).sqrt() <= rec.size + crate::pencil::CLOSE_ENDS_EXTRA {
                    shape = Some(pts.iter().map(|p| (p.x, p.y)).collect());
                }
            }
        }
        // Centerline Smoothing (vector layers; bitmap layers don't smooth)
        if vector_layer {
            simplify(&mut rec, self.brush.look.center);
        }
        let mut extra = vec![];
        if self.brush.auto_fill {
            if let Some(seed) = shape.as_deref().and_then(inside_point) {
                if let Some(poly) = shape.as_ref() {
                    if !rec.closed {
                        // the ends are closed by an invisible line so the paint stays inside
                        let (a, b) = (poly[0], poly[poly.len() - 1]);
                        let mut g = rec.clone();
                        g.id = new_id();
                        g.kind = StrokeKind::Gap;
                        g.brush = None;
                        g.points = vec![vector::plain(b.0, b.1), vector::plain(a.0, a.1)];
                        extra.push(g);
                    }
                }
                // filled with the stroke's own colour
                let mut f = self.new_vstroke(vec![vector::plain(seed.0, seed.1)]);
                f.kind = StrokeKind::Fill;
                f.brush = None;
                f.pen = None;
                f.size = 0.0;
                f.opacity = 1.0;
                f.color = rec.color;
                f.fill = Some(FillSpec { mode: 0, tolerance: self.props.tolerance as u8, gap: (self.props.gap as u32).max(2), grad: None });
                extra.push(f);
            }
        }
        let flatten = if self.brush.auto_flatten && vector_layer { Flatten::Merge } else { Flatten::Off };
        let behind = self.brush.draw_behind;
        self.commit_new(&st, &rec, extra, behind, flatten);
    }

    // ------------------------------------------------------------ Tool Properties

    fn brush_preview_rect(&mut self, r: Rect, size: f32) {
        draw_rectangle(r.x, r.y, r.w, r.h, Color::new(0.88, 0.88, 0.88, 1.0));
        draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.0, C_BORDER);
        let mut look = self.brush.look;
        look.textured = self.brush_textured();
        let t = preview_tex(&look, size, self.props.opacity, self.color, r.w.max(8.0) as u32, r.h.max(8.0) as u32, false);
        draw_texture(&t, r.x, r.y, WHITE);
    }

    /// The Brush Properties area of the Tool Properties view (picture-35).
    pub fn brush_options(&mut self, ui: &mut Ui, r: Rect, y0: f32) -> f32 {
        ui.drawn.insert("brush_props");
        let bitmap = self.active_kind() == LayerKind::Bitmap;
        let mut y = y0;
        ui.text(if bitmap { "Bitmap Brush Properties" } else { "Vector Brush Properties" }, r.x + 4.0, y + 12.0, 12.0, C_DIM);
        y += 20.0;
        let ix = r.x + 12.0;
        let iw = r.w - 24.0;
        let name = self.brush_name();
        let nw = ui.measure(&name, 12.0);
        ui.text(&name, ix + 70.0 + (iw - 70.0 - 24.0 - nw) / 2.0, y + 11.0, 12.0, C_TEXT);
        y += 16.0;
        let tip = Rect::new(ix, y, 62.0, 48.0);
        let pv = Rect::new(ix + 66.0, y, iw - 66.0 - 24.0, 48.0);
        let ar = Rect::new(pv.x + pv.w + 4.0, y, 20.0, 48.0);
        draw_rectangle(tip.x, tip.y, tip.w, tip.h, Color::new(0.88, 0.88, 0.88, 1.0));
        draw_rectangle_lines(tip.x, tip.y, tip.w, tip.h, 1.0, C_BORDER);
        let size = self.props.size_of(Tool::Brush);
        let c = self.color;
        let dot = (size / 2.0).clamp(0.8, 20.0);
        let mut look = self.brush.look;
        look.textured = self.brush_textured();
        if dot > 3.0 {
            let n = (dot * 2.6) as u32 + 2;
            let tt = preview_tex(&look, size, 1.0, c, n, n, true);
            draw_texture(&tt, tip.x + (tip.w - tt.width()) / 2.0, tip.y + (tip.h - tt.height()) / 2.0, WHITE);
        } else {
            draw_circle(tip.x + tip.w / 2.0, tip.y + tip.h / 2.0, dot, Color::from_rgba(c[0], c[1], c[2], 255));
        }
        ui.rects.insert("bt_preview".into(), pv);
        self.brush_preview_rect(pv, size);
        let hov = ui.hover(hid("bt_arrow"), ar);
        draw_rectangle(ar.x, ar.y, ar.w, ar.h, if self.brush_props_open { C_ACCENT } else if hov { C_HOVER } else { Color::new(0.33, 0.33, 0.33, 1.0) });
        tri((ar.x + 6.0, ar.y + 16.0), (ar.x + 6.0, ar.y + 32.0), (ar.x + 15.0, ar.y + 24.0), C_TEXT);
        ui.rects.insert("bt_arrow".into(), ar);
        ui.tip(hid("bt_arrow"), "Open the Brush Properties dialog: every option of the brush's tip and texture");
        if ui.clicked(hid("bt_arrow"), ar) {
            self.brush_props_open = !self.brush_props_open;
        }
        y += 56.0;
        let sw = iw - 62.0;
        let mut rows: Vec<(&str, &str)> = vec![("bt_size", "Maximum Size")];
        if bitmap {
            // Flow and Opacity show on bitmap layers only
            ui.drawn.insert("brush_flow_opacity");
            rows.push(("bt_flow", "Flow"));
            rows.push(("bt_opacity", "Opacity"));
        }
        for (key, label) in rows {
            ui.text(label, ix, y + 11.0, 12.0, C_DIM);
            y += 15.0;
            let (mut v, min, max) = match key {
                "bt_size" => (size, 1.0, 100.0),
                "bt_flow" => (self.brush.look.flow * 100.0, 0.0, 100.0),
                _ => (self.props.opacity * 100.0, 1.0, 100.0),
            };
            let mut changed = ui.slider(&format!("{key}_slider"), Rect::new(ix, y, sw, 20.0), &mut v, min, max);
            if changed {
                v = v.round();
            }
            changed |= ui.number(key, Rect::new(ix + sw + 8.0, y, 54.0, 20.0), &mut v, min, if key == "bt_size" { 300.0 } else { max }, 1.0, 0);
            if changed {
                match key {
                    "bt_size" => {
                        self.props.size.insert(Tool::Brush, v.max(1.0));
                    }
                    "bt_flow" => self.brush.look.flow = (v / 100.0).clamp(0.0, 1.0),
                    _ => self.props.opacity = (v / 100.0).clamp(0.01, 1.0),
                }
            }
            let tip = match key {
                "bt_size" => "Maximum Size: the widest the brush gets. With a pen tablet the width varies between the maximum and minimum size with pressure; with a mouse it is always the maximum.",
                "bt_flow" => "Flow: how much colour each stamp of the tip lays down. It builds up: low flow is lighter at the edges and darker where stamps overlap.",
                _ => "Opacity: the most opaque the whole stroke gets. It does not build up.",
            };
            ui.tip(hid(key), tip);
            y += 26.0;
        }
        y += 4.0;
        // Presets
        let open = self.brush.presets_open;
        let hr = Rect::new(ix, y, 90.0, 20.0);
        if open {
            tri((ix, y + 7.0), (ix + 9.0, y + 7.0), (ix + 4.5, y + 13.0), C_TEXT);
        } else {
            tri((ix + 2.0, y + 5.0), (ix + 2.0, y + 14.0), (ix + 8.0, y + 9.5), C_TEXT);
        }
        ui.text("Presets", ix + 14.0, y + 14.0, 12.0, C_TEXT);
        ui.rects.insert("bt_presets_toggle".into(), hr);
        if ui.clicked(hid("bt_presets_toggle"), hr) {
            self.brush.presets_open = !open;
        }
        let bx = ix + iw - 84.0;
        if self.glyph_button(ui, "bt_preset_new", Rect::new(bx, y, 24.0, 20.0), "preset_new", "New Brush Preset: a preset from the current settings", false) {
            self.brush_act(BrushAct::NewPreset);
        }
        if self.glyph_button(ui, "bt_preset_del", Rect::new(bx + 26.0, y, 24.0, 20.0), "preset_del", "Delete Brush: deletes the selected preset", false) {
            self.brush_act(BrushAct::DeletePreset);
        }
        if self.glyph_button(ui, "bt_preset_menu", Rect::new(ix + iw - 24.0, y, 24.0, 20.0), "menu", "Brush Presets menu", false) {
            let v = self.brush.view;
            let tick = |x: PresetView| if v == x { "[x] " } else { "[ ] " };
            self.ctx_menu = Some((
                ui.inp.mouse,
                vec![
                    ("New Brush Preset".into(), Cmd::Brush(BrushAct::NewPreset)),
                    ("Delete Brush".into(), Cmd::Brush(BrushAct::DeletePreset)),
                    ("Rename Brush".into(), Cmd::Brush(BrushAct::RenamePreset)),
                    ("-".into(), Cmd::Nothing),
                    ("Import Brushes...".into(), Cmd::Brush(BrushAct::ImportPresets)),
                    ("Export Brushes...".into(), Cmd::Brush(BrushAct::ExportPresets)),
                    ("-".into(), Cmd::Nothing),
                    (format!("{}Small Thumbnail", tick(PresetView::Small)), Cmd::Brush(BrushAct::View(PresetView::Small))),
                    (format!("{}Large Thumbnail", tick(PresetView::Large)), Cmd::Brush(BrushAct::View(PresetView::Large))),
                    (format!("{}Stroke View", tick(PresetView::Stroke)), Cmd::Brush(BrushAct::View(PresetView::Stroke))),
                ],
            ));
        }
        y += 24.0;
        if self.brush.presets_open {
            y = self.brush_presets_list(ui, Rect::new(ix, y, iw, 0.0));
            y += 8.0;
        }
        // drawing options
        let mut x = ix;
        let mut opts: Vec<(&str, &str, &str, bool)> = vec![
            ("bt_opt_behind", "draw_behind", "Draw Behind: new strokes go behind the existing artwork", self.brush.draw_behind),
            ("bt_opt_fill", "auto_fill", "Auto Fill: a closed shape fills with its stroke colour", self.brush.auto_fill),
            ("bt_opt_stencil", "stencil", "Stencil Brush: paint only over existing artwork (right-click: Overlay or Repaint mode)", self.brush.stencil),
        ];
        if !bitmap {
            opts.push(("bt_opt_flatten", "flatten", "Auto-Flatten: new strokes merge into the existing artwork (bitmap layers are always flat)", self.brush.auto_flatten));
        }
        opts.push(("bt_opt_snap", "snap", "Snapping: click to turn on or off; right-click or double-click for the snapping modes", self.brush.snapping));
        for (key, kind, tip, on) in opts {
            let br = Rect::new(x, y, 28.0, 26.0);
            let clicked = if kind == "stencil" {
                let id = hid(key);
                let hov = ui.hover(id, br);
                if on {
                    draw_rectangle(br.x, br.y, br.w, br.h, C_ACCENT);
                } else if hov {
                    draw_rectangle(br.x, br.y, br.w, br.h, C_HOVER);
                }
                // a brush over a dark swatch
                draw_rectangle(br.x + 7.0, br.y + 6.0, 14.0, 14.0, Color::new(0.15, 0.15, 0.2, 1.0));
                draw_line(br.x + 9.0, br.y + 18.0, br.x + 19.0, br.y + 8.0, 2.4, Color::new(0.9, 0.35, 0.35, 1.0));
                if self.brush.repaint {
                    draw_circle(br.x + 11.0, br.y + 10.0, 2.0, C_YELLOW);
                }
                ui.rects.insert(key.to_string(), br);
                ui.tip(id, tip);
                ui.clicked(id, br)
            } else {
                self.glyph_button(ui, key, br, kind, tip, on)
            };
            if clicked {
                match key {
                    "bt_opt_behind" => self.brush.draw_behind = !on,
                    "bt_opt_fill" => self.brush.auto_fill = !on,
                    "bt_opt_stencil" => self.brush.stencil = !on,
                    "bt_opt_flatten" => self.brush.auto_flatten = !on,
                    _ => {
                        if ui.inp.double {
                            self.brush_snap_menu(vec2(br.x, br.y + br.h + 2.0));
                        } else {
                            self.brush.snapping = !on;
                        }
                    }
                }
            }
            if matches!(key, "bt_opt_snap" | "bt_opt_stencil") {
                tri((br.x + br.w - 7.0, br.y + br.h - 2.0), (br.x + br.w - 2.0, br.y + br.h - 2.0), (br.x + br.w - 2.0, br.y + br.h - 7.0), C_DIM);
                if ui.over(br) && ui.inp.pressed[1] {
                    ui.inp.pressed[1] = false;
                    let at = vec2(br.x, br.y + br.h + 2.0);
                    if key == "bt_opt_snap" {
                        self.brush_snap_menu(at);
                    } else {
                        let t = |on: bool| if on { "[x] " } else { "[ ] " };
                        self.ctx_menu = Some((
                            at,
                            vec![
                                (format!("{}Overlay Brush Mode", t(!self.brush.repaint)), Cmd::Brush(BrushAct::Stencil(Some(false)))),
                                (format!("{}Repaint Brush Mode", t(self.brush.repaint)), Cmd::Brush(BrushAct::Stencil(Some(true)))),
                            ],
                        ));
                    }
                }
            }
            x += 31.0;
        }
        y += 32.0;
        let frame = Rect::new(r.x, y0 + 16.0, r.w, y - y0 - 14.0);
        draw_rectangle_lines(frame.x, frame.y, frame.w, frame.h, 1.0, Color::new(0.38, 0.38, 0.38, 1.0));
        y + 6.0
    }

    fn brush_snap_menu(&mut self, at: Vec2) {
        let tick = if self.snap_guides { "[x] " } else { "[ ] " };
        self.ctx_menu = Some((at, vec![(format!("{tick}Snap to Alignment Guides (all tools)"), Cmd::Brush(BrushAct::SnapGuides))]));
    }

    fn brush_presets_list(&mut self, ui: &mut Ui, r: Rect) -> f32 {
        let n = self.brush.presets.len();
        let (tw, th, cols) = match self.brush.view {
            PresetView::Small => (40.0, 40.0, ((r.w - 10.0) / 42.0).floor().max(1.0) as usize),
            PresetView::Large => (((r.w - 10.0) / 5.0 - 2.0).min(72.0), 58.0, 5usize),
            PresetView::Stroke => (r.w - 10.0, 30.0, 1),
        };
        let rows = n.div_ceil(cols).max(1);
        let visible_rows = rows.min(if self.brush.view == PresetView::Stroke { 7 } else { 3 });
        let h = visible_rows as f32 * (th + 2.0) + 4.0;
        draw_rectangle(r.x, r.y, r.w, h, C_TEXTAREA);
        draw_rectangle_lines(r.x, r.y, r.w, h, 1.0, C_BORDER);
        let list = Rect::new(r.x, r.y, r.w, h);
        let sid = hid("bt_presets_scroll");
        let content = rows as f32 * (th + 2.0) + 4.0;
        let mut scroll = *ui.scroll.get(&sid).unwrap_or(&0.0);
        if ui.over(list) && ui.inp.wheel.y != 0.0 {
            scroll -= ui.inp.wheel.y * 30.0;
            ui.inp.wheel.y = 0.0;
        }
        scroll = scroll.clamp(0.0, (content - h).max(0.0));
        ui.scroll.insert(sid, scroll);
        ui.clip(Some(list));
        let mut pick = None;
        for i in 0..n {
            let pr = self.brush.presets[i].clone();
            let tr = Rect::new(r.x + 2.0 + (i % cols) as f32 * (tw + 2.0), r.y + 2.0 + (i / cols) as f32 * (th + 2.0) - scroll, tw, th);
            if tr.y + tr.h < r.y || tr.y > r.y + h {
                continue;
            }
            let key = format!("bt_preset_{i}");
            let on = self.brush.preset == Some(i);
            let hov = ui.hover(hid(&key), tr) && list.contains(ui.inp.mouse);
            draw_rectangle(tr.x, tr.y, tr.w, tr.h, if hov { Color::new(0.97, 0.97, 0.97, 1.0) } else { Color::new(0.9, 0.9, 0.9, 1.0) });
            let ink = Color::new(0.08, 0.08, 0.08, 1.0);
            match self.brush.view {
                PresetView::Stroke => {
                    let nm = ui.fit(&pr.name, 12.0, 110.0);
                    ui.text(&nm, tr.x + 6.0, tr.y + 19.0, 12.0, ink);
                    let sr = Rect::new(tr.x + 118.0, tr.y + 1.0, (tr.w - 122.0).max(10.0), tr.h - 2.0);
                    let t = preview_tex(&pr.look, pr.size, pr.opacity, [20, 20, 20], sr.w as u32, sr.h as u32, false);
                    draw_texture(&t, sr.x, sr.y, WHITE);
                }
                PresetView::Large => {
                    let nm = ui.fit(&pr.name, 11.0, tw - 4.0);
                    let w = ui.measure(&nm, 11.0);
                    if on {
                        ui.text_bold(&nm, tr.x + (tw - w) / 2.0, tr.y + 12.0, 11.0, ink);
                    } else {
                        ui.text(&nm, tr.x + (tw - w) / 2.0, tr.y + 12.0, 11.0, ink);
                    }
                    draw_circle(tr.x + tw / 2.0, tr.y + 31.0, (pr.size / 2.0).clamp(0.8, 8.0), ink);
                    ui.text(&format!("{:.0}", pr.size), tr.x + 3.0, tr.y + th - 3.0, 11.0, ink);
                }
                PresetView::Small => {
                    draw_circle(tr.x + tw / 2.0, tr.y + 17.0, (pr.size / 2.0).clamp(0.8, 7.0), ink);
                    ui.text(&format!("{:.0}", pr.size), tr.x + 3.0, tr.y + th - 3.0, 10.0, ink);
                }
            }
            if on {
                draw_rectangle_lines(tr.x, tr.y, tr.w, tr.h, 2.0, Color::new(0.25, 0.3, 0.95, 1.0));
            }
            ui.rects.insert(key.clone(), tr);
            ui.tip(hid(&key), &format!("{} - size {:.0}", pr.name, pr.size));
            if list.contains(ui.inp.mouse) && ui.clicked(hid(&key), tr) {
                pick = Some(i);
            }
        }
        ui.clip(None);
        if content > h {
            let bh = (h * h / content).max(16.0);
            let by = r.y + (h - bh) * (scroll / (content - h));
            draw_rectangle(r.x + r.w - 6.0, by, 5.0, bh, C_HOVER);
        }
        if let Some(i) = pick {
            self.apply_brush_preset_new(i);
        }
        r.y + h
    }

    // ------------------------------------------------------------ Brush Properties dialog

    /// The Brush Properties dialog (picture-41 to 65).
    pub fn brush_dialog(&mut self, ui: &mut Ui) {
        let (sw, sh) = (screen_width(), screen_height());
        ui.overlay.push(Rect::new(0.0, 0.0, sw, sh));
        ui.drawn.insert("brush_props_dlg");
        ui.drawn.insert("brush_dialog");
        draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.0, 0.0, 0.0, 0.35));
        let wh = (sh - 20.0).min(720.0);
        let win = Rect::new(((sw - 380.0) / 2.0 - 130.0).round().max(4.0), ((sh - wh) / 2.0).round(), 380.0, wh);
        draw_rectangle(win.x, win.y, win.w, win.h, C_PANEL);
        draw_rectangle_lines(win.x, win.y, win.w, win.h, 1.0, C_BORDER);
        draw_rectangle(win.x, win.y, win.w, 26.0, C_HEADER);
        let title = self.brush_name();
        let tw = ui.measure(&title, 13.0);
        ui.text_bold(&title, win.x + (win.w - tw) / 2.0, win.y + 18.0, 13.0, WHITE);
        if self.glyph_button(ui, "bd_preset_new", Rect::new(win.x + win.w - 52.0, win.y + 3.0, 22.0, 20.0), "preset_new", "New Brush Preset", false) {
            self.brush_act(BrushAct::NewPreset);
        }
        if self.glyph_button(ui, "bd_preset_del", Rect::new(win.x + win.w - 28.0, win.y + 3.0, 22.0, 20.0), "preset_del", "Delete Brush", false) {
            self.brush_act(BrushAct::DeletePreset);
        }
        let pv = Rect::new(win.x + 12.0, win.y + 32.0, win.w - 24.0, 52.0);
        let size = self.props.size_of(Tool::Brush);
        ui.rects.insert("bd_preview".into(), pv);
        self.brush_preview_rect(pv, size);
        let bitmap = self.active_kind() == LayerKind::Bitmap;
        let textured = self.brush_textured();
        // tabs: Tip, Smoothing (vector layers), Transparency, [x] Dual Tip, [x] Paper Texture
        let mut tx = win.x + 12.0;
        let mut tabs: Vec<(u8, &str)> = vec![(0, "Tip")];
        if !bitmap {
            tabs.push((1, "Smoothing"));
        }
        tabs.extend([(2, "Transparency"), (3, "Dual Tip"), (4, "Paper Texture")]);
        if bitmap && self.brush.tab == 1 {
            self.brush.tab = 0;
        }
        for (i, name) in tabs {
            let check = i >= 3;
            let w = ui.measure(name, 12.0) + 10.0 + if check { 16.0 } else { 0.0 };
            let tr = Rect::new(tx, win.y + 90.0, w, 22.0);
            let on = if i == 3 { self.brush.look.dual_on } else { self.brush.look.paper_on };
            let cb = Rect::new(tr.x + 4.0, tr.y + 4.5, 13.0, 13.0);
            if check && ui.inp.pressed[0] && cb.contains(ui.inp.mouse) {
                // the tick box on the tab turns the dual tip / paper texture on or off
                ui.inp.pressed[0] = false;
                if i == 3 {
                    self.brush.look.dual_on = !on;
                } else {
                    self.brush.look.paper_on = !on;
                }
                self.brush.tab = i;
            }
            if ui.button(&format!("bd_tab_{i}"), tr, if check { "" } else { name }, self.brush.tab == i) {
                self.brush.tab = i;
            }
            if check {
                let on = if i == 3 { self.brush.look.dual_on } else { self.brush.look.paper_on };
                draw_rectangle(cb.x, cb.y, cb.w, cb.h, C_FIELD);
                draw_rectangle_lines(cb.x, cb.y, cb.w, cb.h, 1.0, C_BORDER);
                if on {
                    draw_line(cb.x + 3.0, cb.y + 7.0, cb.x + 5.5, cb.y + 10.0, 2.0, C_ACCENT_HI);
                    draw_line(cb.x + 5.5, cb.y + 10.0, cb.x + 10.5, cb.y + 3.0, 2.0, C_ACCENT_HI);
                }
                ui.text(name, tr.x + 20.0, tr.y + 15.0, 12.0, C_TEXT);
                ui.rects.insert(format!("bd_tab_check_{i}"), cb);
            }
            tx += w + 2.0;
        }
        let body = Rect::new(win.x + 12.0, win.y + 114.0, win.w - 24.0, win.h - 158.0);
        draw_rectangle_lines(body.x, body.y, body.w, body.h, 1.0, C_BORDER);
        match self.brush.tab {
            0 => self.tip_tab(ui, body, bitmap, textured),
            1 => self.smooth_tab(ui, body),
            2 => self.transparency_tab(ui, body, textured),
            3 => self.dual_tab(ui, body, textured),
            _ => self.paper_tab(ui, body, textured),
        }
        let mut popup_rect = None;
        if let Some(which) = self.brush.popup {
            let at = vec2(win.x + win.w + 6.0, win.y + 120.0);
            let mut close = false;
            let (title, key) = match which {
                0 => ("Size Properties", "bd_sz"),
                1 => ("Flow Properties", "bd_fl"),
                _ => ("Opacity Properties", "bd_op"),
            };
            let mut d = match which {
                0 => self.brush.look.size_dyn,
                1 => self.brush.look.flow_dyn,
                _ => self.brush.look.op_dyn,
            };
            popup_rect = Some(dyn_editor(ui, at, title, key, &mut d, &mut close));
            match which {
                0 => {
                    self.brush.look.size_dyn = d;
                    self.props.min_size = d.min;
                }
                1 => self.brush.look.flow_dyn = d,
                _ => self.brush.look.op_dyn = d,
            }
            if close {
                self.brush.popup = None;
            }
        }
        let close = ui.button("bp_close", Rect::new(win.x + win.w - 96.0, win.y + win.h - 36.0, 82.0, 24.0), "Close", true);
        if ui.button("bp_reset", Rect::new(win.x + 14.0, win.y + win.h - 36.0, 88.0, 24.0), "Reset", false) {
            self.apply_brush_preset_new(0);
        }
        let outside = ui.inp.pressed[0] && !win.contains(ui.inp.mouse) && !popup_rect.map(|p| p.contains(ui.inp.mouse)).unwrap_or(false) && self.ctx_menu.is_none() && self.modal.is_none();
        if close || (ui.inp.key(KeyCode::Escape) && self.ctx_menu.is_none()) || outside {
            self.brush_props_open = false;
            self.brush.popup = None;
        }
    }

    /// A slider row: label, slider, number (with an optional unit); `on` false greys it out.
    #[allow(clippy::too_many_arguments)]
    fn brow(&mut self, ui: &mut Ui, key: &str, label: &str, x: f32, y: f32, w: f32, v: &mut f32, min: f32, max: f32, unit: &str, on: bool) -> bool {
        let lw = 104.0;
        ui.text(label, x, y + 14.0, 12.0, if on { C_DIM } else { C_DISABLED });
        let sw = w - lw - 74.0;
        let nr = Rect::new(x + lw + sw + 8.0, y, 62.0, 20.0);
        if !on {
            draw_rectangle(x + lw, y + 8.0, sw, 4.0, C_FIELD);
            draw_rectangle(nr.x, nr.y, nr.w, nr.h, Color::new(0.2, 0.2, 0.2, 1.0));
            ui.text(&format!("{:.0}{unit}", v), nr.x + 5.0, nr.y + 14.0, 12.0, C_DISABLED);
            ui.rects.insert(key.to_string(), nr);
            return false;
        }
        let mut a = *v;
        let mut changed = false;
        if ui.slider(&format!("{key}_slider"), Rect::new(x + lw, y, sw, 20.0), &mut a, min, max) {
            *v = a.round();
            changed = true;
        }
        let mut b = *v;
        if ui.number(key, nr, &mut b, min, max, 1.0, 0) {
            *v = b;
            changed = true;
        }
        if !unit.is_empty() {
            ui.text(unit, nr.x + 40.0, nr.y + 14.0, 11.0, C_DIM);
        }
        changed
    }

    fn tip_grid(&mut self, ui: &mut Ui, r: Rect, cur: u16, solid_only: bool, prefix: &str) -> Option<u16> {
        draw_rectangle(r.x, r.y, r.w, r.h, C_TEXTAREA);
        let tips = tip_names();
        let cw = 50.0;
        let cols = ((r.w - 4.0) / (cw + 2.0)).floor().max(1.0) as usize;
        let sid = hid(&format!("{prefix}_tips_scroll"));
        let rows = tips.len().div_ceil(cols);
        let content = rows as f32 * 56.0 + 4.0;
        let mut scroll = *ui.scroll.get(&sid).unwrap_or(&0.0);
        if ui.over(r) && ui.inp.wheel.y != 0.0 {
            scroll -= ui.inp.wheel.y * 30.0;
            ui.inp.wheel.y = 0.0;
        }
        scroll = scroll.clamp(0.0, (content - r.h).max(0.0));
        ui.scroll.insert(sid, scroll);
        ui.clip(Some(r));
        let mut pick = None;
        for (k, (idx, name)) in tips.iter().enumerate() {
            let cell = Rect::new(r.x + 2.0 + (k % cols) as f32 * (cw + 2.0), r.y + 2.0 + (k / cols) as f32 * 56.0 - scroll, cw, 54.0);
            if cell.y + cell.h < r.y || cell.y > r.y + r.h {
                continue;
            }
            let usable = !solid_only || *idx < 3;
            draw_rectangle(cell.x, cell.y, cell.w, cell.h, Color::new(0.92, 0.92, 0.92, 1.0));
            let nm = ui.fit(name, 10.0, cw - 2.0);
            let nw = ui.measure(&nm, 10.0);
            ui.text(&nm, cell.x + (cw - nw) / 2.0, cell.y + 10.0, 10.0, Color::new(0.08, 0.08, 0.08, 1.0));
            let look = BrushLook { textured: true, tip: *idx, hardness: 1.0, roundness: 1.0, angle: 0.0, ..BrushLook::default() };
            let t = preview_tex(&look, 80.0, 1.0, [0, 0, 0], 40, 40, true);
            draw_texture(&t, cell.x + (cw - 40.0) / 2.0, cell.y + 13.0, WHITE);
            if !usable {
                draw_rectangle(cell.x, cell.y, cell.w, cell.h, Color::new(0.2, 0.2, 0.2, 0.6));
            }
            if *idx == cur {
                draw_rectangle_lines(cell.x, cell.y, cell.w, cell.h, 2.0, Color::new(0.25, 0.3, 0.95, 1.0));
            }
            let key = format!("{prefix}_tip_{idx}");
            ui.rects.insert(key.clone(), cell);
            ui.tip(hid(&key), if usable { name } else { "Textured tips need the Textured Vector brush type" });
            if r.contains(ui.inp.mouse) && ui.clicked(hid(&key), cell) && usable {
                pick = Some(*idx);
            }
        }
        ui.clip(None);
        pick
    }

    #[allow(clippy::too_many_arguments)]
    fn dropdown(&mut self, ui: &mut Ui, key: &str, r: Rect, label: &str, items: Vec<(String, Cmd)>, on: bool) {
        let id = hid(key);
        let hov = ui.hover(id, r) && on;
        draw_rectangle(r.x, r.y, r.w, r.h, if hov { C_HOVER } else { C_TEXTAREA });
        draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.0, C_BORDER);
        ui.text(label, r.x + 6.0, r.y + 14.0, 12.0, if on { C_TEXT } else { C_DISABLED });
        tri((r.x + r.w - 14.0, r.y + 8.0), (r.x + r.w - 6.0, r.y + 8.0), (r.x + r.w - 10.0, r.y + 13.0), C_TEXT);
        ui.rects.insert(key.to_string(), r);
        if on && ui.clicked(id, r) {
            self.ctx_menu = Some((vec2(r.x, r.y + r.h + 1.0), items));
        }
    }

    fn roundness_angle(&mut self, ui: &mut Ui, x: f32, y: f32, w: f32, prefix: &str, dual: bool) -> f32 {
        let (mut ro, mut an, tip, hard) = if dual {
            let d = self.brush.look.dual;
            (d.roundness * 100.0, d.angle, d.tip, d.hardness)
        } else {
            let l = self.brush.look;
            (l.roundness * 100.0, l.angle, l.tip, l.hardness)
        };
        // the tip as it will stamp
        let pr = Rect::new(x + 10.0, y + 10.0, 50.0, 50.0);
        draw_rectangle(pr.x, pr.y, pr.w, pr.h, Color::new(0.92, 0.92, 0.92, 1.0));
        draw_line(pr.x, y + 4.0, pr.x + pr.w, y + 4.0, 1.0, C_TEXT);
        draw_line(x + 3.0, pr.y, x + 3.0, pr.y + pr.h, 1.0, C_TEXT);
        let look = BrushLook { textured: true, tip, hardness: hard, roundness: ro / 100.0, angle: an, ..BrushLook::default() };
        let t = preview_tex(&look, 50.0, 1.0, [0, 0, 0], 46, 46, true);
        draw_texture(&t, pr.x + 2.0, pr.y + 2.0, WHITE);
        ui.text("Roundness & Angle", x + 76.0, y + 10.0, 12.0, C_DIM);
        let sw = w - 76.0 - 74.0;
        let mut changed = false;
        if ui.slider(&format!("{prefix}_round_slider"), Rect::new(x + 76.0, y + 16.0, sw, 20.0), &mut ro, 1.0, 100.0) {
            ro = ro.round();
            changed = true;
        }
        changed |= ui.number(&format!("{prefix}_round"), Rect::new(x + 76.0 + sw + 8.0, y + 16.0, 62.0, 20.0), &mut ro, 1.0, 100.0, 1.0, 0);
        if ui.slider(&format!("{prefix}_angle_slider"), Rect::new(x + 76.0, y + 40.0, sw, 20.0), &mut an, -180.0, 180.0) {
            an = an.round();
            changed = true;
        }
        changed |= ui.number(&format!("{prefix}_angle"), Rect::new(x + 76.0 + sw + 8.0, y + 40.0, 62.0, 20.0), &mut an, -180.0, 180.0, 1.0, 0);
        ui.tip(hid(&format!("{prefix}_round")), "Roundness: squashes the tip vertically (100 % keeps its shape)");
        ui.tip(hid(&format!("{prefix}_angle")), "Angle: turns the tip counter-clockwise; the squash stays relative to the tip's own shape");
        if changed {
            if dual {
                self.brush.look.dual.roundness = (ro / 100.0).clamp(0.01, 1.0);
                self.brush.look.dual.angle = an;
            } else {
                self.brush.look.roundness = (ro / 100.0).clamp(0.01, 1.0);
                self.brush.look.angle = an;
            }
        }
        y + 66.0
    }

    fn tip_menu(&mut self, ui: &mut Ui, x: f32, y: f32, dual: bool, prefix: &str) {
        if self.glyph_button(ui, &format!("{prefix}_tipmenu"), Rect::new(x, y, 22.0, 20.0), "menu", "Tip menu", false) {
            self.ctx_menu = Some((
                ui.inp.mouse,
                vec![("Import Brush Tip...".into(), Cmd::Brush(BrushAct::ImportTip(dual))), ("Export Brush Tip...".into(), Cmd::Brush(BrushAct::ExportTip)), ("Delete Brush Tip".into(), Cmd::Brush(BrushAct::DeleteTip(dual)))],
            ));
        }
        if self.glyph_button(ui, &format!("{prefix}_tipadd"), Rect::new(x, y + 24.0, 22.0, 20.0), "plus", "Import a brush tip from a picture: black is opaque, white is transparent (100 x 100 to 400 x 400 pixels works best)", false) {
            self.brush_act(BrushAct::ImportTip(dual));
        }
        if self.glyph_button(ui, &format!("{prefix}_tipdel"), Rect::new(x, y + 48.0, 22.0, 20.0), "minus", "Delete the selected imported tip", false) {
            self.brush_act(BrushAct::DeleteTip(dual));
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn randomness(&mut self, ui: &mut Ui, x: f32, mut y: f32, w: f32, prefix: &str, dual: bool, on: bool) -> f32 {
        let open = self.brush.randomness_open;
        let hr = Rect::new(x, y, 110.0, 18.0);
        if open {
            tri((x, y + 6.0), (x + 9.0, y + 6.0), (x + 4.5, y + 12.0), C_TEXT);
        } else {
            tri((x + 2.0, y + 4.0), (x + 2.0, y + 13.0), (x + 8.0, y + 8.5), C_TEXT);
        }
        ui.text("Randomness", x + 14.0, y + 13.0, 12.0, C_TEXT);
        draw_line(x + 90.0, y + 9.0, x + w, y + 9.0, 1.0, C_HOVER);
        ui.rects.insert(format!("{prefix}_rnd_toggle"), hr);
        if ui.clicked(hid(&format!("{prefix}_rnd_toggle")), hr) {
            self.brush.randomness_open = !open;
        }
        y += 22.0;
        if !open {
            return y;
        }
        let (mut a, mut b, mut c, mut d, mut e, mut f) = if dual {
            let t = self.brush.look.dual;
            (t.rnd_size * 100.0, t.rnd_angle, t.rnd_spacing * 100.0, t.rnd_count * 100.0, t.rnd_off_x * 100.0, t.rnd_off_y * 100.0)
        } else {
            let t = self.brush.look;
            (t.rnd_size * 100.0, t.rnd_angle, t.rnd_spacing * 100.0, t.rnd_count * 100.0, t.rnd_off_x * 100.0, t.rnd_off_y * 100.0)
        };
        let mut ch = false;
        ch |= self.brow(ui, &format!("{prefix}_rnd_size"), "Random Size", x, y, w, &mut a, 0.0, 100.0, "%", on);
        y += 23.0;
        ch |= self.brow(ui, &format!("{prefix}_rnd_angle"), "Random Angle", x, y, w, &mut b, 0.0, 360.0, "°", on);
        y += 23.0;
        ch |= self.brow(ui, &format!("{prefix}_rnd_spacing"), "Random Spacing", x, y, w, &mut c, 0.0, 100.0, "%", on);
        y += 29.0;
        ch |= self.brow(ui, &format!("{prefix}_rnd_count"), "Random Count", x, y, w, &mut d, 0.0, 100.0, "%", on);
        y += 23.0;
        ch |= self.brow(ui, &format!("{prefix}_rnd_offx"), "Random Offset X", x, y, w, &mut e, 0.0, 300.0, "%", on);
        y += 23.0;
        ch |= self.brow(ui, &format!("{prefix}_rnd_offy"), "Random Offset Y", x, y, w, &mut f, 0.0, 300.0, "%", on);
        y += 23.0;
        if ch {
            let vals = (a / 100.0, b, c / 100.0, d / 100.0, e / 100.0, f / 100.0);
            if dual {
                let t = &mut self.brush.look.dual;
                (t.rnd_size, t.rnd_angle, t.rnd_spacing, t.rnd_count, t.rnd_off_x, t.rnd_off_y) = vals;
            } else {
                let t = &mut self.brush.look;
                (t.rnd_size, t.rnd_angle, t.rnd_spacing, t.rnd_count, t.rnd_off_x, t.rnd_off_y) = vals;
            }
        }
        y
    }

    #[allow(clippy::too_many_arguments)]
    fn hsc(&mut self, ui: &mut Ui, x: f32, mut y: f32, w: f32, prefix: &str, dual: bool, on: bool) -> f32 {
        let (mut h, mut s, mut c) = if dual {
            let d = self.brush.look.dual;
            (d.hardness * 100.0, d.spacing * 100.0, d.count as f32)
        } else {
            let l = self.brush.look;
            (l.hardness * 100.0, l.spacing * 100.0, l.count as f32)
        };
        let mut ch = self.brow(ui, &format!("{prefix}_hardness"), "Hardness", x, y, w, &mut h, 0.0, 100.0, "", on);
        y += 23.0;
        ch |= self.brow(ui, &format!("{prefix}_spacing"), "Spacing", x, y, w, &mut s, 1.0, 500.0, "%", on);
        y += 23.0;
        ch |= self.brow(ui, &format!("{prefix}_count"), "Count", x, y, w, &mut c, 1.0, 20.0, "", on);
        y += 26.0;
        if ch {
            if dual {
                let d = &mut self.brush.look.dual;
                d.hardness = h / 100.0;
                d.spacing = s / 100.0;
                d.count = c.round().max(1.0) as u32;
            } else {
                let l = &mut self.brush.look;
                l.hardness = h / 100.0;
                l.spacing = s / 100.0;
                l.count = c.round().max(1.0) as u32;
                self.props.hardness = h / 100.0;
            }
        }
        y
    }

    fn tip_tab(&mut self, ui: &mut Ui, b: Rect, bitmap: bool, textured: bool) {
        let x = b.x + 8.0;
        let w = b.w - 16.0;
        let mut y = b.y + 8.0;
        ui.text("Brush Type", x, y + 14.0, 12.0, if bitmap { C_DISABLED } else { C_DIM });
        let label = if textured { "Textured Vector" } else { "Solid Vector" };
        self.dropdown(
            ui,
            "bd_type",
            Rect::new(x + 104.0, y, w - 104.0, 20.0),
            if bitmap { "Textured (bitmap layers)" } else { label },
            vec![("Solid Vector Brush".into(), Cmd::Brush(BrushAct::Textured(false))), ("Textured Vector Brush".into(), Cmd::Brush(BrushAct::Textured(true)))],
            !bitmap,
        );
        y += 28.0;
        let grid = Rect::new(x, y, w - 30.0, 112.0);
        if let Some(t) = self.tip_grid(ui, grid, if textured { self.brush.look.tip } else { self.brush.look.tip.min(2) }, !textured, "bd") {
            self.brush.look.tip = t;
        }
        self.tip_menu(ui, x + w - 24.0, y, false, "bd");
        y += 118.0;
        let mut mx = self.props.size_of(Tool::Brush);
        if self.brow(ui, "bd_max_size", "Maximum Size", x, y, w - 28.0, &mut mx, 1.0, 100.0, "", true) {
            self.props.size.insert(Tool::Brush, mx.max(1.0));
        }
        if self.glyph_arrow(ui, "bd_size_more", Rect::new(x + w - 22.0, y - 1.0, 22.0, 44.0), "Size Properties: pressure, tilt, speed, tapers and fade", self.brush.popup == Some(0)) {
            self.brush.popup = if self.brush.popup == Some(0) { None } else { Some(0) };
        }
        y += 23.0;
        let mut mn = (self.brush.look.size_dyn.min * 100.0).round();
        if self.brow(ui, "bd_min_size", "Minimum Size", x, y, w - 28.0, &mut mn, 0.0, 100.0, "%", true) {
            self.brush.look.size_dyn.min = mn / 100.0;
            self.props.min_size = mn / 100.0;
        }
        y += 26.0;
        y = self.roundness_angle(ui, x, y, w, "bd", false);
        let mut ts = self.brush.look.tilt_sens * 100.0;
        if self.brow(ui, "bd_tilt", "Pen Tilt Sensitivity", x, y, w, &mut ts, 0.0, 100.0, "%", true) {
            self.brush.look.tilt_sens = ts / 100.0;
        }
        ui.tip(hid("bd_tilt"), "Pen Tilt Sensitivity: how much a tilted pen stretches the tip. Your pen's tilt isn't read yet, so this has no effect for now.");
        y += 25.0;
        ui.text("Angle Function", x, y + 14.0, 12.0, C_DIM);
        let items: Vec<(String, Cmd)> = ANGLE_FUNCTIONS
            .iter()
            .enumerate()
            .map(|(i, n)| (if i >= 2 { format!("~{n} - needs a pen that reports it") } else { n.to_string() }, Cmd::Brush(BrushAct::AngleFn(i as u8))))
            .collect();
        self.dropdown(ui, "bd_angle_fn", Rect::new(x + 104.0, y, w - 104.0, 20.0), ANGLE_FUNCTIONS[(self.brush.look.angle_fn as usize).min(3)], items, true);
        y += 28.0;
        draw_line(x, y, x + w, y, 1.0, C_HOVER);
        y += 6.0;
        y = self.hsc(ui, x, y, w, "bd", false, textured);
        self.randomness(ui, x, y, w, "bd", false, textured);
    }

    fn smooth_tab(&mut self, ui: &mut Ui, b: Rect) {
        let x = b.x + 8.0;
        let w = b.w - 16.0;
        let mut y = b.y + 10.0;
        let mut c = self.brush.look.center;
        if self.brow(ui, "bd_center", "Centerline", x, y, w, &mut c, 0.0, 100.0, "", true) {
            self.brush.look.center = c;
        }
        ui.tip(hid("bd_center"), "Centerline Smoothing: steadies the line's centre; higher is less shaky but less precise, and rounds sharp angles");
        y += 30.0;
        let mut c2 = self.brush.look.contour;
        if self.brow(ui, "bd_contour", "Contour", x, y, w, &mut c2, 0.0, 100.0, "", true) {
            self.brush.look.contour = c2;
        }
        ui.tip(hid("bd_contour"), "Contour Smoothing: smooths the outline of the stroke (its changes of width)");
        y += 34.0;
        ui.text("Centerline and Contour Smoothing (vector layers only).", x, y + 12.0, 11.0, C_DIM);
    }

    fn transparency_tab(&mut self, ui: &mut Ui, b: Rect, textured: bool) {
        let x = b.x + 8.0;
        let w = b.w - 16.0;
        let mut y = b.y + 10.0;
        if !textured {
            let note = "These options work with the Textured Vector brush type (Tip tab), and always on bitmap layers.";
            for (a, bb) in ui.wrap_lines(note, w, 12.0) {
                ui.text(&note[a..bb], x, y + 12.0, 12.0, C_DIM);
                y += 15.0;
            }
            y += 6.0;
        }
        let mut aa = self.brush.look.antialias;
        if textured {
            if ui.checkbox("bd_antialias", Rect::new(x, y, 160.0, 20.0), "Antialiasing", &mut aa) {
                self.brush.look.antialias = aa;
            }
        } else {
            ui.text("Antialiasing", x + 18.0, y + 14.0, 13.0, C_DISABLED);
        }
        y += 28.0;
        let on = textured && self.brush.look.antialias;
        let mut fl = self.brush.look.flow * 100.0;
        if self.brow(ui, "bd_max_flow", "Maximum Flow", x, y, w - 28.0, &mut fl, 0.0, 100.0, "", on) {
            self.brush.look.flow = fl / 100.0;
        }
        if on && self.glyph_arrow(ui, "bd_flow_more", Rect::new(x + w - 22.0, y - 1.0, 22.0, 44.0), "Flow Properties: pressure, tilt, speed, tapers and fade", self.brush.popup == Some(1)) {
            self.brush.popup = if self.brush.popup == Some(1) { None } else { Some(1) };
        }
        y += 23.0;
        let mut mf = self.brush.look.flow_dyn.min * 100.0;
        if self.brow(ui, "bd_min_flow", "Minimum Flow", x, y, w - 28.0, &mut mf, 0.0, 100.0, "%", on) {
            self.brush.look.flow_dyn.min = mf / 100.0;
        }
        y += 32.0;
        let mut op = self.props.opacity * 100.0;
        if self.brow(ui, "bd_max_op", "Maximum Opacity", x, y, w - 28.0, &mut op, 1.0, 100.0, "", on) {
            self.props.opacity = (op / 100.0).clamp(0.01, 1.0);
        }
        if on && self.glyph_arrow(ui, "bd_op_more", Rect::new(x + w - 22.0, y - 1.0, 22.0, 44.0), "Opacity Properties: pressure, tilt, speed, tapers and fade", self.brush.popup == Some(2)) {
            self.brush.popup = if self.brush.popup == Some(2) { None } else { Some(2) };
        }
        y += 23.0;
        let mut mo = self.brush.look.op_dyn.min * 100.0;
        if self.brow(ui, "bd_min_op", "Minimum Opacity", x, y, w - 28.0, &mut mo, 0.0, 100.0, "%", on) {
            self.brush.look.op_dyn.min = mo / 100.0;
        }
        y += 30.0;
        draw_line(x, y, x + w, y, 1.0, C_HOVER);
        y += 8.0;
        let mut rf = self.brush.look.rnd_flow * 100.0;
        if self.brow(ui, "bd_rnd_flow", "Random Flow", x, y, w, &mut rf, 0.0, 100.0, "%", on) {
            self.brush.look.rnd_flow = rf / 100.0;
        }
        y += 23.0;
        let mut ro = self.brush.look.rnd_opacity * 100.0;
        if self.brow(ui, "bd_rnd_op", "Random Opacity", x, y, w, &mut ro, 0.0, 100.0, "%", on) {
            self.brush.look.rnd_opacity = ro / 100.0;
        }
    }

    fn dual_tab(&mut self, ui: &mut Ui, b: Rect, textured: bool) {
        let x = b.x + 8.0;
        let w = b.w - 16.0;
        let mut y = b.y + 8.0;
        let on = textured && self.brush.look.dual_on;
        if !textured {
            ui.text("Dual tips need the Textured Vector brush type (Tip tab).", x, y + 12.0, 12.0, C_DIM);
            y += 18.0;
        } else if !self.brush.look.dual_on {
            ui.text("Tick the box on this tab to use a dual tip.", x, y + 12.0, 12.0, C_DIM);
            y += 18.0;
        }
        let grid = Rect::new(x, y, w - 30.0, 104.0);
        if let Some(t) = self.tip_grid(ui, grid, self.brush.look.dual.tip, false, "bdd") {
            if on {
                self.brush.look.dual.tip = t;
            }
        }
        if !on {
            draw_rectangle(grid.x, grid.y, grid.w, grid.h, Color::new(0.2, 0.2, 0.2, 0.55));
        }
        self.tip_menu(ui, x + w - 24.0, y, true, "bdd");
        y += 110.0;
        ui.text("Blend Mode", x, y + 14.0, 12.0, if on { C_DIM } else { C_DISABLED });
        let items: Vec<(String, Cmd)> = BLEND_MODES.iter().enumerate().map(|(i, n)| (n.to_string(), Cmd::Brush(BrushAct::Blend(i as u8)))).collect();
        self.dropdown(ui, "bdd_blend", Rect::new(x + 104.0, y, w - 104.0, 20.0), BLEND_MODES[(self.brush.look.dual.blend as usize).min(2)], items, on);
        y += 27.0;
        let mut s = self.brush.look.dual.size;
        if self.brow(ui, "bdd_max_size", "Maximum Size", x, y, w, &mut s, 1.0, 100.0, "", on) {
            self.brush.look.dual.size = s.max(1.0);
        }
        y += 23.0;
        let mut m = self.brush.look.dual.min * 100.0;
        if self.brow(ui, "bdd_min_size", "Minimum Size", x, y, w, &mut m, 0.0, 100.0, "%", on) {
            self.brush.look.dual.min = m / 100.0;
        }
        y += 25.0;
        y = self.roundness_angle(ui, x, y, w, "bdd", true);
        draw_line(x, y, x + w, y, 1.0, C_HOVER);
        y += 6.0;
        y = self.hsc(ui, x, y, w, "bdd", true, on);
        self.randomness(ui, x, y, w, "bdd", true, on);
    }

    fn paper_tab(&mut self, ui: &mut Ui, b: Rect, textured: bool) {
        let x = b.x + 8.0;
        let w = b.w - 16.0;
        let mut y = b.y + 8.0;
        let on = textured && self.brush.look.paper_on;
        if !textured {
            ui.text("Paper textures need the Textured Vector brush type (Tip tab).", x, y + 12.0, 12.0, C_DIM);
            y += 18.0;
        } else if !self.brush.look.paper_on {
            ui.text("Tick the box on this tab to use a paper texture.", x, y + 12.0, 12.0, C_DIM);
            y += 18.0;
        }
        if self.glyph_button(ui, "bdp_menu", Rect::new(x + w - 22.0, y, 22.0, 20.0), "menu", "Paper texture menu", false) {
            self.ctx_menu = Some((ui.inp.mouse, vec![("Import Texture...".into(), Cmd::Brush(BrushAct::ImportPaper)), ("Delete Texture".into(), Cmd::Brush(BrushAct::DeletePaper))]));
        }
        if self.glyph_button(ui, "bdp_add", Rect::new(x + w - 22.0, y + 24.0, 22.0, 20.0), "plus", "Import a paper texture from a picture", false) {
            self.brush_act(BrushAct::ImportPaper);
        }
        if self.glyph_button(ui, "bdp_del", Rect::new(x + w - 22.0, y + 48.0, 22.0, 20.0), "minus", "Delete the selected imported paper texture", false) {
            self.brush_act(BrushAct::DeletePaper);
        }
        let grid = Rect::new(x, y, w - 30.0, (b.y + b.h - y - 96.0).max(120.0));
        draw_rectangle(grid.x, grid.y, grid.w, grid.h, C_TEXTAREA);
        let mut texs = self.pencil.textures();
        if let Some(t) = texs.first_mut() {
            t.1 = "None".into();
        }
        let cw = 54.0;
        let cols = ((grid.w - 4.0) / (cw + 2.0)).floor().max(1.0) as usize;
        for (k, (idx, name)) in texs.iter().enumerate() {
            let cell = Rect::new(grid.x + 2.0 + (k % cols) as f32 * (cw + 2.0), grid.y + 2.0 + (k / cols) as f32 * 58.0, cw, 56.0);
            if cell.y + cell.h > grid.y + grid.h {
                break;
            }
            draw_rectangle(cell.x, cell.y, cell.w, cell.h, Color::new(0.92, 0.92, 0.92, 1.0));
            let nm = ui.fit(name, 10.0, cw - 2.0);
            let nw = ui.measure(&nm, 10.0);
            ui.text(&nm, cell.x + (cw - nw) / 2.0, cell.y + 10.0, 10.0, Color::new(0.08, 0.08, 0.08, 1.0));
            if *idx > 0 {
                // a swatch of the texture
                let key = ((*idx as u64) << 32) | 0xabcd;
                let t = PREVIEWS.with(|p| p.borrow().get(&key).cloned()).unwrap_or_else(|| {
                    let n = 40u32;
                    let bytes: Vec<u8> = (0..n * n)
                        .flat_map(|i| {
                            let v = raster::tex_sample(*idx, (i % n) as f32 * 2.0, (i / n) as f32 * 2.0, 1.0, 1.0);
                            let g = (255.0 * (1.0 - v * 0.85)) as u8;
                            [g, g, g, 255]
                        })
                        .collect();
                    let t = Texture2D::from_rgba8(n as u16, n as u16, &bytes);
                    PREVIEWS.with(|p| p.borrow_mut().insert(key, t.clone()));
                    t
                });
                draw_texture(&t, cell.x + 7.0, cell.y + 13.0, WHITE);
            }
            if self.brush.look.paper.tex == *idx {
                draw_rectangle_lines(cell.x, cell.y, cell.w, cell.h, 2.0, Color::new(0.25, 0.3, 0.95, 1.0));
            }
            let key = format!("bdp_tex_{idx}");
            ui.rects.insert(key.clone(), cell);
            ui.tip(hid(&key), name);
            if on && ui.clicked(hid(&key), cell) {
                self.brush.look.paper.tex = *idx;
            }
        }
        if !on {
            draw_rectangle(grid.x, grid.y, grid.w, grid.h, Color::new(0.2, 0.2, 0.2, 0.55));
        }
        y = grid.y + grid.h + 8.0;
        let mut sc = self.brush.look.paper.scale * 100.0;
        if self.brow(ui, "bdp_scale", "Texture Scale", x, y, w, &mut sc, 25.0, 400.0, "%", on) {
            self.brush.look.paper.scale = (sc / 100.0).clamp(0.25, 4.0);
        }
        y += 28.0;
        let mut ad = self.brush.look.paper.additive;
        if on {
            if ui.checkbox("bdp_additive", Rect::new(x, y, 200.0, 20.0), "Additive", &mut ad) {
                self.brush.look.paper.additive = ad;
            }
            ui.tip(hid("bdp_additive"), "Additive: the texture builds up where one stroke goes over itself");
        } else {
            ui.text("Additive", x + 18.0, y + 14.0, 13.0, C_DISABLED);
        }
        y += 24.0;
        let mut al = self.brush.look.paper.aligned;
        if on {
            if ui.checkbox("bdp_aligned", Rect::new(x, y, 200.0, 20.0), "Aligned", &mut al) {
                self.brush.look.paper.aligned = al;
            }
            ui.tip(hid("bdp_aligned"), "Aligned: the paper stays put for every stroke; off, each stroke gets its own texture position");
        } else {
            ui.text("Aligned", x + 18.0, y + 14.0, 13.0, C_DISABLED);
        }
    }
}

impl VStroke {
    /// A new line from the Brush tool gets the brush's look (and the Stencil Brush mode).
    pub fn with_brush(mut self, app: &App) -> VStroke {
        if self.kind == StrokeKind::Brush && app.tool == Tool::Brush {
            let mut look = app.brush.look;
            if app.active_kind() == LayerKind::Bitmap {
                look.textured = true;
            }
            if !look.textured {
                look.tip = look.tip.min(2);
            }
            self.hardness = if look.textured { look.hardness } else { 1.0 };
            self.pressure_size = look.size_dyn.pressure;
            self.pressure_opacity = look.op_dyn.pressure;
            self.texture = if look.textured && look.paper_on { look.paper.tex } else { 0 };
            self.texture_scale = look.paper.scale;
            self.brush = Some(Box::new(look));
            if app.brush.stencil {
                self.kind = StrokeKind::Stencil;
                self.repaint = app.brush.repaint;
            }
        }
        self
    }
}
