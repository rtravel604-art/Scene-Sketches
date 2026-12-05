//! Right-hand side: Panel (timing + captions), Storyboard outline, Tool Properties; dialogs.

use crate::app::*;
use crate::commands::Cmd;
use crate::model::*;
use crate::panels::header;
use crate::ui::*;
use macroquad::prelude::*;

impl App {
    pub fn right_panel(&mut self, ui: &mut Ui, r: Rect) {
        draw_rectangle(r.x, r.y, r.w, r.h, C_PANEL);
        draw_line(r.x, r.y, r.x, r.y + r.h, 2.0, C_BORDER);
        let tabs = [(RightTab::Panel, "Panel"), (RightTab::Storyboard, "Storyboard"), (RightTab::Tool, "Tool Properties"), (RightTab::Colour, "Colour")];
        draw_rectangle(r.x, r.y, r.w, 26.0, C_HEADER);
        let mut x = r.x + 4.0;
        for (t, name) in tabs {
            let w = ui.measure(name, 12.0) + 18.0;
            let tr = Rect::new(x, r.y + 3.0, w, 23.0);
            let on = self.right_tab == t;
            draw_rectangle(tr.x, tr.y, tr.w, tr.h, if on { C_PANEL } else { Color::new(0.25, 0.25, 0.25, 1.0) });
            draw_rectangle_lines(tr.x, tr.y, tr.w, tr.h + 1.0, 1.0, C_BORDER);
            ui.label_center(name, tr, 12.0, if on { WHITE } else { C_DIM });
            let key = format!("tab_{name}");
            ui.rects.insert(key.clone(), tr);
            if ui.clicked(hid(&key), tr) {
                self.right_tab = t;
            }
            x += w + 2.0;
        }
        let body = Rect::new(r.x + 8.0, r.y + 34.0, r.w - 16.0, r.h - 42.0);
        match self.right_tab {
            RightTab::Panel => self.panel_tab(ui, body),
            RightTab::Storyboard => self.storyboard_tab(ui, body),
            RightTab::Tool => self.tool_tab(ui, body),
            RightTab::Colour => self.colour_tab(ui, body),
        }
    }

