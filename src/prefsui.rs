//! The Preferences dialog (Edit > Preferences, Ctrl+U) and applying preferences to the app.
//! Laid out like the reference picture: Preference Set drop-down with Load.../Save...,
//! tabs across the top, settings in framed groups, OK / Cancel and Restore all Defaults.

use crate::app::*;
use crate::model;
use crate::prefs::{self, Kind, Pref};
use crate::ui::*;
use macroquad::prelude::*;
use std::sync::atomic::Ordering;

impl App {
    /// Word for "scene" and "sequence" in the chosen terminology style.
    pub fn term_scene(&self) -> &'static str {
        if self.prefs.get(Pref::Terminology) >= 0.5 { "Shot" } else { "Scene" }
    }
    pub fn term_sequence(&self) -> &'static str {
        if self.prefs.get(Pref::Terminology) >= 0.5 { "Scene" } else { "Sequence" }
    }

    /// Values read all the time (naming, timing, graphics) are pushed every frame.
    pub fn sync_prefs(&mut self) {
        model::SCENE_INCREMENT.store(self.prefs.get(Pref::SceneIncrement).max(1.0) as u64, Ordering::Relaxed);
        model::SCENE_DIGITS.store(self.prefs.get(Pref::SceneZeros).clamp(1.0, 6.0) as u64, Ordering::Relaxed);
        model::NEW_PANEL_FRAMES.store(self.prefs.get(Pref::DefaultPanelFrames).max(1.0) as u64, Ordering::Relaxed);
        // each panel holds a few drawing layers
        self.tex.limit = (self.prefs.get(Pref::PanelsInCache).max(5.0) as usize * 4).max(20);
        self.tex.mipmaps = self.prefs.on(Pref::Mipmaps);
        self.tex.premultiply = self.prefs.on(Pref::Premultiply);
        self.tex.async_loading = self.prefs.on(Pref::AsyncLoading);
        crate::export::EXPORT_THREADS.store(self.prefs.get(Pref::Threads).clamp(1.0, 16.0) as usize, Ordering::Relaxed);
    }

    /// Preferences that set a starting state (tool sizes, loop, safe areas...). Run at start and on change.
    pub fn apply_prefs(&mut self) {
        let p = &self.prefs;
        self.looping = p.on(Pref::LoopDefault);
        self.safe_area = p.on(Pref::SafeAreas);
        self.props.size.insert(Tool::Brush, p.get(Pref::BrushSize));
        self.props.size.insert(Tool::Pencil, p.get(Pref::PencilSize));
        self.props.smoothing = p.get(Pref::Smoothing) / 100.0;
        self.props.pressure_size = p.on(Pref::PressureSize);
        self.pdf_opts.per_page = p.get(Pref::PdfPerPage).clamp(2.0, 4.0) as usize;
        let premult = p.on(Pref::Premultiply);
        let mips = p.on(Pref::Mipmaps);
        if premult != self.tex.premultiply || mips != self.tex.mipmaps {
            // drawings are uploaded again in the new format
            self.tex.map.clear();
        }
        self.thumbs.clear();
        self.onion_tex.clear();
        self.sync_prefs();
    }

    /// Load the textures of the next panels while playing (Preferences > Advanced).
    pub fn preload(&mut self) {
        if !self.playing || !self.prefs.on(Pref::PreloadDrawings) {
            return;
        }
        let (w, h) = (self.proj.width, self.proj.height);
        let want_panels = self.prefs.get(Pref::PreloadPanels).max(0.0) as usize;
        let want_frames = self.prefs.get(Pref::PreloadFrames).max(0.0) as u32;
        let refs = self.proj.refs();
        let i = self.proj.flat_index(self.sel);
        let (mut panels, mut frames) = (0usize, 0u32);
        for r in refs.iter().skip(i + 1).take(20) {
            if panels >= want_panels && frames >= want_frames {
                break;
            }
            let p = self.proj.panel_at(*r).clone();
            for l in p.layers.iter().filter(|l| l.kind.drawable()) {
                self.tex.get(l, w, h);
            }
            panels += 1;
            frames += p.duration;
        }
    }

    pub fn open_prefs(&mut self) {
        self.prefs_open = true;
        self.prefs_confirm = false;
        self.prefs_dd = false;
        // Cancel goes back to this
        self.prefs_backup = Some(self.prefs.clone());
    }

    /// OK keeps the changes; Cancel (or the window's X) puts the preferences back as they were.
    pub fn close_prefs(&mut self, keep: bool) {
        if keep {
            self.save_prefs();
        } else if let Some(b) = self.prefs_backup.take() {
            self.prefs = b;
            self.apply_prefs();
        }
        self.prefs_backup = None;
        self.prefs_open = false;
        self.prefs_dd = false;
    }

    /// Read a preferences file (Load... button).
    pub fn load_prefs_file(&mut self, path: &std::path::Path) -> Result<(), String> {
        let p = prefs::Prefs::from_file(path)?;
        self.prefs = p;
        self.apply_prefs();
        Ok(())
    }

    fn prefs_file_buttons(&mut self, ui: &mut Ui, x: f32, y: f32) {
        if ui.button("pref_load", Rect::new(x, y, 74.0, 24.0), "Load...", false) && self.mode == RunMode::Normal {
            if let Some(f) = rfd::FileDialog::new().add_filter("Preferences", &["json"]).pick_file() {
                match self.load_prefs_file(&f) {
                    Ok(_) => self.say("Preferences loaded"),
                    Err(e) => self.modal = Some(Modal::Message { title: "Couldn't load preferences".into(), text: e }),
                }
            }
        }
        if ui.button("pref_save", Rect::new(x + 84.0, y, 74.0, 24.0), "Save...", false) && self.mode == RunMode::Normal {
            if let Some(f) = rfd::FileDialog::new().add_filter("Preferences", &["json"]).set_file_name("Scene Sketches preferences.json").save_file() {
                match self.prefs.to_file(&f) {
                    Ok(_) => self.say(format!("Preferences written to {}", f.display())),
                    Err(e) => self.modal = Some(Modal::Message { title: "Couldn't write preferences".into(), text: e }),
                }
            }
        }
    }

    /// One framed group of settings. Returns the group's height.
    fn prefs_group(&mut self, ui: &mut Ui, page: Rect, gy: f32, group: &str, changed: &mut bool) -> f32 {
        let all = prefs::rows();
        let items: Vec<_> = all.iter().filter(|r| r.0 == self.prefs_tab && r.1 == group).collect();
        let left: Vec<_> = items.iter().filter(|r| r.5 == 0).collect();
        let right: Vec<_> = items.iter().filter(|r| r.5 == 1).collect();
        let n = left.len().max(right.len());
        let row_h = 25.0;
        let gh = 26.0 + n as f32 * row_h + 4.0;
        let gr = Rect::new(page.x + 12.0, gy + 8.0, page.w - 24.0, gh - 8.0);
        draw_rectangle_lines(gr.x, gr.y, gr.w, gr.h, 1.0, Color::new(0.42, 0.42, 0.42, 1.0));
        let tw = ui.measure(group, 12.0) + 10.0;
        draw_rectangle(gr.x + 4.0, gr.y - 7.0, tw, 14.0, Color::new(0.3, 0.3, 0.3, 1.0));
        ui.text(group, gr.x + 8.0, gr.y + 4.0, 12.0, C_TEXT);
        let full = right.is_empty();
        for (col, list) in [(0usize, &left), (1usize, &right)] {
            let cx = if col == 0 { gr.x + 22.0 } else { gr.x + gr.w * 0.5 + 10.0 };
            let cw = if full { gr.w - 44.0 } else { gr.w * 0.5 - 34.0 };
            for (k, row) in list.iter().enumerate() {
                let r: &(usize, &str, Pref, &str, Kind, u8) = row;
                let (p, label, kind) = (r.2, r.3, &r.4);
                let ry = gr.y + 14.0 + k as f32 * row_h;
                let key = format!("pref_{:?}", p);
                let v = self.prefs.get(p);
                if self.prefs.is_custom(p) {
                    draw_circle(cx - 10.0, ry + 11.0, 3.0, C_YELLOW);
                }
                let lab_w = if full { 230.0 } else if col == 1 { 250.0 } else { 210.0 };
                match kind {
                    Kind::Bool => {
                        let mut b = v >= 0.5;
                        if ui.checkbox(&key, Rect::new(cx, ry + 1.0, cw, 20.0), label, &mut b) {
                            self.prefs.set_value(p, if b { 1.0 } else { 0.0 });
                            *changed = true;
                        }
                    }
                    Kind::Int { min, max, step } => {
                        ui.label(label, Rect::new(cx, ry, lab_w, 22.0), 13.0, C_TEXT);
                        let mut nv = v;
                        if ui.number(&key, Rect::new(cx + lab_w + 6.0, ry + 1.0, 96.0, 20.0), &mut nv, *min, *max, *step, 0) && (nv - v).abs() > 1e-3 {
                            self.prefs.set_value(p, nv.round());
                            *changed = true;
                        }
                    }
                    Kind::Choice(opts) => {
                        ui.label(label, Rect::new(cx, ry, lab_w, 22.0), 13.0, C_TEXT);
                        let mut bx = cx + lab_w + 6.0;
                        for (i, o) in opts.iter().enumerate() {
                            let bw = ui.measure(o, 12.0) + 14.0;
                            if ui.button(&format!("{key}_{i}"), Rect::new(bx, ry + 1.0, bw, 20.0), o, (v as usize) == i) {
                                self.prefs.set_value(p, i as f32);
                                *changed = true;
                            }
                            bx += bw + 2.0;
                        }
                    }
                    Kind::Radio(_) | Kind::Check(_) => {}
                    Kind::Slider { min, max, step, zero } => {
                        ui.label(label, Rect::new(cx, ry, lab_w, 22.0), 13.0, C_TEXT);
                        let sx = cx + lab_w + 6.0;
                        let sw = (cx + cw - sx - 110.0).max(60.0);
                        let mut nv = v;
                        if ui.slider(&key, Rect::new(sx, ry + 1.0, sw, 20.0), &mut nv, *min, *max) {
                            let snapped = ((nv / step).round() * step).clamp(*min, *max);
                            if (snapped - v).abs() > 1e-3 {
                                self.prefs.set_value(p, snapped);
                                *changed = true;
                            }
                        }
                        let vb = Rect::new(sx + sw + 12.0, ry - 2.0, 96.0, 24.0);
                        draw_rectangle(vb.x, vb.y, vb.w, vb.h, Color::new(0.12, 0.12, 0.12, 1.0));
                        draw_rectangle_lines(vb.x, vb.y, vb.w, vb.h, 1.0, C_BORDER);
                        let txt = if v.abs() < 1e-3 && !zero.is_empty() { zero.to_string() } else { format!("{}", v.round() as i64) };
                        ui.text(&txt, vb.x + 8.0, vb.y + 16.5, 13.0, C_ACCENT_HI);
                    }
                }
            }
        }
        gh
    }

    /// The Preferences window.
    pub fn prefs_overlay(&mut self, ui: &mut Ui) {
        if !self.prefs_open {
            return;
        }
        let (sw, sh) = (screen_width(), screen_height());
        ui.overlay.push(Rect::new(0.0, 0.0, sw, sh));
        ui.drawn.insert("preferences");
        // a dialog opened from here (Keyboard Shortcuts) sits on top and takes the input
        let blocked = self.modal.is_some();
        let saved = ui.inp.clone();
        if blocked {
            ui.inp.pressed = [false; 3];
            ui.inp.keys.clear();
        }
        draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.0, 0.0, 0.0, 0.45));
        let w = 920.0f32.min(sw - 30.0);
        let h = 790.0f32.min(sh - 20.0);
        let win = Rect::new((sw - w) / 2.0, (sh - h) / 2.0, w, h);
        draw_rectangle(win.x + 4.0, win.y + 4.0, win.w, win.h, Color::new(0.0, 0.0, 0.0, 0.35));
        draw_rectangle(win.x, win.y, win.w, win.h, Color::new(0.24, 0.24, 0.24, 1.0));
        draw_rectangle_lines(win.x, win.y, win.w, win.h, 1.0, C_BORDER);
        // title bar
        let tb = Rect::new(win.x, win.y, win.w, 28.0);
        draw_rectangle(tb.x, tb.y, tb.w, tb.h, Color::new(0.94, 0.94, 0.94, 1.0));
        draw_icon(Icon::Logo, Rect::new(tb.x + 6.0, tb.y + 2.0, 24.0, 24.0), C_ACCENT);
        ui.text("Preferences", tb.x + 32.0, tb.y + 19.0, 13.0, Color::new(0.1, 0.1, 0.1, 1.0));
        let mut close: Option<bool> = None;
        if ui.icon_button_col("pref_x", Rect::new(tb.x + tb.w - 34.0, tb.y + 2.0, 30.0, 24.0), Icon::Delete, "Close without keeping changes", false, Color::new(0.2, 0.2, 0.2, 1.0)) {
            close = Some(false);
        }
        // Preference Set drop-down + Load... / Save...
        let y0 = win.y + 38.0;
        ui.text("Preference Set:", win.x + 10.0, y0 + 16.0, 13.0, C_TEXT);
        let dd = Rect::new(win.x + 100.0, y0, 322.0, 24.0);
        draw_rectangle(dd.x, dd.y, dd.w, dd.h, Color::new(0.12, 0.12, 0.12, 1.0));
        draw_rectangle_lines(dd.x, dd.y, dd.w, dd.h, 1.0, C_HOVER);
        ui.text(prefs::SETS[self.prefs.set.min(4)], dd.x + 6.0, dd.y + 16.5, 13.0, C_TEXT);
        draw_line(dd.x + dd.w - 18.0, dd.y + 3.0, dd.x + dd.w - 18.0, dd.y + dd.h - 3.0, 1.0, C_HOVER);
        draw_triangle(vec2(dd.x + dd.w - 13.0, dd.y + 10.0), vec2(dd.x + dd.w - 5.0, dd.y + 10.0), vec2(dd.x + dd.w - 9.0, dd.y + 15.0), C_TEXT);
        ui.rects.insert("pref_set_dd".into(), dd);
        if ui.clicked(hid("pref_set_dd"), dd) {
            self.prefs_dd = !self.prefs_dd;
        }
        // the open list is on top: it takes its clicks before anything underneath
        let list_r = Rect::new(dd.x, dd.y + dd.h, dd.w, prefs::SETS.len() as f32 * 22.0 + 4.0);
        let mut changed = false;
        if self.prefs_dd && ui.inp.pressed[0] && !dd.contains(ui.inp.mouse) {
            if list_r.contains(ui.inp.mouse) {
                let i = (((ui.inp.mouse.y - list_r.y - 2.0) / 22.0).floor().max(0.0) as usize).min(prefs::SETS.len() - 1);
                if self.prefs.set != i {
                    self.prefs.set = i;
                    changed = true;
                    self.say(format!("{} preference set (your own changes are kept)", prefs::SETS[i]));
                }
            }
            self.prefs_dd = false;
            ui.inp.pressed[0] = false;
        }
        self.prefs_file_buttons(ui, dd.x + dd.w + 10.0, y0);
        // tabs across the top
        let ty = y0 + 34.0;
        let mut tx = win.x + 10.0;
        for (i, t) in prefs::TABS.iter().enumerate() {
            let tw = ui.measure(t, 12.0) + 18.0;
            let r = Rect::new(tx, ty, tw, 22.0);
            let on = self.prefs_tab == i;
            draw_rectangle(r.x, r.y, r.w, r.h, if on { Color::new(0.3, 0.3, 0.3, 1.0) } else { Color::new(0.2, 0.2, 0.2, 1.0) });
            draw_rectangle_lines(r.x, r.y, r.w, r.h + if on { 0.0 } else { 1.0 }, 1.0, C_BORDER);
            ui.label_center(t, r, 12.0, if on { WHITE } else { C_TEXT });
            let key = format!("pref_tab_{t}");
            ui.rects.insert(key.clone(), r);
            if ui.clicked(hid(&key), r) {
                self.prefs_tab = i;
                self.prefs_dd = false;
            }
            tx += tw - 1.0;
        }
        // the page with its framed groups
        let page = Rect::new(win.x + 10.0, ty + 22.0, win.w - 20.0, win.h - (ty + 22.0 - win.y) - 46.0);
        draw_rectangle(page.x, page.y, page.w, page.h, Color::new(0.3, 0.3, 0.3, 1.0));
        draw_rectangle_lines(page.x, page.y, page.w, page.h, 1.0, C_BORDER);
        let mut groups: Vec<&'static str> = vec![];
        for r in prefs::rows().iter().filter(|r| r.0 == self.prefs_tab) {
            if !groups.contains(&r.1) {
                groups.push(r.1);
            }
        }
        let mut gy = page.y + 10.0;
        if self.prefs_tab == prefs::DISPLAY_TAB {
            // laid out like the person's picture: title on the left, options with explanations
            if self.prefs_display_page(ui, page) {
                changed = true;
            }
            groups.clear();
        }
        for g in groups {
            let gh = self.prefs_group(ui, page, gy, g, &mut changed);
            gy += gh + 6.0;
        }
        if self.prefs_tab == 0 {
            ui.text("Preserve project length applies once transitions are added.", page.x + 22.0, gy + 16.0, 11.0, C_DIM);
        }
        if self.prefs_tab != prefs::DISPLAY_TAB {
            ui.text("Yellow dot = changed by you: it overrides every preference set.", page.x + 12.0, page.y + page.h - 10.0, 11.0, C_DIM);
        }
        // bottom: Restore all Defaults, OK, Cancel
        let by = win.y + win.h - 36.0;
        if self.prefs_confirm {
            ui.text("Restore all preferences to their defaults?", win.x + 10.0, by + 17.0, 13.0, C_YELLOW);
            if ui.button("pref_reset_yes", Rect::new(win.x + 290.0, by, 60.0, 26.0), "Yes", true) {
                self.prefs.restore_defaults();
                self.apply_prefs();
                self.prefs_confirm = false;
                self.say("All preferences restored to their defaults");
            }
            if ui.button("pref_reset_no", Rect::new(win.x + 356.0, by, 60.0, 26.0), "No", false) {
                self.prefs_confirm = false;
            }
        } else if ui.button("pref_restore", Rect::new(win.x + 10.0, by, 150.0, 26.0), "Restore all Defaults", false) {
            self.prefs_confirm = true;
        }
        if ui.button("pref_ok", Rect::new(win.x + win.w - 166.0, by, 74.0, 26.0), "OK", false) || (ui.inp.key(KeyCode::Enter) && ui.focus == 0) {
            close = Some(true);
        }
        if ui.button("pref_cancel", Rect::new(win.x + win.w - 84.0, by, 74.0, 26.0), "Cancel", false) || (ui.inp.key(KeyCode::Escape) && ui.focus == 0 && !self.prefs_dd) {
            close = Some(false);
        }
        // the open drop-down list sits on top of everything in the window
        if self.prefs_dd {
            let lr = Rect::new(dd.x, dd.y + dd.h, dd.w, prefs::SETS.len() as f32 * 22.0 + 4.0);
            draw_rectangle(lr.x, lr.y, lr.w, lr.h, Color::new(0.14, 0.14, 0.14, 1.0));
            draw_rectangle_lines(lr.x, lr.y, lr.w, lr.h, 1.0, C_HOVER);
            for (i, n) in prefs::SETS.iter().enumerate() {
                let r = Rect::new(lr.x + 2.0, lr.y + 2.0 + i as f32 * 22.0, lr.w - 4.0, 22.0);
                let hov = r.contains(ui.inp.mouse);
                if hov || self.prefs.set == i {
                    draw_rectangle(r.x, r.y, r.w, r.h, if hov { C_ACCENT } else { C_HOVER });
                }
                ui.text(n, r.x + 6.0, r.y + 15.5, 13.0, C_TEXT);
                ui.rects.insert(format!("pref_set_{n}"), r);
            }
            if ui.inp.key(KeyCode::Escape) {
                self.prefs_dd = false;
            }
        }
        if changed {
            self.apply_prefs();
        }
        if let Some(keep) = close {
            self.close_prefs(keep);
        }
        if blocked {
            ui.inp = saved;
        } else {
            ui.inp.pressed[0] = false;
        }
    }

    pub fn save_prefs(&self) {
        if self.mode == RunMode::Normal {
            self.prefs.save();
        }
    }
}
