//! Camera tool properties: Camera Transform, Keyframes and Static Attributes,
//! plus the Function Editor (camera curves over the panel's frames).

use crate::app::*;
use crate::commands::Cmd;
use crate::model::*;
use crate::ui::*;
use macroquad::prelude::*;

const LABEL_W: f32 = 110.0;

/// The camera values the Function Editor and the fields show.
pub const PARAMS: [&str; 5] = ["Offset X", "Offset Y", "Offset Z", "Rotation", "Focal Length"];

pub fn param_of(k: &CameraKey, i: usize, w: u32, h: u32) -> f32 {
    match i {
        0 => k.x - w as f32 / 2.0,
        1 => h as f32 / 2.0 - k.y,
        2 => k.z(),
        3 => k.rotation.to_degrees(),
        _ => k.focal,
    }
}

pub fn set_param(k: &mut CameraKey, i: usize, v: f32, w: u32, h: u32) {
    match i {
        0 => k.x = w as f32 / 2.0 + v,
        1 => k.y = h as f32 / 2.0 - v,
        2 => k.set_z(v),
        3 => k.rotation = v.to_radians(),
        _ => k.focal = v.clamp(5.0, 300.0),
    }
}

impl App {
    /// The keyframe the Keyframes options work on: the picked one, or the one under the playhead.
    pub fn cam_selected(&self) -> Option<u32> {
        let keys = &self.panel().camera_keys;
        if let Some(f) = self.cam_sel {
            if keys.iter().any(|k| k.frame == f) {
                return Some(f);
            }
        }
        let lf = self.cam_local_frame();
        keys.iter().find(|k| k.frame == lf).map(|k| k.frame)
    }

    /// Change the selected keyframe (or set one at the playhead first).
    pub fn cam_edit(&mut self, f: impl FnOnce(&mut CameraKey, u32, u32)) {
        let (w, h) = (self.proj.width, self.proj.height);
        let frame = match self.cam_selected() {
            Some(fr) => fr,
            None => self.cam_local_frame(),
        };
        let mut k = self.panel().camera_at(frame as f32, w, h);
        k.frame = frame;
        if let Some(existing) = self.panel().camera_keys.iter().find(|x| x.frame == frame) {
            k = *existing;
        }
        f(&mut k, w, h);
        self.panel_mut().set_camera_key(k);
        self.cam_sel = Some(frame);
        self.touch();
    }

    pub fn cam_reset_key(&mut self) {
        let Some(fr) = self.cam_selected() else {
            self.say("Pick a keyframe first");
            return;
        };
        self.checkpoint();
        let (w, h) = (self.proj.width, self.proj.height);
        let mut k = CameraKey::home(w, h);
        k.frame = fr;
        self.panel_mut().set_camera_key(k);
        self.touch();
        self.say(format!("Keyframe at frame {} reset", fr + 1));
    }

    pub fn cam_delete_selected(&mut self) {
        let Some(fr) = self.cam_selected() else {
            self.say("Pick a keyframe first");
            return;
        };
        self.checkpoint();
        self.panel_mut().camera_keys.retain(|k| k.frame != fr);
        self.cam_sel = None;
        self.touch();
        self.say(format!("Keyframe at frame {} deleted", fr + 1));
    }

    /// Align Camera Key with Stage View Position: the key frames what the Stage view shows now.
    pub fn cam_align_with_stage(&mut self) {
        let (w, h) = (self.proj.width as f32, self.proj.height as f32);
        let area = self.stage;
        let fit = ((area.w - 60.0) / w).min((area.h - 60.0) / h).max(0.05);
        let center = self.view.to_canvas(vec2(area.x + area.w / 2.0, area.y + area.h / 2.0));
        let zoom_total = (self.view.zoom / fit).clamp(0.1, 10.0);
        let rot = -self.view.rot;
        self.checkpoint();
        self.cam_edit(|k, _, _| {
            k.x = center.x;
            k.y = center.y;
            // keep the lens; the truck makes up the rest
            k.zoom = (zoom_total * 36.0 / k.focal.max(1.0)).clamp(0.05, 20.0);
            k.rotation = rot;
        });
        self.say("Camera key aligned with the Stage view");
    }

    pub fn cam_go_selected(&mut self) {
        let Some(fr) = self.cam_selected().or(self.cam_sel) else {
            self.say("Pick a keyframe first");
            return;
        };
        let start = self.proj.panel_start(self.sel);
        self.scrub_to(start + fr);
    }

