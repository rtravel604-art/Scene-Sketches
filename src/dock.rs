//! Bottom dock: the thumbnails strip, the timeline (panels + sound tracks) and the thumbnail grid view.

use crate::app::*;
use crate::commands::Cmd;
use crate::model::*;
use crate::raster;
use crate::ui::*;
use macroquad::prelude::*;

const THUMB_W: u32 = 192;

impl App {
    /// Small picture of a panel, refreshed lazily when its drawing changes.
    pub fn thumb(&mut self, id: Id, budget: &mut u32) -> Option<Texture2D> {
        let p = self.proj.panel(id)?;
        let key = p.look_key();
        if let Some((k, t)) = self.thumbs.get(&id) {
            if *k == key || *budget == 0 || (self.stroke.is_some() && self.sel == id) {
                return Some(t.clone());
            }
        }
        if *budget == 0 {
            return None;
        }
        *budget -= 1;
        let (w, h) = (self.proj.width, self.proj.height);
        let th = (THUMB_W * h / w).max(1);
        let comp = raster::composite(p, w, h, Some([255, 255, 255]));
        let small = raster::downscale(&comp, w, h, THUMB_W, th);
        let t = Texture2D::from_rgba8(THUMB_W as u16, th as u16, &small);
        t.set_filter(FilterMode::Linear);
        self.thumbs.insert(id, (key, t.clone()));
        Some(t)
    }

    pub fn dock(&mut self, ui: &mut Ui, r: Rect) {
        draw_rectangle(r.x, r.y, r.w, r.h, C_WINDOW);
        draw_line(r.x, r.y, r.x + r.w, r.y, 2.0, C_BORDER);
        let hr = Rect::new(r.x, r.y, r.w, 26.0);
        draw_rectangle(hr.x, hr.y, hr.w, hr.h, C_HEADER);
        // tabs on the right, like a docked view
        let mut x = r.x + r.w - 8.0;
        for (t, name) in [(DockTab::Thumbnails, "Thumbnails"), (DockTab::Timeline, "Timeline")] {
            let w = ui.measure(name, 12.0) + 20.0;
            x -= w + 2.0;
            let tr = Rect::new(x, r.y + 3.0, w, 23.0);
            let on = self.dock_tab == t;
            draw_rectangle(tr.x, tr.y, tr.w, tr.h, if on { C_WINDOW } else { Color::new(0.25, 0.25, 0.25, 1.0) });
            draw_rectangle_lines(tr.x, tr.y, tr.w, tr.h + 1.0, 1.0, C_BORDER);
            ui.label_center(name, tr, 12.0, if on { WHITE } else { C_DIM });
            let key = format!("dock_{name}");
            ui.rects.insert(key.clone(), tr);
            if ui.clicked(hid(&key), tr) {
                self.dock_tab = t;
            }
        }
        let tabs_x = x;
        let body = Rect::new(r.x, r.y + 26.0, r.w, r.h - 26.0);
        match self.dock_tab {
            DockTab::Thumbnails => {
                let info = format!("{} panels in {} scenes   {}", self.proj.panel_count(), self.proj.scene_count(), timecode(self.proj.total_frames(), self.proj.fps));
                ui.text(&info, r.x + 10.0, r.y + 18.0, 12.0, C_DIM);
                self.thumbnails(ui, body, false);
            }
            DockTab::Timeline => {
                self.timeline_header(ui, Rect::new(r.x, r.y, tabs_x - r.x - 8.0, 26.0));
                self.timeline(ui, body);
            }
        }
    }

    // ------------------------------------------------------------ thumbnails
    fn card_layout(&self, area: Rect, grid: bool, scroll: f32) -> Vec<(Id, Rect, bool)> {
        let (w, h) = (self.proj.width as f32, self.proj.height as f32);
        let (img_w, card_h) = if grid {
            (200.0, 18.0 + 200.0 * h / w + 24.0)
        } else {
            let ih = (area.h - 18.0 - 24.0 - 26.0).clamp(50.0, 140.0);
            (ih * w / h, 18.0 + ih + 24.0)
        };
        let card_w = img_w + 22.0;
        let mut out = vec![];
        let mut x = area.x + 10.0;
        let mut y = area.y + 8.0;
        let mut last_scene = None;
        for r in self.proj.refs() {
            let scene_id = self.proj.sequences[r.seq].scenes[r.scene].id;
            let new_scene = last_scene.is_some() && last_scene != Some(scene_id);
            if new_scene {
                x += 14.0;
            }
            if grid && x + card_w > area.x + area.w - 10.0 && x > area.x + 10.0 + 14.0 {
                x = area.x + 10.0;
                y += card_h + 14.0;
            }
            let rr = if grid { Rect::new(x, y - scroll, card_w, card_h) } else { Rect::new(x - scroll, y, card_w, card_h) };
            out.push((r.id, rr, new_scene || last_scene.is_none()));
            x += card_w + 8.0;
            last_scene = Some(scene_id);
        }
        out
    }

