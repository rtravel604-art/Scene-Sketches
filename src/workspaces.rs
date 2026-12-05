//! Workspaces: eight ready-made arrangements of the views (Drawing, Timeline, Overview,
//! Horizontal, Vertical, Pitch Mode, PDF View, 3D View), plus your own saved ones.
//! Also the main-area views those workspaces use: overview, paper boards, pitch, PDF preview,
//! and the Top view of the camera.

use crate::app::*;
use crate::commands::Cmd;
use crate::docking::{Center, Layout, View, Zone, ZoneState};
use crate::model::*;
use crate::stage::quad;
use crate::ui::*;
use macroquad::prelude::*;

pub const BUILTIN: [&str; 8] = ["Drawing", "Timeline", "Overview", "Horizontal", "Vertical", "Pitch Mode", "PDF View", "3D View"];

pub fn icon_for(name: &str) -> Icon {
    match name {
        "Drawing" => Icon::Brush,
        "Timeline" => Icon::WsTimeline,
        "Overview" => Icon::Grid,
        "Horizontal" => Icon::WsHorizontal,
        "Vertical" => Icon::WsVertical,
        "Pitch Mode" => Icon::WsPitch,
        "PDF View" => Icon::Pdf,
        "3D View" => Icon::Cube,
        _ => Icon::Folder,
    }
}

pub fn describe(name: &str) -> &'static str {
    match name {
        "Drawing" => "Drawing: large Stage view, Thumbnails at the bottom, all tools, Panel and Storyboard views",
        "Timeline" => "Timeline: large Stage view with the Timeline at the bottom for timing panels and sound",
        "Overview" => "Overview: the Thumbnails fill the window so you can reorganise the panels",
        "Horizontal" => "Horizontal: classic paper storyboard, three panels at a time with their information below",
        "Vertical" => "Vertical: classic paper storyboard, two panels at a time with their information at the side",
        "Pitch Mode" => "Pitch Mode: full screen, no toolbars or menus - just the story (Esc to leave)",
        "PDF View" => "PDF View: preview the PDF pages and set up the export",
        "3D View" => "3D View: Camera view, Top view, Timeline and Layers for working with the camera",
        _ => "Your saved workspace",
    }
}

fn layout(zones: &[(Zone, &[View], usize, f32)], center: Center, chrome: bool, camera_view: bool) -> Layout {
    let mut all = vec![];
    for z in [Zone::Top, Zone::Left, Zone::StageSide, Zone::Right, Zone::Bottom] {
        let spec = zones.iter().find(|s| s.0 == z);
        all.push(match spec {
            Some((_, v, a, s)) => ZoneState { zone: z, views: v.to_vec(), active: *a, size: *s },
            None => ZoneState { zone: z, views: vec![], active: 0, size: 0.0 },
        });
    }
    Layout { zones: all, floats: vec![], center, chrome, camera_view, toolbars: crate::docking::default_toolbars(), titles: vec![], layers_folded: false }
}

pub fn builtin(name: &str) -> Option<Layout> {
    let right = [View::Panel, View::Storyboard, View::ToolProps, View::Colour];
    Some(match name {
        "Drawing" => Layout::default(),
        "Timeline" => layout(
            &[(Zone::Left, &[View::Tools], 0, 40.0), (Zone::StageSide, &[View::Layers], 0, 196.0), (Zone::Right, &right, 0, 400.0), (Zone::Bottom, &[View::Timeline, View::Thumbnails], 0, 280.0)],
            Center::Stage,
            true,
            false,
        ),
        "Overview" => layout(&[(Zone::Right, &[View::Panel, View::Storyboard], 0, 380.0)], Center::Overview, true, false),
        "Horizontal" => layout(&[(Zone::Right, &[View::Storyboard], 0, 300.0)], Center::Horizontal, true, false),
        "Vertical" => layout(&[(Zone::Right, &[View::Storyboard], 0, 300.0)], Center::Vertical, true, false),
        "Pitch Mode" => layout(&[], Center::Pitch, false, false),
        "PDF View" => layout(&[(Zone::Right, &[View::PdfOptions, View::PdfExport, View::Storyboard], 0, 320.0)], Center::PdfPreview, true, false),
        "3D View" => layout(
            &[
                (Zone::Left, &[View::Tools], 0, 40.0),
                (Zone::StageSide, &[View::Layers], 0, 196.0),
                (Zone::Right, &[View::Top, View::ToolProps], 0, 360.0),
                (Zone::Bottom, &[View::Timeline], 0, 232.0),
            ],
            Center::Stage,
            true,
            true,
        ),
        _ => return None,
    })
}