    pub fn panel_tab(&mut self, ui: &mut Ui, r: Rect) {
        ui.drawn.insert("panel_props");
        let refs = self.proj.refs();
        let pr = self.proj.find(self.sel).unwrap_or(refs[0]);
        let scene_count = self.proj.sequences[pr.seq].scenes[pr.scene].panels.len();
        let lw = 64.0;
        let mut y = r.y;
        let ts = format!("{}:", self.term_scene());
        ui.text(&ts, r.x, y + 15.0, 12.0, C_DIM);
        let mut sname = self.proj.sequences[pr.seq].scenes[pr.scene].name.clone();
        let (changed, _) = ui.text_line("pp_scene", Rect::new(r.x + lw, y, r.w - lw, 22.0), &mut sname);
        if ui.focus_started && ui.focus == hid("pp_scene") {
            self.checkpoint();
        }
        if changed {
            self.proj.sequences[pr.seq].scenes[pr.scene].name = sname;
            self.dirty = true;
        }
        y += 28.0;
        ui.text("Panel:", r.x, y + 15.0, 12.0, C_DIM);
        draw_rectangle(r.x + lw, y, 80.0, 22.0, C_FIELD);
        draw_rectangle_lines(r.x + lw, y, 80.0, 22.0, 1.0, C_BORDER);
        ui.text(&format!("{}", pr.panel + 1), r.x + lw + 6.0, y + 15.5, 13.0, C_TEXT);
        ui.text(&format!("/{}", scene_count), r.x + lw + 86.0, y + 15.5, 13.0, C_DIM);
        let seq = &self.proj.sequences[pr.seq];
        let seq_label = if seq.act.is_empty() { seq.name.clone() } else { format!("{} - {}", seq.act, seq.name) };
        let sl = ui.fit(&seq_label, 12.0, r.w - lw - 130.0);
        ui.text(&sl, r.x + lw + 120.0, y + 15.5, 12.0, C_DIM);
        y += 28.0;
        ui.text("Duration:", r.x, y + 15.0, 12.0, C_DIM);
        let fps = self.proj.fps;
        let dur = self.panel().duration;
        if ui.focus != hid("pp_duration") {
            self.dur_edit = timecode(dur, fps);
        }
        let dr = Rect::new(r.x + lw, y, 110.0, 22.0);
        let mut text = self.dur_edit.clone();
        let (_, done) = ui.text_line("pp_duration", dr, &mut text);
        self.dur_edit = text;
        if done {
            if let Some(f) = parse_duration(&self.dur_edit, fps) {
                if f != dur {
                    self.set_duration(self.sel, f);
                }
            }
        }
        let mut step = 0i32;
        if ui.icon_button("pp_dur_minus", Rect::new(dr.x + dr.w + 4.0, y, 22.0, 22.0), Icon::Minus, "One frame shorter", false) {
            step = -1;
        }
        if ui.icon_button("pp_dur_plus", Rect::new(dr.x + dr.w + 28.0, y, 22.0, 22.0), Icon::Plus, "One frame longer", false) {
            step = 1;
        }
        if step != 0 {
            let nd = (dur as i32 + step).max(1) as u32;
            self.set_duration(self.sel, nd);
        }
        let dur = self.panel().duration;
        ui.text(&format!("({} frames)", dur), dr.x + dr.w + 58.0, y + 15.5, 12.0, C_DIM);
        y += 30.0;
        if !self.prefs.on(crate::prefs::Pref::CompactInfo) {
            let mut x = r.x + lw;
            for (label, secs) in [("1s", 1.0f32), ("2s", 2.0), ("3s", 3.0), ("5s", 5.0)] {
                if ui.button(&format!("pp_quick_{label}"), Rect::new(x, y, 34.0, 20.0), label, false) {
                    self.set_duration(self.sel, (secs * fps as f32) as u32);
                }
                x += 38.0;
            }
            y += 28.0;
        }
        draw_line(r.x, y, r.x + r.w, y, 1.0, C_BORDER);
        y += 6.0;
        let mut cmd = None;
        let mut x = r.x;
        for (key, icon, tip, c) in [
            ("pp_first", Icon::First, "First panel", Cmd::FirstPanel),
            ("pp_prev", Icon::Prev, "Previous panel", Cmd::PrevPanel),
            ("pp_play", if self.playing { Icon::Pause } else { Icon::Play }, "Play / pause", Cmd::Play),
            ("pp_stop", Icon::Stop, "Stop", Cmd::Stop),
            ("pp_next", Icon::Next, "Next panel", Cmd::NextPanel),
            ("pp_last", Icon::Last, "Last panel", Cmd::LastPanel),
        ] {
            if ui.icon_button_col(key, Rect::new(x, y, 30.0, 26.0), icon, tip, c == Cmd::Play && self.playing, C_BLUE) {
                cmd = Some(c);
            }
            x += 32.0;
        }
        ui.text(&timecode(self.frame, fps), x + 10.0, y + 18.0, 13.0, C_TEXT);
        if let Some(c) = cmd {
            self.run(c);
        }
        y += 30.0;
        if !self.prefs.on(crate::prefs::Pref::CompactInfo) {
            let si_arrow = if self.sel_info_open { "v Selection Information" } else { "> Selection Information" };
            if ui.button("pp_sel_info", Rect::new(r.x, y, r.w, 18.0), si_arrow, false) {
                self.sel_info_open = !self.sel_info_open;
            }
            y += 20.0;
            if self.sel_info_open {
                let start_f = self.proj.panel_start(self.sel);
                let out_f = start_f + dur.saturating_sub(1);
                draw_rectangle(r.x, y, r.w, 54.0, Color::new(0.18, 0.18, 0.20, 1.0));
                draw_rectangle_lines(r.x, y, r.w, 54.0, 1.0, C_BORDER);
                ui.text(&format!("In:       {}   (frame #{start_f})", timecode(start_f, fps)), r.x + 8.0, y + 15.0, 11.5, C_TEXT);
                ui.text(&format!("Out:      {}   (frame #{out_f})", timecode(out_f, fps)), r.x + 8.0, y + 31.0, 11.5, C_TEXT);
                ui.text(&format!("Duration: {}   ({dur} frames)", timecode(dur, fps)), r.x + 8.0, y + 47.0, 11.5, C_TEXT);
                y += 58.0;
            }
        }
        ui.drawn.insert("captions");
        let avail = (r.y + r.h - y).max(160.0);
        let each = avail / 4.0;
        let titles = ["Dialogue", "Action Notes", "Slugging", "Notes"];
        let keys = ["cap_dialogue", "cap_action", "cap_slugging", "cap_notes"];
        let placeholders = ["What the characters say", "What happens in the panel", "Timing, scene and camera notes", "Anything else for the team"];
        let hl = self.search.clone();
        for i in 0..4 {
            let sy = y + i as f32 * each;
            header(ui, Rect::new(r.x, sy, r.w, 20.0), titles[i]);
            let ar = Rect::new(r.x, sy + 22.0, r.w, each - 28.0);
            let p = self.panel();
            let mut s = match i {
                0 => p.dialogue.clone(),
                1 => p.action.clone(),
                2 => p.slugging.clone(),
                _ => p.notes.clone(),
            };
            let changed = ui.text_area(keys[i], ar, &mut s, placeholders[i], &hl);
            if ui.focus_started && ui.focus == hid(keys[i]) {
                self.checkpoint();
            }
            if changed {
                let p = self.panel_mut();
                match i {
                    0 => p.dialogue = s,
                    1 => p.action = s,
                    2 => p.slugging = s,
                    _ => p.notes = s,
                }
                self.dirty = true;
                self.changed_at = get_time();
            }
        }
    }

