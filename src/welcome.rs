//! Welcome Screen (`Help > Show Welcome Screen` and on startup in Normal mode):
//! Create a new project with resolution presets (+/- management), open recent
//! projects, browse for existing projects, or access tutorials and documentation.

use crate::app::{App, RunMode};
use crate::export::ColourSpace;
use crate::export_extra::{default_docs_dir, sanitize_stem};
use crate::io;
use crate::model::Project;
use crate::movieui::{dd_button, dd_popup, framed_box};
use crate::ui::*;
use macroquad::prelude::*;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolutionPreset {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub built_in: bool,
}

pub fn builtin_res_presets() -> Vec<ResolutionPreset> {
    let mk = |name: &str, width, height, fps| ResolutionPreset { name: name.into(), width, height, fps, built_in: true };
    vec![
        mk("HDTV_1080p24", 1920, 1080, 24),
        mk("HDTV_720p24", 1280, 720, 24),
        mk("HDTV_1080p30", 1920, 1080, 30),
        mk("UHD_4K_p24", 3840, 2160, 24),
        mk("Film_2K_185", 1998, 1080, 24),
        mk("Vertical_1080x1920", 1080, 1920, 24),
    ]
}

fn presets_path() -> PathBuf {
    io::app_dir().join("resolution-presets.json")
}

pub fn load_res_presets() -> Vec<ResolutionPreset> {
    let mut list = builtin_res_presets();
    if let Ok(s) = std::fs::read_to_string(presets_path()) {
        if let Ok(custom) = serde_json::from_str::<Vec<ResolutionPreset>>(&s) {
            for pr in custom {
                if !pr.built_in && !list.iter().any(|x| x.name == pr.name) {
                    list.push(pr);
                }
            }
        }
    }
    list
}

pub fn save_res_presets(list: &[ResolutionPreset]) {
    let dir = io::app_dir();
    let _ = std::fs::create_dir_all(&dir);
    let custom: Vec<&ResolutionPreset> = list.iter().filter(|p| !p.built_in).collect();
    if let Ok(s) = serde_json::to_string_pretty(&custom) {
        let _ = std::fs::write(presets_path(), s);
    }
}

#[derive(Clone, Debug)]
pub struct WelcomeState {
    pub open: bool,
    pub name: String,
    pub dir: String,
    pub format_idx: usize,
    pub title: String,
    pub subtitle: String,
    pub colour_space: ColourSpace,
    pub presets: Vec<ResolutionPreset>,
    pub preset_idx: usize,
    pub width_str: String,
    pub height_str: String,
    pub fps_str: String,
    pub fov_vertical: bool,
    pub compact_file: bool,
    pub recent: Vec<PathBuf>,
    pub dd: Option<u8>,
    pub add_preset_dlg: Option<String>,
}

impl WelcomeState {
    pub fn new(mode: RunMode, start_open: bool) -> Self {
        let presets = if mode == RunMode::Normal { load_res_presets() } else { builtin_res_presets() };
        let recent = if mode == RunMode::Normal { io::load_recent_projects() } else { vec![] };
        Self {
            open: start_open,
            name: String::new(),
            dir: default_docs_dir(),
            format_idx: 0,
            title: String::new(),
            subtitle: String::new(),
            colour_space: ColourSpace::Srgb,
            presets,
            preset_idx: 0,
            width_str: "1920".into(),
            height_str: "1080".into(),
            fps_str: "24".into(),
            fov_vertical: true,
            compact_file: false,
            recent,
            dd: None,
            add_preset_dlg: None,
        }
    }

    fn apply_preset(&mut self, idx: usize) {
        if let Some(p) = self.presets.get(idx) {
            self.preset_idx = idx;
            self.width_str = p.width.to_string();
            self.height_str = p.height.to_string();
            self.fps_str = p.fps.to_string();
        }
    }

