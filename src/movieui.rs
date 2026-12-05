//! Export to Movie dialog (attachments/picture-78..92): destination, format, resolution,
//! colour space, clip splitting, Export Range (+ Scenes Picker), Burn-In, Camera Grids,
//! Captions, and Movie Options (WMV, Flash, QuickTime/MP4, Scripted).

use crate::app::App;
use crate::export::*;
use crate::model::Id;
use crate::ui::*;
use macroquad::prelude::*;

#[derive(Clone, Debug, Default)]
pub struct MovieDlgState {
    pub open: bool,
    pub tab: usize,
    /// Open dropdown id (1 fmt, 2 res, 3 cs, 4 clip, 5 units, 6 repeat, 7 cap_src, 8 cap_font, 9 cap_pos, 10 wmv_prof, 11 qt_codec)
    pub dd: Option<u8>,
    pub opts_open: bool,
    pub picker_open: bool,
    pub filter_seq: String,
    pub filter_sc: String,
    pub picker_sel: Vec<Id>,
    pub last_pick: Option<usize>,
    pub cap_col_menu: Option<u8>, // 0 text colour, 1 bg colour
}

pub(crate) fn framed_box(ui: &mut Ui, r: Rect, title: &str) {
    draw_rectangle_lines(r.x, r.y + 7.0, r.w, r.h - 7.0, 1.0, Color::new(0.38, 0.38, 0.38, 1.0));
    let tw = ui.measure(title, 12.0);
    draw_rectangle(r.x + 8.0, r.y, tw + 8.0, 14.0, C_PANEL);
    ui.text(title, r.x + 12.0, r.y + 11.0, 12.0, C_DIM);
}

pub(crate) fn radio(ui: &mut Ui, key: &str, r: Rect, label: &str, on: bool, enabled: bool) -> bool {
    let id = hid(key);
    let hov = enabled && ui.hover(id, r);
    let cx = r.x + 8.0;
    let cy = r.y + r.h / 2.0;
    let col = if enabled { C_TEXT } else { C_DISABLED };
    draw_circle_lines(cx, cy, 6.0, 1.2, if on { C_ACCENT_HI } else { col });
    if on {
        draw_circle(cx, cy, 3.2, C_ACCENT_HI);
    }
    if hov {
        draw_rectangle(r.x + 18.0, r.y, r.w - 18.0, r.h, Color::new(1.0, 1.0, 1.0, 0.05));
    }
    ui.text(label, r.x + 22.0, r.y + 15.0, 12.0, col);
    ui.rects.insert(key.into(), r);
    enabled && ui.clicked(id, r)
}

pub(crate) fn dd_button(ui: &mut Ui, key: &str, r: Rect, text: &str, enabled: bool) -> bool {
    let id = hid(key);
    let hov = enabled && ui.hover(id, r);
    draw_rectangle(r.x, r.y, r.w, r.h, if enabled { if hov { C_HOVER } else { Color::new(0.14, 0.14, 0.15, 1.0) } } else { Color::new(0.18, 0.18, 0.19, 1.0) });
    draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.0, C_BORDER);
    let fit = ui.fit(text, 12.0, (r.w - 22.0).max(20.0));
    ui.text(&fit, r.x + 8.0, r.y + 15.0, 12.0, if enabled { C_TEXT } else { C_DISABLED });
    let ax = r.x + r.w - 13.0;
    let ay = r.y + r.h / 2.0 - 2.0;
    draw_triangle(vec2(ax, ay), vec2(ax + 7.0, ay), vec2(ax + 3.5, ay + 5.0), if enabled { C_DIM } else { C_DISABLED });
    ui.rects.insert(key.into(), r);
    enabled && ui.clicked(id, r)
}

pub(crate) fn dd_popup(ui: &mut Ui, key_prefix: &str, anchor: Rect, items: &[String], cur: usize) -> Option<usize> {
    let ih = 22.0;
    let h = items.len() as f32 * ih + 4.0;
    let w = anchor.w.max(200.0);
    let y = if anchor.y + anchor.h + h < screen_height() - 10.0 { anchor.y + anchor.h + 1.0 } else { (anchor.y - h - 1.0).max(8.0) };
    let box_r = Rect::new(anchor.x, y, w, h);
    draw_rectangle(box_r.x, box_r.y, box_r.w, box_r.h, C_PANEL);
    draw_rectangle_lines(box_r.x, box_r.y, box_r.w, box_r.h, 1.0, C_ACCENT_HI);
    let mut picked = None;
    for (i, label) in items.iter().enumerate() {
        let ir = Rect::new(box_r.x + 2.0, box_r.y + 2.0 + i as f32 * ih, box_r.w - 4.0, ih);
        let k = format!("{key_prefix}_{i}");
        ui.rects.insert(k.clone(), ir);
        let hov = ir.contains(ui.inp.mouse);
        if i == cur || hov {
            draw_rectangle(ir.x, ir.y, ir.w, ir.h, if hov { C_ACCENT } else { Color::new(0.24, 0.36, 0.48, 1.0) });
        }
        ui.text(label, ir.x + 8.0, ir.y + 15.0, 12.0, WHITE);
        if hov && ui.inp.pressed[0] {
            picked = Some(i);
        }
    }
    if box_r.contains(ui.inp.mouse) && ui.inp.pressed[0] {
        ui.inp.pressed[0] = false;
    }
    picked
}

impl App {
    pub fn movie_open(&self) -> bool {
        self.movie_dlg.open
    }

