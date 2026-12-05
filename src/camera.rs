//! Camera: keyframes per panel, the Camera tool on the stage, and the Camera toolbar commands.

use crate::app::*;
use crate::model::*;
use crate::ui::*;
use macroquad::prelude::*;

#[derive(Clone, Copy, PartialEq)]
pub enum CamDrag {
    Move,
    Zoom,
    Rotate,
}

impl App {
    /// The selected panel's local frame under the playhead.
    pub fn cam_local_frame(&self) -> u32 {
        let start = self.proj.panel_start(self.sel);
        let dur = self.panel().duration.max(1);
        self.frame.saturating_sub(start).min(dur - 1)
    }

    pub fn current_camera(&self) -> CameraKey {
        let (w, h) = (self.proj.width, self.proj.height);
        self.panel().camera_at(self.cam_local_frame() as f32, w, h)
    }

    /// Add a keyframe that keeps the current view at a frame of the selected panel.
    pub fn cam_add_key(&mut self, local: u32, label: &str) {
        let (w, h) = (self.proj.width, self.proj.height);
        let dur = self.panel().duration.max(1);
        let local = local.min(dur - 1);
        if self.panel().camera_keys.iter().any(|k| k.frame == local) {
            self.say(format!("There is already a camera keyframe at frame {}", local + 1));
            return;
        }
        let mut k = self.panel().camera_at(local as f32, w, h);
        k.frame = local;
        self.checkpoint();
        self.panel_mut().set_camera_key(k);
        self.touch();
        self.say(format!("Camera keyframe added {label} (frame {})", local + 1));
    }

    pub fn cam_copy(&mut self) {
        let p = self.panel();
        if p.camera_keys.is_empty() {
            self.say("This panel has no camera keyframes to copy");
            return;
        }
        let (keys, dur) = (p.camera_keys.clone(), p.duration);
        let n = keys.len();
        self.cam_clip = Some((keys, dur));
        self.say(format!("Copied {n} camera keyframe(s)"));
    }

    /// Paste the copied camera and stretch its timing to fit the selected panel.
    pub fn cam_paste_fit(&mut self) {
        let Some((keys, src_dur)) = self.cam_clip.clone() else {
            self.say("Copy a camera from a panel first");
            return;
        };
        let dst = self.panel().duration.max(1);
        let scale = (dst - 1) as f32 / (src_dur.max(2) - 1) as f32;
        self.checkpoint();
        let p = self.panel_mut();
        p.camera_keys.clear();
        for k in keys {
            let mut n = k;
            n.frame = ((k.frame as f32 * scale).round() as u32).min(dst - 1);
            p.set_camera_key(n);
        }
        self.touch();
        self.say("Camera pasted and fitted to the panel");
    }

    pub fn cam_delete_key(&mut self) {
        let lf = self.cam_local_frame();
        if !self.panel().camera_keys.iter().any(|k| k.frame == lf) {
            self.say("No camera keyframe at the playhead");
            return;
        }
        self.checkpoint();
        self.panel_mut().camera_keys.retain(|k| k.frame != lf);
        self.touch();
    }

    /// Camera frame corners on screen for a camera.
    pub fn cam_corners(&self, c: &CameraKey) -> [Vec2; 4] {
        let (w, h) = (self.proj.width as f32, self.proj.height as f32);
        let (hw, hh) = (w / 2.0 / c.eff_zoom(), h / 2.0 / c.eff_zoom());
        let (s, co) = c.rotation.sin_cos();
        let pt = |dx: f32, dy: f32| self.view.to_screen(vec2(c.x + dx * co - dy * s, c.y + dx * s + dy * co));
        [pt(-hw, -hh), pt(hw, -hh), pt(hw, hh), pt(-hw, hh)]
    }

    fn cam_rotate_handle(c: &[Vec2; 4]) -> Vec2 {
        let top = (c[0] + c[1]) / 2.0;
        let center = (c[0] + c[2]) / 2.0;
        top + (top - center).normalize_or_zero() * 26.0
    }