    fn parsed_dims(&self) -> (u32, u32, u32) {
        let w = self.width_str.trim().parse::<u32>().unwrap_or(1920).clamp(320, 4096);
        let h = self.height_str.trim().parse::<u32>().unwrap_or(1080).clamp(240, 4096);
        let fps = self.fps_str.trim().parse::<u32>().unwrap_or(24).clamp(1, 120);
        (w, h, fps)
    }
}

fn white_input(ui: &mut Ui, key: &str, r: Rect, buf: &mut String, focused_highlight: bool) {
    if focused_highlight {
        let id = hid(key);
        let focused = ui.focus == id;
        draw_rectangle(r.x, r.y, r.w, r.h, WHITE);
        draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.2, if focused { C_ACCENT_HI } else { C_BORDER });
        ui.rects.insert(key.into(), r);
        if ui.over(r) {
            ui.want_cursor = miniquad::CursorIcon::Text;
        }
        if ui.clicked(id, r) {
            ui.focus = id;
            ui.focus_started = true;
            ui.cursor = buf.len();
        }
        if ui.focus == id {
            ui.edit_text_pub(buf);
        }
        let fit = ui.fit(buf, 12.5, (r.w - 10.0).max(20.0));
        ui.text(&fit, r.x + 6.0, r.y + 15.5, 12.5, Color::new(0.08, 0.08, 0.10, 1.0));
    } else {
        ui.text_line(key, r, buf);
    }
}

impl App {
    pub fn open_welcome_screen(&mut self) {
        self.commit_pending();
        if self.mode == RunMode::Normal {
            self.welcome.recent = io::load_recent_projects();
            self.welcome.presets = load_res_presets();
        }
        self.welcome.dd = None;
        self.welcome.add_preset_dlg = None;
        self.welcome.open = true;
    }

    pub fn create_project_from_welcome(&mut self) {
        let raw_name = self.welcome.name.trim().to_string();
        if raw_name.is_empty() {
            return;
        }
        let (w, h, fps) = self.welcome.parsed_dims();
        let mut p = Project::new(&raw_name, w, h, fps);
        let title = self.welcome.title.trim();
        let sub = self.welcome.subtitle.trim();
        if !title.is_empty() {
            p.sequences[0].name = if sub.is_empty() { title.to_string() } else { format!("{title} - {sub}") };
        }
        let stem = sanitize_stem(&raw_name);
        let dir = PathBuf::from(self.welcome.dir.trim());
        let save_target = if self.mode == RunMode::Normal && !self.welcome.dir.trim().is_empty() {
            let _ = std::fs::create_dir_all(&dir);
            if dir.is_dir() { Some(dir.join(format!("{stem}.scenesketch"))) } else { None }
        } else {
            None
        };
        self.load(p, save_target.clone());
        if let Some(ref fpath) = save_target {
            let _ = self.save_to(fpath);
            self.welcome.recent = io::load_recent_projects();
        }
        self.welcome.open = false;
        self.say(format!("Created project \"{raw_name}\" ({w} x {h} @ {fps} fps)"));
    }