    pub fn thumbnails(&mut self, ui: &mut Ui, area: Rect, grid: bool) {
        ui.drawn.insert("thumbnails");
        let sid = hid(if grid { "grid_scroll" } else { "th_scroll" });
        let mut scroll = if grid { *ui.scroll.get(&sid).unwrap_or(&0.0) } else { self.th_scroll };
        let cards0 = self.card_layout(area, grid, 0.0);
        let extent = cards0.last().map(|(_, r, _)| if grid { r.y + r.h - area.y + 20.0 } else { r.x + r.w - area.x + 20.0 }).unwrap_or(0.0);
        let view_len = if grid { area.h } else { area.w };
        if ui.over(area) && (ui.inp.wheel.y != 0.0 || ui.inp.wheel.x != 0.0) {
            scroll -= (ui.inp.wheel.y + ui.inp.wheel.x) * 60.0;
        }
        // keep the selected panel in view (strip only)
        if !grid && self.th_drag.is_none() {
            if let Some((_, r, _)) = cards0.iter().find(|(id, _, _)| *id == self.sel) {
                let left = r.x - area.x;
                if left - scroll < 0.0 {
                    scroll = left - 10.0;
                } else if left + r.w - scroll > area.w {
                    scroll = left + r.w - area.w + 10.0;
                }
            }
        }
        scroll = scroll.clamp(0.0, (extent - view_len).max(0.0));
        if grid {
            ui.scroll.insert(sid, scroll);
        } else {
            self.th_scroll = scroll;
        }
        let cards = self.card_layout(area, grid, scroll);
        ui.clip(Some(area));
        let fps = self.proj.fps;
        let refs = self.proj.refs();
        let mut budget = 3u32;
        let mut press: Option<(Id, bool)> = None;
        let dragging = self.th_drag.map(|(_, s)| s.distance(ui.inp.mouse) > 6.0).unwrap_or(false);
        for (i, (id, rr, scene_start)) in cards.iter().enumerate() {
            let visible = rr.x + rr.w >= area.x && rr.x <= area.x + area.w && rr.y + rr.h >= area.y && rr.y <= area.y + area.h;
            if !visible {
                continue;
            }
            let r = refs[i];
            let scene = &self.proj.sequences[r.seq].scenes[r.scene];
            let scene_name = scene.name.clone();
            let n_in_scene = scene.panels.len();
            let p = self.proj.panel(*id).unwrap();
            let dur = p.duration;
            let dialogue = p.dialogue.clone();
            let n_layers = p.layers.len();
            if *scene_start && i > 0 {
                draw_rectangle(rr.x - 10.0, rr.y, 3.0, rr.h, C_YELLOW);
            }
            let selected = *id == self.sel;
            let is_dragged = dragging && self.th_drag.map(|d| d.0) == Some(*id);
            draw_rectangle(rr.x, rr.y, rr.w, rr.h, if is_dragged { Color::new(0.3, 0.3, 0.3, 0.5) } else { Color::new(0.2, 0.2, 0.2, 1.0) });
            if selected {
                draw_rectangle_lines(rr.x - 1.0, rr.y - 1.0, rr.w + 2.0, rr.h + 2.0, 3.0, C_RED);
            } else if self.panel_matches(*id) {
                draw_rectangle_lines(rr.x - 1.0, rr.y - 1.0, rr.w + 2.0, rr.h + 2.0, 2.0, C_YELLOW);
            } else {
                draw_rectangle_lines(rr.x, rr.y, rr.w, rr.h, 1.0, C_BORDER);
            }
            let head = format!("{} ({}/{}) {}", scene_name, r.panel + 1, n_in_scene, short_time(dur, fps));
            ui.label(&head, Rect::new(rr.x + 5.0, rr.y + 1.0, rr.w - 10.0, 16.0), 11.0, C_TEXT);
            let img = Rect::new(rr.x + 3.0, rr.y + 18.0, rr.w - 22.0, rr.h - 18.0 - 24.0);
            draw_rectangle(img.x, img.y, img.w, img.h, WHITE);
            if let Some(t) = self.thumb(*id, &mut budget) {
                draw_texture_ex(&t, img.x, img.y, WHITE, DrawTextureParams { dest_size: Some(vec2(img.w, img.h)), ..Default::default() });
            }
            draw_rectangle_lines(img.x, img.y, img.w, img.h, 1.0, Color::new(0.5, 0.5, 0.5, 1.0));
            // layer strip on the right
            let sx = img.x + img.w + 2.0;
            draw_rectangle(sx, img.y, 15.0, img.h, Color::new(0.16, 0.16, 0.16, 1.0));
            for k in 0..n_layers.min(((img.h - 4.0) / 14.0) as usize) {
                let c = if k == 0 { C_ACCENT } else { Color::new(0.45, 0.45, 0.45, 1.0) };
                draw_rectangle(sx + 2.0, img.y + 2.0 + k as f32 * 14.0, 11.0, 12.0, c);
            }
            let cap = if dialogue.is_empty() { String::new() } else { format!("\u{201C}{}\u{201D}", dialogue.replace('\n', " ")) };
            ui.label(&cap, Rect::new(rr.x + 5.0, rr.y + rr.h - 22.0, rr.w - 10.0, 20.0), 11.0, C_DIM);
            let key = format!("thumb_{i}");
            ui.rects.insert(key.clone(), *rr);
            if ui.over(*rr) && ui.inp.pressed[1] && ui.active == 0 {
                self.select_panel(*id);
                self.ctx_menu = Some((
                    ui.inp.mouse,
                    vec![
                        ("New Panel".into(), Cmd::NewPanel),
                        ("Duplicate Panel".into(), Cmd::DupPanel),
                        ("Delete Panel".into(), Cmd::DelPanel),
                        ("Start New Scene Here".into(), Cmd::SplitScene),
                        ("Join Scene with Previous".into(), Cmd::JoinScene),
                        ("New Scene".into(), Cmd::NewScene),
                        ("Delete Scene".into(), Cmd::DelScene),
                    ],
                ));
            }
            if ui.clicked(hid(&key), *rr) {
                press = Some((*id, ui.inp.double));
            }
        }
        if let Some((id, double)) = press {
            if self.playing {
                self.pause();
            }
            self.select_panel(id);
            self.th_drag = Some((id, ui.inp.mouse));
            if double && grid {
                self.grid_view = false;
                self.th_drag = None;
                if self.docking.layout.center == crate::docking::Center::Overview {
                    // open the panel for drawing
                    self.docking.pending = Some("Drawing".into());
                }
            }
        }
        // drag to reorder
        if let Some((id, start)) = self.th_drag {
            let moved = start.distance(ui.inp.mouse) > 6.0;
            let m = ui.inp.mouse;
            let target = cards
                .iter()
                .filter(|(cid, _, _)| *cid != id)
                .filter(|(_, r, _)| if grid { r.y + r.h < m.y || (r.y <= m.y && r.x + r.w / 2.0 < m.x) } else { r.x + r.w / 2.0 < m.x })
                .count();
            if moved {
                // insertion marker
                let others: Vec<&(Id, Rect, bool)> = cards.iter().filter(|(cid, _, _)| *cid != id).collect();
                let mx = if target < others.len() { others[target].1.x - 5.0 } else { others.last().map(|c| c.1.x + c.1.w + 4.0).unwrap_or(area.x) };
                let my = if target < others.len() { others[target].1.y } else { others.last().map(|c| c.1.y).unwrap_or(area.y) };
                let ch = cards.first().map(|c| c.1.h).unwrap_or(100.0);
                draw_rectangle(mx - 1.5, my, 3.0, ch, C_ACCENT_HI);
                if let Some(t) = self.thumbs.get(&id).map(|x| x.1.clone()) {
                    draw_texture_ex(&t, m.x - 40.0, m.y - 22.0, Color::new(1.0, 1.0, 1.0, 0.7), DrawTextureParams { dest_size: Some(vec2(80.0, 45.0)), ..Default::default() });
                }
                // auto-scroll near the edges
                if !grid {
                    if m.x < area.x + 30.0 {
                        self.th_scroll = (self.th_scroll - 8.0).max(0.0);
                    } else if m.x > area.x + area.w - 30.0 {
                        self.th_scroll += 8.0;
                    }
                }
                self.drop_index = Some(target);
            }
            if !ui.inp.down[0] {
                self.th_drag = None;
                self.drop_index = None;
                if moved {
                    let from = self.proj.flat_index(id);
                    if from != target {
                        self.checkpoint();
                        self.proj.move_panel(id, target);
                        self.frame = self.proj.panel_start(id);
                        self.touch();
                        self.say("Moved panel");
                    }
                }
            }
        }
        ui.clip(None);
        // scrollbar
        if extent > view_len && !grid {
            let bar_y = area.y + area.h - 8.0;
            draw_rectangle(area.x, bar_y, area.w, 6.0, Color::new(0.2, 0.2, 0.2, 1.0));
            let tw = (view_len / extent * area.w).max(30.0);
            let tx = area.x + scroll / (extent - view_len) * (area.w - tw);
            draw_rectangle(tx, bar_y, tw, 6.0, C_HOVER);
        }
    }