    /// Reset Camera: removes every camera keyframe in the selected scene.
    pub fn cam_reset_scene(&mut self) {
        let Some(r) = self.proj.find(self.sel) else { return };
        let any = self.proj.sequences[r.seq].scenes[r.scene].panels.iter().any(|p| !p.camera_keys.is_empty());
        if !any {
            self.say("This scene's camera is already static");
            return;
        }
        self.checkpoint();
        for p in self.proj.sequences[r.seq].scenes[r.scene].panels.iter_mut() {
            p.camera_keys.clear();
        }
        self.cam_sel = None;
        self.touch();
        self.say("Camera reset for the whole scene");
    }

    fn cp_label(&self, ui: &mut Ui, text: &str, x: f32, y: f32) {
        ui.text(text, x, y + 15.0, 12.0, C_DIM);
    }

    fn cp_section(&self, ui: &mut Ui, title: &str, r: Rect, y: &mut f32) {
        *y += 4.0;
        draw_line(r.x, *y, r.x + r.w, *y, 1.0, C_BORDER);
        ui.text_bold(title, r.x, *y + 17.0, 13.0, WHITE);
        *y += 26.0;
    }

    /// Camera tool options in Tool Properties. Returns where the next section starts.
    pub fn camera_options(&mut self, ui: &mut Ui, r: Rect, y0: f32) -> f32 {
        let mut y = y0;
        let (w, h) = (self.proj.width, self.proj.height);
        let cx = r.x + LABEL_W;
        let mut cmd: Option<Cmd> = None;

        // ---- Camera Transform
        self.cp_section(ui, "Camera Transform", r, &mut y);
        let bw = 30.0;
        let mut x = r.x;
        for (key, icon, tip, c) in [
            ("cp_begin", Icon::CamBegin, "Add Keyframe at Beginning of Current Panel", Cmd::CamKeyBegin),
            ("cp_current", Icon::CamCurrent, "Add Keyframe at Beginning of Current Frame", Cmd::CamKeyCurrent),
            ("cp_end", Icon::CamEnd, "Add Keyframe at End of Current Panel", Cmd::CamKeyEnd),
            ("cp_reset", Icon::Delete, "Reset Camera: delete every keyframe in this scene", Cmd::CamReset),
            ("cp_copy", Icon::CamCopy, "Copy Camera from Selected Panel", Cmd::CamCopy),
            ("cp_paste", Icon::CamPaste, "Paste and Fit Camera on Selected Panel", Cmd::CamPaste),
        ] {
            if ui.icon_button(key, Rect::new(x, y, bw, 26.0), icon, tip, false) {
                cmd = Some(c);
            }
            x += bw + 4.0;
        }
        y += 34.0;
        let p = self.panel().clone();
        self.cp_label(ui, "Ease In (frames)", r.x, y);
        let mut ei = p.camera_ease_in as f32;
        if ui.number("cp_ease_in", Rect::new(cx, y + 2.0, 80.0, 20.0), &mut ei, 0.0, 600.0, 1.0, 0) && ei as u32 != p.camera_ease_in {
            if ui.inp.pressed[0] || ui.inp.wheel.y != 0.0 || ui.focus_lost {
                self.checkpoint();
            }
            self.panel_mut().camera_ease_in = ei.max(0.0) as u32;
            self.touch();
        }
        y += 28.0;
        self.cp_label(ui, "Ease Out (frames)", r.x, y);
        let mut eo = p.camera_ease_out as f32;
        if ui.number("cp_ease_out", Rect::new(cx, y + 2.0, 80.0, 20.0), &mut eo, 0.0, 600.0, 1.0, 0) && eo as u32 != p.camera_ease_out {
            if ui.inp.pressed[0] || ui.inp.wheel.y != 0.0 || ui.focus_lost {
                self.checkpoint();
            }
            self.panel_mut().camera_ease_out = eo.max(0.0) as u32;
            self.touch();
        }
        y += 30.0;

        // ---- Keyframes
        self.cp_section(ui, "Keyframes", r, &mut y);
        let keys = p.camera_keys.clone();
        let sel = self.cam_selected();
        if keys.is_empty() {
            ui.text("No keyframes on this panel yet.", r.x, y + 14.0, 12.0, C_DIM);
            y += 24.0;
        } else {
            let mut kx = r.x;
            for k in &keys {
                let label = format!("{}", k.frame + 1);
                let kw = ui.measure(&label, 12.0) + 20.0;
                if kx + kw > r.x + r.w {
                    kx = r.x;
                    y += 24.0;
                }
                if ui.button(&format!("cp_key_{}", k.frame), Rect::new(kx, y, kw, 20.0), &label, sel == Some(k.frame)) {
                    self.cam_sel = Some(k.frame);
                }
                kx += kw + 3.0;
            }
            y += 26.0;
        }
        let mut x = r.x;
        for (key, label) in [("cp_key_reset", "Reset Keyframe"), ("cp_key_delete", "Delete Keyframe"), ("cp_key_go", "Go to Keyframe")] {
            let bw = ui.measure(label, 12.0) + 16.0;
            if ui.button(key, Rect::new(x, y, bw, 22.0), label, false) {
                match key {
                    "cp_key_reset" => self.cam_reset_key(),
                    "cp_key_delete" => self.cam_delete_selected(),
                    _ => self.cam_go_selected(),
                }
            }
            x += bw + 4.0;
        }
        y += 28.0;
        let mut x = r.x;
        for (key, label) in [("cp_align", "Align Camera Key with Stage View"), ("cp_function", "Function Editor...")] {
            let bw = ui.measure(label, 12.0) + 16.0;
            if ui.button(key, Rect::new(x, y, bw, 22.0), label, false) {
                if key == "cp_align" {
                    self.cam_align_with_stage();
                } else {
                    self.fe_open = true;
                }
            }
            x += bw + 4.0;
        }
        y += 32.0;
        // values of the selected keyframe (or of the camera at the playhead)
        let cam = match self.cam_selected() {
            Some(f) => *keys.iter().find(|k| k.frame == f).unwrap(),
            None => self.current_camera(),
        };
        let editing = if self.cam_selected().is_some() { "selected keyframe" } else { "playhead (editing adds a keyframe)" };
        ui.text(&format!("Values at the {editing}"), r.x, y + 12.0, 11.0, C_DIM);
        y += 20.0;
        let fw = ((r.w - LABEL_W) / 3.0 - 4.0).max(50.0);
        let row = |ui: &mut Ui, this: &mut App, label: &str, idx: &[(usize, bool)], y: &mut f32| {
            this.cp_label(ui, label, r.x, *y);
            for (n, (pi, active)) in idx.iter().enumerate() {
                let fx = cx + n as f32 * (fw + 4.0);
                let fr = Rect::new(fx, *y + 2.0, fw, 20.0);
                if !*active {
                    // a 2D project only rotates around Z
                    draw_rectangle(fr.x, fr.y, fr.w, fr.h, Color::new(0.2, 0.2, 0.2, 1.0));
                    draw_rectangle_lines(fr.x, fr.y, fr.w, fr.h, 1.0, C_BORDER);
                    ui.text("0", fr.x + 5.0, fr.y + 14.5, 12.0, Color::new(0.45, 0.45, 0.45, 1.0));
                    continue;
                }
                let old = param_of(&cam, *pi, w, h);
                let mut v = old;
                let step = match pi {
                    2 => 0.5,
                    3 => 1.0,
                    4 => 1.0,
                    _ => 5.0,
                };
                let dec = if *pi == 2 { 1 } else { 0 };
                if ui.number(&format!("cp_param_{pi}"), fr, &mut v, -10000.0, 10000.0, step, dec) && (v - old).abs() > 1e-4 {
                    if ui.inp.pressed[0] || ui.inp.wheel.y != 0.0 || ui.focus_lost {
                        this.checkpoint();
                    }
                    let pi = *pi;
                    this.cam_edit(|k, w, h| set_param(k, pi, v, w, h));
                }
            }
            *y += 28.0;
        };
        row(ui, self, "Offset X, Y, Z", &[(0, true), (1, true), (2, true)], &mut y);
        row(ui, self, "Focal Length (mm)", &[(4, true)], &mut y);
        row(ui, self, "Rotation X, Y, Z", &[(9, false), (9, false), (3, true)], &mut y);

        // ---- Static Attributes
        self.cp_section(ui, "Static Attributes", r, &mut y);
        let grey = Color::new(0.55, 0.55, 0.55, 1.0);
        self.cp_label(ui, "Pivot", r.x, y);
        ui.text("0, 0, 0  (3D only)", cx, y + 15.0, 12.0, grey);
        y += 22.0;
        self.cp_label(ui, "Near Plane", r.x, y);
        ui.text("0.1  (3D only)", cx, y + 15.0, 12.0, grey);
        y += 22.0;
        self.cp_label(ui, "Far Plane", r.x, y);
        ui.text("1000  (3D only)", cx, y + 15.0, 12.0, grey);
        y += 22.0;
        let scene_frames: u32 = self.proj.find(self.sel).map(|pr| self.proj.sequences[pr.seq].scenes[pr.scene].panels.iter().map(|p| p.duration).sum()).unwrap_or(0);
        self.cp_label(ui, "Scene Duration", r.x, y);
        ui.text(&timecode(scene_frames, self.proj.fps), cx, y + 15.0, 13.0, C_TEXT);
        y += 22.0;
        self.cp_label(ui, "Panel Duration", r.x, y);
        ui.text(&timecode(p.duration, self.proj.fps), cx, y + 15.0, 13.0, C_TEXT);
        y += 26.0;
        if let Some(c) = cmd {
            self.run(c);
        }
        y
    }

