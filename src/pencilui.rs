//! Pencil tool screens: the Pencil Properties area of the Tool Properties view (preview, Maximum
//! Size, Centerline Smoothing, Shape, Presets and the drawing options), and the Pencil Properties
//! dialog (Size and Smoothness tab with the Size / Opacity Properties pop-ups, Texture tab).

use crate::app::*;
use crate::commands::Cmd;
use crate::model::*;
use crate::pencil::*;
use crate::ui::*;
use macroquad::prelude::*;

fn tri(a: (f32, f32), b: (f32, f32), c: (f32, f32), col: Color) {
    draw_triangle(vec2(a.0, a.1), vec2(b.0, b.1), vec2(c.0, c.1), col);
}

/// Small pictures for the pencil's buttons (drawn in a 16 x 16 box centred in `r`).
pub fn glyph(kind: &str, r: Rect, c: Color) {
    let ox = r.x + (r.w - 16.0) / 2.0;
    let oy = r.y + (r.h - 16.0) / 2.0;
    let p = |x: f32, y: f32| (ox + x, oy + y);
    let l = |a: (f32, f32), b: (f32, f32), t: f32| draw_line(ox + a.0, oy + a.1, ox + b.0, oy + b.1, t, c);
    let red = Color::new(0.9, 0.2, 0.2, 1.0);
    match kind {
        "cap_round" | "cap_flat" => {
            // a thick line end seen from above, with the centre line in red
            if kind == "cap_round" {
                draw_rectangle(ox + 3.0, oy + 8.0, 10.0, 8.0, c);
                draw_circle(ox + 8.0, oy + 8.0, 5.0, c);
            } else {
                draw_rectangle(ox + 3.0, oy + 4.0, 10.0, 12.0, c);
            }
            l((8.0, 7.0), (8.0, 16.0), 1.4);
            draw_line(ox + 8.0, oy + 7.0, ox + 8.0, oy + 16.0, 1.4, red);
        }
        "join_round" | "join_mitre" | "join_bevel" => {
            // an L-shaped thick corner, the centre line in red
            draw_rectangle(ox + 2.0, oy + 6.0, 4.0, 10.0, c);
            draw_rectangle(ox + 2.0, oy + 2.0, 12.0, 4.0, c);
            match kind {
                "join_round" => {
                    draw_rectangle(ox + 2.0, oy + 2.0, 4.0, 4.0, Color::new(0.2, 0.2, 0.2, 1.0));
                    draw_circle(ox + 6.0, oy + 6.0, 4.0, c);
                }
                "join_bevel" => tri(p(2.0, 6.0), p(6.0, 2.0), p(2.0, 2.0), Color::new(0.2, 0.2, 0.2, 1.0)),
                _ => {}
            }
            draw_line(ox + 4.0, oy + 16.0, ox + 4.0, oy + 4.0, 1.2, red);
            draw_line(ox + 4.0, oy + 4.0, ox + 14.0, oy + 4.0, 1.2, red);
        }
        "preset_new" | "preset_del" => {
            // a pencil with a plus or a minus
            l((3.0, 13.0), (11.0, 5.0), 3.0);
            tri(p(1.5, 14.5), p(2.2, 11.0), p(5.0, 13.8), C_YELLOW);
            if kind == "preset_new" {
                l((10.0, 3.0), (16.0, 3.0), 1.6);
                l((13.0, 0.0), (13.0, 6.0), 1.6);
            } else {
                l((10.0, 3.0), (16.0, 3.0), 1.6);
            }
        }
        "menu" => {
            draw_rectangle_lines(ox + 2.0, oy + 1.0, 11.0, 13.0, 1.0, c);
            for y in [4.5, 7.5, 10.5] {
                l((4.5, y), (10.5, y), 1.0);
            }
            tri(p(12.0, 13.0), p(16.0, 13.0), p(14.0, 15.5), c);
        }
        "draw_behind" => {
            draw_circle_lines(ox + 8.0, oy + 8.0, 6.0, 1.6, C_BLUE);
            l((2.0, 12.0), (14.0, 4.0), 2.0);
        }
        "auto_fill" => {
            draw_circle(ox + 8.0, oy + 8.5, 5.5, Color::new(0.85, 0.2, 0.2, 1.0));
            draw_circle_lines(ox + 8.0, oy + 8.5, 5.5, 1.0, c);
        }
        "trim" | "align" => {
            draw_circle_lines(ox + 8.0, oy + 9.0, 5.5, 1.3, Color::new(0.85, 0.45, 0.45, 1.0));
            if kind == "trim" {
                l((3.0, 4.0), (12.0, 3.5), 1.3);
            } else {
                draw_circle(ox + 8.0, oy + 3.5, 1.6, C_BLUE);
                l((4.0, 3.5), (12.0, 3.5), 1.0);
            }
        }
        "flatten" => {
            draw_rectangle(ox + 2.0, oy + 3.0, 12.0, 1.4, c);
            draw_rectangle(ox + 2.0, oy + 13.0, 12.0, 1.4, C_BLUE);
            l((5.0, 6.0), (5.0, 11.5), 1.2);
            tri(p(3.0, 9.5), p(7.0, 9.5), p(5.0, 12.0), c);
            draw_text("A", ox + 8.0, oy + 12.0, 11.0, C_BLUE);
        }
        "close_gap" => {
            l((2.0, 12.0), (8.0, 4.0), 1.4);
            l((8.0, 4.0), (14.0, 12.0), 1.4);
        }
        "snap" => {
            // a magnet
            l((4.0, 3.0), (4.0, 9.0), 2.4);
            l((12.0, 3.0), (12.0, 9.0), 2.4);
            draw_circle_lines(ox + 8.0, oy + 9.0, 4.0, 2.4, c);
            draw_rectangle(ox + 2.8, oy + 13.0, 2.4, 2.5, c);
            draw_rectangle(ox + 10.8, oy + 13.0, 2.4, 2.5, c);
        }
        "plus" => {
            l((3.0, 8.0), (13.0, 8.0), 1.6);
            l((8.0, 3.0), (8.0, 13.0), 1.6);
        }
        "minus" => l((3.0, 8.0), (13.0, 8.0), 1.6),
        _ => crate::ltui::glyph(kind, r, c),
    }
}

impl App {
    pub fn glyph_button(&mut self, ui: &mut Ui, key: &str, r: Rect, kind: &str, tip: &str, on: bool) -> bool {
        let id = hid(key);
        let hov = ui.hover(id, r);
        if on {
            draw_rectangle(r.x, r.y, r.w, r.h, C_ACCENT);
        } else if hov {
            draw_rectangle(r.x, r.y, r.w, r.h, C_HOVER);
        }
        glyph(kind, r, if on { WHITE } else { C_TEXT });
        ui.rects.insert(key.to_string(), r);
        ui.tip(id, tip);
        ui.clicked(id, r)
    }