    pub fn set_duration(&mut self, id: Id, frames: u32) {
        self.checkpoint();
        if let Some(p) = self.proj.panel_mut(id) {
            p.duration = frames.clamp(1, 24 * 60 * 60);
        }
        self.touch();
    }

    pub fn storyboard_tab(&mut self, ui: &mut Ui, r: Rect) {
        let mut y = r.y;
        ui.text("Project:", r.x, y + 15.0, 12.0, C_DIM);
        let mut name = self.proj.name.clone();
        let (ch, _) = ui.text_line("sb_name", Rect::new(r.x + 70.0, y, r.w - 70.0, 22.0), &mut name);
        if ui.focus_started && ui.focus == hid("sb_name") {
            self.checkpoint();
        }
        if ch {
            // project names are limited to 30 characters unless the preference lifts it
            let limited = !self.prefs.on(crate::prefs::Pref::NoNameLimit);
            if limited && name.chars().count() > 30 {
                name = name.chars().take(30).collect();
                self.say("Project names are limited to 30 characters (Preferences > Project Settings)");
            }
            self.proj.name = name;
            self.dirty = true;
        }
        y += 28.0;
        ui.text(&format!("Frame size: {} x {}", self.proj.width, self.proj.height), r.x, y + 14.0, 12.0, C_TEXT);
        y += 22.0;
        ui.text("Frame rate:", r.x, y + 14.0, 12.0, C_DIM);
        let mut x = r.x + 74.0;
        for f in [12u32, 24, 25, 30] {
            if ui.button(&format!("sb_fps_{f}"), Rect::new(x, y, 40.0, 20.0), &f.to_string(), self.proj.fps == f) && self.proj.fps != f {
                self.change_fps(f);
            }
            x += 44.0;
        }
        y += 28.0;
        let tf = self.proj.total_frames();
        let trans_cnt: usize = self.proj.panels().iter().filter(|p| p.transition.is_some()).count();
        let summary = format!("{} seq, {} scenes, {} panels, {} trans, {}", self.proj.sequences.len(), self.proj.scene_count(), self.proj.panel_count(), trans_cnt, timecode(tf, self.proj.fps));
        ui.text(&summary, r.x, y + 14.0, 11.5, C_TEXT);
        y += 26.0;
        let mut cmd = None;
        let bw = (r.w - 8.0) / 3.0;
        let rows = [
            [("New Scene", Cmd::NewScene), ("Scene Starts Here", Cmd::SplitScene), ("Join Scene", Cmd::JoinScene)],
            [("Scene Earlier", Cmd::SceneEarlier), ("Scene Later", Cmd::SceneLater), ("Duplicate Scene", Cmd::DupScene)],
            [("Sequence Starts Here", Cmd::SplitSequence), ("Join Sequence", Cmd::JoinSequence), ("Renumber Scenes", Cmd::Renumber)],
        ];
        for row in rows {
            let mut x = r.x;
            for (label, c) in row {
                if ui.button(&format!("sb_{label}"), Rect::new(x, y, bw, 22.0), label, false) {
                    cmd = Some(c);
                }
                x += bw + 4.0;
            }
            y += 26.0;
        }
        y += 4.0;
        draw_line(r.x, y, r.x + r.w, y, 1.0, C_BORDER);
        y += 6.0;
        let list = Rect::new(r.x, y, r.w, r.y + r.h - y);
        let sid = hid("sb_scroll");
        let mut scroll = *ui.scroll.get(&sid).unwrap_or(&0.0);
        if ui.over(list) && ui.inp.wheel.y != 0.0 {
            scroll -= ui.inp.wheel.y * 30.0;
        }
        let rows_n: usize = self.proj.sequences.iter().map(|s| 1 + s.scenes.len()).sum();
        scroll = scroll.clamp(0.0, (rows_n as f32 * 26.0 + 40.0 - list.h).max(0.0));
        ui.scroll.insert(sid, scroll);
        ui.clip(Some(list));
        let mut yy = list.y - scroll;
        let cur = self.proj.find(self.sel);
        let mut select = None;
        let fps = self.proj.fps;
        for si in 0..self.proj.sequences.len() {
            let seq_id = self.proj.sequences[si].id;
            draw_rectangle(list.x, yy, list.w, 24.0, C_HEADER);
            ui.text("Act", list.x + 4.0, yy + 16.0, 11.0, C_DIM);
            let mut act = self.proj.sequences[si].act.clone();
            let ak = format!("sb_act_{seq_id}");
            let (c1, _) = ui.text_line(&ak, Rect::new(list.x + 28.0, yy + 2.0, 90.0, 20.0), &mut act);
            if ui.focus_started && ui.focus == hid(&ak) {
                self.checkpoint();
            }
            if c1 {
                self.proj.sequences[si].act = act;
                self.dirty = true;
            }
            let mut sname = self.proj.sequences[si].name.clone();
            let sk = format!("sb_seq_{seq_id}");
            let (c2, _) = ui.text_line(&sk, Rect::new(list.x + 124.0, yy + 2.0, list.w - 128.0, 20.0), &mut sname);
            if ui.focus_started && ui.focus == hid(&sk) {
                self.checkpoint();
            }
            if c2 {
                self.proj.sequences[si].name = sname;
                self.dirty = true;
            }
            yy += 26.0;
            for ci in 0..self.proj.sequences[si].scenes.len() {
                let c = &self.proj.sequences[si].scenes[ci];
                let rr = Rect::new(list.x + 14.0, yy, list.w - 14.0, 24.0);
                let is_cur = cur.map(|p| p.seq == si && p.scene == ci).unwrap_or(false);
                let key = format!("sb_scene_{}", c.id);
                let frames: u32 = c.panels.iter().map(|p| p.duration).sum();
                let label = format!("{} {}   {} panel{}   {}", if self.prefs.get(crate::prefs::Pref::Terminology) >= 0.5 { "Shot" } else { "Scene" }, c.name, c.panels.len(), if c.panels.len() == 1 { "" } else { "s" }, timecode(frames, fps));
                let first = c.panels[0].id;
                let hov = ui.hover(hid(&key), rr);
                draw_rectangle(rr.x, rr.y, rr.w, rr.h - 2.0, if is_cur { C_ACCENT } else if hov { C_HOVER } else { Color::new(0.24, 0.24, 0.24, 1.0) });
                ui.label(&label, Rect::new(rr.x + 6.0, rr.y, rr.w - 8.0, rr.h - 2.0), 12.0, C_TEXT);
                if ui.clicked(hid(&key), rr) {
                    select = Some(first);
                }
                yy += 26.0;
            }
        }
        ui.clip(None);
        if let Some(id) = select {
            if self.playing {
                self.pause();
            }
            self.select_panel(id);
        }
        if let Some(c) = cmd {
            self.run(c);
        }
    }