    pub fn grid_overlay(&mut self, ui: &mut Ui, r: Rect) {
        if !self.grid_view {
            return;
        }
        ui.overlay.push(r);
        draw_rectangle(r.x, r.y, r.w, r.h, C_WINDOW);
        let hr = Rect::new(r.x, r.y, r.w, 30.0);
        draw_rectangle(hr.x, hr.y, hr.w, hr.h, C_HEADER);
        ui.text_bold("All panels", r.x + 12.0, r.y + 20.0, 14.0, WHITE);
        ui.text("Drag to reorder. Double-click a panel to open it. Right-click for more.", r.x + 110.0, r.y + 20.0, 12.0, C_DIM);
        if ui.button("grid_close", Rect::new(r.x + r.w - 90.0, r.y + 4.0, 80.0, 22.0), "Close", false) {
            self.grid_view = false;
            return;
        }
        if self.modal.is_some() || self.ctx_menu.is_some() {
            return;
        }
        self.thumbnails(ui, Rect::new(r.x, r.y + 30.0, r.w, r.h - 30.0), true);
    }

    // ------------------------------------------------------------ timeline
    pub fn timeline_header(&mut self, ui: &mut Ui, r: Rect) {
        let mut x = r.x + 6.0;
        let y = r.y + 3.0;
        if ui.icon_button("tl_zout", Rect::new(x, y, 22.0, 20.0), Icon::ZoomOut, "Zoom the timeline out (Ctrl+wheel)", false) {
            self.ppf = (self.ppf / 1.4).max(0.3);
        }
        x += 24.0;
        if ui.icon_button("tl_zin", Rect::new(x, y, 22.0, 20.0), Icon::ZoomIn, "Zoom the timeline in", false) {
            self.ppf = (self.ppf * 1.4).min(40.0);
        }
        x += 24.0;
        if ui.button("tl_fit", Rect::new(x, y, 40.0, 20.0), "Fit", false) {
            let span = self.total_frames().max(1) as f32;
            self.ppf = ((r.w + 200.0 - 140.0) / span).clamp(0.3, 40.0);
            self.tl_scroll = 0.0;
        }
        x += 46.0;
        if ui.button("tl_import", Rect::new(x, y, 96.0, 20.0), "Import Sound", false) {
            self.run(Cmd::ImportAudio);
        }
        x += 100.0;
        if ui.button("tl_addtrack", Rect::new(x, y, 70.0, 20.0), "+ Track", false) {
            self.run(Cmd::AddTrack);
        }
        x += 80.0;
        if let Some(cid) = self.sel_clip {
            if let Some(c) = self.proj.clip(cid).cloned() {
                let name = ui.fit(&c.name, 12.0, 120.0);
                ui.text(&format!("Clip: {name}"), x, y + 14.0, 12.0, C_TEXT);
                x += ui.measure(&format!("Clip: {name}"), 12.0) + 10.0;
                ui.text("Volume", x, y + 14.0, 12.0, C_DIM);
                x += 46.0;
                let mut v = c.volume * 100.0;
                let before = v;
                if ui.number("tl_vol", Rect::new(x, y, 58.0, 20.0), &mut v, 0.0, 200.0, 5.0, 0) && v != before {
                    if !matches!(self.undo.last(), Some(_)) || ui.inp.pressed[0] || ui.inp.wheel.y != 0.0 || ui.focus_lost {
                        self.checkpoint();
                    }
                    if let Some(cm) = self.proj.clip_mut(cid) {
                        cm.volume = v / 100.0;
                    }
                    self.touch();
                }
                x += 62.0;
                ui.text("%", x, y + 14.0, 12.0, C_DIM);
                x += 16.0;
                let linked = c.linked_panel.is_some();
                if ui.button("tl_link", Rect::new(x, y, 104.0, 20.0), if linked { "Linked to panel" } else { "Link to panel" }, linked) {
                    self.run(Cmd::LinkClip);
                }
                x += 108.0;
                if ui.button("tl_delclip", Rect::new(x, y, 54.0, 20.0), "Delete", false) {
                    self.run(Cmd::DelClip);
                }
            }
        } else {
            ui.text("Drag a panel's right edge to retime it. Drop sound files here.", x, y + 14.0, 12.0, C_DIM);
        }
    }