    pub fn camera_overlay(&mut self, ui: &mut Ui) {
        let extras = self.stage_opts.cam_label || self.stage_opts.cam_mask || self.stage_opts.cam_path;
        if self.playing || (self.tool != Tool::Camera && self.panel().camera_keys.is_empty() && !self.prefs.on(crate::prefs::Pref::CameraFrameAlways) && !extras) {
            return;
        }
        let cam = self.current_camera();
        let c = self.cam_corners(&cam);
        let col = Color::new(0.75, 0.15, 0.15, 1.0);
        for i in 0..4 {
            draw_line(c[i].x, c[i].y, c[(i + 1) % 4].x, c[(i + 1) % 4].y, 2.0, col);
        }
        // a small arrow on top shows which way is up
        let top = (c[0] + c[1]) / 2.0;
        let center = (c[0] + c[2]) / 2.0;
        let up = (top - center).normalize_or_zero();
        let side = vec2(-up.y, up.x);
        draw_triangle(top + up * 10.0, top + side * 7.0, top - side * 7.0, col);
        if self.tool == Tool::Camera {
            for p in c.iter() {
                draw_rectangle(p.x - 4.5, p.y - 4.5, 9.0, 9.0, WHITE);
                draw_rectangle_lines(p.x - 4.5, p.y - 4.5, 9.0, 9.0, 1.5, col);
            }
            let rh = Self::cam_rotate_handle(&c);
            draw_line(top.x, top.y, rh.x, rh.y, 1.0, col);
            draw_circle(rh.x, rh.y, 5.0, WHITE);
            draw_circle_lines(rh.x, rh.y, 5.0, 1.5, col);
        }
        // Camera Label (Stage view bar) - always there with the Camera tool
        if self.tool == Tool::Camera || self.stage_opts.cam_label {
            let keyed = self.panel().camera_keys.iter().any(|k| k.frame == self.cam_local_frame());
            let label = format!("Camera  frame {}{}", self.cam_local_frame() + 1, if keyed { "  (keyframe)" } else { "" });
            ui.text(&label, c[0].x + 4.0, c[0].y - 6.0, 12.0, col);
        }
    }

    /// Camera tool: drag inside the frame to move, a corner to zoom, the top dot to rotate.
    /// Editing sets a keyframe at the playhead.
    pub fn camera_input(&mut self, ui: &mut Ui, over: bool, cm: Vec2) {
        let inp = ui.inp.clone();
        let id = hid("stage");
        let (w, h) = (self.proj.width, self.proj.height);
        if over && inp.pressed[0] && ui.active == 0 {
            ui.active = id;
            let cam = self.current_camera();
            let c = self.cam_corners(&cam);
            let rh = Self::cam_rotate_handle(&c);
            let m = inp.mouse;
            let kind = if rh.distance(m) < 10.0 {
                Some(CamDrag::Rotate)
            } else if c.iter().any(|p| p.distance(m) < 10.0) {
                Some(CamDrag::Zoom)
            } else {
                // inside the frame?
                let mut inside = false;
                let mut j = 3;
                for i in 0..4 {
                    let (a, b) = (c[i], c[j]);
                    if (a.y > m.y) != (b.y > m.y) && m.x < (b.x - a.x) * (m.y - a.y) / (b.y - a.y) + a.x {
                        inside = !inside;
                    }
                    j = i;
                }
                if inside { Some(CamDrag::Move) } else { None }
            };
            if let Some(k) = kind {
                self.checkpoint();
                let lf = self.cam_local_frame();
                let mut key = cam;
                key.frame = lf;
                self.panel_mut().set_camera_key(key);
                self.cam_drag = Some((k, key, cm));
            }
            return;
        }
        if ui.active != id {
            return;
        }
        let Some((kind, orig, start)) = self.cam_drag else { return };
        if inp.down[0] {
            let mut k = orig;
            let center = vec2(orig.x, orig.y);
            match kind {
                CamDrag::Move => {
                    k.x = orig.x + (cm.x - start.x);
                    k.y = orig.y + (cm.y - start.y);
                }
                CamDrag::Zoom => {
                    let d0 = start.distance(center).max(1.0);
                    let d1 = cm.distance(center).max(1.0);
                    k.zoom = (orig.zoom * d0 / d1).clamp(0.1, 10.0);
                }
                CamDrag::Rotate => {
                    let mut a = orig.rotation + (cm - center).to_angle() - (start - center).to_angle();
                    if inp.shift {
                        let step = std::f32::consts::PI / 12.0;
                        a = (a / step).round() * step;
                    }
                    k.rotation = a;
                }
            }
            let _ = (w, h);
            self.panel_mut().set_camera_key(k);
            self.dirty = true;
        } else {
            self.cam_drag = None;
            self.touch();
        }
    }
}