fn custom_path() -> std::path::PathBuf {
    crate::io::app_dir().join("workspaces.json")
}

pub fn load_custom() -> Vec<(String, Layout)> {
    std::fs::read_to_string(custom_path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

impl App {
    fn save_custom(&self) {
        if self.mode == RunMode::Normal {
            if let Ok(s) = serde_json::to_string_pretty(&self.custom_workspaces) {
                let _ = std::fs::write(custom_path(), s);
            }
        }
    }

    pub fn workspace_names(&self) -> Vec<String> {
        BUILTIN.iter().map(|s| s.to_string()).chain(self.custom_workspaces.iter().map(|(n, _)| n.clone())).collect()
    }

    pub fn load_workspace(&mut self, name: &str) {
        let l = builtin(name).or_else(|| self.custom_workspaces.iter().find(|(n, _)| n == name).map(|(_, l)| l.clone()));
        let Some(l) = l else {
            self.say(format!("No workspace called {name}"));
            return;
        };
        if name == "Pitch Mode" && self.workspace_name != "Pitch Mode" {
            self.workspace_prev = self.workspace_name.clone();
        }
        self.docking.layout = l;
        self.docking.layout.repair();
        self.docking.drag = None;
        self.workspace_name = name.to_string();
        self.fit_pending = true;
        self.grid_view = false;
        // keep the tab bookkeeping in step with the new arrangement
        let bottom_tl = self.docking.layout.zones.iter().any(|z| z.views.get(z.active) == Some(&View::Timeline));
        self.dock_tab = if bottom_tl { DockTab::Timeline } else { DockTab::Thumbnails };
        // the new arrangement decides which views show; don't pull others back in
        self.docking.last_right = Some(self.right_tab);
        self.docking.last_dock = Some(self.dock_tab);
        self.save_layout();
        if name == "Pitch Mode" {
            self.say("Pitch Mode - Esc to leave");
        } else {
            self.say(format!("{name} workspace"));
        }
    }

    pub fn save_workspace_as(&mut self, name: &str) {
        if BUILTIN.contains(&name) {
            self.modal = Some(Modal::Message { title: "Name in use".into(), text: format!("\"{name}\" is a ready-made workspace. Pick another name.") });
            return;
        }
        let l = self.docking.layout.clone();
        if let Some(e) = self.custom_workspaces.iter_mut().find(|(n, _)| n == name) {
            e.1 = l;
        } else {
            self.custom_workspaces.push((name.to_string(), l));
        }
        self.workspace_name = name.to_string();
        self.save_custom();
        self.say(format!("Workspace \"{name}\" saved"));
    }

    pub fn delete_workspace(&mut self) {
        let name = self.workspace_name.clone();
        if BUILTIN.contains(&name.as_str()) {
            self.say("Ready-made workspaces can't be deleted");
            return;
        }
        self.custom_workspaces.retain(|(n, _)| *n != name);
        self.save_custom();
        self.load_workspace("Drawing");
    }

    /// Workspace toolbar (in the menu bar, right side). Returns its left edge.
    pub fn workspace_toolbar(&mut self, ui: &mut Ui, right: f32) -> f32 {
        let name_w = 120.0;
        let mut x = right - 8.0 - 46.0 - name_w - 4.0 - BUILTIN.len() as f32 * 24.0;
        let left = x - 72.0;
        ui.text("Workspace", left + 4.0, 16.5, 12.0, C_DIM);
        let mut cmd = None;
        for n in BUILTIN {
            let r = Rect::new(x, 2.0, 22.0, 20.0);
            if ui.icon_button(&format!("ws_{n}"), r, icon_for(n), describe(n), self.workspace_name == n) {
                cmd = Some(Cmd::LoadWorkspace(n.to_string()));
            }
            x += 24.0;
        }
        x += 4.0;
        let nr = Rect::new(x, 3.0, name_w, 18.0);
        if ui.button("ws_menu", nr, "", false) {
            let mut items: Vec<(String, Cmd)> = self.workspace_names().into_iter().map(|n| (n.clone(), Cmd::LoadWorkspace(n))).collect();
            items.push(("Save Workspace As...".into(), Cmd::SaveWorkspace));
            if !BUILTIN.contains(&self.workspace_name.as_str()) {
                items.push((format!("Delete \"{}\"", self.workspace_name), Cmd::DeleteWorkspace));
            }
            items.push(("Reset This Workspace".into(), Cmd::LoadWorkspace(self.workspace_name.clone())));
            self.ctx_menu = Some((vec2(nr.x, nr.y + nr.h + 2.0), items));
        }
        let label = ui.fit(&self.workspace_name, 12.0, name_w - 18.0);
        ui.text(&label, nr.x + 6.0, nr.y + 13.5, 12.0, C_TEXT);
        draw_triangle(vec2(nr.x + nr.w - 12.0, nr.y + 7.0), vec2(nr.x + nr.w - 4.0, nr.y + 7.0), vec2(nr.x + nr.w - 8.0, nr.y + 12.0), C_DIM);
        x += name_w + 4.0;
        if ui.button("ws_save", Rect::new(x, 3.0, 44.0, 18.0), "Save", false) {
            cmd = Some(Cmd::SaveWorkspace);
        }
        if let Some(c) = cmd {
            self.run(c);
        }
        left
    }

    // ------------------------------------------------------------ main-area views

    pub fn draw_center(&mut self, ui: &mut Ui, c: Center, r: Rect) {
        match c {
            Center::Stage => {}
            Center::Overview => {
                draw_rectangle(r.x, r.y, r.w, r.h, C_WINDOW);
                draw_rectangle(r.x, r.y, r.w, 24.0, C_HEADER);
                ui.text("Overview - drag panels to reorder them, double-click a panel to draw on it, right-click for more", r.x + 10.0, r.y + 16.0, 12.0, C_TEXT);
                ui.drawn.insert("overview");
                self.thumbnails(ui, Rect::new(r.x, r.y + 24.0, r.w, r.h - 24.0), true);
            }
            Center::Horizontal => self.board(ui, r, false),
            Center::Vertical => self.board(ui, r, true),
            Center::Pitch => self.pitch(ui, r),
            Center::PdfPreview => self.pdf_preview(ui, r),
        }
    }

    /// The whole panel picture (all visible layers) fitted in `r`, optionally through the camera.
    pub fn draw_panel_image(&mut self, id: Id, r: Rect, cam: Option<CameraKey>) {
        let (w, h) = (self.proj.width, self.proj.height);
        draw_rectangle(r.x, r.y, r.w, r.h, WHITE);
        let Some(p) = self.proj.panel(id).cloned() else { return };
        let s = r.w / w as f32;
        let m = cam.map(|c| c.to_output(w, h)).unwrap_or(crate::raster::Affine::IDENTITY);
        let pt = |x: f32, y: f32| {
            let (a, b) = m.apply(x, y);
            vec2(r.x + a * s, r.y + b * s)
        };
        let corners = [pt(0.0, 0.0), pt(w as f32, 0.0), pt(w as f32, h as f32), pt(0.0, h as f32)];
        for (li, op) in p.render_stack() {
            if let Some(t) = self.tex.get(&p.layers[li], w, h) {
                let pm = self.tex.premultiply;
                crate::stage::layer_material(pm);
                quad(Some(&t), corners, Color::new(1.0, 1.0, 1.0, op));
                if pm {
                    crate::stage::layer_material(false);
                }
            }
        }
    }

    fn caption_box(&mut self, ui: &mut Ui, key: &str, id: Id, field: usize, r: Rect) {
        let p = self.proj.panel(id).cloned().unwrap();
        let mut s = match field {
            0 => p.dialogue,
            1 => p.action,
            2 => p.slugging,
            _ => p.notes,
        };
        let titles = ["Dialogue", "Action Notes", "Slugging", "Notes"];
        ui.text(titles[field], r.x, r.y + 11.0, 11.0, C_DIM);
        let ar = Rect::new(r.x, r.y + 14.0, r.w, r.h - 14.0);
        let hl = self.search.clone();
        let changed = ui.text_area(key, ar, &mut s, "", &hl);
        if ui.focus_started && ui.focus == hid(key) {
            self.checkpoint();
        }
        if changed {
            if let Some(p) = self.proj.panel_mut(id) {
                match field {
                    0 => p.dialogue = s,
                    1 => p.action = s,
                    2 => p.slugging = s,
                    _ => p.notes = s,
                }
            }
            self.dirty = true;
            self.changed_at = get_time();
        }
    }

    /// Classic paper storyboard: three panels side by side (info below) or two stacked (info beside).
    fn board(&mut self, ui: &mut Ui, r: Rect, vertical: bool) {
        ui.drawn.insert(if vertical { "board_v" } else { "board_h" });
        draw_rectangle(r.x, r.y, r.w, r.h, Color::new(0.33, 0.33, 0.33, 1.0));
        let per = if vertical { 2 } else { 3 };
        let refs = self.proj.refs();
        let n = refs.len();
        let pages = n.div_ceil(per).max(1);
        let page = (self.proj.flat_index(self.sel) / per).min(pages - 1);
        // header with page navigation
        draw_rectangle(r.x, r.y, r.w, 30.0, C_HEADER);
        let mut go = None;
        if ui.button("board_prev", Rect::new(r.x + 8.0, r.y + 4.0, 70.0, 22.0), "< Page", false) && page > 0 {
            go = Some(page - 1);
        }
        ui.text(&format!("Page {} of {}", page + 1, pages), r.x + 90.0, r.y + 20.0, 13.0, C_TEXT);
        if ui.button("board_next", Rect::new(r.x + 190.0, r.y + 4.0, 70.0, 22.0), "Page >", false) && page + 1 < pages {
            go = Some(page + 1);
        }
        ui.text(if vertical { "Vertical board - two panels per page" } else { "Horizontal board - three panels per page" }, r.x + 280.0, r.y + 20.0, 12.0, C_DIM);
        // the paper
        let paper = Rect::new(r.x + 16.0, r.y + 42.0, r.w - 32.0, r.h - 58.0);
        draw_rectangle(paper.x + 4.0, paper.y + 4.0, paper.w, paper.h, Color::new(0.0, 0.0, 0.0, 0.25));
        draw_rectangle(paper.x, paper.y, paper.w, paper.h, Color::new(0.96, 0.96, 0.94, 1.0));
        let ink = Color::new(0.15, 0.15, 0.15, 1.0);
        let (pw, ph) = (self.proj.width as f32, self.proj.height as f32);
        for slot in 0..per {
            let idx = page * per + slot;
            if idx >= n {
                break;
            }
            let pr = refs[idx];
            let id = pr.id;
            let scene = self.proj.sequences[pr.seq].scenes[pr.scene].name.clone();
            let count = self.proj.sequences[pr.seq].scenes[pr.scene].panels.len();
            let dur = self.proj.panel_at(pr).duration;
            let cell = if vertical {
                let ch = (paper.h - 24.0) / per as f32;
                Rect::new(paper.x + 12.0, paper.y + 12.0 + slot as f32 * ch, paper.w - 24.0, ch - 10.0)
            } else {
                let cw = (paper.w - 24.0) / per as f32;
                Rect::new(paper.x + 12.0 + slot as f32 * cw, paper.y + 12.0, cw - 14.0, paper.h - 24.0)
            };
            let img = if vertical {
                let ih = cell.h - 22.0;
                let iw = (ih * pw / ph).min(cell.w * 0.55);
                Rect::new(cell.x, cell.y + 20.0, iw, iw * ph / pw)
            } else {
                Rect::new(cell.x, cell.y + 20.0, cell.w, cell.w * ph / pw)
            };
            let head = format!("Scene {}   Panel {}/{}   {}", scene, pr.panel + 1, count, timecode(dur, self.proj.fps));
            ui.text_bold(&head, cell.x, cell.y + 14.0, 12.0, ink);
            self.draw_panel_image(id, img, None);
            let selected = id == self.sel;
            draw_rectangle_lines(img.x, img.y, img.w, img.h, if selected { 3.0 } else { 1.0 }, if selected { C_RED } else { ink });
            let key = format!("board_img_{slot}");
            ui.rects.insert(key.clone(), img);
            if ui.clicked(hid(&key), img) {
                if ui.inp.double {
                    self.select_panel(id);
                    self.docking.pending = Some("Drawing".into());
                } else {
                    self.select_panel(id);
                }
            }
            // panel information: below (horizontal) or at the side (vertical)
            let info = if vertical { Rect::new(img.x + img.w + 14.0, img.y, cell.x + cell.w - img.x - img.w - 14.0, img.h.max(cell.h - 22.0)) } else { Rect::new(cell.x, img.y + img.h + 8.0, cell.w, cell.y + cell.h - img.y - img.h - 8.0) };
            let fields = [0usize, 1, 3];
            let each = info.h / fields.len() as f32;
            for (k, f) in fields.iter().enumerate() {
                let fr = Rect::new(info.x, info.y + k as f32 * each, info.w, each - 6.0);
                self.caption_box(ui, &format!("board_cap_{slot}_{f}"), id, *f, fr);
            }
        }
        if let Some(pg) = go {
            let i = (pg * per).min(n - 1);
            self.select_panel(refs[i].id);
        }
    }

    /// Pitch Mode: the board full screen, shot through the camera while playing.
    fn pitch(&mut self, ui: &mut Ui, r: Rect) {
        use crate::prefs::Pref;
        ui.drawn.insert("pitch");
        // Preferences > Pitch Mode: background, controls bar, dialogue
        let bg = match self.prefs.get(Pref::PitchBackground) as usize {
            1 => Color::new(0.16, 0.16, 0.16, 1.0),
            2 => WHITE,
            _ => BLACK,
        };
        let show_bar = self.prefs.on(Pref::PitchControls);
        let show_dialogue = self.prefs.on(Pref::PitchDialogue);
        draw_rectangle(r.x, r.y, r.w, r.h, bg);
        let (pw, ph) = (self.proj.width as f32, self.proj.height as f32);
        let bar_h = if show_bar { 56.0 } else { 0.0 };
        let cap_h = if show_dialogue && !show_bar { 40.0 } else { 0.0 };
        let avail = Rect::new(r.x, r.y, r.w, r.h - bar_h - cap_h);
        let s = (avail.w / pw).min(avail.h / ph);
        let img = Rect::new(avail.x + (avail.w - pw * s) / 2.0, avail.y + (avail.h - ph * s) / 2.0, pw * s, ph * s);
        let cam = self.current_camera();
        let id = self.sel;
        ui.clip(Some(img));
        self.draw_panel_image(id, img, Some(cam));
        ui.clip(None);
        let mut cmd = None;
        let d = self.panel().dialogue.replace('\n', " ");
        if !show_bar {
            if show_dialogue && !d.is_empty() {
                let t = ui.fit(&format!("\u{201C}{d}\u{201D}"), 18.0, r.w - 40.0);
                let tw = ui.measure(&t, 18.0);
                let col = if self.prefs.get(Pref::PitchBackground) as usize == 2 { BLACK } else { Color::new(0.9, 0.9, 0.8, 1.0) };
                ui.text(&t, r.x + (r.w - tw) / 2.0, r.y + r.h - 14.0, 18.0, col);
            }
            if ui.inp.key(KeyCode::Escape) && ui.focus == 0 {
                let back = if self.workspace_prev == "Pitch Mode" { "Drawing".to_string() } else { self.workspace_prev.clone() };
                self.docking.pending = Some(back);
            }
            return;
        }
        // the small control strip
        let b = Rect::new(r.x, r.y + r.h - bar_h, r.w, bar_h);
        draw_rectangle(b.x, b.y, b.w, b.h, Color::new(0.08, 0.08, 0.08, 1.0));
        let mut x = b.x + 16.0;
        for (key, icon, c) in [("pitch_prev", Icon::Prev, Cmd::PrevPanel), ("pitch_play", if self.playing { Icon::Pause } else { Icon::Play }, Cmd::Play), ("pitch_next", Icon::Next, Cmd::NextPanel)] {
            if ui.icon_button_col(key, Rect::new(x, b.y + 12.0, 36.0, 32.0), icon, "", false, WHITE) {
                cmd = Some(c);
            }
            x += 40.0;
        }
        if let Some(pr) = self.proj.find(id) {
            let sc = &self.proj.sequences[pr.seq].scenes[pr.scene];
            let t = format!("Scene {}  Panel {}/{}", sc.name, pr.panel + 1, sc.panels.len());
            ui.text_bold(&t, x + 12.0, b.y + 24.0, 14.0, WHITE);
        }
        if show_dialogue && !d.is_empty() {
            let t = ui.fit(&format!("\u{201C}{d}\u{201D}"), 15.0, b.w - x - 340.0);
            ui.text(&t, x + 12.0, b.y + 44.0, 15.0, Color::new(0.9, 0.9, 0.8, 1.0));
        }
        let hint = "Space play  |  Left/Right panels  |  Esc leave Pitch Mode";
        let hw = ui.measure(hint, 12.0);
        ui.text(hint, b.x + b.w - hw - 16.0, b.y + 34.0, 12.0, C_DIM);
        if ui.button("pitch_exit", Rect::new(b.x + b.w - 120.0, b.y + 4.0, 104.0, 18.0), "Leave Pitch", false) || (ui.inp.key(KeyCode::Escape) && ui.focus == 0) {
            let back = if self.workspace_prev == "Pitch Mode" { "Drawing".to_string() } else { self.workspace_prev.clone() };
            self.docking.pending = Some(back);
        }
        if let Some(c) = cmd {
            self.run(c);
        }
    }

    /// PDF View: the pages as they will be exported.
    fn pdf_preview(&mut self, ui: &mut Ui, r: Rect) {
        ui.drawn.insert("pdf_preview");
        draw_rectangle(r.x, r.y, r.w, r.h, Color::new(0.3, 0.3, 0.3, 1.0));
        let per = self.pdf_opts.per_page.clamp(1, 6);
        let refs = self.proj.refs();
        let pages = refs.len().div_ceil(per).max(1);
        self.board_page = self.board_page.min(pages - 1);
        draw_rectangle(r.x, r.y, r.w, 30.0, C_HEADER);
        if ui.button("pdf_prev", Rect::new(r.x + 8.0, r.y + 4.0, 70.0, 22.0), "< Page", false) && self.board_page > 0 {
            self.board_page -= 1;
        }
        ui.text(&format!("Page {} of {}", self.board_page + 1, pages), r.x + 90.0, r.y + 20.0, 13.0, C_TEXT);
        if ui.button("pdf_next", Rect::new(r.x + 190.0, r.y + 4.0, 70.0, 22.0), "Page >", false) && self.board_page + 1 < pages {
            self.board_page += 1;
        }
        if ui.button("pdf_export", Rect::new(r.x + r.w - 130.0, r.y + 4.0, 120.0, 22.0), "Export PDF...", true) {
            self.run(Cmd::ExportPdfDialog);
        }
        // page in points (Letter landscape) scaled into the area
        let (pw, ph) = (792.0f32, 612.0f32);
        let avail = Rect::new(r.x + 20.0, r.y + 44.0, r.w - 40.0, r.h - 60.0);
        let s = (avail.w / pw).min(avail.h / ph);
        let page = Rect::new(avail.x + (avail.w - pw * s) / 2.0, avail.y + (avail.h - ph * s) / 2.0, pw * s, ph * s);
        draw_rectangle(page.x + 5.0, page.y + 5.0, page.w, page.h, Color::new(0.0, 0.0, 0.0, 0.3));
        draw_rectangle(page.x, page.y, page.w, page.h, WHITE);
        let ink = Color::new(0.1, 0.1, 0.1, 1.0);
        let grey = Color::new(0.4, 0.4, 0.4, 1.0);
        // PDF y goes up; convert
        let at = |x: f32, y_pdf: f32| vec2(page.x + x * s, page.y + (ph - y_pdf) * s);
        let margin = 36.0;
        let top = ph - margin;
        let t0 = at(margin, top - 12.0);
        ui.text_bold(&self.proj.name, t0.x, t0.y, (14.0 * s).max(7.0), ink);
        let rt = format!("Page {} of {}", self.board_page + 1, pages);
        let rw = ui.measure(&rt, (9.0 * s).max(6.0));
        let t1 = at(pw - margin, top - 10.0);
        ui.text(&rt, t1.x - rw, t1.y, (9.0 * s).max(6.0), ink);
        let l0 = at(margin, top - 32.0);
        let l1 = at(pw - margin, top - 32.0);
        draw_line(l0.x, l0.y, l1.x, l1.y, 1.0, grey);
        let area_top = top - 40.0;
        let area_bottom = margin + 14.0;
        let row_h = (area_top - area_bottom) / per as f32;
        let (iw, ih) = crate::export::pdf_image_size(&self.proj, per, row_h);
        let fs = (9.0 * s).max(6.0);
        for slot in 0..per {
            let idx = self.board_page * per + slot;
            if idx >= refs.len() {
                break;
            }
            let pr = refs[idx];
            let rtop = area_top - slot as f32 * row_h;
            let sc = self.proj.sequences[pr.seq].scenes[pr.scene].name.clone();
            let cnt = self.proj.sequences[pr.seq].scenes[pr.scene].panels.len();
            let pnl = self.proj.panel_at(pr).clone();
            let lab = at(margin, rtop - 11.0);
            ui.text_bold(&format!("Scene {}   Panel {} of {}   {}", sc, pr.panel + 1, cnt, timecode(pnl.duration, self.proj.fps)), lab.x, lab.y, fs, ink);
            let ip = at(margin, rtop - 18.0);
            let img = Rect::new(ip.x, ip.y, iw * s, ih * s);
            self.draw_panel_image(pr.id, img, None);
            draw_rectangle_lines(img.x, img.y, img.w, img.h, 1.0, ink);
            let x0 = margin + iw + 18.0;
            let col_w = (pw - margin - x0 - 14.0) / 2.0;
            let f = |i: usize, t: &String| if self.pdf_opts.fields[i] { t.clone() } else { String::new() };
            let cols = [[("DIALOGUE", f(0, &pnl.dialogue)), ("ACTION", f(1, &pnl.action))], [("SLUGGING", f(2, &pnl.slugging)), ("NOTES", f(3, &pnl.notes))]];
            for (ci, col) in cols.iter().enumerate() {
                let cx = x0 + ci as f32 * (col_w + 14.0);
                let mut y = rtop - 11.0;
                let bottom = rtop - row_h + 10.0;
                for (title, text) in col.iter() {
                    if text.trim().is_empty() || y < bottom + 12.0 {
                        continue;
                    }
                    let p0 = at(cx, y);
                    ui.text_bold(title, p0.x, p0.y, (7.5 * s).max(5.0), grey);
                    y -= 11.0;
                    let lines = ui.wrap_lines(text, col_w * s, fs);
                    for (a, b) in lines {
                        if y < bottom {
                            break;
                        }
                        let p1 = at(cx, y);
                        ui.text(&text[a..b], p1.x, p1.y, fs, ink);
                        y -= 11.0;
                    }
                    y -= 5.0;
                }
            }
            if slot + 1 < per && idx + 1 < refs.len() {
                let a = at(margin, rtop - row_h + 3.0);
                let b = at(pw - margin, rtop - row_h + 3.0);
                draw_line(a.x, a.y, b.x, b.y, 1.0, Color::new(0.8, 0.8, 0.8, 1.0));
            }
        }
    }

    /// Panel PDF Options & Page layout settings view.
    pub fn pdf_options_view(&mut self, ui: &mut Ui, r: Rect) {
        let mut y = r.y;
        ui.text("Panels/page:", r.x, y + 15.0, 12.0, C_DIM);
        let mut x = r.x + 86.0;
        for n in [2usize, 3, 4] {
            if ui.button(&format!("pdf_per_page_{n}"), Rect::new(x, y, 36.0, 22.0), &n.to_string(), self.pdf_opts.per_page == n) {
                self.pdf_opts.per_page = n;
                self.board_page = 0;
            }
            x += 40.0;
        }
        y += 28.0;
        self.panel_pdf_options_view(ui, Rect::new(r.x, y, r.w, (r.h - 28.0).max(200.0)));
    }

    /// Top view: the drawing seen from above with the camera in front of it.
    /// Drag the camera sideways to move it, towards or away from the drawing to zoom.
    pub fn top_view(&mut self, ui: &mut Ui, r: Rect) {
        ui.drawn.insert("top_view");
        draw_rectangle(r.x, r.y, r.w, r.h, Color::new(0.16, 0.17, 0.19, 1.0));
        let (w, h) = (self.proj.width, self.proj.height);
        let wf = w as f32;
        let s = (r.w - 60.0) / wf;
        let plane_y = r.y + 40.0;
        let x0 = r.x + 30.0;
        let d1 = wf * 0.9; // camera distance that frames the whole drawing
        let to_screen = |c: &CameraKey| vec2(x0 + c.x * s, (plane_y + d1 / c.zoom.max(0.05) * s).min(r.y + r.h - 16.0));
        // the drawing plane
        draw_line(x0, plane_y, x0 + wf * s, plane_y, 4.0, Color::new(0.9, 0.9, 0.9, 1.0));
        ui.text("Drawing (seen from above)", x0, plane_y - 10.0, 11.0, C_DIM);
        let keys = self.panel().camera_keys.clone();
        let cam = self.current_camera();
        let frustum = |c: &CameraKey, col: Color, th: f32| {
            let p = to_screen(c);
            let half = wf / 2.0 / c.eff_zoom();
            draw_line(p.x, p.y, x0 + (c.x - half) * s, plane_y, th, col);
            draw_line(p.x, p.y, x0 + (c.x + half) * s, plane_y, th, col);
            draw_line(x0 + (c.x - half) * s, plane_y, x0 + (c.x + half) * s, plane_y, th + 1.0, col);
        };
        for k in &keys {
            frustum(k, Color::new(0.9, 0.75, 0.2, 0.35), 1.0);
            let p = to_screen(k);
            draw_circle(p.x, p.y, 3.0, C_YELLOW);
        }
        if keys.len() > 1 {
            for k in 1..keys.len() {
                let a = to_screen(&keys[k - 1]);
                let b = to_screen(&keys[k]);
                draw_line(a.x, a.y, b.x, b.y, 1.0, C_YELLOW);
            }
        }
        frustum(&cam, Color::new(0.85, 0.2, 0.2, 1.0), 1.5);
        let cp = to_screen(&cam);
        draw_rectangle(cp.x - 9.0, cp.y - 6.0, 18.0, 12.0, Color::new(0.85, 0.2, 0.2, 1.0));
        ui.text(&format!("Camera  zoom {:.0}%  frame {}", cam.zoom * 100.0, self.cam_local_frame() + 1), r.x + 10.0, r.y + r.h - 4.0, 11.0, C_TEXT);
        let key = "top_cam";
        let hr = Rect::new(cp.x - 14.0, cp.y - 12.0, 28.0, 24.0);
        ui.rects.insert(key.into(), hr);
        let id = hid(key);
        if ui.hover(id, hr) {
            ui.want_cursor = miniquad::CursorIcon::Move;
        }
        if ui.clicked(id, hr) {
            self.checkpoint();
            let mut k = cam;
            k.frame = self.cam_local_frame();
            self.panel_mut().set_camera_key(k);
        }
        if ui.active == id {
            if ui.inp.down[0] {
                let m = ui.inp.mouse;
                let mut k = cam;
                k.frame = self.cam_local_frame();
                k.x = ((m.x - x0) / s).clamp(-wf, 2.0 * wf);
                let dist = ((m.y - plane_y) / s).max(d1 * 0.1);
                k.zoom = (d1 / dist).clamp(0.1, 10.0);
                self.panel_mut().set_camera_key(k);
                self.dirty = true;
            } else {
                self.touch();
            }
        }
        let _ = h;
    }
}