    /// The preset's (or the current settings') name.
    pub fn pencil_name(&self) -> String {
        self.pencil.preset.and_then(|i| self.pencil.presets.get(i)).map(|p| p.name.clone()).unwrap_or_else(|| "Pencil".into())
    }

    pub fn pencil_preset_now(&self, name: &str) -> PencilPreset {
        let p = &self.pencil;
        PencilPreset {
            name: name.to_string(),
            size: self.props.size_of(Tool::Pencil),
            opacity: p.max_opacity,
            center: p.center,
            contour: p.contour,
            flat_start: p.flat_start,
            flat_end: p.flat_end,
            join: p.join,
            size_dyn: p.size_dyn,
            op_dyn: p.op_dyn,
            texture: self.props.texture,
            texture_scale: self.props.texture_scale,
            texture_strength: self.props.texture_strength,
        }
    }

    pub fn apply_pencil_preset(&mut self, i: usize) {
        let Some(pr) = self.pencil.presets.get(i).cloned() else { return };
        self.props.size.insert(Tool::Pencil, pr.size);
        let p = &mut self.pencil;
        p.max_opacity = pr.opacity;
        p.center = pr.center;
        p.contour = pr.contour;
        p.flat_start = pr.flat_start;
        p.flat_end = pr.flat_end;
        p.join = pr.join;
        p.size_dyn = pr.size_dyn;
        p.op_dyn = pr.op_dyn;
        p.preset = Some(i);
        self.props.texture = pr.texture;
        self.props.texture_scale = pr.texture_scale;
        self.props.texture_strength = pr.texture_strength;
        self.props.min_size = pr.size_dyn.min;
    }

    fn save_pencil_presets(&self) {
        if self.pencil.persist {
            if let Ok(s) = serde_json::to_string_pretty(&self.pencil.presets) {
                let _ = std::fs::write(crate::io::app_dir().join("pencil_presets.json"), s);
            }
        }
    }

    fn save_texture_palette(&self) -> bool {
        if !self.pencil.persist {
            return false;
        }
        let dir = crate::io::app_dir().join("pencil_textures");
        let _ = std::fs::create_dir_all(&dir);
        let mut custom = vec![];
        if let Ok(c) = crate::raster::CUSTOM_TEX.read() {
            for (i, t) in c.iter().enumerate() {
                let bytes: Vec<u8> = t.alpha.iter().flat_map(|a| [0u8, 0, 0, *a]).collect();
                let img = Image { bytes, width: t.w as u16, height: t.h as u16 };
                img.export_png(dir.join(format!("texture_{i}.png")).to_str().unwrap_or(""));
                custom.push(t.name.clone());
            }
        }
        let v = serde_json::json!({"builtin": self.pencil.tex_names, "custom": custom});
        std::fs::write(dir.join("palette.json"), v.to_string()).is_ok()
    }

    pub fn rename_pencil_preset(&mut self, name: &str) {
        if let Some(p) = self.pencil.preset.and_then(|i| self.pencil.presets.get_mut(i)) {
            p.name = name.to_string();
        }
        self.save_pencil_presets();
    }

    pub fn rename_pencil_texture(&mut self, name: &str) {
        let t = self.props.texture;
        if t < crate::raster::BUILTIN_TEXTURES {
            if let Some(n) = self.pencil.tex_names.get_mut(t as usize) {
                *n = name.to_string();
            }
        } else if let Ok(mut c) = crate::raster::CUSTOM_TEX.write() {
            if let Some(x) = c.get_mut((t - crate::raster::BUILTIN_TEXTURES) as usize) {
                x.name = name.to_string();
            }
        }
        self.save_texture_palette();
    }