    pub fn open_movie_dialog(&mut self) {
        self.commit_pending();
        if self.movie_opts.dest_dir.is_empty() {
            if let Some(p) = &self.path {
                if let Some(dir) = p.parent() {
                    self.movie_opts.dest_dir = dir.to_string_lossy().to_string();
                }
            }
        }
        self.movie_dlg.open = true;
        self.movie_dlg.dd = None;
        self.movie_dlg.opts_open = false;
        self.movie_dlg.picker_open = false;
        self.movie_dlg.cap_col_menu = None;
    }

    pub fn movie_export_overlay(&mut self, ui: &mut Ui) {
        if !self.movie_dlg.open {
            return;
        }
        let (sw, sh) = (screen_width(), screen_height());
        ui.overlay.push(Rect::new(0.0, 0.0, sw, sh));
        ui.drawn.insert("export_movie_dlg");
        draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.0, 0.0, 0.0, 0.45));

        let win = Rect::new(((sw - 500.0) / 2.0).round(), ((sh - 620.0) / 2.0).round().max(10.0), 500.0, 620.0);
        draw_rectangle(win.x, win.y, win.w, win.h, C_PANEL);
        draw_rectangle_lines(win.x, win.y, win.w, win.h, 1.0, C_BORDER);
        draw_rectangle(win.x, win.y, win.w, 26.0, C_HEADER);
        ui.text_bold("Export to Movie", win.x + 12.0, win.y + 18.0, 13.0, WHITE);

        let sub_open = self.movie_dlg.opts_open || self.movie_dlg.picker_open || self.movie_dlg.cap_col_menu.is_some();
        let mut y = win.y + 34.0;
        let ix = win.x + 12.0;
        let iw = win.w - 24.0;

        // ---------------- Destination Path
        let dest_r = Rect::new(ix, y, iw, 96.0);
        framed_box(ui, dest_r, "Destination Path");
        let dy = y + 20.0;
        ui.text_line("me_dest", Rect::new(ix + 10.0, dy, iw - 52.0, 22.0), &mut self.movie_opts.dest_dir);
        let br_r = Rect::new(ix + iw - 36.0, dy, 26.0, 22.0);
        if ui.button("me_browse", br_r, "...", false) && !sub_open {
            if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                self.movie_opts.dest_dir = dir.to_string_lossy().to_string();
            }
        }
        ui.tip(hid("me_browse"), "Browse for destination folder");
        ui.text("File Pattern", ix + 10.0, dy + 38.0, 12.0, C_DIM);
        ui.text_line("me_pattern", Rect::new(ix + 10.0, dy + 44.0, iw - 20.0, 22.0), &mut self.movie_opts.file_pattern);
        y += 104.0;

        // ---------------- Export Movie Format
        let fmt_r = Rect::new(ix, y, iw, 184.0);
        framed_box(ui, fmt_r, "Export Movie Format");
        let mut fy = y + 20.0;
        let lx = ix + 12.0;
        let fx = ix + 124.0;
        let fw = iw - 136.0;

        ui.text("Movie Format:", lx, fy + 15.0, 12.0, C_DIM);
        let fmt_rect = Rect::new(fx, fy, fw, 22.0);
        if dd_button(ui, "me_fmt", fmt_rect, self.movie_opts.fmt.label(), !sub_open) {
            self.movie_dlg.dd = if self.movie_dlg.dd == Some(1) { None } else { Some(1) };
        }
        fy += 28.0;

        let alpha_ok = self.movie_opts.fmt.supports_alpha();
        if alpha_ok {
            let mut tb = self.movie_opts.transparent_bg;
            if ui.checkbox("me_alpha", Rect::new(lx + 10.0, fy, 185.0, 20.0), "Transparent Background", &mut tb) && !sub_open {
                self.movie_opts.transparent_bg = tb;
            }
        } else {
            draw_rectangle_lines(lx + 10.0, fy + 3.0, 14.0, 14.0, 1.0, C_BORDER);
            ui.text("Transparent Background", lx + 30.0, fy + 15.0, 12.0, C_DISABLED);
            ui.rects.insert("me_alpha".into(), Rect::new(lx + 10.0, fy, 185.0, 20.0));
        }
        let opts_r = Rect::new(fx + fw - 108.0, fy - 1.0, 108.0, 22.0);
        if self.movie_opts.fmt.has_options() {
            if ui.button("me_opts", opts_r, "Movie Options", false) && !sub_open {
                self.movie_dlg.opts_open = true;
                self.movie_dlg.dd = None;
            }
        } else {
            draw_rectangle(opts_r.x, opts_r.y, opts_r.w, opts_r.h, Color::new(0.2, 0.2, 0.2, 1.0));
            draw_rectangle_lines(opts_r.x, opts_r.y, opts_r.w, opts_r.h, 1.0, C_BORDER);
            ui.text("Movie Options", opts_r.x + 12.0, opts_r.y + 15.0, 12.0, C_DISABLED);
            ui.rects.insert("me_opts".into(), opts_r);
        }
        fy += 28.0;

        ui.text("Resolution:", lx, fy + 15.0, 12.0, C_DIM);
        let res_rect = Rect::new(fx, fy, fw, 22.0);
        let res_lbl = self.movie_opts.res.label(self.proj.width, self.proj.height);
        if dd_button(ui, "me_res", res_rect, &res_lbl, !sub_open) {
            self.movie_dlg.dd = if self.movie_dlg.dd == Some(2) { None } else { Some(2) };
        }
        fy += 28.0;

        ui.text("Colour Space:", lx, fy + 15.0, 12.0, C_DIM);
        let cs_rect = Rect::new(fx, fy, fw, 22.0);
        if dd_button(ui, "me_cs", cs_rect, self.movie_opts.colour_space.label(), !sub_open) {
            self.movie_dlg.dd = if self.movie_dlg.dd == Some(3) { None } else { Some(3) };
        }
        fy += 28.0;

        ui.text("One Clip:", lx, fy + 15.0, 12.0, C_DIM);
        let clip_rect = Rect::new(fx, fy, fw, 22.0);
        if dd_button(ui, "me_clip", clip_rect, self.movie_opts.one_clip.label(), !sub_open) {
            self.movie_dlg.dd = if self.movie_dlg.dd == Some(4) { None } else { Some(4) };
        }
        fy += 26.0;

        let mut inc = self.movie_opts.include_trans;
        if ui.checkbox("me_trans", Rect::new(fx, fy, 170.0, 20.0), "Include Transitions", &mut inc) && !sub_open {
            self.movie_opts.include_trans = inc;
        }
        y += 192.0;

        // ---------------- 4-Tab Section (Export Range, Burn-In, Camera Grids, Captions)
        let tab_names = ["Export Range", "Burn-In", "Camera Grids", "Captions"];
        let mut tx = ix;
        for (i, tname) in tab_names.iter().enumerate() {
            let tw = ui.measure(tname, 12.0) + 20.0;
            let tr = Rect::new(tx, y, tw, 24.0);
            if ui.button(&format!("me_tab_{i}"), tr, tname, self.movie_dlg.tab == i) && !sub_open {
                self.movie_dlg.tab = i;
                self.movie_dlg.dd = None;
            }
            tx += tw + 2.0;
        }
        y += 24.0;
        let tab_box = Rect::new(ix, y, iw, 186.0);
        draw_rectangle(tab_box.x, tab_box.y, tab_box.w, tab_box.h, Color::new(0.20, 0.20, 0.21, 1.0));
        draw_rectangle_lines(tab_box.x, tab_box.y, tab_box.w, tab_box.h, 1.0, C_BORDER);
        let inner = Rect::new(tab_box.x + 12.0, tab_box.y + 12.0, tab_box.w - 24.0, tab_box.h - 24.0);
        draw_rectangle_lines(inner.x, inner.y, inner.w, inner.h, 1.0, Color::new(0.32, 0.32, 0.34, 1.0));

        let mut units_rect = Rect::default();
        let mut repeat_rect = Rect::default();
        let mut cap_src_rect = Rect::default();
        let mut cap_font_rect = Rect::default();
        let mut cap_pos_rect = Rect::default();

        match self.movie_dlg.tab {
            0 => {
                // Export Range
                let rx = inner.x + 12.0;
                let mut ry = inner.y + 12.0;
                let tracked_count = self.proj.panels().iter().filter(|p| p.revised).count();
                if radio(ui, "me_rng_all", Rect::new(rx, ry, 180.0, 22.0), "All", self.movie_opts.range == ExportRange::All, !sub_open) {
                    self.movie_opts.range = ExportRange::All;
                }
                ry += 26.0;
                if radio(ui, "me_rng_sel", Rect::new(rx, ry, 140.0, 22.0), "Selected Scenes", self.movie_opts.range == ExportRange::SelectedScenes, !sub_open) {
                    self.movie_opts.range = ExportRange::SelectedScenes;
                }
                let sel_sum = if self.movie_opts.selected_scenes.is_empty() {
                    "".into()
                } else {
                    format!("{} scene(s)", self.movie_opts.selected_scenes.len())
                };
                draw_rectangle(rx + 150.0, ry, 140.0, 22.0, Color::new(0.14, 0.14, 0.15, 1.0));
                draw_rectangle_lines(rx + 150.0, ry, 140.0, 22.0, 1.0, C_BORDER);
                ui.text(&sel_sum, rx + 156.0, ry + 15.0, 12.0, C_TEXT);
                if ui.button("me_sel_scenes", Rect::new(rx + 298.0, ry, 72.0, 22.0), "Select...", false) && !sub_open {
                    self.movie_opts.range = ExportRange::SelectedScenes;
                    self.movie_dlg.picker_sel = self.movie_opts.selected_scenes.clone();
                    self.movie_dlg.picker_open = true;
                    self.movie_dlg.dd = None;
                }
                ry += 26.0;
                if radio(ui, "me_rng_scene", Rect::new(rx, ry, 200.0, 22.0), "Current Scene", self.movie_opts.range == ExportRange::CurrentScene, !sub_open) {
                    self.movie_opts.range = ExportRange::CurrentScene;
                }
                ry += 26.0;
                if radio(ui, "me_rng_panel", Rect::new(rx, ry, 200.0, 22.0), "Current Panel", self.movie_opts.range == ExportRange::CurrentPanel, !sub_open) {
                    self.movie_opts.range = ExportRange::CurrentPanel;
                }
                ry += 26.0;
                let tlbl = format!("Tracked Panels - [{tracked_count} panel{}]", if tracked_count == 1 { "" } else { "s" });
                if radio(ui, "me_rng_tracked", Rect::new(rx, ry, 260.0, 22.0), &tlbl, self.movie_opts.range == ExportRange::TrackedPanels, !sub_open && tracked_count > 0) {
                    self.movie_opts.range = ExportRange::TrackedPanels;
                }
            }
            1 => {
                // Burn-In
                let rx = inner.x + 12.0;
                let mut ry = inner.y + 12.0;
                let mut btc = self.movie_opts.burn_tc;
                if ui.checkbox("me_burn_tc", Rect::new(rx, ry, 200.0, 22.0), "Print Time Code", &mut btc) && !sub_open {
                    self.movie_opts.burn_tc = btc;
                }
                ry += 26.0;
                let mut bsp = self.movie_opts.burn_scene_panel;
                if ui.checkbox("me_burn_sc", Rect::new(rx, ry, 280.0, 22.0), "Print Scene Names and Panel Numbers", &mut bsp) && !sub_open {
                    self.movie_opts.burn_scene_panel = bsp;
                }
                ry += 26.0;
                let mut bdur = self.movie_opts.burn_dur;
                if ui.checkbox("me_burn_dur", Rect::new(rx, ry, 240.0, 22.0), "Print Additional Duration", &mut bdur) && !sub_open {
                    self.movie_opts.burn_dur = bdur;
                }
                ry += 28.0;
                let on = self.movie_opts.burn_dur && !sub_open;
                ui.text("Units:", rx + 18.0, ry + 15.0, 12.0, if self.movie_opts.burn_dur { C_DIM } else { C_DISABLED });
                units_rect = Rect::new(rx + 86.0, ry, 130.0, 22.0);
                let ulbl = if self.movie_opts.burn_units == BurnUnits::TimeCode { "Time Code" } else { "Frames" };
                if dd_button(ui, "me_burn_units", units_rect, ulbl, on) {
                    self.movie_dlg.dd = if self.movie_dlg.dd == Some(5) { None } else { Some(5) };
                }
                ry += 28.0;
                ui.text("Repeat:", rx + 18.0, ry + 15.0, 12.0, if self.movie_opts.burn_dur { C_DIM } else { C_DISABLED });
                repeat_rect = Rect::new(rx + 86.0, ry, 130.0, 22.0);
                if dd_button(ui, "me_burn_repeat", repeat_rect, self.movie_opts.burn_repeat.label(), on) {
                    self.movie_dlg.dd = if self.movie_dlg.dd == Some(6) { None } else { Some(6) };
                }
            }
            2 => {
                // Camera Grids
                let rx = inner.x + 12.0;
                let mut ry = inner.y + 14.0;
                for (k, lbl, val) in [
                    ("me_grid_title", "Title Safe Area", &mut self.movie_opts.grid_title_safe),
                    ("me_grid_action", "Action Safe Area", &mut self.movie_opts.grid_action_safe),
                    ("me_grid_43safe", "4:3 Safe Area", &mut self.movie_opts.grid_43_safe),
                    ("me_grid_43ref", "4:3 Reference", &mut self.movie_opts.grid_43_ref),
                ] {
                    let mut v = *val;
                    if ui.checkbox(k, Rect::new(rx, ry, 200.0, 22.0), lbl, &mut v) && !sub_open {
                        *val = v;
                    }
                    ry += 28.0;
                }
            }
            _ => {
                // Captions
                let rx = inner.x + 12.0;
                let mut ry = inner.y + 12.0;
                let cx = rx + 96.0;
                ui.text("Print Captions", rx, ry + 15.0, 12.0, C_DIM);
                cap_src_rect = Rect::new(cx, ry, inner.w - 118.0, 22.0);
                if dd_button(ui, "me_cap_src", cap_src_rect, self.movie_opts.cap_source.label(), !sub_open) {
                    self.movie_dlg.dd = if self.movie_dlg.dd == Some(7) { None } else { Some(7) };
                }
                ry += 28.0;
                ui.text("Font", rx, ry + 15.0, 12.0, C_DIM);
                cap_font_rect = Rect::new(cx, ry, inner.w - 118.0, 22.0);
                if dd_button(ui, "me_cap_font", cap_font_rect, &self.movie_opts.cap_font, !sub_open) {
                    self.movie_dlg.dd = if self.movie_dlg.dd == Some(8) { None } else { Some(8) };
                }
                ry += 28.0;
                ui.text("Height %", rx, ry + 15.0, 12.0, C_DIM);
                let mut hp = self.movie_opts.cap_height_pct as f32;
                if ui.number("me_cap_h", Rect::new(cx, ry, 72.0, 20.0), &mut hp, 1.0, 20.0, 1.0, 0) && !sub_open {
                    self.movie_opts.cap_height_pct = hp.round().clamp(1.0, 20.0) as u32;
                }
                ui.text("Text Colour", cx + 88.0, ry + 15.0, 12.0, C_DIM);
                let tc = self.movie_opts.cap_text_color;
                let tcr = Rect::new(cx + 168.0, ry, 24.0, 20.0);
                draw_rectangle(tcr.x, tcr.y, tcr.w, tcr.h, Color::from_rgba(tc[0], tc[1], tc[2], 255));
                draw_rectangle_lines(tcr.x, tcr.y, tcr.w, tcr.h, 1.0, C_TEXT);
                ui.rects.insert("me_cap_tcol".into(), tcr);
                if ui.clicked(hid("me_cap_tcol"), tcr) && !sub_open {
                    self.movie_dlg.cap_col_menu = Some(0);
                }
                ry += 28.0;
                ui.text("Position", rx, ry + 15.0, 12.0, C_DIM);
                cap_pos_rect = Rect::new(cx, ry, 118.0, 22.0);
                if dd_button(ui, "me_cap_pos", cap_pos_rect, self.movie_opts.cap_pos.label(), !sub_open) {
                    self.movie_dlg.dd = if self.movie_dlg.dd == Some(9) { None } else { Some(9) };
                }
                let mut bg_on = self.movie_opts.cap_use_bg;
                if ui.checkbox("me_cap_usebg", Rect::new(cx + 124.0, ry, 86.0, 20.0), "Bg Colour", &mut bg_on) && !sub_open {
                    self.movie_opts.cap_use_bg = bg_on;
                }
                let bc = self.movie_opts.cap_bg_color;
                let bcr = Rect::new(cx + 216.0, ry, 24.0, 20.0);
                draw_rectangle(bcr.x, bcr.y, bcr.w, bcr.h, Color::from_rgba(bc[0], bc[1], bc[2], 255));
                draw_rectangle_lines(bcr.x, bcr.y, bcr.w, bcr.h, 1.0, C_TEXT);
                ui.rects.insert("me_cap_bcol".into(), bcr);
                if ui.clicked(hid("me_cap_bcol"), bcr) && !sub_open {
                    self.movie_dlg.cap_col_menu = Some(1);
                }
                ry += 28.0;
                ui.text("Max Lines", rx, ry + 15.0, 12.0, C_DIM);
                let mut ml = self.movie_opts.cap_max_lines as f32;
                if ui.number("me_cap_lines", Rect::new(cx, ry, 72.0, 20.0), &mut ml, 1.0, 10.0, 1.0, 0) && !sub_open {
                    self.movie_opts.cap_max_lines = ml.round().clamp(1.0, 10.0) as u32;
                }
            }
        }

        // ---------------- Bottom row
        let by = win.y + win.h - 46.0;
        let mut oa = self.movie_opts.open_after;
        if ui.checkbox("me_open_after", Rect::new(ix, by, 230.0, 22.0), "Open document/folder after export", &mut oa) && !sub_open {
            self.movie_opts.open_after = oa;
        }
        let do_export = ui.button("me_export", Rect::new(win.x + win.w - 178.0, by - 2.0, 78.0, 26.0), "Export", true) && !sub_open;
        let do_close = (ui.button("me_close", Rect::new(win.x + win.w - 92.0, by - 2.0, 78.0, 26.0), "Close", false) || (!sub_open && ui.inp.key(KeyCode::Escape))) && !sub_open;

        // Open dropdown menus (drawn on top of main dialog)
        if !sub_open {
            if let Some(dd) = self.movie_dlg.dd {
                let mut close_dd = false;
                match dd {
                    1 => {
                        let items: Vec<String> = MovieFormat::ALL.iter().map(|f| f.label().to_string()).collect();
                        let cur = MovieFormat::ALL.iter().position(|f| *f == self.movie_opts.fmt).unwrap_or(0);
                        if let Some(p) = dd_popup(ui, "me_fmt_opt", fmt_rect, &items, cur) {
                            self.movie_opts.fmt = MovieFormat::ALL[p];
                            close_dd = true;
                        }
                    }
                    2 => {
                        let items: Vec<String> = ExportRes::ALL.iter().map(|r| r.label(self.proj.width, self.proj.height)).collect();
                        let cur = ExportRes::ALL.iter().position(|r| *r == self.movie_opts.res).unwrap_or(0);
                        if let Some(p) = dd_popup(ui, "me_res_opt", res_rect, &items, cur) {
                            self.movie_opts.res = ExportRes::ALL[p];
                            close_dd = true;
                        }
                    }
                    3 => {
                        let items: Vec<String> = ColourSpace::ALL.iter().map(|c| c.label().to_string()).collect();
                        let cur = ColourSpace::ALL.iter().position(|c| *c == self.movie_opts.colour_space).unwrap_or(0);
                        if let Some(p) = dd_popup(ui, "me_cs_opt", cs_rect, &items, cur) {
                            self.movie_opts.colour_space = ColourSpace::ALL[p];
                            close_dd = true;
                        }
                    }
                    4 => {
                        let items: Vec<String> = OneClip::ALL.iter().map(|c| c.label().to_string()).collect();
                        let cur = OneClip::ALL.iter().position(|c| *c == self.movie_opts.one_clip).unwrap_or(0);
                        if let Some(p) = dd_popup(ui, "me_clip_opt", clip_rect, &items, cur) {
                            self.movie_opts.one_clip = OneClip::ALL[p];
                            close_dd = true;
                        }
                    }
                    5 => {
                        let items = vec!["Time Code".into(), "Frames".into()];
                        let cur = if self.movie_opts.burn_units == BurnUnits::TimeCode { 0 } else { 1 };
                        if let Some(p) = dd_popup(ui, "me_units_opt", units_rect, &items, cur) {
                            self.movie_opts.burn_units = if p == 0 { BurnUnits::TimeCode } else { BurnUnits::Frames };
                            close_dd = true;
                        }
                    }
                    6 => {
                        let items: Vec<String> = BurnRepeat::ALL.iter().map(|r| r.label().to_string()).collect();
                        let cur = BurnRepeat::ALL.iter().position(|r| *r == self.movie_opts.burn_repeat).unwrap_or(0);
                        if let Some(p) = dd_popup(ui, "me_rep_opt", repeat_rect, &items, cur) {
                            self.movie_opts.burn_repeat = BurnRepeat::ALL[p];
                            close_dd = true;
                        }
                    }
                    7 => {
                        let items: Vec<String> = CaptionSource::ALL.iter().map(|s| s.label().to_string()).collect();
                        let cur = CaptionSource::ALL.iter().position(|s| *s == self.movie_opts.cap_source).unwrap_or(0);
                        if let Some(p) = dd_popup(ui, "me_capsrc_opt", cap_src_rect, &items, cur) {
                            self.movie_opts.cap_source = CaptionSource::ALL[p];
                            close_dd = true;
                        }
                    }
                    8 => {
                        let items = vec!["Arial".into(), "Sans Bold".into(), "Monospace".into()];
                        let cur = items.iter().position(|s| s == &self.movie_opts.cap_font).unwrap_or(0);
                        if let Some(p) = dd_popup(ui, "me_capfont_opt", cap_font_rect, &items, cur) {
                            self.movie_opts.cap_font = items[p].clone();
                            close_dd = true;
                        }
                    }
                    9 => {
                        let items: Vec<String> = CaptionPos::ALL.iter().map(|s| s.label().to_string()).collect();
                        let cur = CaptionPos::ALL.iter().position(|s| *s == self.movie_opts.cap_pos).unwrap_or(4);
                        if let Some(p) = dd_popup(ui, "me_cappos_opt", cap_pos_rect, &items, cur) {
                            self.movie_opts.cap_pos = CaptionPos::ALL[p];
                            close_dd = true;
                        }
                    }
                    _ => close_dd = true,
                }
                if close_dd || ui.inp.pressed[0] {
                    self.movie_dlg.dd = None;
                }
            }
        }

        // Sub-dialogs
        if self.movie_dlg.opts_open {
            self.movie_options_subdlg(ui, sw, sh);
        }
        if self.movie_dlg.picker_open {
            self.scenes_picker_subdlg(ui, sw, sh);
        }
        if let Some(which) = self.movie_dlg.cap_col_menu {
            self.caption_color_subdlg(ui, sw, sh, which);
        }

        if do_export {
            self.movie_dlg.open = false;
            if self.mode == crate::app::RunMode::Normal {
                let p = self.proj.clone();
                let sel = self.sel;
                let opts = self.movie_opts.clone();
                let ff = self.prefs.on(crate::prefs::Pref::UseFfmpeg);
                let prog = crate::export::spawn(move |pr| crate::export::export_movie_opts(&p, sel, &opts, pr, ff, true));
                self.modal = Some(crate::app::Modal::Job { label: "Exporting movie".into(), prog });
            }
        } else if do_close {
            self.movie_dlg.open = false;
            self.movie_dlg.dd = None;
        }
        ui.inp.pressed[0] = false;
    }

    fn movie_options_subdlg(&mut self, ui: &mut Ui, sw: f32, sh: f32) {
        draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.0, 0.0, 0.0, 0.45));
        let win = Rect::new(((sw - 380.0) / 2.0).round(), ((sh - 220.0) / 2.0).round(), 380.0, 220.0);
        draw_rectangle(win.x, win.y, win.w, win.h, C_PANEL);
        draw_rectangle_lines(win.x, win.y, win.w, win.h, 1.0, C_ACCENT_HI);
        draw_rectangle(win.x, win.y, win.w, 26.0, C_HEADER);
        let title = match self.movie_opts.fmt {
            MovieFormat::Wmv => "WMV Options",
            MovieFormat::Flash => "Flash Export Settings",
            MovieFormat::Scripted => "Scripted Movie Settings",
            _ => "QuickTime / Movie Options",
        };
        ui.text_bold(title, win.x + 10.0, win.y + 18.0, 13.0, WHITE);
        ui.drawn.insert("movie_opts_dlg");

        let ix = win.x + 14.0;
        let iw = win.w - 28.0;
        let mut y = win.y + 42.0;
        let mut wmv_prof_rect = Rect::default();
        let mut qt_codec_rect = Rect::default();

        match self.movie_opts.fmt {
            MovieFormat::Wmv => {
                ui.text("Variable Bit Rate Quality", ix, y + 14.0, 12.0, C_DIM);
                let mut q = self.movie_opts.wmv_quality as f32;
                if ui.slider("mo_wmv_q", Rect::new(ix + 146.0, y + 1.0, iw - 208.0, 18.0), &mut q, 1.0, 100.0) {
                    self.movie_opts.wmv_quality = q.round().clamp(1.0, 100.0) as u8;
                }
                if ui.number("mo_wmv_qnum", Rect::new(ix + iw - 54.0, y, 54.0, 20.0), &mut q, 1.0, 100.0, 1.0, 0) {
                    self.movie_opts.wmv_quality = q.round().clamp(1.0, 100.0) as u8;
                }
                y += 34.0;
                let mut snd = self.movie_opts.wmv_sound;
                if ui.checkbox("mo_wmv_sound", Rect::new(ix, y, 100.0, 20.0), "Sound", &mut snd) {
                    self.movie_opts.wmv_sound = snd;
                }
                y += 28.0;
                ui.text("Profile", ix, y + 15.0, 12.0, if snd { C_DIM } else { C_DISABLED });
                wmv_prof_rect = Rect::new(ix + 70.0, y, iw - 70.0, 22.0);
                if dd_button(ui, "mo_wmv_prof", wmv_prof_rect, self.movie_opts.wmv_profile.label(), snd) {
                    self.movie_dlg.dd = if self.movie_dlg.dd == Some(10) { None } else { Some(10) };
                }
            }
            MovieFormat::Flash => {
                let mut prot = self.movie_opts.swf_protect;
                if ui.checkbox("mo_swf_prot", Rect::new(ix, y, 180.0, 20.0), "Protect From Import", &mut prot) {
                    self.movie_opts.swf_protect = prot;
                }
                y += 26.0;
                let mut comp = self.movie_opts.swf_compress;
                if ui.checkbox("mo_swf_comp", Rect::new(ix, y, 140.0, 20.0), "Compress", &mut comp) {
                    self.movie_opts.swf_compress = comp;
                }
                y += 28.0;
                ui.text("JPEG Quality", ix, y + 14.0, 12.0, C_DIM);
                let mut jq = self.movie_opts.swf_jpeg_quality as f32;
                if ui.slider("mo_swf_jq", Rect::new(ix + 94.0, y + 1.0, iw - 156.0, 18.0), &mut jq, 1.0, 100.0) {
                    self.movie_opts.swf_jpeg_quality = jq.round().clamp(1.0, 100.0) as u8;
                }
                if ui.number("mo_swf_jqnum", Rect::new(ix + iw - 54.0, y, 54.0, 20.0), &mut jq, 1.0, 100.0, 1.0, 0) {
                    self.movie_opts.swf_jpeg_quality = jq.round().clamp(1.0, 100.0) as u8;
                }
            }
            MovieFormat::Scripted => {
                ui.text("Post-render script / command:", ix, y + 14.0, 12.0, C_DIM);
                y += 24.0;
                ui.text_line("mo_script", Rect::new(ix, y, iw, 22.0), &mut self.movie_opts.script_cmd);
            }
            _ => {
                ui.text("Codec", ix, y + 15.0, 12.0, C_DIM);
                qt_codec_rect = Rect::new(ix + 70.0, y, iw - 70.0, 22.0);
                if dd_button(ui, "mo_qt_codec", qt_codec_rect, self.movie_opts.qt_codec.label(), true) {
                    self.movie_dlg.dd = if self.movie_dlg.dd == Some(11) { None } else { Some(11) };
                }
                y += 34.0;
                let mut qs = self.movie_opts.qt_sound;
                if ui.checkbox("mo_qt_sound", Rect::new(ix, y, 160.0, 20.0), "Include Sound", &mut qs) {
                    self.movie_opts.qt_sound = qs;
                }
            }
        }

        if let Some(dd) = self.movie_dlg.dd {
            let mut close_dd = false;
            if dd == 10 {
                let items: Vec<String> = WmvAudioProfile::ALL.iter().map(|p| p.label().to_string()).collect();
                let cur = WmvAudioProfile::ALL.iter().position(|p| *p == self.movie_opts.wmv_profile).unwrap_or(0);
                if let Some(p) = dd_popup(ui, "mo_wmv_prof_opt", wmv_prof_rect, &items, cur) {
                    self.movie_opts.wmv_profile = WmvAudioProfile::ALL[p];
                    close_dd = true;
                }
            } else if dd == 11 {
                let items: Vec<String> = QtCodec::ALL.iter().map(|c| c.label().to_string()).collect();
                let cur = QtCodec::ALL.iter().position(|c| *c == self.movie_opts.qt_codec).unwrap_or(0);
                if let Some(p) = dd_popup(ui, "mo_qt_codec_opt", qt_codec_rect, &items, cur) {
                    self.movie_opts.qt_codec = QtCodec::ALL[p];
                    close_dd = true;
                }
            }
            if close_dd || ui.inp.pressed[0] {
                self.movie_dlg.dd = None;
            }
        }

        if ui.button("mo_ok", Rect::new(win.x + win.w - 170.0, win.y + win.h - 36.0, 74.0, 24.0), "OK", true) || ui.inp.key(KeyCode::Escape) {
            self.movie_dlg.opts_open = false;
            self.movie_dlg.dd = None;
        }
        if ui.button("mo_cancel", Rect::new(win.x + win.w - 88.0, win.y + win.h - 36.0, 74.0, 24.0), "Cancel", false) {
            self.movie_dlg.opts_open = false;
            self.movie_dlg.dd = None;
        }
    }

    fn scenes_picker_subdlg(&mut self, ui: &mut Ui, sw: f32, sh: f32) {
        if let Some(ok) = scenes_picker_modal(
            ui,
            &self.proj,
            sw,
            sh,
            &mut self.movie_dlg.filter_seq,
            &mut self.movie_dlg.filter_sc,
            &mut self.movie_dlg.picker_sel,
            &mut self.movie_dlg.last_pick,
        ) {
            if ok {
                self.movie_opts.selected_scenes = self.movie_dlg.picker_sel.clone();
            }
            self.movie_dlg.picker_open = false;
        }
    }

    fn caption_color_subdlg(&mut self, ui: &mut Ui, sw: f32, sh: f32, which: u8) {
        let target = if which == 0 { &mut self.movie_opts.cap_text_color } else { &mut self.movie_opts.cap_bg_color };
        if color_presets_modal(ui, sw, sh, if which == 0 { "Caption Text Colour" } else { "Caption Background Colour" }, target) {
            self.movie_dlg.cap_col_menu = None;
        }
    }
}