    /// Change the frame rate, keeping each panel's length in seconds.
    pub fn change_fps(&mut self, f: u32) {
        self.checkpoint();
        let old = self.proj.fps as f64;
        for s in self.proj.sequences.iter_mut() {
            for c in s.scenes.iter_mut() {
                for p in c.panels.iter_mut() {
                    p.duration = ((p.duration as f64 / old) * f as f64).round().max(1.0) as u32;
                }
            }
        }
        self.proj.fps = f;
        self.frame = self.proj.panel_start(self.sel);
        self.touch();
    }

    /// Colour tab: the current swatch (solid or gradient), sliders and the palette.
    pub fn colour_tab(&mut self, ui: &mut Ui, r: Rect) {
        ui.drawn.insert("colour_tab");
        let mut y = r.y;
        // swatch preview + Opacity
        let pr = Rect::new(r.x, y, (r.w - 132.0).max(70.0), 32.0);
        let (c1, c2) = (self.color, self.color2);
        let slices = 48;
        for i in 0..slices {
            let t = i as f32 / (slices - 1) as f32;
            let tt = match self.swatch {
                0 => 0.0,
                1 => t,
                _ => (2.0 * t - 1.0).abs(),
            };
            let c = [0, 1, 2].map(|k| (c1[k] as f32 + (c2[k] as f32 - c1[k] as f32) * tt) as u8);
            let x = pr.x + pr.w * i as f32 / slices as f32;
            draw_rectangle(x, pr.y, pr.w / slices as f32 + 1.0, pr.h, Color::from_rgba(c[0], c[1], c[2], 255));
        }
        draw_rectangle_lines(pr.x, pr.y, pr.w, pr.h, 1.0, C_BORDER);
        ui.rects.insert("sw_preview".into(), pr);
        if ui.clicked(hid("sw_preview"), pr) && ui.inp.double {
            self.open_picker();
        }
        ui.tip(hid("sw_preview"), "Double-click to open the Colour Picker");
        ui.text("Opacity", pr.x + pr.w + 8.0, y + 20.0, 12.0, C_DIM);
        let mut op_pct = (self.props.opacity * 100.0).round();
        if ui.number("col_op", Rect::new(r.x + r.w - 58.0, y + 6.0, 58.0, 20.0), &mut op_pct, 1.0, 100.0, 5.0, 0) {
            self.props.opacity = (op_pct / 100.0).clamp(0.01, 1.0);
        }
        y += 40.0;
        let bw = (r.w - 8.0) / 3.0;
        for (i, (k, name)) in [("sw_solid", "Solid"), ("sw_linear", "Linear Gradient"), ("sw_radial", "Radial Gradient")].iter().enumerate() {
            if ui.button(k, Rect::new(r.x + i as f32 * (bw + 4.0), y, bw, 22.0), name, self.swatch == i as u8) {
                self.swatch = i as u8;
                if i == 0 {
                    self.edit_c2 = false;
                }
            }
        }
        y += 30.0;
        if self.swatch > 0 {
            ui.text("Editing:", r.x, y + 15.0, 12.0, C_DIM);
            for (i, (k, name, c)) in [("sw_start", "Start colour", c1), ("sw_end", "End colour", c2)].iter().enumerate() {
                let rr = Rect::new(r.x + 60.0 + i as f32 * 130.0, y, 124.0, 22.0);
                let on = self.edit_c2 == (i == 1);
                if ui.button(k, rr, "", on) {
                    self.edit_c2 = i == 1;
                }
                draw_rectangle(rr.x + 4.0, rr.y + 4.0, 14.0, 14.0, Color::from_rgba(c[0], c[1], c[2], 255));
                ui.text(name, rr.x + 24.0, rr.y + 15.5, 12.0, C_TEXT);
            }
            y += 30.0;
        }
        let mut col = if self.edit_c2 { self.color2 } else { self.color };
        for (k, name) in ["Red", "Green", "Blue"].iter().enumerate() {
            ui.text(name, r.x, y + 14.0, 12.0, C_DIM);
            let mut v = col[k] as f32;
            if ui.slider(&format!("rgb_{k}"), Rect::new(r.x + 50.0, y, r.w - 112.0, 20.0), &mut v, 0.0, 255.0) {
                col[k] = v.round() as u8;
            }
            let mut v2 = col[k] as f32;
            if ui.number(&format!("rgbn_{k}"), Rect::new(r.x + r.w - 52.0, y, 52.0, 20.0), &mut v2, 0.0, 255.0, 1.0, 0) {
                col[k] = v2 as u8;
            }
            y += 26.0;
        }
        // Hue, Saturation and Value with visual gradient bars behind the sliders
        let (mut hh, mut ss, mut vv) = crate::paintui::rgb_to_hsv(col);
        let mut hsv_changed = false;
        for (k, name) in ["Hue", "Sat", "Value"].iter().enumerate() {
            ui.text(name, r.x, y + 14.0, 12.0, C_DIM);
            let sr = Rect::new(r.x + 50.0, y, r.w - 112.0, 20.0);
            let steps = 24;
            for i in 0..steps {
                let t = i as f32 / (steps - 1) as f32;
                let gc = match k {
                    0 => crate::paintui::hsv_to_rgb(t * 0.999, 1.0, 1.0),
                    1 => crate::paintui::hsv_to_rgb(hh.min(0.9999), t, vv.max(0.25)),
                    _ => crate::paintui::hsv_to_rgb(hh.min(0.9999), ss, t),
                };
                let gx = sr.x + sr.w * i as f32 / steps as f32;
                draw_rectangle(gx, sr.y + 4.0, sr.w / steps as f32 + 1.0, 12.0, Color::from_rgba(gc[0], gc[1], gc[2], 210));
            }
            let (val, max) = match k {
                0 => (&mut hh, 360.0),
                1 => (&mut ss, 100.0),
                _ => (&mut vv, 100.0),
            };
            let mut v = *val * max;
            if ui.slider(&format!("hsv_{k}"), sr, &mut v, 0.0, max) {
                *val = v / max;
                hsv_changed = true;
            }
            let mut v2 = (*val * max).round();
            if ui.number(&format!("hsvn_{k}"), Rect::new(r.x + r.w - 52.0, y, 52.0, 20.0), &mut v2, 0.0, max, 1.0, 0) {
                *val = v2 / max;
                hsv_changed = true;
            }
            y += 26.0;
        }
        if hsv_changed {
            col = crate::paintui::hsv_to_rgb(hh.min(0.9999), ss, vv);
        }
        let hex = format!("#{:02X}{:02X}{:02X}", col[0], col[1], col[2]);
        ui.text(&hex, r.x, y + 15.0, 13.0, C_TEXT);
        if ui.button("sw_picker", Rect::new(r.x + 76.0, y, 104.0, 22.0), "Colour Picker...", false) {
            self.open_picker();
        }
        if ui.button("pal_del", Rect::new(r.x + r.w - 28.0, y, 24.0, 22.0), "-", false) && self.palette.len() > 1 {
            let idx = self.sel_swatch.min(self.palette.len() - 1);
            self.palette.remove(idx);
            self.sel_swatch = self.sel_swatch.min(self.palette.len() - 1);
        }
        ui.tip(hid("pal_del"), "Remove selected swatch");
        if ui.button("pal_add", Rect::new(r.x + r.w - 56.0, y, 24.0, 22.0), "+", false) && !self.palette.contains(&col) {
            self.palette.push(col);
            self.sel_swatch = self.palette.len() - 1;
        }
        ui.tip(hid("pal_add"), "Add current colour to Swatches");
        y += 32.0;
        ui.text_bold("Swatches", r.x, y + 14.0, 13.0, C_TEXT);
        y += 22.0;
        let sw = 28.0;
        let per_row = ((r.w + 4.0) / (sw + 4.0)).floor().max(1.0) as usize;
        for (i, c) in self.palette.clone().iter().enumerate() {
            let x = r.x + (i % per_row) as f32 * (sw + 4.0);
            let yy = y + (i / per_row) as f32 * (sw + 4.0);
            let rr = Rect::new(x, yy, sw, sw);
            draw_rectangle(rr.x, rr.y, rr.w, rr.h, Color::from_rgba(c[0], c[1], c[2], 255));
            let on = *c == col;
            draw_rectangle_lines(rr.x, rr.y, rr.w, rr.h, if on { 3.0 } else { 1.0 }, if on { WHITE } else { C_BORDER });
            ui.rects.insert(format!("pal_{i}"), rr);
            if ui.clicked(hid(&format!("pal_{i}")), rr) {
                col = *c;
                self.sel_swatch = i;
            }
        }
        if self.edit_c2 {
            self.color2 = col;
        } else {
            self.color = col;
        }
        y += self.palette.len().div_ceil(per_row) as f32 * (sw + 4.0) + 10.0;
        let tip = "Paint tools use this swatch. Gradients painted on vector layers can be moved later with Edit Gradient/Texture.";
        let lines = ui.wrap_lines(tip, r.w, 12.0);
        for (a, b) in lines {
            if y + 16.0 > r.y + r.h {
                break;
            }
            ui.text(&tip[a..b], r.x, y + 12.0, 12.0, C_DIM);
            y += 16.0;
        }
    }