    pub fn pencil_act(&mut self, a: PencilAct) {
        match a {
            PencilAct::StartCap(f) => self.pencil.flat_start = f,
            PencilAct::EndCap(f) => self.pencil.flat_end = f,
            PencilAct::Join(j) => self.pencil.join = j,
            PencilAct::NewPreset => {
                let name = format!("Pencil {}", self.pencil.presets.len() + 1);
                let p = self.pencil_preset_now(&name);
                self.pencil.presets.push(p);
                self.pencil.preset = Some(self.pencil.presets.len() - 1);
                self.save_pencil_presets();
                self.say(format!("New pencil preset: {name}"));
            }
            PencilAct::DeletePreset => {
                let Some(i) = self.pencil.preset.filter(|i| *i < self.pencil.presets.len()) else {
                    self.say("Pick a preset to delete");
                    return;
                };
                let name = self.pencil.presets.remove(i).name;
                self.pencil.preset = if self.pencil.presets.is_empty() { None } else { Some(i.min(self.pencil.presets.len() - 1)) };
                self.save_pencil_presets();
                self.say(format!("Preset {name} deleted"));
            }
            PencilAct::RenamePreset => {
                if self.pencil.preset.is_none() {
                    self.say("Pick a preset to rename");
                    return;
                }
                self.modal = Some(Modal::Prompt { title: "Rename Brush".into(), value: self.pencil_name() });
            }
            PencilAct::ExportPresets => {
                if let Some(f) = rfd::FileDialog::new().add_filter("Pencil presets", &["xml"]).set_file_name("Pencil presets.xml").save_file() {
                    let xml = presets_to_xml(&self.pencil.presets);
                    match std::fs::write(&f, xml) {
                        Ok(_) => self.say(format!("{} pencil presets exported", self.pencil.presets.len())),
                        Err(e) => self.say(format!("Could not export the presets: {e}")),
                    }
                }
            }
            PencilAct::ImportPresets => {
                if let Some(f) = rfd::FileDialog::new().add_filter("Pencil presets", &["xml"]).add_filter("Photoshop brushes", &["abr"]).pick_file() {
                    if f.extension().map(|e| e.eq_ignore_ascii_case("abr")).unwrap_or(false) {
                        self.say("Photoshop brushes (.abr) can't be read yet: brush import comes in a later version");
                        return;
                    }
                    let got = std::fs::read_to_string(&f).ok().map(|s| presets_from_xml(&s)).unwrap_or_default();
                    if got.is_empty() {
                        self.say("No pencil presets found in that file");
                    } else {
                        let n = got.len();
                        self.pencil.presets.extend(got);
                        self.save_pencil_presets();
                        self.say(format!("{n} pencil presets imported"));
                    }
                }
            }
            PencilAct::View(v) => self.pencil.view = v,
            PencilAct::SnapGuides => self.snap_guides = !self.snap_guides,
            PencilAct::NewTexture => {
                if let Some(f) = rfd::FileDialog::new().add_filter("Picture", &["png", "jpg", "jpeg", "bmp", "tga"]).pick_file() {
                    let name = f.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "Texture".into());
                    match std::fs::read(&f).ok().and_then(|b| Image::from_file_with_format(&b, None).ok()) {
                        Some(img) => {
                            let i = self.add_pencil_texture(&name, &img);
                            self.props.texture = i;
                            self.save_texture_palette();
                            self.say(format!("Texture {name} added"));
                        }
                        None => self.say("That picture couldn't be read"),
                    }
                }
            }
            PencilAct::DeleteTexture => {
                let t = self.props.texture;
                if t < crate::raster::BUILTIN_TEXTURES {
                    self.say("The built-in textures stay in the palette; pick an imported texture to delete");
                    return;
                }
                if let Ok(mut c) = crate::raster::CUSTOM_TEX.write() {
                    let k = (t - crate::raster::BUILTIN_TEXTURES) as usize;
                    if k < c.len() {
                        c.remove(k);
                    }
                }
                self.props.texture = 0;
                self.save_texture_palette();
                self.say("Texture deleted");
            }
            PencilAct::RenameTexture => {
                let name = self.pencil.textures().into_iter().find(|t| t.0 == self.props.texture).map(|t| t.1).unwrap_or_default();
                self.modal = Some(Modal::Prompt { title: "Rename Texture".into(), value: name });
            }
            PencilAct::DefaultTextures => {
                let ok = self.save_texture_palette();
                self.say(if ok { "This texture palette is now the default for new projects" } else { "Texture palette set as default for this session" });
            }
        }
    }

    /// Add a picture texture to the palette; returns its index.
    pub fn add_pencil_texture(&mut self, name: &str, img: &Image) -> u8 {
        let (w, h) = (img.width as u32, img.height as u32);
        let opaque = img.bytes.chunks_exact(4).all(|c| c[3] == 255);
        let alpha = img.bytes.chunks_exact(4).map(|c| if opaque { 255 - ((c[0] as u32 + c[1] as u32 + c[2] as u32) / 3) as u8 } else { c[3] }).collect();
        let mut c = crate::raster::CUSTOM_TEX.write().unwrap();
        c.push(crate::raster::CustomTex { name: name.to_string(), w, h, alpha });
        crate::raster::BUILTIN_TEXTURES + (c.len() - 1) as u8
    }

    /// A stroke preview with the pencil's settings (pressure rising and falling along it).
    pub fn pen_preview(&self, r: Rect, size: f32, sd: &Dynamics, od: &Dynamics, max_op: f32, scale_to_fit: bool) {
        let c = self.color;
        let half = size / 2.0;
        let k = if scale_to_fit { ((r.h * 0.3) / half.max(0.5)).min(1.0) } else { 1.0 };
        let n = 90usize;
        let pt = |t: f32| vec2(r.x + 12.0 + t * (r.w - 24.0), r.y + r.h * 0.5 - (t * std::f32::consts::TAU).sin() * r.h * 0.2);
        let mut total = 0.0;
        for i in 1..=n {
            total += pt(i as f32 / n as f32).distance(pt((i - 1) as f32 / n as f32));
        }
        let mut arc = 0.0;
        for i in 0..=n {
            let t = i as f32 / n as f32;
            if i > 0 {
                arc += pt(t).distance(pt((i - 1) as f32 / n as f32));
            }
            let p = (t * std::f32::consts::PI).sin().max(0.0) * 0.8 + 0.2;
            let rr = half * factor(sd, p, 0.0, arc / k.max(0.01), Some(total / k.max(0.01))) * k;
            let a = (factor(od, p, 0.0, arc / k.max(0.01), Some(total / k.max(0.01))) * max_op).clamp(0.0, 1.0);
            if rr >= 0.2 {
                let q = pt(t);
                draw_circle(q.x, q.y, rr.max(0.5), Color::from_rgba(c[0], c[1], c[2], (a * 255.0) as u8));
            }
        }
    }

    /// The Pencil Properties area of the Tool Properties view (picture-23).
    pub fn pencil_options(&mut self, ui: &mut Ui, r: Rect, y0: f32) -> f32 {
        ui.drawn.insert("pencil_props");
        let mut y = y0;
        let fx = r.x;
        let fw = r.w;
        ui.text("Pencil Properties", fx + 4.0, y + 12.0, 12.0, C_DIM);
        y += 20.0;
        let ix = fx + 12.0;
        let iw = fw - 24.0;
        // preview: the tip, a stroke, and the arrow that opens the Pencil Properties dialog
        let name = self.pencil_name();
        let nw = ui.measure(&name, 12.0);
        ui.text(&name, ix + 70.0 + (iw - 70.0 - 24.0 - nw) / 2.0, y + 11.0, 12.0, C_TEXT);
        y += 16.0;
        let tip = Rect::new(ix, y, 62.0, 48.0);
        let pv = Rect::new(ix + 66.0, y, iw - 66.0 - 24.0, 48.0);
        let ar = Rect::new(pv.x + pv.w + 4.0, y, 20.0, 48.0);
        for b in [tip, pv] {
            draw_rectangle(b.x, b.y, b.w, b.h, Color::new(0.88, 0.88, 0.88, 1.0));
            draw_rectangle_lines(b.x, b.y, b.w, b.h, 1.0, C_BORDER);
        }
        let size = self.props.size_of(Tool::Pencil);
        let c = self.color;
        draw_circle(tip.x + tip.w / 2.0, tip.y + tip.h / 2.0, (size / 2.0).clamp(0.8, 20.0), Color::from_rgba(c[0], c[1], c[2], 255));
        ui.rects.insert("pp_preview".into(), pv);
        self.pen_preview(pv, size, &self.pencil.size_dyn.clone(), &self.pencil.op_dyn.clone(), self.pencil.max_opacity, true);
        let hov = ui.hover(hid("pp_arrow"), ar);
        draw_rectangle(ar.x, ar.y, ar.w, ar.h, if self.brush_props_open { C_ACCENT } else if hov { C_HOVER } else { Color::new(0.33, 0.33, 0.33, 1.0) });
        tri((ar.x + 6.0, ar.y + 16.0), (ar.x + 6.0, ar.y + 32.0), (ar.x + 15.0, ar.y + 24.0), C_TEXT);
        ui.rects.insert("pp_arrow".into(), ar);
        ui.tip(hid("pp_arrow"), "Open the Pencil Properties dialog: every option of the pencil's shape and texture");
        if ui.clicked(hid("pp_arrow"), ar) {
            self.brush_props_open = !self.brush_props_open;
        }
        y += 56.0;
        // Maximum Size and Centerline Smoothing
        let sw = iw - 62.0;
        ui.text("Maximum Size", ix, y + 11.0, 12.0, C_DIM);
        y += 15.0;
        let mut s = size;
        if ui.slider("pp_size_slider", Rect::new(ix, y, sw, 20.0), &mut s, 1.0, 100.0) {
            self.props.size.insert(Tool::Pencil, s.round().max(1.0));
        }
        let mut s2 = size;
        if ui.number("pp_size", Rect::new(ix + sw + 8.0, y, 54.0, 20.0), &mut s2, 1.0, 300.0, 1.0, 0) {
            self.props.size.insert(Tool::Pencil, s2);
        }
        ui.tip(hid("pp_size"), "Maximum Size: the widest the pencil line gets. With a pen tablet the width varies between the maximum and minimum size with pressure; with a mouse it is always the maximum.");
        y += 26.0;
        ui.text("Centerline Smoothing", ix, y + 11.0, 12.0, C_DIM);
        y += 15.0;
        let mut cs = self.pencil.center;
        if ui.slider("pp_center_slider", Rect::new(ix, y, sw, 20.0), &mut cs, 0.0, 100.0) {
            self.pencil.center = cs.round();
        }
        let mut cs2 = self.pencil.center;
        if ui.number("pp_center", Rect::new(ix + sw + 8.0, y, 54.0, 20.0), &mut cs2, 0.0, 100.0, 1.0, 0) {
            self.pencil.center = cs2;
        }
        ui.tip(hid("pp_center"), "Centerline Smoothing: how many control points the centre line keeps. Fewer points: smoother but less faithful.");
        y += 30.0;
        y = self.shape_row(ui, ix, y, "pp");
        y += 6.0;
        // Presets
        let open = self.pencil.presets_open;
        let hr = Rect::new(ix, y, 90.0, 20.0);
        if open {
            tri((ix, y + 7.0), (ix + 9.0, y + 7.0), (ix + 4.5, y + 13.0), C_TEXT);
        } else {
            tri((ix + 2.0, y + 5.0), (ix + 2.0, y + 14.0), (ix + 8.0, y + 9.5), C_TEXT);
        }
        ui.text("Presets", ix + 14.0, y + 14.0, 12.0, C_TEXT);
        ui.rects.insert("pp_presets_toggle".into(), hr);
        if ui.clicked(hid("pp_presets_toggle"), hr) {
            self.pencil.presets_open = !open;
        }
        let bx = ix + iw - 84.0;
        if self.glyph_button(ui, "pp_preset_new", Rect::new(bx, y, 24.0, 20.0), "preset_new", "New Brush Preset: a preset from the current settings", false) {
            self.pencil_act(PencilAct::NewPreset);
        }
        if self.glyph_button(ui, "pp_preset_del", Rect::new(bx + 26.0, y, 24.0, 20.0), "preset_del", "Delete Brush Preset: deletes the selected preset", false) {
            self.pencil_act(PencilAct::DeletePreset);
        }
        if self.glyph_button(ui, "pp_preset_menu", Rect::new(ix + iw - 24.0, y, 24.0, 20.0), "menu", "Brush Presets menu", false) {
            self.open_preset_menu(ui.inp.mouse);
        }
        y += 24.0;
        if self.pencil.presets_open {
            y = self.presets_list(ui, Rect::new(ix, y, iw, 0.0));
            y += 8.0;
        }
        // drawing options
        let opts: [(&str, &str, &str, bool); 7] = [
            ("pp_opt_behind", "draw_behind", "Draw Behind: new lines go behind the existing artwork", self.pencil.draw_behind),
            ("pp_opt_fill", "auto_fill", "Auto Fill: drawing a closed shape fills it with the current colour", self.pencil.auto_fill),
            ("pp_opt_trim", "trim", "Trim Extra Lines: drawing a closed shape removes the ends that stick out", self.pencil.trim),
            ("pp_opt_align", "align", "Align Handles After Trim: where the trimmed ends meet becomes a smooth curve instead of a corner", self.pencil.align),
            ("pp_opt_flatten", "flatten", "Auto Flatten: new lines merge into the artwork (lines are cut where they cross, so each part can be selected)", self.pencil.auto_flatten),
            ("pp_opt_gap", "close_gap", "Auto-Close Gap: small gaps at the ends of your lines are closed by an invisible line so the shape can be painted", self.pencil.auto_gap),
            ("pp_opt_snap", "snap", "Snapping: click to turn on or off; right-click or double-click for the snapping modes", self.pencil.snapping),
        ];
        let mut x = ix;
        for (key, kind, tip, on) in opts {
            let br = Rect::new(x, y, 28.0, 26.0);
            let dim = key == "pp_opt_align" && !self.pencil.trim;
            if self.glyph_button(ui, key, br, kind, tip, on) {
                match key {
                    "pp_opt_behind" => self.pencil.draw_behind = !on,
                    "pp_opt_fill" => self.pencil.auto_fill = !on,
                    "pp_opt_trim" => self.pencil.trim = !on,
                    "pp_opt_align" => self.pencil.align = !on,
                    "pp_opt_flatten" => self.pencil.auto_flatten = !on,
                    "pp_opt_gap" => self.pencil.auto_gap = !on,
                    _ => {
                        if ui.inp.double {
                            self.open_snap_menu(vec2(br.x, br.y + br.h + 2.0));
                        } else {
                            self.pencil.snapping = !on;
                        }
                    }
                }
            }
            if dim {
                draw_rectangle(br.x, br.y, br.w, br.h, Color::new(0.16, 0.16, 0.16, 0.5));
            }
            if key == "pp_opt_snap" {
                tri((br.x + br.w - 7.0, br.y + br.h - 2.0), (br.x + br.w - 2.0, br.y + br.h - 2.0), (br.x + br.w - 2.0, br.y + br.h - 7.0), C_DIM);
                if ui.over(br) && ui.inp.pressed[1] {
                    ui.inp.pressed[1] = false;
                    self.open_snap_menu(vec2(br.x, br.y + br.h + 2.0));
                }
            }
            x += 31.0;
        }
        y += 32.0;
        let frame = Rect::new(fx, y0 + 16.0, fw, y - y0 - 14.0);
        draw_rectangle_lines(frame.x, frame.y, frame.w, frame.h, 1.0, Color::new(0.38, 0.38, 0.38, 1.0));
        y + 6.0
    }

    fn open_snap_menu(&mut self, at: Vec2) {
        let tick = if self.snap_guides { "[x] " } else { "[ ] " };
        self.ctx_menu = Some((at, vec![(format!("{tick}Snap to Alignment Guides (all tools)"), Cmd::Pencil(PencilAct::SnapGuides))]));
    }

    fn open_preset_menu(&mut self, at: Vec2) {
        let v = self.pencil.view;
        let tick = |x: PresetView| if v == x { "[x] " } else { "[ ] " };
        self.ctx_menu = Some((
            at,
            vec![
                ("New Brush Preset".into(), Cmd::Pencil(PencilAct::NewPreset)),
                ("Delete Brush".into(), Cmd::Pencil(PencilAct::DeletePreset)),
                ("Rename Brush".into(), Cmd::Pencil(PencilAct::RenamePreset)),
                ("-".into(), Cmd::Nothing),
                ("Import Brushes...".into(), Cmd::Pencil(PencilAct::ImportPresets)),
                ("Export Brushes...".into(), Cmd::Pencil(PencilAct::ExportPresets)),
                ("-".into(), Cmd::Nothing),
                (format!("{}Small Thumbnail", tick(PresetView::Small)), Cmd::Pencil(PencilAct::View(PresetView::Small))),
                (format!("{}Large Thumbnail", tick(PresetView::Large)), Cmd::Pencil(PencilAct::View(PresetView::Large))),
                (format!("{}Stroke View", tick(PresetView::Stroke)), Cmd::Pencil(PencilAct::View(PresetView::Stroke))),
            ],
        ));
    }

    /// Start / End / Join buttons, each with its pop-up of styles.
    fn shape_row(&mut self, ui: &mut Ui, x: f32, y: f32, prefix: &str) -> f32 {
        let mut cx = x;
        let p = &self.pencil;
        let items = [
            ("start", "Start", if p.flat_start { "cap_flat" } else { "cap_round" }, "Start: the style of the first tip you drew (Round or Flat)"),
            ("end", "End", if p.flat_end { "cap_flat" } else { "cap_round" }, "End: the style of the last tip you drew (Round or Flat)"),
            (
                "join",
                "Join",
                match p.join {
                    Join::Round => "join_round",
                    Join::Mitre => "join_mitre",
                    Join::Bevel => "join_bevel",
                },
                "Join: the style of the corners, where the line turns abruptly (Round, Mitre or Bevel)",
            ),
        ];
        for (k, label, glyph_kind, tip) in items {
            ui.text(label, cx, y + 16.0, 12.0, C_DIM);
            cx += ui.measure(label, 12.0) + 6.0;
            let br = Rect::new(cx, y, 28.0, 24.0);
            let key = format!("{prefix}_{k}");
            draw_rectangle(br.x, br.y, br.w, br.h, Color::new(0.2, 0.2, 0.2, 1.0));
            if self.glyph_button(ui, &key, br, glyph_kind, tip, false) {
                let at = vec2(br.x, br.y + br.h + 2.0);
                let items: Vec<(String, Cmd)> = match k {
                    "start" => vec![("Round".into(), Cmd::Pencil(PencilAct::StartCap(false))), ("Flat".into(), Cmd::Pencil(PencilAct::StartCap(true)))],
                    "end" => vec![("Round".into(), Cmd::Pencil(PencilAct::EndCap(false))), ("Flat".into(), Cmd::Pencil(PencilAct::EndCap(true)))],
                    _ => vec![
                        ("Round".into(), Cmd::Pencil(PencilAct::Join(Join::Round))),
                        ("Mitre".into(), Cmd::Pencil(PencilAct::Join(Join::Mitre))),
                        ("Bevel".into(), Cmd::Pencil(PencilAct::Join(Join::Bevel))),
                    ],
                };
                self.ctx_menu = Some((at, items));
            }
            tri((br.x + br.w - 6.0, br.y + br.h - 2.0), (br.x + br.w - 2.0, br.y + br.h - 2.0), (br.x + br.w - 2.0, br.y + br.h - 6.0), C_DIM);
            cx += 40.0;
        }
        y + 28.0
    }

    /// The presets list: small or large thumbnails, or strokes with their names.
    fn presets_list(&mut self, ui: &mut Ui, r: Rect) -> f32 {
        let n = self.pencil.presets.len();
        let (tw, th, cols) = match self.pencil.view {
            PresetView::Small => (40.0, 40.0, ((r.w - 4.0) / 42.0).floor().max(1.0) as usize),
            PresetView::Large => (72.0, 70.0, ((r.w - 4.0) / 74.0).floor().max(1.0) as usize),
            PresetView::Stroke => (r.w - 4.0, 30.0, 1),
        };
        let rows = n.div_ceil(cols).max(1);
        let h = (rows as f32 * (th + 2.0) + 4.0).max(80.0);
        draw_rectangle(r.x, r.y, r.w, h, C_TEXTAREA);
        draw_rectangle_lines(r.x, r.y, r.w, h, 1.0, C_BORDER);
        let mut pick = None;
        for i in 0..n {
            let pr = self.pencil.presets[i].clone();
            let tr = Rect::new(r.x + 2.0 + (i % cols) as f32 * (tw + 2.0), r.y + 2.0 + (i / cols) as f32 * (th + 2.0), tw, th);
            let key = format!("pp_preset_{i}");
            let on = self.pencil.preset == Some(i);
            let hov = ui.hover(hid(&key), tr);
            draw_rectangle(tr.x, tr.y, tr.w, tr.h, if hov { Color::new(0.97, 0.97, 0.97, 1.0) } else { Color::new(0.9, 0.9, 0.9, 1.0) });
            let ink = Color::new(0.08, 0.08, 0.08, 1.0);
            match self.pencil.view {
                PresetView::Stroke => {
                    let nm = ui.fit(&pr.name, 12.0, 110.0);
                    ui.text(&nm, tr.x + 6.0, tr.y + 19.0, 12.0, ink);
                    let sr = Rect::new(tr.x + 118.0, tr.y, tr.w - 122.0, tr.h);
                    let keep = self.color;
                    self.color = [20, 20, 20];
                    self.pen_preview(sr, pr.size, &pr.size_dyn, &pr.op_dyn, pr.opacity, true);
                    self.color = keep;
                }
                PresetView::Large => {
                    let nm = ui.fit(&pr.name, 12.0, tw - 6.0);
                    let w = ui.measure(&nm, 12.0);
                    if on {
                        ui.text_bold(&nm, tr.x + (tw - w) / 2.0, tr.y + 14.0, 12.0, ink);
                    } else {
                        ui.text(&nm, tr.x + (tw - w) / 2.0, tr.y + 14.0, 12.0, ink);
                    }
                    draw_circle(tr.x + tw / 2.0, tr.y + 36.0, (pr.size / 2.0).clamp(0.8, 9.0), ink);
                    ui.text(&format!("{:.0}", pr.size), tr.x + 4.0, tr.y + th - 4.0, 11.0, ink);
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
            if ui.clicked(hid(&key), tr) {
                pick = Some(i);
            }
        }
        if let Some(i) = pick {
            self.apply_pencil_preset(i);
        }
        r.y + h
    }

    /// The Pencil Properties dialog (picture-30 to 34).
    pub fn pencil_dialog(&mut self, ui: &mut Ui) {
        let (sw, sh) = (screen_width(), screen_height());
        ui.overlay.push(Rect::new(0.0, 0.0, sw, sh));
        ui.drawn.insert("brush_props_dlg");
        ui.drawn.insert("pencil_dialog");
        draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.0, 0.0, 0.0, 0.35));
        let win = Rect::new(((sw - 360.0) / 2.0 - 120.0).round().max(4.0), ((sh - 500.0) / 2.0).round(), 360.0, 500.0);
        draw_rectangle(win.x, win.y, win.w, win.h, C_PANEL);
        draw_rectangle_lines(win.x, win.y, win.w, win.h, 1.0, C_BORDER);
        draw_rectangle(win.x, win.y, win.w, 26.0, C_HEADER);
        let title = self.pencil_name();
        let tw = ui.measure(&title, 13.0);
        ui.text_bold(&title, win.x + (win.w - tw) / 2.0, win.y + 18.0, 13.0, WHITE);
        if self.glyph_button(ui, "pd_preset_new", Rect::new(win.x + win.w - 52.0, win.y + 3.0, 22.0, 20.0), "preset_new", "New Brush Preset", false) {
            self.pencil_act(PencilAct::NewPreset);
        }
        if self.glyph_button(ui, "pd_preset_del", Rect::new(win.x + win.w - 28.0, win.y + 3.0, 22.0, 20.0), "preset_del", "Delete Brush Preset", false) {
            self.pencil_act(PencilAct::DeletePreset);
        }
        let pv = Rect::new(win.x + 12.0, win.y + 34.0, win.w - 24.0, 56.0);
        draw_rectangle(pv.x, pv.y, pv.w, pv.h, Color::new(0.95, 0.95, 0.95, 1.0));
        draw_rectangle_lines(pv.x, pv.y, pv.w, pv.h, 1.0, C_BORDER);
        let size = self.props.size_of(Tool::Pencil);
        self.pen_preview(pv, size, &self.pencil.size_dyn.clone(), &self.pencil.op_dyn.clone(), self.pencil.max_opacity, true);
        // tabs
        let mut tx = win.x + 12.0;
        for (i, name) in ["Size and Smoothness", "Texture"].iter().enumerate() {
            let w = ui.measure(name, 12.0) + 18.0;
            if ui.button(&format!("pd_tab_{i}"), Rect::new(tx, win.y + 98.0, w, 22.0), name, self.pencil.tab == i as u8) {
                self.pencil.tab = i as u8;
            }
            tx += w + 2.0;
        }
        let body = Rect::new(win.x + 12.0, win.y + 122.0, win.w - 24.0, win.h - 170.0);
        draw_rectangle_lines(body.x, body.y, body.w, body.h, 1.0, C_BORDER);
        if self.pencil.tab == 0 {
            self.size_tab(ui, body);
        } else {
            self.texture_tab(ui, body);
        }
        let mut popup_rect = None;
        if let Some(opacity) = self.pencil.popup {
            popup_rect = Some(self.dyn_popup(ui, vec2(win.x + win.w + 6.0, win.y + 60.0), opacity));
        }
        let close = ui.button("bp_close", Rect::new(win.x + win.w - 96.0, win.y + win.h - 36.0, 82.0, 24.0), "Close", true);
        if ui.button("bp_reset", Rect::new(win.x + 14.0, win.y + win.h - 36.0, 88.0, 24.0), "Reset", false) {
            self.apply_pencil_preset(0);
        }
        let outside = ui.inp.pressed[0] && !win.contains(ui.inp.mouse) && !popup_rect.map(|p| p.contains(ui.inp.mouse)).unwrap_or(false) && self.ctx_menu.is_none() && self.modal.is_none();
        if close || (ui.inp.key(KeyCode::Escape) && self.ctx_menu.is_none()) || outside {
            self.brush_props_open = false;
            self.pencil.popup = None;
        }
    }

    pub fn slider_row(&mut self, ui: &mut Ui, key: &str, label: &str, x: f32, y: f32, w: f32, v: &mut f32, min: f32, max: f32, pct: bool) -> bool {
        ui.text(label, x, y + 14.0, 12.0, C_DIM);
        let lw = 130.0;
        let sw = w - lw - 70.0;
        let mut a = *v;
        let mut changed = false;
        if ui.slider(&format!("{key}_slider"), Rect::new(x + lw, y, sw, 20.0), &mut a, min, max) {
            *v = a.round();
            changed = true;
        }
        let mut b = *v;
        if ui.number(key, Rect::new(x + lw + sw + 8.0, y, 58.0, 20.0), &mut b, min, max, 1.0, 0) {
            *v = b;
            changed = true;
        }
        if pct {
            ui.text("%", x + lw + sw + 8.0 + 40.0, y + 14.0, 11.0, C_DIM);
        }
        changed
    }

    fn size_tab(&mut self, ui: &mut Ui, b: Rect) {
        let x = b.x + 10.0;
        let w = b.w - 44.0;
        let mut y = b.y + 10.0;
        let mut v = self.props.size_of(Tool::Pencil);
        if self.slider_row(ui, "pd_max_size", "Maximum Size", x, y, w, &mut v, 1.0, 100.0, false) {
            self.props.size.insert(Tool::Pencil, v.max(1.0));
        }
        if self.glyph_arrow(ui, "pd_size_more", Rect::new(x + w + 4.0, y - 1.0, 22.0, 46.0), "Size Properties: pressure, tilt, speed, tapers and fade", self.pencil.popup == Some(false)) {
            self.pencil.popup = if self.pencil.popup == Some(false) { None } else { Some(false) };
        }
        y += 26.0;
        let mut m = (self.pencil.size_dyn.min * 100.0).round();
        if self.slider_row(ui, "pd_min_size", "Minimum Size", x, y, w, &mut m, 0.0, 100.0, true) {
            self.pencil.size_dyn.min = (m / 100.0).clamp(0.0, 1.0);
            self.props.min_size = self.pencil.size_dyn.min;
        }
        y += 34.0;
        let mut c = self.pencil.center;
        if self.slider_row(ui, "pd_center", "Centerline Smoothing", x, y, w, &mut c, 0.0, 100.0, false) {
            self.pencil.center = c;
        }
        y += 26.0;
        let mut c2 = self.pencil.contour;
        if self.slider_row(ui, "pd_contour", "Contour Smoothing", x, y, w, &mut c2, 0.0, 100.0, false) {
            self.pencil.contour = c2;
        }
        y += 34.0;
        let mut o = (self.pencil.max_opacity * 100.0).round();
        if self.slider_row(ui, "pd_max_op", "Maximum Opacity", x, y, w, &mut o, 1.0, 100.0, false) {
            self.pencil.max_opacity = (o / 100.0).clamp(0.01, 1.0);
        }
        if self.glyph_arrow(ui, "pd_op_more", Rect::new(x + w + 4.0, y - 1.0, 22.0, 46.0), "Opacity Properties: pressure, tilt, speed, tapers and fade", self.pencil.popup == Some(true)) {
            self.pencil.popup = if self.pencil.popup == Some(true) { None } else { Some(true) };
        }
        y += 26.0;
        let mut mo = (self.pencil.op_dyn.min * 100.0).round();
        if self.slider_row(ui, "pd_min_op", "Minimum Opacity", x, y, w, &mut mo, 0.0, 100.0, true) {
            self.pencil.op_dyn.min = (mo / 100.0).clamp(0.0, 1.0);
        }
        y += 34.0;
        ui.text_bold("Shape", x, y + 12.0, 12.0, C_TEXT);
        y += 18.0;
        self.shape_row(ui, x, y, "pd");
        y += 32.0;
        let note = "With a mouse the line is always its maximum size and opacity unless speed, tapers or fade are on.";
        for (a, bb) in ui.wrap_lines(note, b.w - 20.0, 11.0) {
            ui.text(&note[a..bb], x, y + 10.0, 11.0, C_DIM);
            y += 14.0;
        }
    }

    pub fn glyph_arrow(&mut self, ui: &mut Ui, key: &str, r: Rect, tip: &str, on: bool) -> bool {
        let id = hid(key);
        let hov = ui.hover(id, r);
        draw_rectangle(r.x, r.y, r.w, r.h, if on { C_ACCENT } else if hov { C_HOVER } else { Color::new(0.2, 0.2, 0.2, 1.0) });
        draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.0, if on { C_RED } else { C_BORDER });
        let cy = r.y + r.h / 2.0;
        tri((r.x + 7.0, cy - 7.0), (r.x + 7.0, cy + 7.0), (r.x + 15.0, cy), C_TEXT);
        ui.rects.insert(key.to_string(), r);
        ui.tip(id, tip);
        ui.clicked(id, r)
    }

    /// Size Properties / Opacity Properties pop-up (picture-33).
    fn dyn_popup(&mut self, ui: &mut Ui, at: Vec2, opacity: bool) -> Rect {
        let mut d = if opacity { self.pencil.op_dyn } else { self.pencil.size_dyn };
        let mut close = false;
        let r = dyn_editor(ui, at, if opacity { "Opacity Properties" } else { "Size Properties" }, if opacity { "pd_op" } else { "pd_sz" }, &mut d, &mut close);
        if close {
            self.pencil.popup = None;
        }
        if opacity {
            self.pencil.op_dyn = d;
        } else {
            self.pencil.size_dyn = d;
            self.props.min_size = d.min;
        }
        r
    }
}