    pub fn timeline(&mut self, ui: &mut Ui, r: Rect) {
        ui.drawn.insert("timeline");
        let head_w = 96.0;
        let ruler_h = 22.0;
        let scene_h = 16.0;
        let panel_h = 66.0;
        let track_h = 46.0;
        let x0 = r.x + head_w;
        let cw = r.w - head_w;
        let fps = self.proj.fps as f64;
        let total = self.total_frames();
        let inp = ui.inp.clone();
        let content = Rect::new(x0, r.y, cw, r.h);
        // zoom / scroll
        if ui.over(r) && inp.wheel.y != 0.0 && ui.active == 0 {
            if inp.ctrl {
                let f_at = (inp.mouse.x - x0 + self.tl_scroll) / self.ppf;
                self.ppf = (self.ppf * 1.2f32.powf(inp.wheel.y)).clamp(0.3, 40.0);
                self.tl_scroll = f_at * self.ppf - (inp.mouse.x - x0);
            } else if inp.shift {
                self.tl_vscroll -= inp.wheel.y * 30.0;
            } else {
                self.tl_scroll -= inp.wheel.y * 60.0;
            }
        }
        let audio_end_f = (crate::audio::audio_end(&self.proj) * fps) as f32;
        let span = (total as f32).max(audio_end_f) * self.ppf + 200.0;
        self.tl_scroll = self.tl_scroll.clamp(0.0, (span - cw).max(0.0));
        // keep the playhead visible while playing
        if self.playing {
            let px = self.frame as f32 * self.ppf - self.tl_scroll;
            if px > cw - 40.0 || px < 0.0 {
                self.tl_scroll = (self.frame as f32 * self.ppf - 40.0).max(0.0);
            }
        }
        let ppf = self.ppf;
        let scroll = self.tl_scroll;
        let fx = |f: f32| x0 + f * ppf - scroll;
        let to_frame = |x: f32| ((x - x0 + scroll) / ppf).max(0.0);

        // header column
        draw_rectangle(r.x, r.y, head_w, r.h, C_HEADER);
        draw_line(x0, r.y, x0, r.y + r.h, 1.0, C_BORDER);
        ui.text(&timecode(self.frame, self.proj.fps), r.x + 6.0, r.y + 16.0, 12.0, C_YELLOW);
        ui.text("Scenes", r.x + 6.0, r.y + ruler_h + 12.0, 11.0, C_DIM);
        ui.text("Panels", r.x + 6.0, r.y + ruler_h + scene_h + panel_h / 2.0 + 4.0, 12.0, C_TEXT);

        ui.clip(Some(content));
        // ruler
        draw_rectangle(x0, r.y, cw, ruler_h, Color::new(0.2, 0.2, 0.2, 1.0));
        let step_s = [0.25f64, 0.5, 1.0, 2.0, 5.0, 10.0, 30.0, 60.0].iter().copied().find(|s| (s * fps) as f32 * ppf >= 70.0).unwrap_or(120.0);
        let first = (scroll / ppf / (step_s * fps) as f32).floor() as i64;
        let mut k = first;
        loop {
            let f = (k as f64 * step_s * fps) as f32;
            let x = fx(f);
            if x > x0 + cw {
                break;
            }
            draw_line(x, r.y + 10.0, x, r.y + ruler_h, 1.0, C_DIM);
            let secs = k as f64 * step_s;
            let label = if step_s < 1.0 { format!("{:.2}s", secs) } else if secs >= 60.0 { format!("{}:{:02}", secs as i64 / 60, secs as i64 % 60) } else { format!("{}s", secs as i64) };
            ui.text(&label, x + 3.0, r.y + 11.0, 10.0, C_DIM);
            k += 1;
        }
        if ppf >= 3.0 {
            let f0 = (scroll / ppf) as i64;
            let f1 = ((scroll + cw) / ppf) as i64 + 1;
            for f in f0..f1 {
                let x = fx(f as f32);
                draw_line(x, r.y + 17.0, x, r.y + ruler_h, 1.0, Color::new(0.4, 0.4, 0.4, 1.0));
            }
        }
        // scenes and panels
        let sy = r.y + ruler_h;
        let py = sy + scene_h;
        let mut f = 0u32;
        let refs = self.proj.refs();
        let mut scene_start = 0u32;
        let mut budget = 2u32;
        let mut panel_rects: Vec<(Id, Rect)> = vec![];
        for (i, pr) in refs.iter().enumerate() {
            let p = self.proj.panel_at(*pr).clone();
            let scene = &self.proj.sequences[pr.seq].scenes[pr.scene];
            let last_in_scene = pr.panel + 1 == scene.panels.len();
            if pr.panel == 0 {
                scene_start = f;
            }
            if last_in_scene {
                let sx0 = fx(scene_start as f32);
                let sx1 = fx((f + p.duration) as f32);
                let col = if pr.scene % 2 == 0 { Color::new(0.35, 0.33, 0.22, 1.0) } else { Color::new(0.25, 0.3, 0.36, 1.0) };
                draw_rectangle(sx0, sy + 1.0, sx1 - sx0 - 1.0, scene_h - 2.0, col);
                let name = format!("Scene {}", scene.name);
                let t = ui.fit(&name, 11.0, (sx1 - sx0 - 6.0).max(0.0));
                ui.text(&t, sx0 + 4.0, sy + 12.0, 11.0, C_TEXT);
            }
            let rr = Rect::new(fx(f as f32), py + 2.0, p.duration as f32 * ppf - 1.0, panel_h - 4.0);
            panel_rects.push((p.id, rr));
            if rr.x + rr.w >= x0 && rr.x <= x0 + cw {
                let selected = p.id == self.sel;
                draw_rectangle(rr.x, rr.y, rr.w, rr.h, if selected { Color::new(0.33, 0.33, 0.33, 1.0) } else { Color::new(0.24, 0.24, 0.24, 1.0) });
                let ih = rr.h - 18.0;
                let iw = (ih * self.proj.width as f32 / self.proj.height as f32).min(rr.w - 4.0);
                if iw > 8.0 {
                    if let Some(t) = self.thumb(p.id, &mut budget) {
                        draw_texture_ex(&t, rr.x + 2.0, rr.y + 2.0, WHITE, DrawTextureParams { dest_size: Some(vec2(iw, ih)), source: Some(Rect::new(0.0, 0.0, t.width() * (iw / (ih * self.proj.width as f32 / self.proj.height as f32)).min(1.0), t.height())), ..Default::default() });
                    }
                }
                let lbl = format!("{}  {}", i + 1, short_time(p.duration, self.proj.fps));
                let t = ui.fit(&lbl, 11.0, (rr.w - 6.0).max(0.0));
                ui.text(&t, rr.x + 3.0, rr.y + rr.h - 4.0, 11.0, C_TEXT);
                draw_rectangle_lines(rr.x, rr.y, rr.w, rr.h, if selected { 2.0 } else { 1.0 }, if selected { C_RED } else { C_BORDER });
                // resize handle
                draw_rectangle(rr.x + rr.w - 3.0, rr.y + 4.0, 2.0, rr.h - 8.0, Color::new(0.6, 0.6, 0.6, 0.6));
                // camera keyframes as small diamonds
                for k in &p.camera_keys {
                    let kx = fx((f + k.frame) as f32) + ppf / 2.0;
                    let ky = rr.y + rr.h - 18.0;
                    draw_triangle(vec2(kx, ky - 5.0), vec2(kx + 5.0, ky), vec2(kx - 5.0, ky), C_YELLOW);
                    draw_triangle(vec2(kx, ky + 5.0), vec2(kx + 5.0, ky), vec2(kx - 5.0, ky), C_YELLOW);
                }
                ui.rects.insert(format!("tl_panel_{i}"), rr);
            }
            f += p.duration;
        }
        // end of board marker
        let ex = fx(f as f32);
        draw_line(ex, sy, ex, r.y + r.h, 1.0, C_DIM);
        ui.clip(None);

        // sound tracks
        let ty0 = py + panel_h + 4.0;
        let tracks_area = Rect::new(r.x, ty0, r.w, r.y + r.h - ty0);
        let n_tracks = self.proj.audio_tracks.len();
        let max_v = (n_tracks as f32 * track_h - tracks_area.h).max(0.0);
        self.tl_vscroll = self.tl_vscroll.clamp(0.0, max_v);
        let vs = self.tl_vscroll;
        let mut clip_rects: Vec<(Id, usize, Rect)> = vec![];
        ui.clip(Some(tracks_area));
        for ti in 0..n_tracks {
            let y = ty0 + ti as f32 * track_h - vs;
            let t = self.proj.audio_tracks[ti].clone();
            draw_rectangle(r.x, y, head_w, track_h - 2.0, Color::new(0.23, 0.23, 0.23, 1.0));
            ui.text(&t.name, r.x + 8.0, y + 18.0, 12.0, C_TEXT);
            if ui.icon_button(&format!("tl_mute_{}", t.id), Rect::new(r.x + 60.0, y + 6.0, 24.0, 20.0), if t.muted { Icon::Mute } else { Icon::Sound }, "Mute / unmute track", t.muted) {
                self.checkpoint();
                self.proj.audio_tracks[ti].muted = !t.muted;
                self.touch();
            }
            draw_rectangle(x0, y, cw, track_h - 2.0, Color::new(0.19, 0.19, 0.19, 1.0));
            ui.clip(Some(Rect::new(x0, ty0, cw, tracks_area.h)));
            for c in &t.clips {
                let cx = fx((c.start * fps) as f32);
                let cwid = (c.length() * fps) as f32 * ppf;
                let cr = Rect::new(cx, y + 2.0, cwid.max(2.0), track_h - 6.0);
                clip_rects.push((c.id, ti, cr));
                if cr.x + cr.w < x0 || cr.x > x0 + cw {
                    continue;
                }
                let sel = self.sel_clip == Some(c.id);
                draw_rectangle(cr.x, cr.y, cr.w, cr.h, if t.muted { Color::new(0.25, 0.3, 0.28, 1.0) } else { Color::new(0.17, 0.42, 0.36, 1.0) });
                // waveform
                let vol = c.volume;
                if let Some(pk) = self.peaks_for(c.source).cloned() {
                    let mid = cr.y + cr.h / 2.0;
                    let x_start = cr.x.max(x0);
                    let x_end = (cr.x + cr.w).min(x0 + cw);
                    let mut xx = x_start;
                    while xx < x_end {
                        let t_in = c.trim_in + ((xx - cr.x) / ppf) as f64 / fps;
                        let bi = (t_in * 100.0) as usize;
                        let a = pk.get(bi).copied().unwrap_or(0.0) * vol;
                        let hh = (a * (cr.h / 2.0 - 2.0)).min(cr.h / 2.0 - 1.0);
                        draw_line(xx, mid - hh, xx, mid + hh, 1.0, Color::new(0.55, 0.85, 0.75, 0.9));
                        xx += 2.0;
                    }
                }
                // volume line (1.0 sits in the middle, 2.0 at the top)
                let vy = cr.y + cr.h - (vol / 2.0) * cr.h;
                draw_line(cr.x, vy, cr.x + cr.w, vy, 1.5, C_YELLOW);
                let label = format!("{}{}", if c.linked_panel.is_some() { "[linked] " } else { "" }, c.name);
                let lt = ui.fit(&label, 11.0, (cr.w - 6.0).max(0.0));
                ui.text(&lt, cr.x + 4.0, cr.y + 12.0, 11.0, WHITE);
                draw_rectangle_lines(cr.x, cr.y, cr.w, cr.h, if sel { 2.0 } else { 1.0 }, if sel { WHITE } else { C_BORDER });
                let ci = clip_rects.len() - 1;
                ui.rects.insert(format!("tl_clip_{ci}"), cr);
            }
            ui.clip(Some(tracks_area));
        }
        ui.clip(None);
        // playhead
        let phx = fx(self.frame as f32);
        if phx >= x0 && phx <= x0 + cw {
            draw_line(phx, r.y, phx, r.y + r.h, 1.5, C_RED);
            draw_triangle(vec2(phx - 6.0, r.y), vec2(phx + 6.0, r.y), vec2(phx, r.y + 9.0), C_RED);
        }

        // ---- interaction
        let tid = hid("timeline");
        let over_content = ui.over(content) && (ui.active == 0 || ui.active == tid);
        if over_content && ui.active == 0 {
            // hover cursors
            for (_, rr) in &panel_rects {
                if (inp.mouse.x - (rr.x + rr.w)).abs() < 5.0 && inp.mouse.y >= rr.y && inp.mouse.y <= rr.y + rr.h {
                    ui.want_cursor = miniquad::CursorIcon::EWResize;
                }
            }
        }
        if over_content && inp.pressed[0] && ui.active == 0 {
            ui.active = tid;
            ui.inp.pressed[0] = false;
            let m = inp.mouse;
            if m.y < sy + scene_h {
                self.tl_drag = Some(TlDrag::Scrub);
            } else if m.y < py + panel_h {
                let mut hit = None;
                for (id, rr) in &panel_rects {
                    if (m.x - (rr.x + rr.w)).abs() < 5.0 && m.y >= rr.y {
                        hit = Some((*id, true));
                        break;
                    }
                }
                if hit.is_none() {
                    for (id, rr) in &panel_rects {
                        if rr.contains(m) {
                            hit = Some((*id, false));
                        }
                    }
                }
                match hit {
                    Some((id, true)) => {
                        self.checkpoint();
                        let d = self.proj.panel(id).unwrap().duration;
                        self.tl_drag = Some(TlDrag::Resize { panel: id, dur0: d, x0: m.x });
                    }
                    Some((id, false)) => {
                        if self.playing {
                            self.pause();
                        }
                        self.select_panel(id);
                        self.tl_drag = Some(TlDrag::MovePanel { panel: id, x0: m.x, moved: false });
                    }
                    None => self.tl_drag = Some(TlDrag::Scrub),
                }
            } else {
                let mut hit = None;
                for (cid, _, cr) in &clip_rects {
                    if cr.contains(m) && m.y >= ty0 {
                        hit = Some((*cid, *cr));
                    }
                }
                if let Some((cid, cr)) = hit {
                    self.sel_clip = Some(cid);
                    let c = self.proj.clip(cid).unwrap().clone();
                    let vy = cr.y + cr.h - (c.volume / 2.0) * cr.h;
                    let kind = if (m.x - cr.x).abs() < 6.0 {
                        ClipDrag::TrimIn
                    } else if (m.x - (cr.x + cr.w)).abs() < 6.0 {
                        ClipDrag::TrimOut
                    } else if (m.y - vy).abs() < 4.0 {
                        ClipDrag::Volume
                    } else {
                        ClipDrag::Move
                    };
                    self.checkpoint();
                    self.tl_drag = Some(TlDrag::Clip { clip: cid, kind, x0: m.x, start0: c.start, in0: c.trim_in, out0: c.trim_out, vol0: c.volume, y0: m.y });
                } else {
                    self.sel_clip = None;
                    self.tl_drag = Some(TlDrag::Scrub);
                }
            }
        }
        if ui.active == tid {
            let m = inp.mouse;
            match self.tl_drag {
                Some(TlDrag::Scrub) => {
                    let f = to_frame(m.x).floor() as u32;
                    self.scrub_to(f);
                }
                Some(TlDrag::Resize { panel, dur0, x0: sx }) => {
                    let d = ((m.x - sx) / ppf).round() as i32;
                    let nd = (dur0 as i32 + d).max(1) as u32;
                    if let Some(p) = self.proj.panel_mut(panel) {
                        if p.duration != nd {
                            p.duration = nd;
                            self.proj.update_linked_clips();
                            self.dirty = true;
                            self.changed_at = get_time();
                        }
                    }
                    ui.want_cursor = miniquad::CursorIcon::EWResize;
                }
                Some(TlDrag::MovePanel { panel, x0: sx, moved }) => {
                    let mv = moved || (m.x - sx).abs() > 6.0;
                    self.tl_drag = Some(TlDrag::MovePanel { panel, x0: sx, moved: mv });
                    if mv {
                        let target = panel_rects.iter().filter(|(id, _)| *id != panel).filter(|(_, rr)| rr.x + rr.w / 2.0 < m.x).count();
                        let others: Vec<&(Id, Rect)> = panel_rects.iter().filter(|(id, _)| *id != panel).collect();
                        let mx = if target < others.len() { others[target].1.x } else { others.last().map(|o| o.1.x + o.1.w).unwrap_or(x0) };
                        draw_rectangle(mx - 1.5, py, 3.0, panel_h, C_ACCENT_HI);
                        if !inp.down[0] {
                            let from = self.proj.flat_index(panel);
                            if from != target {
                                self.checkpoint();
                                self.proj.move_panel(panel, target);
                                self.frame = self.proj.panel_start(panel);
                                self.touch();
                            }
                        }
                    }
                }
                Some(TlDrag::Clip { clip, kind, x0: sx, start0, in0, out0, vol0, y0 }) => {
                    let dt = ((m.x - sx) / ppf) as f64 / fps;
                    let snap = |t: f64| if inp.alt { t } else { (t * fps).round() / fps };
                    let src_len = self.proj.clip(clip).and_then(|c| self.proj.source(c.source)).map(|s| s.seconds()).unwrap_or(0.0);
                    // which track is under the mouse
                    let target_track = (((m.y - ty0 + vs) / track_h).floor().max(0.0) as usize).min(n_tracks.saturating_sub(1));
                    if let Some(c) = self.proj.clip_mut(clip) {
                        match kind {
                            ClipDrag::Move => {
                                c.start = snap((start0 + dt).max(0.0));
                                if let Some(pid) = c.linked_panel {
                                    let _ = pid;
                                }
                            }
                            ClipDrag::TrimIn => {
                                let ni = snap((in0 + dt).clamp(0.0, out0 - 1.0 / fps));
                                c.trim_in = ni;
                                c.start = (start0 + (ni - in0)).max(0.0);
                            }
                            ClipDrag::TrimOut => {
                                c.trim_out = snap((out0 + dt).clamp(in0 + 1.0 / fps, src_len));
                            }
                            ClipDrag::Volume => {
                                let h = track_h - 6.0;
                                c.volume = (vol0 + (y0 - m.y) / h * 2.0).clamp(0.0, 2.0);
                            }
                        }
                    }
                    if kind == ClipDrag::Move {
                        // keep a linked clip's offset in step with where it was dropped
                        let fps_u = self.proj.fps;
                        let start = self.proj.clip(clip).map(|c| c.start).unwrap_or(0.0);
                        let linked = self.proj.clip(clip).and_then(|c| c.linked_panel);
                        if linked.is_some() {
                            let (pid, ps) = self.proj.panel_at_frame((start * fps).floor() as u32);
                            if let Some(c) = self.proj.clip_mut(clip) {
                                c.linked_panel = Some(pid);
                                c.link_offset = start - ps as f64 / fps_u as f64;
                            }
                        }
                        let cur_track = self.proj.audio_tracks.iter().position(|t| t.clips.iter().any(|c| c.id == clip));
                        if let Some(ct) = cur_track {
                            if ct != target_track && target_track < n_tracks {
                                let pos = self.proj.audio_tracks[ct].clips.iter().position(|c| c.id == clip).unwrap();
                                let c = self.proj.audio_tracks[ct].clips.remove(pos);
                                self.proj.audio_tracks[target_track].clips.push(c);
                            }
                        }
                    }
                    self.dirty = true;
                    self.changed_at = get_time();
                }
                None => {}
            }
            if !inp.down[0] {
                if matches!(self.tl_drag, Some(TlDrag::Resize { .. }) | Some(TlDrag::Clip { .. })) {
                    self.touch();
                }
                self.tl_drag = None;
            }
        }
    }
}