    pub fn panel_matches(&self, id: Id) -> bool {
        let q = self.search.trim().to_lowercase();
        if q.is_empty() {
            return false;
        }
        let Some(p) = self.proj.panel(id) else { return false };
        [&p.dialogue, &p.action, &p.slugging, &p.notes].iter().enumerate().any(|(i, t)| self.search_fields[i] && t.to_lowercase().contains(&q))
    }

    pub fn modal_overlay(&mut self, ui: &mut Ui) {
        if self.modal.is_none() {
            return;
        }
        let (sw, sh) = (screen_width(), screen_height());
        ui.overlay.push(Rect::new(0.0, 0.0, sw, sh));
        draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.0, 0.0, 0.0, 0.45));
        let w = 560.0f32.min(sw - 40.0);
        let mut next: Option<Option<Modal>> = None;
        let mut run_cmd = None;
        match self.modal.as_ref().unwrap() {
            Modal::Message { title, text } => {
                let text = text.clone();
                let title = title.clone();
                let ls = ui.wrap_lines(&text, w - 40.0, 13.0);
                let h = 100.0 + ls.len() as f32 * 18.0;
                let r = Rect::new((sw - w) / 2.0, (sh - h) / 2.0, w, h);
                draw_rectangle(r.x, r.y, r.w, r.h, C_PANEL);
                draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.0, C_BORDER);
                ui.text_bold(&title, r.x + 20.0, r.y + 30.0, 15.0, WHITE);
                for (i, (a, b)) in ls.iter().enumerate() {
                    ui.text(&text[*a..*b], r.x + 20.0, r.y + 56.0 + i as f32 * 18.0, 13.0, C_TEXT);
                }
                if ui.button("modal_ok", Rect::new(r.x + r.w - 100.0, r.y + r.h - 36.0, 80.0, 24.0), "OK", true) || ui.inp.key(KeyCode::Enter) || ui.inp.key(KeyCode::Escape) {
                    next = Some(None);
                }
            }
            Modal::Confirm { text, then } => {
                let text = text.clone();
                let then = then.clone();
                let h = 130.0;
                let r = Rect::new((sw - w) / 2.0, (sh - h) / 2.0, w, h);
                draw_rectangle(r.x, r.y, r.w, r.h, C_PANEL);
                draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.0, C_BORDER);
                let ls = ui.wrap_lines(&text, w - 40.0, 13.0);
                for (i, (a, b)) in ls.iter().enumerate() {
                    ui.text(&text[*a..*b], r.x + 20.0, r.y + 34.0 + i as f32 * 18.0, 13.0, C_TEXT);
                }
                if ui.button("modal_yes", Rect::new(r.x + r.w - 190.0, r.y + r.h - 36.0, 80.0, 24.0), "Continue", true) {
                    run_cmd = Some(then);
                    next = Some(None);
                }
                if ui.button("modal_no", Rect::new(r.x + r.w - 100.0, r.y + r.h - 36.0, 80.0, 24.0), "Cancel", false) || ui.inp.key(KeyCode::Escape) {
                    next = Some(None);
                }
            }
            Modal::Prompt { title, value } => {
                let title = title.clone();
                let mut value = value.clone();
                let h = 130.0;
                let r = Rect::new((sw - w) / 2.0, (sh - h) / 2.0, w, h);
                draw_rectangle(r.x, r.y, r.w, r.h, C_PANEL);
                draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.0, C_BORDER);
                ui.text_bold(&title, r.x + 20.0, r.y + 30.0, 15.0, WHITE);
                if ui.focus != hid("modal_prompt") {
                    ui.focus = hid("modal_prompt");
                    ui.cursor = value.len();
                }
                let (_, done) = ui.text_line("modal_prompt", Rect::new(r.x + 20.0, r.y + 46.0, r.w - 40.0, 24.0), &mut value);
                let renaming = matches!(title.as_str(), "Rename Tab" | "Rename Brush" | "Rename Texture");
                let ok = ui.button("modal_prompt_ok", Rect::new(r.x + r.w - 190.0, r.y + r.h - 36.0, 80.0, 24.0), if renaming { "OK" } else { "Save" }, true);
                let cancel = ui.button("modal_prompt_cancel", Rect::new(r.x + r.w - 100.0, r.y + r.h - 36.0, 80.0, 24.0), "Cancel", false);
                if (ok || done) && !value.trim().is_empty() && !cancel {
                    ui.focus = 0;
                    next = Some(None);
                    let name = value.trim().to_string();
                    self.modal = None;
                    if title == "Rename Brush" && self.tool == Tool::Brush {
                        self.rename_brush_preset(&name);
                    } else if title == "Rename Brush" {
                        self.rename_pencil_preset(&name);
                    } else if title == "Rename Texture" {
                        self.rename_pencil_texture(&name);
                    } else if renaming {
                        if let Some(v) = self.rename_view.take() {
                            self.docking.layout.set_title(v, &name);
                            self.save_layout();
                        }
                    } else {
                        self.save_workspace_as(&name);
                    }
                } else if cancel || ui.inp.key(KeyCode::Escape) {
                    ui.focus = 0;
                    next = Some(None);
                } else if let Some(Modal::Prompt { value: v, .. }) = &mut self.modal {
                    *v = value;
                }
            }
            Modal::Job { label, prog } => {
                let label = label.clone();
                let prog = prog.clone();
                let h = 110.0;
                let r = Rect::new((sw - w) / 2.0, (sh - h) / 2.0, w, h);
                draw_rectangle(r.x, r.y, r.w, r.h, C_PANEL);
                draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.0, C_BORDER);
                ui.text_bold(&label, r.x + 20.0, r.y + 32.0, 15.0, WHITE);
                let f = prog.fraction().clamp(0.0, 1.0);
                draw_rectangle(r.x + 20.0, r.y + 52.0, r.w - 40.0, 14.0, C_FIELD);
                draw_rectangle(r.x + 20.0, r.y + 52.0, (r.w - 40.0) * f, 14.0, C_ACCENT_HI);
                ui.text(&format!("{:.0}%", f * 100.0), r.x + 20.0, r.y + 90.0, 12.0, C_DIM);
                if prog.finished.load(std::sync::atomic::Ordering::SeqCst) {
                    let res = prog.result.lock().unwrap().take();
                    next = Some(Some(match res {
                        Some(Ok(m)) => Modal::Message { title: "Export finished".into(), text: m },
                        Some(Err(e)) => Modal::Message { title: "Export failed".into(), text: e },
                        None => Modal::Message { title: "Export".into(), text: "Done".into() },
                    }));
                }
            }
        }
        if let Some(n) = next {
            self.modal = n;
            ui.inp.pressed[0] = false;
        }
        if let Some(c) = run_cmd {
            self.run(c);
        }
    }
}