/// Shared modal Scenes Picker (Sequence/Scene filters + Shift/Ctrl multi-select + Sequence select).
/// Returns `Some(true)` on OK, `Some(false)` on Cancel/Escape, `None` while open.
pub(crate) fn scenes_picker_modal(
    ui: &mut Ui,
    proj: &crate::model::Project,
    sw: f32,
    sh: f32,
    filter_seq: &mut String,
    filter_sc: &mut String,
    picker_sel: &mut Vec<Id>,
    last_pick: &mut Option<usize>,
) -> Option<bool> {
    draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.0, 0.0, 0.0, 0.45));
    let win = Rect::new(((sw - 380.0) / 2.0).round(), ((sh - 380.0) / 2.0).round(), 380.0, 380.0);
    draw_rectangle(win.x, win.y, win.w, win.h, C_PANEL);
    draw_rectangle_lines(win.x, win.y, win.w, win.h, 1.0, C_ACCENT_HI);
    draw_rectangle(win.x, win.y, win.w, 26.0, C_HEADER);
    ui.text_bold("Scenes Picker", win.x + 10.0, win.y + 18.0, 13.0, WHITE);
    ui.drawn.insert("scenes_picker_dlg");

    let ix = win.x + 12.0;
    let iw = win.w - 24.0;
    let mut y = win.y + 38.0;
    ui.text("Filter  Seq:", ix, y + 15.0, 12.0, C_DIM);
    ui.text_line("sp_fseq", Rect::new(ix + 74.0, y, 80.0, 20.0), filter_seq);
    ui.text("Scene:", ix + 168.0, y + 15.0, 12.0, C_DIM);
    ui.text_line("sp_fsc", Rect::new(ix + 214.0, y, 90.0, 20.0), filter_sc);
    y += 30.0;

    let list_r = Rect::new(ix, y, iw, win.h - 118.0);
    draw_rectangle(list_r.x, list_r.y, list_r.w, list_r.h, Color::new(0.14, 0.14, 0.15, 1.0));
    draw_rectangle_lines(list_r.x, list_r.y, list_r.w, list_r.h, 1.0, C_BORDER);

    let fseq = filter_seq.trim().to_lowercase();
    let fsc = filter_sc.trim().to_lowercase();
    let mut flat: Vec<Id> = vec![];
    for seq in &proj.sequences {
        for sc in &seq.scenes {
            if (fseq.is_empty() || seq.name.to_lowercase().contains(&fseq)) && (fsc.is_empty() || sc.name.to_lowercase().contains(&fsc)) {
                flat.push(sc.id);
            }
        }
    }
    let mut ry = list_r.y + 4.0;
    let mut idx = 0usize;
    for seq in &proj.sequences {
        if !fseq.is_empty() && !seq.name.to_lowercase().contains(&fseq) {
            continue;
        }
        if ry + 22.0 > list_r.y + list_r.h {
            break;
        }
        let seq_r = Rect::new(list_r.x + 4.0, ry, list_r.w - 8.0, 20.0);
        if ui.button(&format!("sp_seq_{}", seq.id), seq_r, &format!("Sequence: {}", seq.name), false) {
            for sc in &seq.scenes {
                if !picker_sel.contains(&sc.id) {
                    picker_sel.push(sc.id);
                }
            }
        }
        ry += 22.0;
        for sc in &seq.scenes {
            if !fsc.is_empty() && !sc.name.to_lowercase().contains(&fsc) {
                continue;
            }
            if ry + 22.0 > list_r.y + list_r.h {
                break;
            }
            let on = picker_sel.contains(&sc.id);
            let sr = Rect::new(list_r.x + 18.0, ry, list_r.w - 24.0, 20.0);
            if ui.button(&format!("sp_item_{idx}"), sr, &format!("Scene {} ({} panels)", sc.name, sc.panels.len()), on) {
                if ui.inp.shift {
                    if let Some(prev) = *last_pick {
                        let (a, b) = (prev.min(idx), prev.max(idx));
                        for &sid in flat.iter().skip(a).take(b - a + 1) {
                            if !picker_sel.contains(&sid) {
                                picker_sel.push(sid);
                            }
                        }
                    }
                } else if ui.inp.ctrl {
                    if on {
                        picker_sel.retain(|x| *x != sc.id);
                    } else {
                        picker_sel.push(sc.id);
                    }
                } else {
                    *picker_sel = vec![sc.id];
                }
                *last_pick = Some(idx);
            }
            ry += 22.0;
            idx += 1;
        }
    }

    if ui.button("sp_ok", Rect::new(win.x + win.w - 170.0, win.y + win.h - 36.0, 74.0, 24.0), "OK", true) {
        return Some(true);
    }
    if ui.button("sp_cancel", Rect::new(win.x + win.w - 88.0, win.y + win.h - 36.0, 74.0, 24.0), "Cancel", false) || ui.inp.key(KeyCode::Escape) {
        return Some(false);
    }
    None
}