/// The pressure / tilt / speed / taper / fade pop-up for one property (Size, Flow or Opacity).
pub fn dyn_editor(ui: &mut Ui, at: Vec2, title: &str, p: &str, d: &mut Dynamics, close: &mut bool) -> Rect {
    {
        let r = Rect::new(at.x.min(screen_width() - 250.0), at.y.min(screen_height() - 396.0).max(0.0), 244.0, 390.0);
        ui.drawn.insert(match title {
            "Opacity Properties" => "opacity_props",
            "Flow Properties" => "flow_props",
            _ => "size_props",
        });
        draw_rectangle(r.x, r.y, r.w, r.h, C_PANEL);
        draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.0, C_BORDER);
        draw_rectangle(r.x, r.y, r.w, 24.0, C_HEADER);
        ui.text_bold(title, r.x + 8.0, r.y + 17.0, 12.0, WHITE);
        if ui.button(&format!("{p}_close"), Rect::new(r.x + r.w - 22.0, r.y + 3.0, 18.0, 18.0), "x", false) {
            *close = true;
        }
        let x = r.x + 10.0;
        let mut y = r.y + 32.0;
        ui.checkbox(&format!("{p}_pressure"), Rect::new(x, y, 100.0, 20.0), "Pressure", &mut d.pressure);
        if d.pressure {
            ui.checkbox(&format!("{p}_pressure_inv"), Rect::new(x + 110.0, y, 100.0, 20.0), "Invert", &mut d.pressure_inv);
        } else {
            ui.text("Invert", x + 128.0, y + 14.0, 13.0, C_DISABLED);
        }
        y += 24.0;
        // tilt: this pen input doesn't report tilt yet
        draw_rectangle_lines(x, y + 3.5, 13.0, 13.0, 1.0, C_BORDER);
        ui.text("Tilt", x + 18.0, y + 14.0, 13.0, C_DISABLED);
        ui.text("Invert", x + 128.0, y + 14.0, 13.0, C_DISABLED);
        let tr = Rect::new(x, y, 210.0, 20.0);
        ui.rects.insert(format!("{p}_tilt"), tr);
        if ui.hover(hid(&format!("{p}_tilt")), tr) {
            ui.tip(hid(&format!("{p}_tilt")), "Tilt: your pen's tilt isn't read yet, so the pen counts as upright");
        }
        y += 24.0;
        ui.checkbox(&format!("{p}_speed"), Rect::new(x, y, 100.0, 20.0), "Speed", &mut d.speed);
        if d.speed {
            ui.checkbox(&format!("{p}_speed_inv"), Rect::new(x + 110.0, y, 100.0, 20.0), "Invert", &mut d.speed_inv);
        } else {
            ui.text("Invert", x + 128.0, y + 14.0, 13.0, C_DISABLED);
        }
        y += 26.0;
        ui.text("Speed Sensitivity", x, y + 12.0, 12.0, if d.speed { C_TEXT } else { C_DISABLED });
        y += 16.0;
        let mut s = (d.speed_sens * 100.0).round();
        if ui.slider(&format!("{p}_sens_slider"), Rect::new(x, y, 150.0, 20.0), &mut s, 0.0, 100.0) {
            d.speed_sens = s.round() / 100.0;
        }
        let mut s2 = (d.speed_sens * 100.0).round();
        if ui.number(&format!("{p}_sens"), Rect::new(x + 160.0, y, 60.0, 20.0), &mut s2, 0.0, 100.0, 1.0, 0) {
            d.speed_sens = s2 / 100.0;
        }
        y += 28.0;
        draw_line(x, y, r.x + r.w - 10.0, y, 1.0, C_BORDER);
        y += 8.0;
        ui.text("Taper", x, y + 15.0, 12.0, C_TEXT);
        let mode = if d.taper_pct { "By Percentage" } else { "By Distance" };
        if ui.button(&format!("{p}_taper_mode"), Rect::new(x + 50.0, y + 1.0, 120.0, 20.0), mode, false) {
            d.taper_pct = !d.taper_pct;
        }
        ui.tip(hid(&format!("{p}_taper_mode")), "Tapers in pixels (By Distance) or in % of the line (By Percentage)");
        y += 28.0;
        let unit_max = if d.taper_pct { 100.0 } else { 2000.0 };
        for (k, label) in [("start", "Start Taper"), ("end", "End Taper"), ("fade", "Fade Distance")] {
            let (on, len) = match k {
                "start" => (&mut d.start_taper, &mut d.start_len),
                "end" => (&mut d.end_taper, &mut d.end_len),
                _ => (&mut d.fade, &mut d.fade_len),
            };
            ui.checkbox(&format!("{p}_{k}"), Rect::new(x, y, 160.0, 20.0), label, on);
            y += 22.0;
            let mx = if k == "fade" { 5000.0 } else { unit_max };
            let mut a = len.min(mx);
            if ui.slider(&format!("{p}_{k}_len_slider"), Rect::new(x, y, 150.0, 20.0), &mut a, 0.0, mx) {
                *len = a.round();
            }
            let mut b = len.min(mx);
            if ui.number(&format!("{p}_{k}_len"), Rect::new(x + 160.0, y, 60.0, 20.0), &mut b, 0.0, mx, 1.0, 0) {
                *len = b;
            }
            y += 30.0;
        }
        ui.overlay.push(r);
        r
    }
}