    pub fn welcome_overlay(&mut self, ui: &mut Ui) {
        if !self.welcome.open {
            return;
        }
        let (sw, sh) = (screen_width(), screen_height());
        ui.overlay.push(Rect::new(0.0, 0.0, sw, sh));
        ui.drawn.insert("welcome_dlg");
        draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.05, 0.05, 0.07, 0.72));

        let (ww, wh) = (770.0f32.min(sw - 20.0), 552.0f32.min(sh - 20.0));
        let win = Rect::new(((sw - ww) / 2.0).round(), ((sh - wh) / 2.0).round(), ww, wh);
        draw_rectangle(win.x, win.y, win.w, win.h, C_PANEL);
        draw_rectangle_lines(win.x, win.y, win.w, win.h, 1.0, C_ACCENT_HI);

        // Top Welcome banner (original Scene Sketches look)
        let hdr_h = 84.0;
        draw_rectangle(win.x, win.y, win.w, hdr_h, Color::new(0.24, 0.25, 0.42, 1.0));
        draw_rectangle(win.x, win.y + hdr_h - 28.0, win.w, 28.0, Color::new(0.18, 0.19, 0.34, 1.0));
        ui.text_bold("SCENE SKETCHES", win.x + 26.0, win.y + 42.0, 26.0, WHITE);
        ui.text("Storyboard & Animatic Studio", win.x + 28.0, win.y + 68.0, 13.0, Color::new(0.82, 0.85, 0.96, 1.0));
        if ui.button("wlc_x", Rect::new(win.x + win.w - 28.0, win.y + 8.0, 20.0, 20.0), "x", false) {
            self.welcome.open = false;
            return;
        }

        let body_y = win.y + hdr_h + 10.0;
        let bot_h = 38.0;
        let col_h = win.y + win.h - bot_h - body_y - 8.0;
        let left_w = 486.0f32.min(win.w - 260.0);
        let right_x = win.x + 12.0 + left_w + 10.0;
        let right_w = win.x + win.w - 12.0 - right_x;

        // ---------------- Left: Create a New Project
        let lx = win.x + 12.0;
        framed_box(ui, Rect::new(lx, body_y, left_w, col_h), "Create a New Project");
        let lbl_x = lx + 14.0;
        let fld_x = lx + 122.0;
        let fld_w = (left_w - 246.0).max(120.0);
        let btn_x = fld_x + fld_w + 8.0;
        let btn_w = (lx + left_w - 12.0 - btn_x).max(86.0);
        let mut y = body_y + 20.0;

        ui.text("Project Name:", lbl_x, y + 15.0, 12.0, C_DIM);
        let mut name_buf = self.welcome.name.clone();
        white_input(ui, "wlc_name", Rect::new(fld_x, y, fld_w, 22.0), &mut name_buf, true);
        self.welcome.name = name_buf;
        let can_create = !self.welcome.name.trim().is_empty();
        if can_create {
            if ui.button("wlc_create", Rect::new(btn_x, y, btn_w, 22.0), "Create Project", true) {
                self.create_project_from_welcome();
                return;
            }
        } else {
            let cr = Rect::new(btn_x, y, btn_w, 22.0);
            draw_rectangle(cr.x, cr.y, cr.w, cr.h, Color::new(0.24, 0.24, 0.25, 1.0));
            draw_rectangle_lines(cr.x, cr.y, cr.w, cr.h, 1.0, C_BORDER);
            ui.rects.insert("wlc_create".into(), cr);
            ui.text("Create Project", cr.x + 10.0, cr.y + 15.0, 12.0, C_DISABLED);
        }
        y += 28.0;

        ui.text("Project Directory:", lbl_x, y + 15.0, 12.0, C_DIM);
        ui.text_line("wlc_dir", Rect::new(fld_x, y, fld_w, 22.0), &mut self.welcome.dir);
        if ui.button("wlc_browse", Rect::new(btn_x, y, btn_w, 22.0), "Browse...", false) {
            if self.mode == RunMode::Normal {
                if let Some(dir) = self.file_dialog().pick_folder() {
                    self.welcome.dir = dir.to_string_lossy().into_owned();
                }
            }
        }
        y += 28.0;

        let formats = ["Scene Sketches (*.scenesketch)", "Compact Package (*.scenesketch)"];
        ui.text("Project Format:", lbl_x, y + 15.0, 12.0, C_DIM);
        let fmt_r = Rect::new(fld_x, y, fld_w, 22.0);
        if dd_button(ui, "wlc_fmt", fmt_r, formats[self.welcome.format_idx.min(1)], true) {
            self.welcome.dd = if self.welcome.dd == Some(2) { None } else { Some(2) };
        }
        y += 28.0;

        ui.text("Project Title:", lbl_x, y + 15.0, 12.0, C_DIM);
        ui.text_line("wlc_title", Rect::new(fld_x, y, fld_w, 22.0), &mut self.welcome.title);
        y += 28.0;

        ui.text("Project Subtitle:", lbl_x, y + 15.0, 12.0, C_DIM);
        ui.text_line("wlc_subtitle", Rect::new(fld_x, y, fld_w, 22.0), &mut self.welcome.subtitle);
        y += 30.0;

        // Settings group inside Create a New Project
        let set_h = (body_y + col_h - 32.0 - y).max(166.0);
        framed_box(ui, Rect::new(lx + 10.0, y, left_w - 20.0, set_h), "Settings");
        let mut sy = y + 18.0;
        let slx = lx + 20.0;

        ui.text("Colour Space:", slx, sy + 15.0, 12.0, C_DIM);
        let cs_r = Rect::new(fld_x, sy, fld_w, 22.0);
        if dd_button(ui, "wlc_cs", cs_r, self.welcome.colour_space.label(), true) {
            self.welcome.dd = if self.welcome.dd == Some(3) { None } else { Some(3) };
        }
        sy += 26.0;

        let cur_cam_lbl = self.welcome.presets.get(self.welcome.preset_idx).map(|p| p.name.clone()).unwrap_or_else(|| "Custom".into());
        ui.text("Camera Size:", slx, sy + 15.0, 12.0, C_DIM);
        let cam_r = Rect::new(fld_x, sy, fld_w, 22.0);
        if dd_button(ui, "wlc_cam", cam_r, &cur_cam_lbl, true) {
            self.welcome.dd = if self.welcome.dd == Some(4) { None } else { Some(4) };
        }
        if ui.button("wlc_pre_add", Rect::new(btn_x, sy, 26.0, 22.0), "+", false) {
            let (w, h, fps) = self.welcome.parsed_dims();
            self.welcome.add_preset_dlg = Some(format!("Custom_{w}x{h}p{fps}"));
        }
        let can_del = self.welcome.presets.get(self.welcome.preset_idx).map(|p| !p.built_in).unwrap_or(false);
        if can_del {
            if ui.button("wlc_pre_del", Rect::new(btn_x + 30.0, sy, 26.0, 22.0), "-", false) {
                self.welcome.presets.remove(self.welcome.preset_idx);
                self.welcome.preset_idx = self.welcome.preset_idx.min(self.welcome.presets.len().saturating_sub(1));
                self.welcome.apply_preset(self.welcome.preset_idx);
                if self.mode == RunMode::Normal {
                    save_res_presets(&self.welcome.presets);
                }
            }
        } else {
            let dr = Rect::new(btn_x + 30.0, sy, 26.0, 22.0);
            draw_rectangle_lines(dr.x, dr.y, dr.w, dr.h, 1.0, C_BORDER);
            ui.rects.insert("wlc_pre_del".into(), dr);
            ui.text("-", dr.x + 10.0, dr.y + 15.0, 12.0, C_DISABLED);
        }
        sy += 26.0;

        ui.text("Width:", slx, sy + 15.0, 12.0, C_DIM);
        ui.text_line("wlc_w", Rect::new(fld_x, sy, 84.0, 20.0), &mut self.welcome.width_str);
        sy += 24.0;

        ui.text("Height:", slx, sy + 15.0, 12.0, C_DIM);
        ui.text_line("wlc_h", Rect::new(fld_x, sy, 84.0, 20.0), &mut self.welcome.height_str);
        sy += 24.0;

        ui.text("Frame Rate:", slx, sy + 15.0, 12.0, C_DIM);
        ui.text_line("wlc_fps", Rect::new(fld_x, sy, 84.0, 20.0), &mut self.welcome.fps_str);
        sy += 24.0;

        ui.text("Field of View:", slx, sy + 15.0, 12.0, C_DIM);
        let fov_r = Rect::new(fld_x, sy, 110.0, 22.0);
        if dd_button(ui, "wlc_fov", fov_r, if self.welcome.fov_vertical { "Vertical" } else { "Horizontal" }, true) {
            self.welcome.dd = if self.welcome.dd == Some(5) { None } else { Some(5) };
        }

        ui.checkbox("wlc_compact", Rect::new(fld_x, body_y + col_h - 26.0, 220.0, 20.0), "Use compact file structure", &mut self.welcome.compact_file);

        // ---------------- Right: Recent Projects + Open Project...
        framed_box(ui, Rect::new(right_x, body_y, right_w, col_h - 32.0), "Recent Projects");
        let list_top = body_y + 20.0;
        let list_bot = body_y + col_h - 38.0;
        let mut open_recent: Option<PathBuf> = None;
        if self.welcome.recent.is_empty() {
            ui.text("No recent projects", right_x + 16.0, list_top + 20.0, 12.0, C_DIM);
        } else {
            for (i, path) in self.welcome.recent.iter().enumerate() {
                let ry = list_top + i as f32 * 30.0;
                if ry + 28.0 > list_bot {
                    break;
                }
                let rr = Rect::new(right_x + 8.0, ry, right_w - 16.0, 26.0);
                let id = hid(&format!("wlc_recent_{i}"));
                let hov = ui.hover(id, rr);
                if hov {
                    draw_rectangle(rr.x, rr.y, rr.w, rr.h, C_HOVER);
                }
                draw_rectangle(rr.x + 4.0, rr.y + 4.0, 18.0, 18.0, Color::new(0.32, 0.34, 0.68, 1.0));
                ui.text_bold("S", rr.x + 9.0, rr.y + 17.5, 11.5, WHITE);
                let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("Project");
                let fit = ui.fit(stem, 12.5, (rr.w - 30.0).max(40.0));
                ui.text(&fit, rr.x + 28.0, rr.y + 17.5, 12.5, if hov { WHITE } else { C_TEXT });
                ui.rects.insert(format!("wlc_recent_{i}"), rr);
                ui.tip(id, &path.to_string_lossy());
                if ui.clicked(id, rr) {
                    open_recent = Some(path.clone());
                }
            }
        }
        if let Some(p) = open_recent {
            if p.exists() {
                self.open_path(&p);
                self.welcome.open = false;
                return;
            } else {
                self.welcome.recent.retain(|x| x != &p);
                self.say("That recent project file was moved or deleted");
            }
        }
        if ui.button("wlc_open_proj", Rect::new(right_x + right_w - 118.0, body_y + col_h - 26.0, 118.0, 24.0), "Open Project...", false) {
            if self.mode == RunMode::Normal {
                if let Some(f) = self.file_dialog().add_filter("Scene Sketches project", &["scenesketch", "inkreel"]).pick_file() {
                    self.open_path(&f);
                    self.welcome.open = false;
                    return;
                }
            }
        }

        let bot_y = win.y + win.h - bot_h;
        if ui.button("wlc_close", Rect::new(win.x + win.w - 88.0, bot_y + 4.0, 74.0, 24.0), "Close", false)
            || (self.welcome.add_preset_dlg.is_none() && ui.inp.key(KeyCode::Escape))
        {
            self.welcome.open = false;
        }

        // Open dropdowns
        if let Some(dd) = self.welcome.dd {
            let mut close = false;
            match dd {
                2 => {
                    let items: Vec<String> = formats.iter().map(|s| (*s).into()).collect();
                    if let Some(p) = dd_popup(ui, "wlc_fmt_opt", fmt_r, &items, self.welcome.format_idx) {
                        self.welcome.format_idx = p;
                        self.welcome.compact_file = p == 1;
                        close = true;
                    }
                }
                3 => {
                    let items: Vec<String> = ColourSpace::ALL.iter().map(|c| c.label().into()).collect();
                    let cur = ColourSpace::ALL.iter().position(|c| *c == self.welcome.colour_space).unwrap_or(1);
                    if let Some(p) = dd_popup(ui, "wlc_cs_opt", cs_r, &items, cur) {
                        self.welcome.colour_space = ColourSpace::ALL[p];
                        close = true;
                    }
                }
                4 => {
                    let items: Vec<String> = self.welcome.presets.iter().map(|p| format!("{} ({}x{} @ {})", p.name, p.width, p.height, p.fps)).collect();
                    if let Some(p) = dd_popup(ui, "wlc_cam_opt", cam_r, &items, self.welcome.preset_idx) {
                        self.welcome.apply_preset(p);
                        close = true;
                    }
                }
                5 => {
                    let items = vec!["Vertical".into(), "Horizontal".into()];
                    let cur = if self.welcome.fov_vertical { 0 } else { 1 };
                    if let Some(p) = dd_popup(ui, "wlc_fov_opt", fov_r, &items, cur) {
                        self.welcome.fov_vertical = p == 0;
                        close = true;
                    }
                }
                _ => {}
            }
            if close || ui.inp.pressed[0] {
                self.welcome.dd = None;
            }
        }

        // Sub-modal: Add Resolution Preset (+)
        if let Some(mut pname) = self.welcome.add_preset_dlg.take() {
            draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.0, 0.0, 0.0, 0.45));
            let pop = Rect::new(((sw - 340.0) / 2.0).round(), ((sh - 150.0) / 2.0).round(), 340.0, 150.0);
            draw_rectangle(pop.x, pop.y, pop.w, pop.h, C_PANEL);
            draw_rectangle_lines(pop.x, pop.y, pop.w, pop.h, 1.0, C_ACCENT_HI);
            ui.text_bold("Add Resolution Preset", pop.x + 14.0, pop.y + 24.0, 13.0, WHITE);
            let (w, h, fps) = self.welcome.parsed_dims();
            ui.text(&format!("Size: {w} x {h} @ {fps} fps"), pop.x + 14.0, pop.y + 46.0, 12.0, C_DIM);
            ui.text_line("wlc_pre_name", Rect::new(pop.x + 14.0, pop.y + 58.0, pop.w - 28.0, 22.0), &mut pname);
            let mut keep = true;
            if ui.button("wlc_pre_ok", Rect::new(pop.x + pop.w - 170.0, pop.y + pop.h - 36.0, 74.0, 24.0), "Add", true) {
                let n = pname.trim();
                if !n.is_empty() {
                    self.welcome.presets.push(ResolutionPreset { name: n.into(), width: w, height: h, fps, built_in: false });
                    self.welcome.preset_idx = self.welcome.presets.len() - 1;
                    if self.mode == RunMode::Normal {
                        save_res_presets(&self.welcome.presets);
                    }
                }
                keep = false;
            }
            if ui.button("wlc_pre_cancel", Rect::new(pop.x + pop.w - 88.0, pop.y + pop.h - 36.0, 74.0, 24.0), "Cancel", false) || ui.inp.key(KeyCode::Escape) {
                keep = false;
            }
            if keep {
                self.welcome.add_preset_dlg = Some(pname);
            }
        }
    }
}