/// Shared 8-swatch colour picker modal. Returns `true` when closed or a swatch was chosen.
pub(crate) fn color_presets_modal(ui: &mut Ui, sw: f32, sh: f32, title: &str, target: &mut [u8; 3]) -> bool {
    draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.0, 0.0, 0.0, 0.4));
    let win = Rect::new(((sw - 260.0) / 2.0).round(), ((sh - 120.0) / 2.0).round(), 260.0, 120.0);
    draw_rectangle(win.x, win.y, win.w, win.h, C_PANEL);
    draw_rectangle_lines(win.x, win.y, win.w, win.h, 1.0, C_ACCENT_HI);
    ui.text_bold(title, win.x + 12.0, win.y + 22.0, 12.0, WHITE);
    let presets: [[u8; 3]; 8] = [[255, 255, 255], [0, 0, 0], [245, 210, 60], [220, 60, 60], [70, 170, 240], [80, 190, 90], [180, 180, 185], [40, 40, 46]];
    for (i, c) in presets.iter().enumerate() {
        let sr = Rect::new(win.x + 14.0 + (i % 8) as f32 * 29.0, win.y + 38.0, 24.0, 24.0);
        draw_rectangle(sr.x, sr.y, sr.w, sr.h, Color::from_rgba(c[0], c[1], c[2], 255));
        draw_rectangle_lines(sr.x, sr.y, sr.w, sr.h, 1.0, C_TEXT);
        if ui.clicked(hid(&format!("cap_c_{i}")), sr) {
            *target = *c;
            return true;
        }
    }
    ui.button("cap_c_close", Rect::new(win.x + win.w - 86.0, win.y + win.h - 34.0, 72.0, 22.0), "Close", false) || ui.inp.key(KeyCode::Escape)
}