impl App {

    /// Texture tab (picture-34): the pencil texture palette.
    fn texture_tab(&mut self, ui: &mut Ui, b: Rect) {
        let x = b.x + 8.0;
        let mut y = b.y + 8.0;
        if self.glyph_button(ui, "pd_tex_new", Rect::new(b.x + b.w - 84.0, y, 22.0, 20.0), "plus", "New Texture: a picture's transparency becomes a pencil texture (it follows the line along its length)", false) {
            self.pencil_act(PencilAct::NewTexture);
        }
        if self.glyph_button(ui, "pd_tex_del", Rect::new(b.x + b.w - 60.0, y, 22.0, 20.0), "minus", "Delete Texture: removes the selected imported texture", false) {
            self.pencil_act(PencilAct::DeleteTexture);
        }
        if self.glyph_button(ui, "pd_tex_menu", Rect::new(b.x + b.w - 30.0, y, 22.0, 20.0), "menu", "Texture menu", false) {
            self.ctx_menu = Some((
                ui.inp.mouse,
                vec![
                    ("New Texture...".into(), Cmd::Pencil(PencilAct::NewTexture)),
                    ("Delete Texture".into(), Cmd::Pencil(PencilAct::DeleteTexture)),
                    ("Rename Texture".into(), Cmd::Pencil(PencilAct::RenameTexture)),
                    ("-".into(), Cmd::Nothing),
                    ("Use as Default Pencil Texture Palette".into(), Cmd::Pencil(PencilAct::DefaultTextures)),
                ],
            ));
        }
        y += 26.0;
        let grid = Rect::new(x, y, b.w - 16.0, 190.0);
        draw_rectangle(grid.x, grid.y, grid.w, grid.h, C_TEXTAREA);
        let texs = self.pencil.textures();
        let cols = 5usize;
        let cw = (grid.w - 4.0) / cols as f32;
        let ink = [20u8, 20, 20];
        for (k, (idx, name)) in texs.iter().enumerate() {
            let cell = Rect::new(grid.x + 2.0 + (k % cols) as f32 * cw, grid.y + 2.0 + (k / cols) as f32 * 38.0, cw - 2.0, 36.0);
            if cell.y + cell.h > grid.y + grid.h {
                break;
            }
            let key = format!("pd_tex_{idx}");
            let on = self.props.texture == *idx;
            draw_rectangle(cell.x, cell.y, cell.w, cell.h, Color::new(0.92, 0.92, 0.92, 1.0));
            let nm = ui.fit(name, 10.0, cell.w - 4.0);
            ui.text(&nm, cell.x + 2.0, cell.y + 10.0, 10.0, Color::new(0.1, 0.1, 0.1, 1.0));
            // a short textured stroke
            for i in 0..((cell.w - 8.0) as i32) {
                for j in -4..=4 {
                    let a = crate::raster::tex_sample(*idx, i as f32 * 2.0, j as f32 * 2.0, 1.0, if *idx == 0 { 0.0 } else { 0.85 });
                    if a > 0.05 {
                        draw_rectangle(cell.x + 4.0 + i as f32, cell.y + 24.0 + j as f32, 1.0, 1.0, Color::from_rgba(ink[0], ink[1], ink[2], (a * 255.0) as u8));
                    }
                }
            }
            if on {
                draw_rectangle_lines(cell.x, cell.y, cell.w, cell.h, 2.0, Color::new(0.25, 0.3, 0.95, 1.0));
            }
            ui.rects.insert(key.clone(), cell);
            ui.tip(hid(&key), name);
            if ui.clicked(hid(&key), cell) {
                self.props.texture = *idx;
            }
        }
        y += 198.0;
        let w = b.w - 16.0;
        let mut ts = (self.props.texture_scale * 100.0).round();
        if self.slider_row(ui, "pd_tex_scale", "Texture Scale %", x, y, w, &mut ts, 25.0, 400.0, false) {
            self.props.texture_scale = (ts / 100.0).clamp(0.25, 4.0);
        }
        y += 26.0;
        let mut st = (self.props.texture_strength * 100.0).round();
        if self.slider_row(ui, "pd_tex_strength", "Texture Strength %", x, y, w, &mut st, 0.0, 100.0, false) {
            self.props.texture_strength = (st / 100.0).clamp(0.0, 1.0);
        }
    }
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('"', "&quot;").replace('<', "&lt;").replace('>', "&gt;")
}
fn unesc(s: &str) -> String {
    s.replace("&quot;", "\"").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
}

/// Export Brushes: an .xml file with one entry per preset.
pub fn presets_to_xml(v: &[PencilPreset]) -> String {
    let mut s = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<PencilPresets app=\"Scene Sketches\" version=\"1\">\n");
    for p in v {
        let data = serde_json::to_string(p).unwrap_or_default();
        s.push_str(&format!("  <preset name=\"{}\" size=\"{}\" data=\"{}\"/>\n", esc(&p.name), p.size, esc(&data)));
    }
    s.push_str("</PencilPresets>\n");
    s
}

/// Import Brushes: the presets in an .xml file written by Export Brushes.
pub fn presets_from_xml(s: &str) -> Vec<PencilPreset> {
    let mut out = vec![];
    for part in s.split("<preset ").skip(1) {
        let Some(a) = part.find("data=\"") else { continue };
        let rest = &part[a + 6..];
        let Some(e) = rest.find('"') else { continue };
        if let Ok(p) = serde_json::from_str::<PencilPreset>(&unesc(&rest[..e])) {
            out.push(p);
        }
    }
    out
}
