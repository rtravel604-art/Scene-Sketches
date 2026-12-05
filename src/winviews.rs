//! Views opened from the Windows menu: Side View (the camera seen from the side),
//! Message Log (every status message) and Project Management (the project's file and contents).

use crate::app::*;
use crate::commands::Cmd;
use crate::model::*;
use crate::ui::*;
use macroquad::prelude::*;

impl App {
    /// Side view: the drawing seen edge-on from the side, the camera in front of it.
    /// Drag the camera up or down to move it, towards or away from the drawing to zoom.
    pub fn side_view(&mut self, ui: &mut Ui, r: Rect) {
        ui.drawn.insert("side_view");
        draw_rectangle(r.x, r.y, r.w, r.h, Color::new(0.16, 0.17, 0.19, 1.0));
        let hf = self.proj.height as f32;
        let s = ((r.h - 60.0) / hf).max(0.01);
        let plane_x = r.x + 40.0;
        let y0 = r.y + 30.0;
        let d1 = hf * 1.6; // camera distance that frames the whole drawing (it is wider than tall)
        let right = r.x + r.w - 16.0;
        let to_screen = |c: &CameraKey| vec2((plane_x + d1 / c.zoom.max(0.05) * s * 0.5).min(right), y0 + c.y * s);
        draw_line(plane_x, y0, plane_x, y0 + hf * s, 4.0, Color::new(0.9, 0.9, 0.9, 1.0));
        ui.text("Drawing (side)", r.x + 6.0, r.y + 16.0, 11.0, C_DIM);
        let keys = self.panel().camera_keys.clone();
        let cam = self.current_camera();
        let frustum = |c: &CameraKey, col: Color, th: f32| {
            let p = to_screen(c);
            let half = hf / 2.0 / c.eff_zoom();
            draw_line(p.x, p.y, plane_x, y0 + (c.y - half) * s, th, col);
            draw_line(p.x, p.y, plane_x, y0 + (c.y + half) * s, th, col);
            draw_line(plane_x, y0 + (c.y - half) * s, plane_x, y0 + (c.y + half) * s, th + 1.0, col);
        };
        for k in &keys {
            frustum(k, Color::new(0.9, 0.75, 0.2, 0.35), 1.0);
            let p = to_screen(k);
            draw_circle(p.x, p.y, 3.0, C_YELLOW);
        }
        for k in 1..keys.len() {
            let a = to_screen(&keys[k - 1]);
            let b = to_screen(&keys[k]);
            draw_line(a.x, a.y, b.x, b.y, 1.0, C_YELLOW);
        }
        frustum(&cam, Color::new(0.85, 0.2, 0.2, 1.0), 1.5);
        let cp = to_screen(&cam);
        draw_rectangle(cp.x - 6.0, cp.y - 9.0, 12.0, 18.0, Color::new(0.85, 0.2, 0.2, 1.0));
        ui.text(&format!("Camera  zoom {:.0}%  frame {}", cam.zoom * 100.0, self.cam_local_frame() + 1), r.x + 10.0, r.y + r.h - 4.0, 11.0, C_TEXT);
        let key = "side_cam";
        let hr = Rect::new(cp.x - 12.0, cp.y - 14.0, 24.0, 28.0);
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
                k.y = ((m.y - y0) / s).clamp(-hf, 2.0 * hf);
                let dist = ((m.x - plane_x) / (s * 0.5)).max(d1 * 0.1);
                k.zoom = (d1 / dist).clamp(0.1, 10.0);
                self.panel_mut().set_camera_key(k);
                self.dirty = true;
            } else {
                self.touch();
            }
        }
    }

    /// Message Log: every message the app has shown, newest first.
    pub fn message_log_view(&mut self, ui: &mut Ui, r: Rect) {
        ui.drawn.insert("message_log");
        let now = get_time();
        if ui.button("log_clear", Rect::new(r.x + r.w - 70.0, r.y, 70.0, 22.0), "Clear", false) {
            self.log.clear();
        }
        ui.text(&format!("{} message{}", self.log.len(), if self.log.len() == 1 { "" } else { "s" }), r.x, r.y + 15.0, 12.0, C_DIM);
        let list = Rect::new(r.x, r.y + 28.0, r.w, r.h - 28.0);
        draw_rectangle(list.x, list.y, list.w, list.h, C_FIELD);
        ui.clip(Some(list));
        let mut y = list.y + 4.0;
        for (t, msg) in self.log.iter().rev() {
            if y > list.y + list.h {
                break;
            }
            let ago = (now - t).max(0.0);
            let when = if ago < 60.0 { format!("{:.0} s ago", ago) } else if ago < 3600.0 { format!("{:.0} min ago", ago / 60.0) } else { format!("{:.1} h ago", ago / 3600.0) };
            ui.text(&when, list.x + 6.0, y + 13.0, 11.0, C_DIM);
            let m = ui.fit(msg, 12.0, list.w - 90.0);
            ui.text(&m, list.x + 80.0, y + 13.0, 12.0, C_TEXT);
            y += 20.0;
        }
        if self.log.is_empty() {
            ui.text("Nothing yet - messages from saving, exporting and editing appear here.", list.x + 6.0, list.y + 18.0, 12.0, C_DIM);
        }
        ui.clip(None);
    }

    /// Project Management: where the project is saved, its format and what it holds.
    pub fn project_view(&mut self, ui: &mut Ui, r: Rect) {
        ui.drawn.insert("project_view");
        let p = &self.proj;
        let sounds: usize = p.audio_tracks.iter().map(|t| t.clips.len()).sum();
        let layers: usize = p.panels().iter().map(|pn| pn.layers.len()).sum();
        let saved = if self.path.is_none() {
            "never saved".to_string()
        } else if self.dirty {
            "has unsaved changes".to_string()
        } else {
            "saved".to_string()
        };
        let rows: Vec<(&str, String)> = vec![
            ("Project", p.name.clone()),
            ("File", self.path.as_ref().map(|x| x.display().to_string()).unwrap_or_else(|| "(not saved yet)".into())),
            ("State", saved),
            ("Frame size", format!("{} x {} pixels", p.width, p.height)),
            ("Frame rate", format!("{} fps", p.fps)),
            ("Length", timecode(p.total_frames(), p.fps)),
            ("Acts / sequences", format!("{}", p.sequences.len())),
            ("Scenes", format!("{}", p.scene_count())),
            ("Panels", format!("{}", p.panel_count())),
            ("Layers", format!("{layers}")),
            ("Sound clips", format!("{sounds}")),
        ];
        let mut y = r.y;
        for (k, v) in rows {
            ui.text(k, r.x, y + 15.0, 12.0, C_DIM);
            let v = ui.fit(&v, 12.0, r.w - 130.0);
            ui.text(&v, r.x + 130.0, y + 15.0, 12.0, C_TEXT);
            y += 22.0;
        }
        y += 10.0;
        let mut x = r.x;
        let mut cmd = None;
        for (key, label, c) in [("pm_save", "Save", Cmd::Save), ("pm_saveas", "Save As...", Cmd::SaveAs), ("pm_open", "Open...", Cmd::Open), ("pm_settings", "Preferences...", Cmd::Preferences)] {
            let w = ui.measure(label, 12.0) + 20.0;
            if ui.button(key, Rect::new(x, y, w, 24.0), label, false) {
                cmd = Some(c);
            }
            x += w + 6.0;
        }
        y += 36.0;
        let note = "A copy of the previous save is kept beside the file (.bak), and the project is saved automatically (Preferences > Advanced > Auto-save).";
        for (a, b) in ui.wrap_lines(note, r.w, 12.0) {
            ui.text(&note[a..b], r.x, y + 12.0, 12.0, C_DIM);
            y += 16.0;
        }
        if let Some(c) = cmd {
            self.run(c);
        }
    }
}