trait UiEditCompat {
    fn edit_text_pub(&mut self, buf: &mut String);
}

impl UiEditCompat for Ui {
    fn edit_text_pub(&mut self, buf: &mut String) {
        self.edit_buf = buf.clone();
        self.cursor = self.cursor.min(self.edit_buf.len());
        let keys = self.inp.keys.clone();
        let chars = self.inp.chars.clone();
        for ch in chars {
            if !ch.is_control() {
                self.edit_buf.insert(self.cursor, ch);
                self.cursor += ch.len_utf8();
            }
        }
        for k in keys {
            match k {
                KeyCode::Backspace if self.cursor > 0 => {
                    let prev = self.edit_buf[..self.cursor].char_indices().last().map(|(i, _)| i).unwrap_or(0);
                    self.edit_buf.remove(prev);
                    self.cursor = prev;
                }
                KeyCode::Left if self.cursor > 0 => {
                    self.cursor = self.edit_buf[..self.cursor].char_indices().last().map(|(i, _)| i).unwrap_or(0);
                }
                KeyCode::Right if self.cursor < self.edit_buf.len() => {
                    let next = self.edit_buf[self.cursor..].char_indices().nth(1).map(|(i, _)| self.cursor + i).unwrap_or(self.edit_buf.len());
                    self.cursor = next;
                }
                KeyCode::Home => self.cursor = 0,
                KeyCode::End => self.cursor = self.edit_buf.len(),
                _ => {}
            }
        }
        *buf = std::mem::take(&mut self.edit_buf);
    }
}