    /// Function Editor: each camera value drawn over the panel's frames; drag keyframes to change them.
    pub fn function_editor_overlay(&mut self, ui: &mut Ui) {
        if !self.fe_open {
            return;
        }
        let (sw, sh) = (screen_width(), screen_height());
        ui.overlay.push(Rect::new(0.0, 0.0, sw, sh));
        ui.drawn.insert("function_editor");
        draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.0, 0.0, 0.0, 0.4));
        let win = Rect::new((sw - 760.0) / 2.0, (sh - 470.0) / 2.0, 760.0, 470.0);
        draw_rectangle(win.x, win.y, win.w, win.h, C_PANEL);
        draw_rectangle_lines(win.x, win.y, win.w, win.h, 1.0, C_BORDER);
        draw_rectangle(win.x, win.y, win.w, 26.0, C_HEADER);
        ui.text_bold("Function Editor - Camera", win.x + 10.0, win.y + 18.0, 13.0, WHITE);
        let (w, h) = (self.proj.width, self.proj.height);
        let p = self.panel().clone();
        let dur = p.duration.max(2);
        // parameter list
        for (i, name) in PARAMS.iter().enumerate() {
            let rr = Rect::new(win.x + 10.0, win.y + 40.0 + i as f32 * 28.0, 130.0, 24.0);
            if ui.button(&format!("fe_param_{i}"), rr, name, self.fe_param == i) {
                self.fe_param = i;
            }
        }
        ui.text("Faint lines: the other", win.x + 10.0, win.y + 196.0, 11.0, C_DIM);
        ui.text("values, for reference.", win.x + 10.0, win.y + 210.0, 11.0, C_DIM);
        ui.text("Drag a key up or down", win.x + 10.0, win.y + 238.0, 11.0, C_DIM);
        ui.text("to change its value,", win.x + 10.0, win.y + 252.0, 11.0, C_DIM);
        ui.text("sideways to move it", win.x + 10.0, win.y + 266.0, 11.0, C_DIM);
        ui.text("to another frame.", win.x + 10.0, win.y + 280.0, 11.0, C_DIM);
        let g = Rect::new(win.x + 160.0, win.y + 40.0, win.w - 176.0, win.h - 90.0);
        if ui.over(g) && ui.inp.wheel.y != 0.0 {
            self.fe_zoom = (self.fe_zoom * 1.15f32.powf(ui.inp.wheel.y)).clamp(0.5, 4.0);
        }
        if ui.over(g) && (ui.inp.pressed[2] || (ui.inp.pressed[0] && ui.inp.holding(KeyCode::Space))) && self.fe_drag.is_none() {
            self.fe_pan_drag = Some((ui.inp.mouse, self.fe_pan));
            ui.inp.pressed[0] = false;
        }
        if let Some((m0, p0)) = self.fe_pan_drag {
            if ui.inp.down[0] || ui.inp.down[2] {
                self.fe_pan = p0 + (ui.inp.mouse - m0);
            } else {
                self.fe_pan_drag = None;
            }
        }
        draw_rectangle(g.x, g.y, g.w, g.h, Color::new(0.14, 0.14, 0.14, 1.0));
        draw_rectangle_lines(g.x, g.y, g.w, g.h, 1.0, C_BORDER);
        // value range of each curve
        let samples: Vec<CameraKey> = (0..dur).map(|f| p.camera_at(f as f32, w, h)).collect();
        let range = |pi: usize| {
            let mut lo = f32::MAX;
            let mut hi = f32::MIN;
            for k in samples.iter().chain(p.camera_keys.iter()) {
                let v = param_of(k, pi, w, h);
                lo = lo.min(v);
                hi = hi.max(v);
            }
            if hi - lo < 1.0 {
                lo -= 1.0;
                hi += 1.0;
            }
            let pad = (hi - lo) * 0.1;
            (lo - pad, hi + pad)
        };
        let fe_pan = self.fe_pan;
        let fe_zoom = self.fe_zoom;
        let fx = |f: f32| g.x + 8.0 + fe_pan.x + f / (dur - 1) as f32 * (g.w - 16.0) * fe_zoom;
        // frame grid
        for f in (0..dur).step_by(((dur / 12).max(1)) as usize) {
            let x = fx(f as f32);
            draw_line(x, g.y, x, g.y + g.h, 1.0, Color::new(0.2, 0.2, 0.2, 1.0));
            ui.text(&format!("{}", f + 1), x + 2.0, g.y + g.h + 14.0, 10.0, C_DIM);
        }
        let colors = [Color::new(0.9, 0.35, 0.35, 1.0), Color::new(0.35, 0.85, 0.4, 1.0), Color::new(0.4, 0.6, 1.0, 1.0), Color::new(0.95, 0.8, 0.3, 1.0), Color::new(0.8, 0.5, 0.95, 1.0)];
        for pi in 0..PARAMS.len() {
            let (lo, hi) = range(pi);
            let fy = |v: f32| g.y + g.h - 8.0 - (v - lo) / (hi - lo) * (g.h - 16.0);
            let mut col = colors[pi];
            if pi != self.fe_param {
                col.a = 0.25;
            }
            for f in 1..dur as usize {
                let a = param_of(&samples[f - 1], pi, w, h);
                let b = param_of(&samples[f], pi, w, h);
                draw_line(fx((f - 1) as f32), fy(a), fx(f as f32), fy(b), if pi == self.fe_param { 2.0 } else { 1.0 }, col);
            }
            if pi == self.fe_param {
                ui.text(&format!("{:.1}", hi), g.x + 4.0, g.y + 12.0, 10.0, C_DIM);
                ui.text(&format!("{:.1}", lo), g.x + 4.0, g.y + g.h - 4.0, 10.0, C_DIM);
            }
        }
        // keyframes of the selected value
        let pi = self.fe_param;
        let (lo, hi) = range(pi);
        let fy = |v: f32| g.y + g.h - 8.0 - (v - lo) / (hi - lo) * (g.h - 16.0);
        for (i, k) in p.camera_keys.iter().enumerate() {
            let pt = vec2(fx(k.frame as f32), fy(param_of(k, pi, w, h)));
            let rr = Rect::new(pt.x - 6.0, pt.y - 6.0, 12.0, 12.0);
            let key = format!("fe_key_{i}");
            ui.rects.insert(key.clone(), rr);
            draw_rectangle(rr.x, rr.y, rr.w, rr.h, if self.cam_sel == Some(k.frame) { C_YELLOW } else { WHITE });
            draw_rectangle_lines(rr.x, rr.y, rr.w, rr.h, 1.0, BLACK);
            if ui.clicked(hid(&key), rr) {
                self.checkpoint();
                self.fe_drag = Some((i, k.frame));
                self.cam_sel = Some(k.frame);
            }
        }
        if let Some((i, orig_frame)) = self.fe_drag {
            if ui.inp.down[0] {
                let m = ui.inp.mouse;
                let v = lo + (g.y + g.h - 8.0 - m.y) / (g.h - 16.0) * (hi - lo);
                let nf = (((m.x - g.x - 8.0 - self.fe_pan.x) / ((g.w - 16.0) * self.fe_zoom)) * (dur - 1) as f32).round().clamp(0.0, (dur - 1) as f32) as u32;
                let pm = self.panel_mut();
                if let Some(k) = pm.camera_keys.get(i).copied() {
                    let mut nk = k;
                    set_param(&mut nk, pi, v, w, h);
                    // move sideways only onto a free frame
                    let free = nf == k.frame || !pm.camera_keys.iter().any(|x| x.frame == nf);
                    if free {
                        nk.frame = nf;
                    }
                    pm.camera_keys.remove(i);
                    pm.set_camera_key(nk);
                    let ni = pm.camera_keys.iter().position(|x| x.frame == nk.frame).unwrap_or(i);
                    self.fe_drag = Some((ni, orig_frame));
                    self.cam_sel = Some(nk.frame);
                    self.dirty = true;
                }
            } else {
                self.fe_drag = None;
                self.touch();
            }
        }
        if ui.button("fe_close", Rect::new(win.x + win.w - 96.0, win.y + win.h - 36.0, 84.0, 26.0), "Close", true) || ui.inp.key(KeyCode::Escape) {
            self.fe_open = false;
            self.fe_drag = None;
        }
        ui.inp.pressed[0] = false;
    }
}
