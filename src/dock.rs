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
        // Rendering: Immediate updates every thumbnail at once; Background builds them on a worker thread
        let mode = self.render_mode();
        let unlimited = mode == 1;
        if let Some((k, t)) = self.thumbs.get(&id) {
            // Delay Before Updating Thumbnails: the panel being edited waits until you pause
            let delay = self.prefs.get(crate::prefs::Pref::ThumbDelay) as f64 / 1000.0;
            let waiting = self.sel == id && get_time() - self.changed_at < delay;
            if *k == key || (*budget == 0 && !unlimited) || (self.stroke.is_some() && self.sel == id) || waiting {
                return Some(t.clone());
            }
        }
        if mode == 2 {
            return self.thumb_background(id);
        }
        if *budget == 0 && !unlimited {
            return None;
        }
        *budget = budget.saturating_sub(1);
        let (w, h) = (self.proj.width, self.proj.height);
        // lighter thumbnails with "Use Optimized Drawings"
        let thumb_w: u32 = if self.prefs.on(crate::prefs::Pref::OptimizedDrawings) { 96 } else { THUMB_W };
        let th = (thumb_w * h / w).max(1);
        let comp = raster::composite(p, w, h, Some([255, 255, 255]));
        let small = raster::downscale(&comp, w, h, thumb_w, th);
        let t = Texture2D::from_rgba8(thumb_w as u16, th as u16, &small);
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
    fn card_layout(&self, area: Rect, grid: bool, scroll: f32) -> Vec<(Id, Rect, bool, bool, Id, Id, bool)> {
        let (w, h) = (self.proj.width as f32, self.proj.height as f32);
        let (img_w, card_h) = if grid {
            (200.0, 18.0 + 200.0 * h / w + 24.0)
        } else {
            let ih = (area.h - 18.0 - 24.0 - 26.0).clamp(50.0, 140.0);
            (ih * w / h, 18.0 + ih + 24.0)
        };
        // leave 31 px for card padding + the layer strip (with name, lock and eye)
        let card_w = img_w + 31.0;
        let list_w = (area.w - 24.0).max(card_w + 24.0);
        let mut out = vec![];
        let mut x = area.x + 22.0;
        let mut y = area.y + 8.0;
        let mut last_scene = None;
        let mut last_seq = None;
        for r in self.proj.refs() {
            let seq_id = self.proj.sequences[r.seq].id;
            let scene_id = self.proj.sequences[r.seq].scenes[r.scene].id;
            let collapsed = self.collapsed_scenes.contains(&scene_id);
            if collapsed && r.panel > 0 {
                continue;
            }
            let new_seq = last_seq.is_some() && last_seq != Some(seq_id);
            let new_scene = last_scene.is_some() && last_scene != Some(scene_id);
            if new_seq {
                x += 22.0;
            } else if new_scene {
                x += 20.0;
            }
            if grid && x + card_w > area.x + list_w - 8.0 && x > area.x + 28.0 {
                x = area.x + if new_scene || last_scene.is_none() { 22.0 } else { 10.0 };
                y += card_h + 18.0;
            }
            let rr = if grid { Rect::new(x, y - scroll, card_w, card_h) } else { Rect::new(x - scroll, y, card_w, card_h) };
            out.push((r.id, rr, new_scene || last_scene.is_none(), new_seq, seq_id, scene_id, collapsed));
            x += card_w + 8.0;
            last_scene = Some(scene_id);
            last_seq = Some(seq_id);
        }
        out
    }

    pub fn thumbnails(&mut self, ui: &mut Ui, area: Rect, grid: bool) {
        ui.drawn.insert("thumbnails");
        self.import_ui.th_panel_rects.clear();
        let sid = hid(if grid { "grid_scroll" } else { "th_scroll" });
        let mut scroll = if grid { *ui.scroll.get(&sid).unwrap_or(&0.0) } else { self.th_scroll };
        let cards0 = self.card_layout(area, grid, 0.0);
        let extent = cards0.last().map(|(_, r, ..)| if grid { r.y + r.h - area.y + 20.0 } else { r.x + r.w - area.x + 36.0 }).unwrap_or(0.0);
        let view_len = if grid { area.h } else { (area.w - 24.0).max(40.0) };
        if ui.over(area) && (ui.inp.wheel.y != 0.0 || ui.inp.wheel.x != 0.0) {
            scroll -= (ui.inp.wheel.y + ui.inp.wheel.x) * 60.0;
        }
        // keep the selected panel in view (strip only)
        if !grid && self.th_drag.is_none() {
            let sel_scene = self.proj.find(self.sel).map(|r| self.proj.sequences[r.seq].scenes[r.scene].id);
            let target_card = cards0.iter().find(|(id, ..)| *id == self.sel).or_else(|| sel_scene.and_then(|sc| cards0.iter().find(|(_, _, _, _, _, sid, _)| *sid == sc)));
            if let Some((_, r, ..)) = target_card {
                let left = r.x - area.x;
                if left - scroll < 20.0 {
                    scroll = left - 24.0;
                } else if left + r.w - scroll > view_len {
                    scroll = left + r.w - view_len + 10.0;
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
        let content_area = Rect::new(area.x, area.y, (area.w - 22.0).max(20.0), area.h);
        ui.clip(Some(content_area));

        // sequence bands + New sequence dividers, and scene container boxes with Expand / Collapse buttons
        let mut seq_runs: Vec<(Id, f32, f32, f32, f32, bool)> = vec![];
        let mut scene_runs: Vec<(Id, f32, f32, f32, f32, bool, bool)> = vec![];
        let mut seen_scenes: Vec<Id> = vec![];
        for (_, rr, _, new_seq, seq_id, scene_id, collapsed) in &cards {
            let first_for_scene = !seen_scenes.contains(scene_id);
            if first_for_scene {
                seen_scenes.push(*scene_id);
            }
            if let Some(last) = seq_runs.last_mut().filter(|r| r.0 == *seq_id && (r.2 - rr.y).abs() < 1.0) {
                last.3 = rr.x + rr.w;
                last.4 = last.4.max(rr.y + rr.h);
            } else {
                seq_runs.push((*seq_id, rr.x, rr.y, rr.x + rr.w, rr.y + rr.h, *new_seq));
            }
            if let Some(last) = scene_runs.last_mut().filter(|r| r.0 == *scene_id && (r.2 - rr.y).abs() < 1.0) {
                last.3 = rr.x + rr.w;
                last.4 = last.4.max(rr.y + rr.h);
            } else {
                scene_runs.push((*scene_id, rr.x, rr.y, rr.x + rr.w, rr.y + rr.h, first_for_scene, *collapsed));
            }
        }
        for (_, x0, y0, x1, y1, new_seq) in &seq_runs {
            let sr = Rect::new(x0 - 18.0, y0 - 5.0, (x1 - x0) + 23.0, (y1 - y0) + 10.0);
            if sr.x + sr.w >= content_area.x && sr.x <= content_area.x + content_area.w {
                draw_rectangle(sr.x, sr.y, sr.w, sr.h, Color::new(0.20, 0.27, 0.36, 0.55));
                draw_line(sr.x, sr.y, sr.x + sr.w, sr.y, 1.5, Color::new(0.32, 0.45, 0.62, 0.8));
                draw_line(sr.x, sr.y + sr.h, sr.x + sr.w, sr.y + sr.h, 1.5, Color::new(0.32, 0.45, 0.62, 0.8));
                if *new_seq {
                    draw_line(sr.x - 3.0, sr.y - 1.0, sr.x - 3.0, sr.y + sr.h + 1.0, 2.0, Color::new(0.10, 0.12, 0.15, 1.0));
                }
            }
        }
        let mut toggle_scene: Option<Id> = None;
        for (scene_id, x0, y0, x1, y1, first_for_scene, collapsed) in &scene_runs {
            let sc_r = Rect::new(x0 - 15.0, y0 - 2.0, (x1 - x0) + 18.0, (y1 - y0) + 4.0);
            if sc_r.x + sc_r.w < content_area.x || sc_r.x > content_area.x + content_area.w {
                continue;
            }
            draw_rectangle(sc_r.x, sc_r.y, sc_r.w, sc_r.h, Color::new(0.14, 0.14, 0.15, 0.95));
            draw_rectangle_lines(sc_r.x, sc_r.y, sc_r.w, sc_r.h, 1.0, Color::new(0.30, 0.30, 0.33, 1.0));
            if *first_for_scene {
                let br = Rect::new(sc_r.x + 2.0, sc_r.y + 3.0, 11.0, 11.0);
                let bkey = format!("th_collapse_{scene_id}");
                let bid = hid(&bkey);
                let hov = ui.hover(bid, br);
                draw_rectangle(br.x, br.y, br.w, br.h, if hov { C_HOVER } else { Color::new(0.24, 0.24, 0.26, 1.0) });
                draw_rectangle_lines(br.x, br.y, br.w, br.h, 1.0, Color::new(0.55, 0.55, 0.58, 1.0));
                draw_line(br.x + 2.5, br.y + 5.5, br.x + 8.5, br.y + 5.5, 1.4, WHITE);
                if *collapsed {
                    draw_line(br.x + 5.5, br.y + 2.5, br.x + 5.5, br.y + 8.5, 1.4, WHITE);
                }
                ui.rects.insert(bkey, br);
                ui.tip(bid, if *collapsed { "Expand scene" } else { "Collapse scene" });
                if ui.clicked(bid, br) {
                    toggle_scene = Some(*scene_id);
                }
            }
        }
        if let Some(sc_id) = toggle_scene {
            if let Some(pos) = self.collapsed_scenes.iter().position(|x| *x == sc_id) {
                self.collapsed_scenes.remove(pos);
            } else {
                self.collapsed_scenes.push(sc_id);
            }
        }

        let fps = self.proj.fps;
        let mut budget = 3u32;
        let mut press: Option<(Id, bool)> = None;
        let mut range_pick: Option<Id> = None;
        let mut layer_action: Option<(Id, Id, &str)> = None;
        let dragging = self.th_drag.map(|(_, s)| s.distance(ui.inp.mouse) > 6.0).unwrap_or(false);
        for (i, (id, rr, _, _, _, _, collapsed)) in cards.iter().enumerate() {
            let visible = rr.x + rr.w >= content_area.x && rr.x <= content_area.x + content_area.w && rr.y + rr.h >= content_area.y && rr.y <= content_area.y + content_area.h;
            if !visible {
                continue;
            }
            let r = self.proj.find(*id).unwrap();
            let scene = &self.proj.sequences[r.seq].scenes[r.scene];
            let scene_name = scene.name.clone();
            let n_in_scene = scene.panels.len();
            let p = self.proj.panel(*id).unwrap().clone();
            let dur = p.duration;
            let dialogue = p.dialogue.clone();
            let selected = *id == self.sel;
            let is_dragged = dragging && self.th_drag.map(|d| d.0) == Some(*id);
            if *collapsed && n_in_scene > 1 {
                // stacked card hint behind a collapsed multi-panel scene
                draw_rectangle(rr.x + 3.0, rr.y + 3.0, rr.w, rr.h, Color::new(0.24, 0.24, 0.26, 1.0));
                draw_rectangle_lines(rr.x + 3.0, rr.y + 3.0, rr.w, rr.h, 1.0, C_BORDER);
            }
            draw_rectangle(rr.x, rr.y, rr.w, rr.h, if is_dragged { Color::new(0.3, 0.3, 0.3, 0.5) } else { Color::new(0.2, 0.2, 0.2, 1.0) });
            if selected {
                draw_rectangle_lines(rr.x - 1.0, rr.y - 1.0, rr.w + 2.0, rr.h + 2.0, 3.0, C_RED);
            } else if self.panel_sel.contains(id) {
                // picked together with the current panel (Shift+click)
                draw_rectangle_lines(rr.x - 1.0, rr.y - 1.0, rr.w + 2.0, rr.h + 2.0, 3.0, Color::new(0.98, 0.45, 0.25, 1.0));
            } else if self.panel_matches(*id) {
                draw_rectangle_lines(rr.x - 1.0, rr.y - 1.0, rr.w + 2.0, rr.h + 2.0, 2.0, C_YELLOW);
            } else {
                draw_rectangle_lines(rr.x, rr.y, rr.w, rr.h, 1.0, C_BORDER);
            }
            // drag and drop handle (2x4 dots on top-left of header)
            for row in 0..4 {
                for col in 0..2 {
                    draw_circle(rr.x + 5.0 + col as f32 * 3.0, rr.y + 4.5 + row as f32 * 3.0, 0.9, C_DIM);
                }
            }
            let head = format!("{} ({}/{}) {}", scene_name, r.panel + 1, n_in_scene, short_time(dur, fps));
            ui.label(&head, Rect::new(rr.x + 14.0, rr.y + 1.0, rr.w - 18.0, 16.0), 11.0, C_TEXT);
            let img = Rect::new(rr.x + 3.0, rr.y + 18.0, rr.w - 31.0, rr.h - 18.0 - 24.0);
            draw_rectangle(img.x, img.y, img.w, img.h, WHITE);
            if let Some(t) = self.thumb(*id, &mut budget) {
                draw_texture_ex(&t, img.x, img.y, WHITE, DrawTextureParams { dest_size: Some(vec2(img.w, img.h)), ..Default::default() });
            }
            draw_rectangle_lines(img.x, img.y, img.w, img.h, 1.0, Color::new(0.5, 0.5, 0.5, 1.0));
            // layer strip on the right: layer name, lock/unlock, show/hide
            let sx = img.x + img.w + 2.0;
            let sw = 24.0;
            draw_rectangle(sx, img.y, sw, img.h, Color::new(0.16, 0.16, 0.16, 1.0));
            let order: Vec<usize> = p.display_order().into_iter().map(|(li, _)| li).filter(|li| p.layers[*li].kind != LayerKind::Group).collect();
            let max_slots = ((img.h / 20.0) as usize).max(1);
            let show_n = order.len().min(max_slots);
            let slot_h = if show_n > 0 { img.h / show_n as f32 } else { img.h };
            let mut layer_hit = false;
            for (k, li) in order.iter().take(show_n).enumerate() {
                let l = &p.layers[*li];
                let lr = Rect::new(sx, img.y + k as f32 * slot_h, sw, (slot_h - 1.0).max(4.0));
                let lsel = selected && l.id == self.layer;
                let bg = if lsel { C_ACCENT } else if k % 2 == 0 { Color::new(0.28, 0.25, 0.29, 1.0) } else { Color::new(0.23, 0.23, 0.25, 1.0) };
                draw_rectangle(lr.x, lr.y, lr.w, lr.h, bg);
                draw_rectangle_lines(lr.x, lr.y, lr.w, lr.h, 1.0, Color::new(0.14, 0.14, 0.14, 1.0));
                let mut icons_h = 0.0;
                if lr.h >= 38.0 {
                    icons_h = 26.0;
                    let lock_r = Rect::new(lr.x + 6.0, lr.y + lr.h - 25.0, 12.0, 12.0);
                    let eye_r = Rect::new(lr.x + 6.0, lr.y + lr.h - 13.0, 12.0, 12.0);
                    let lkey = format!("th_lay_lock_{}_{}", *id, l.id);
                    if ui.icon_button_col(&lkey, lock_r, if l.locked { Icon::Lock } else { Icon::Unlock }, "Lock / unlock layer", false, if l.locked { C_YELLOW } else { WHITE }) {
                        layer_action = Some((*id, l.id, "lock"));
                        layer_hit = true;
                    }
                    let ekey = format!("th_lay_eye_{}_{}", *id, l.id);
                    if ui.icon_button_col(&ekey, eye_r, if l.visible { Icon::Eye } else { Icon::EyeOff }, "Show / hide layer", false, if l.visible { WHITE } else { C_DIM }) {
                        layer_action = Some((*id, l.id, "eye"));
                        layer_hit = true;
                    }
                } else if lr.h >= 22.0 {
                    icons_h = 12.0;
                    let lock_r = Rect::new(lr.x + 1.0, lr.y + lr.h - 12.0, 11.0, 11.0);
                    let eye_r = Rect::new(lr.x + 12.0, lr.y + lr.h - 12.0, 11.0, 11.0);
                    let lkey = format!("th_lay_lock_{}_{}", *id, l.id);
                    if ui.icon_button_col(&lkey, lock_r, if l.locked { Icon::Lock } else { Icon::Unlock }, "Lock / unlock layer", false, if l.locked { C_YELLOW } else { WHITE }) {
                        layer_action = Some((*id, l.id, "lock"));
                        layer_hit = true;
                    }
                    let ekey = format!("th_lay_eye_{}_{}", *id, l.id);
                    if ui.icon_button_col(&ekey, eye_r, if l.visible { Icon::Eye } else { Icon::EyeOff }, "Show / hide layer", false, if l.visible { WHITE } else { C_DIM }) {
                        layer_action = Some((*id, l.id, "eye"));
                        layer_hit = true;
                    }
                }
                let name_h = lr.h - icons_h - 4.0;
                if name_h >= 12.0 {
                    let t = ui.fit(&l.name, 10.0, name_h);
                    ui.text_vertical(&t, lr.x + 8.0, lr.y + 3.0, 10.0, if lsel { WHITE } else { C_TEXT });
                }
                let skey = format!("th_lay_{}_{}", *id, l.id);
                ui.rects.insert(skey.clone(), lr);
                if !layer_hit && ui.clicked(hid(&skey), lr) {
                    layer_action = Some((*id, l.id, "select"));
                    layer_hit = true;
                }
            }
            let cap = if dialogue.is_empty() || self.prefs.on(crate::prefs::Pref::CompactInfo) { String::new() } else { format!("\u{201C}{}\u{201D}", dialogue.replace('\n', " ")) };
            ui.label(&cap, Rect::new(rr.x + 5.0, rr.y + rr.h - 22.0, rr.w - 10.0, 20.0), 11.0, C_DIM);
            let key = format!("thumb_{i}");
            ui.rects.insert(key.clone(), *rr);
            self.import_ui.th_panel_rects.push((*id, *rr));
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
            if !layer_hit && ui.clicked(hid(&key), *rr) {
                if ui.inp.shift {
                    range_pick = Some(*id);
                } else {
                    press = Some((*id, ui.inp.double));
                }
            }
        }
        if let Some((pid, lid, what)) = layer_action {
            if self.playing {
                self.pause();
            }
            self.select_panel(pid);
            self.layer = lid;
            if what == "eye" || what == "lock" {
                self.checkpoint();
                if let Some(l) = self.proj.panel_mut(pid).and_then(|p| p.layer_mut(lid)) {
                    if what == "eye" {
                        l.visible = !l.visible;
                    } else {
                        l.locked = !l.locked;
                    }
                }
                self.touch();
            }
        }
        if let Some(id) = range_pick {
            if self.playing {
                self.pause();
            }
            self.select_panel_range(id);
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
                .filter(|(cid, ..)| *cid != id)
                .filter(|(_, r, ..)| if grid { r.y + r.h < m.y || (r.y <= m.y && r.x + r.w / 2.0 < m.x) } else { r.x + r.w / 2.0 < m.x })
                .count();
            if moved {
                // insertion marker
                let others: Vec<&(Id, Rect, bool, bool, Id, Id, bool)> = cards.iter().filter(|(cid, ..)| *cid != id).collect();
                let mx = if target < others.len() { others[target].1.x - 5.0 } else { others.last().map(|c| c.1.x + c.1.w + 4.0).unwrap_or(area.x) };
                let my = if target < others.len() { others[target].1.y } else { others.last().map(|c| c.1.y).unwrap_or(area.y) };
                let ch = cards.first().map(|c| c.1.h).unwrap_or(100.0);
                draw_rectangle(mx - 1.5, my, 3.0, ch, C_ACCENT_HI);
                if let Some(t) = self.thumbs.get(&id).map(|x| x.1.clone()) {
                    draw_texture_ex(&t, m.x - 40.0, m.y - 22.0, Color::new(1.0, 1.0, 1.0, 0.7), DrawTextureParams { dest_size: Some(vec2(80.0, 45.0)), ..Default::default() });
                }
                // auto-scroll near the edges
                if !grid {
                    if m.x < content_area.x + 30.0 {
                        self.th_scroll = (self.th_scroll - 8.0).max(0.0);
                    } else if m.x > content_area.x + content_area.w - 30.0 {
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
                    let others: Vec<Id> = cards.iter().filter(|(cid, ..)| *cid != id).map(|c| c.0).collect();
                    let target_flat = if target < others.len() {
                        let idx = self.proj.flat_index(others[target]);
                        if from < idx { idx - 1 } else { idx }
                    } else {
                        self.proj.panel_count()
                    };
                    if from != target_flat {
                        self.checkpoint();
                        self.proj.move_panel(id, target_flat);
                        self.frame = self.proj.panel_start(id);
                        self.touch();
                        self.say("Moved panel");
                    }
                }
            }
        }
        ui.clip(None);
        // Expand all scenes / Collapse all scenes (top-right)
        let bx = area.x + area.w - 20.0;
        let er = Rect::new(bx, area.y + 4.0, 16.0, 16.0);
        let cr = Rect::new(bx, area.y + 22.0, 16.0, 16.0);
        if ui.button("th_expand_all", er, "+", false) {
            self.collapsed_scenes.clear();
        }
        ui.tip(hid("th_expand_all"), "Expand all scenes");
        if ui.button("th_collapse_all", cr, "-", false) {
            self.collapsed_scenes = self.proj.sequences.iter().flat_map(|s| s.scenes.iter()).map(|c| c.id).collect();
        }
        ui.tip(hid("th_collapse_all"), "Collapse all scenes");
        // scrollbar
        if extent > view_len && !grid {
            let bar_y = area.y + area.h - 8.0;
            draw_rectangle(area.x, bar_y, view_len, 6.0, Color::new(0.2, 0.2, 0.2, 1.0));
            let tw = (view_len / extent * view_len).max(30.0);
            let tx = area.x + scroll / (extent - view_len) * (view_len - tw);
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

    // the timeline is in timeline.rs
}
