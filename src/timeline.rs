//! Timeline view (as in the person's picture): current timecode and project length; a ruler with
//! act / sequence tags and the sequence bar; the video track (V1, pictures); the camera track
//! (keyframes, < + >); the storyboard track (scenes, panels, transitions; Seq / Scene / Panel);
//! the layer animation track (L: layer, < + >); audio tracks (mute, solo, lock). Bottom bar:
//! Audio Scrubbing, Snapping, Overwrite Clips, Animatic Editing Mode, Timeline menu, Reset Zoom,
//! zoom slider and scrollbar.

use crate::animatic;
use crate::app::*;
use crate::commands::Cmd;
use crate::model::*;
use crate::ui::*;
use macroquad::prelude::*;
use std::sync::Arc;

#[derive(Clone, Debug)]
pub struct TlOpts {
    pub audio_scrub: bool,
    pub snapping: bool,
    pub overwrite: bool,
    pub animatic_mode: bool,
    pub video_locked: bool,
    pub video_visible: bool,
}

impl Default for TlOpts {
    fn default() -> Self {
        TlOpts { audio_scrub: false, snapping: true, overwrite: false, animatic_mode: false, video_locked: false, video_visible: true }
    }
}

const HEAD_W: f32 = 120.0;
const RULER_H: f32 = 30.0;
const VIDEO_H: f32 = 24.0;
const CAM_H: f32 = 18.0;
const SCENE_H: f32 = 16.0;
const PANEL_H: f32 = 58.0;
const LAYER_H: f32 = 18.0;
const TRACK_H: f32 = 36.0;
const BAR_H: f32 = 24.0;
/// the Timeline needs this much height to show its tracks
pub const MIN_HEIGHT: f32 = 334.0;

fn diamond(x: f32, y: f32, r: f32, c: Color) {
    draw_triangle(vec2(x, y - r), vec2(x + r, y), vec2(x - r, y), c);
    draw_triangle(vec2(x, y + r), vec2(x + r, y), vec2(x - r, y), c);
}

impl App {
    // ------------------------------------------------------------ video track and transitions
    /// Import a PNG picture onto the video track at the playhead (5 seconds long).
    pub fn import_image_file(&mut self, path: &std::path::Path) {
        let Ok(bytes) = std::fs::read(path) else {
            self.say("Couldn't read that picture");
            return;
        };
        let img = match Image::from_file_with_format(&bytes, None) {
            Ok(i) => i,
            Err(_) => {
                self.say("Pictures must be PNG files");
                return;
            }
        };
        let (w, h) = (img.width as u32, img.height as u32);
        self.checkpoint();
        let name = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "Picture".into());
        let len = self.proj.fps * 5;
        let c = VideoClip { id: new_id(), name, start: self.frame, len, w, h, blob: None, px: Some(Arc::new(img.bytes)) };
        self.sel_vclip = Some(c.id);
        self.proj.video_clips.push(c);
        self.touch();
        self.say("Picture added to the video track at the playhead");
    }

    pub fn vclip_texture(&mut self, id: Id) -> Option<Texture2D> {
        if let Some(t) = self.vclip_tex.get(&id) {
            return Some(t.clone());
        }
        let c = self.proj.video_clips.iter().find(|c| c.id == id)?;
        let px = c.px.as_ref()?;
        let t = Texture2D::from_rgba8(c.w as u16, c.h as u16, px);
        t.set_filter(FilterMode::Linear);
        self.vclip_tex.insert(id, t.clone());
        Some(t)
    }

    pub fn delete_vclip(&mut self) -> bool {
        let Some(id) = self.sel_vclip else { return false };
        if self.tl.video_locked {
            self.say("The video track is locked");
            return true;
        }
        self.checkpoint();
        self.proj.video_clips.retain(|c| c.id != id);
        self.sel_vclip = None;
        self.touch();
        self.say("Picture removed from the video track");
        true
    }

    /// Add (or change) the transition into the selected panel.
    pub fn set_transition(&mut self, kind: Option<&str>) {
        if self.proj.flat_index(self.sel) == 0 && kind.is_some() {
            self.say("The first panel has nothing before it to come in from");
            return;
        }
        self.checkpoint();
        let fps = self.proj.fps;
        let sel = self.sel;
        let p = self.panel_mut();
        match kind {
            Some(k) => {
                let frames = p.transition.as_ref().map(|t| t.frames).unwrap_or((fps / 2).max(1)).min(p.duration.max(1));
                p.transition = Some(Transition { kind: k.to_string(), frames });
            }
            None => p.transition = None,
        }
        self.sel_trans = kind.map(|_| sel);
        self.touch();
        self.say(match kind {
            Some(k) => format!("{k} transition into this panel"),
            None => "Transition removed".to_string(),
        });
    }

    /// While playing (or in Camera View): the transition into the panel and pictures of the video track.
    pub fn stage_animatic(&mut self, cc: [Vec2; 4]) {
        let show = self.playing || self.docking.layout.camera_view;
        if !show {
            return;
        }
        let (w, h) = (self.proj.width, self.proj.height);
        // a picture of the video track covers the frame (when V1 is visible)
        if self.tl.video_visible {
            if let Some(c) = animatic::clip_at(&self.proj, self.frame).map(|c| (c.id, c.w, c.h)) {
                if let Some(t) = self.vclip_texture(c.0) {
                    crate::stage::quad(None, cc, BLACK);
                    let s = (w as f32 / c.1.max(1) as f32).min(h as f32 / c.2.max(1) as f32);
                    let (iw, ih) = (c.1 as f32 * s, c.2 as f32 * s);
                    let m = crate::raster::Affine::translate((w as f32 - iw) / 2.0, (h as f32 - ih) / 2.0);
                    let corners = self.corners_of(&m, iw, ih);
                    crate::stage::quad(Some(&t), corners, WHITE);
                }
                return;
            }
        }
        // the transition into this panel: the panel before shows over it, fading / wiping / sliding away
        let i = self.proj.flat_index(self.sel);
        let Some(tr) = self.panel().transition.clone() else { return };
        let local = self.cam_local_frame();
        if i == 0 || local >= tr.frames {
            return;
        }
        let refs = self.proj.refs();
        let prev_id = refs[i - 1].id;
        let Some(prev) = self.proj.panel(prev_id).cloned() else { return };
        let key = prev.look_key();
        let tex = match &self.trans_tex {
            Some((id, k, t)) if *id == prev_id && *k == key => t.clone(),
            _ => {
                let last = prev.duration.max(1) - 1;
                let comp = animatic::composite_at(&prev, w, h, last, Some([255, 255, 255]));
                let t = Texture2D::from_rgba8(w as u16, h as u16, &comp);
                t.set_filter(FilterMode::Linear);
                self.trans_tex = Some((prev_id, key, t.clone()));
                t
            }
        };
        let t = (local as f32 + 1.0) / (tr.frames as f32 + 1.0);
        let (wf, hf) = (w as f32, h as f32);
        let part = |u0: f32, u1: f32, x0: f32| {
            let m = crate::raster::Affine::translate(x0, 0.0);
            let c = self.corners_of(&m, (u1 - u0) * wf, hf);
            let v = |p: Vec2, u: f32, vv: f32| Vertex::new(p.x, p.y, 0.0, u, vv, WHITE);
            draw_mesh(&Mesh { vertices: vec![v(c[0], u0, 0.0), v(c[1], u1, 0.0), v(c[2], u1, 1.0), v(c[3], u0, 1.0)], indices: vec![0, 1, 2, 0, 2, 3], texture: Some(tex.clone()) });
        };
        match tr.kind.as_str() {
            // the old panel stays on the right of the moving edge
            "Wipe" => part(t, 1.0, t * wf),
            // the old panel slides out to the left
            "Slide" => part(t, 1.0, 0.0),
            _ => crate::stage::quad(Some(&tex), cc, Color::new(1.0, 1.0, 1.0, 1.0 - t)),
        }
    }

    // ------------------------------------------------------------ layer animation keys
    /// Add a layer animation key at the playhead for the selected layer (animation turns on).
    pub fn layer_key_add(&mut self) {
        let lf = self.cam_local_frame();
        let layer = self.layer;
        let Some(l) = self.panel().layer(layer).cloned() else { return };
        if !l.kind.drawable() {
            self.say("Pick a drawing layer to animate");
            return;
        }
        self.checkpoint();
        let mut k = animatic::layer_key_at(&Layer { animate: true, ..l.clone() }, lf as f32).unwrap_or_else(|| animatic::rest_key(lf));
        k.frame = lf;
        if let Some(lm) = self.panel_mut().layer_mut(layer) {
            lm.animate = true;
            animatic::set_layer_key(lm, k);
        }
        self.touch();
        self.say(format!("Layer animation key at frame {}", lf + 1));
    }

    /// Change the layer animation at the playhead (adds a key there).
    pub fn layer_key_edit(&mut self, f: impl FnOnce(&mut LayerKey)) {
        let lf = self.cam_local_frame();
        let layer = self.layer;
        let Some(l) = self.panel().layer(layer).cloned() else { return };
        let mut k = animatic::layer_key_at(&Layer { animate: true, ..l }, lf as f32).unwrap_or_else(|| animatic::rest_key(lf));
        k.frame = lf;
        f(&mut k);
        if let Some(lm) = self.panel_mut().layer_mut(layer) {
            lm.animate = true;
            animatic::set_layer_key(lm, k);
        }
        self.touch();
    }

    /// Go to the previous / next key (camera or layer) on the whole timeline.
    pub fn jump_key(&mut self, camera: bool, forward: bool) {
        let mut frames = vec![];
        let layer_pos = self.panel().layers.iter().position(|l| l.id == self.layer).unwrap_or(0);
        for pn in self.proj.panels() {
            let start = self.proj.panel_start(pn.id);
            if camera {
                frames.extend(pn.camera_keys.iter().map(|k| start + k.frame));
            } else if let Some(l) = pn.layers.get(layer_pos) {
                if l.animate {
                    frames.extend(l.keys.iter().map(|k| start + k.frame));
                }
            }
        }
        frames.sort();
        let cur = self.frame;
        let target = if forward { frames.iter().find(|f| **f > cur).copied() } else { frames.iter().rev().find(|f| **f < cur).copied() };
        match target {
            Some(f) => self.scrub_to(f),
            None => self.say("No more keyframes that way"),
        }
    }

    // ------------------------------------------------------------ menu
    pub fn timeline_menu(&mut self, at: Vec2) {
        let has_trans = self.panel().transition.is_some();
        let mut items: Vec<(String, Cmd)> = vec![
            ("Import Sound Clips...".into(), Cmd::ImportAudio),
            ("Import Image...".into(), Cmd::ImportImage),
            ("New Audio Track".into(), Cmd::AddTrack),
            ("-".into(), Cmd::Nothing),
        ];
        for k in animatic::TRANSITIONS {
            items.push((format!("Add {k} Transition to Panel"), Cmd::SetTransition(k.to_string())));
        }
        items.push((format!("{}Remove Transition", if has_trans { "" } else { "~" }), Cmd::SetTransition(String::new())));
        items.push(("-".into(), Cmd::Nothing));
        items.push(("Add Camera Keyframe at Playhead".into(), Cmd::CamKeyCurrent));
        items.push(("Add Layer Animation Key at Playhead".into(), Cmd::LayerKeyAdd));
        items.push(("Start New Sequence Here".into(), Cmd::SplitSequence));
        items.push(("Fit Timeline to Window".into(), Cmd::TimelineFit));
        self.ctx_menu = Some((at, items));
    }

    pub fn timeline_fit(&mut self, width: f32) {
        let span = self.total_frames().max(1) as f32;
        self.ppf = ((width - HEAD_W - 40.0) / span).clamp(0.3, 40.0);
        self.tl_scroll = 0.0;
    }

    // ------------------------------------------------------------ header bar (above the timeline)
    pub fn timeline_header(&mut self, ui: &mut Ui, r: Rect) {
        let mut x = r.x + 6.0;
        let y = r.y + 3.0;
        for (key, label, w, cmd) in [("tl_import", "Import Sound", 96.0, Cmd::ImportAudio), ("tl_import_img", "Import Image", 96.0, Cmd::ImportImage), ("tl_addtrack", "New Audio Track", 118.0, Cmd::AddTrack)] {
            if ui.button(key, Rect::new(x, y, w, 20.0), label, false) {
                self.run(cmd);
            }
            x += w + 4.0;
        }
        x += 6.0;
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
        } else if let Some(pid) = self.sel_trans {
            // the selected transition: its kind and length
            if let Some(tr) = self.proj.panel(pid).and_then(|p| p.transition.clone()) {
                ui.text("Transition:", x, y + 14.0, 12.0, C_DIM);
                x += 70.0;
                for k in animatic::TRANSITIONS {
                    let w = ui.measure(k, 12.0) + 16.0;
                    if ui.button(&format!("tl_trans_{}", k.to_lowercase()), Rect::new(x, y, w, 20.0), k, tr.kind == k) && tr.kind != k {
                        self.checkpoint();
                        if let Some(p) = self.proj.panel_mut(pid) {
                            if let Some(t) = p.transition.as_mut() {
                                t.kind = k.to_string();
                            }
                        }
                        self.touch();
                    }
                    x += w + 3.0;
                }
                x += 6.0;
                ui.text("Frames", x, y + 14.0, 12.0, C_DIM);
                x += 46.0;
                let mut v = tr.frames as f32;
                let dur = self.proj.panel(pid).map(|p| p.duration).unwrap_or(1);
                if ui.number("tl_trans_frames", Rect::new(x, y, 54.0, 20.0), &mut v, 1.0, dur.max(1) as f32, 1.0, 0) && v as u32 != tr.frames {
                    if ui.inp.pressed[0] || ui.inp.wheel.y != 0.0 || ui.focus_lost {
                        self.checkpoint();
                    }
                    if let Some(p) = self.proj.panel_mut(pid) {
                        if let Some(t) = p.transition.as_mut() {
                            t.frames = (v as u32).clamp(1, dur.max(1));
                        }
                    }
                    self.touch();
                }
                x += 60.0;
                if ui.button("tl_trans_remove", Rect::new(x, y, 64.0, 20.0), "Remove", false) {
                    self.select_panel(pid);
                    self.set_transition(None);
                }
            }
        } else if let Some(vid) = self.sel_vclip {
            if let Some(c) = self.proj.video_clips.iter().find(|c| c.id == vid).cloned() {
                let name = ui.fit(&c.name, 12.0, 160.0);
                ui.text(&format!("Picture: {name}   {} x {}   {}", c.w, c.h, short_time(c.len, self.proj.fps)), x, y + 14.0, 12.0, C_TEXT);
            }
        } else {
            ui.text("Drag a panel's or scene's right edge to retime it. Drop sound or PNG files here.", x, y + 14.0, 12.0, C_DIM);
        }
    }

    // ------------------------------------------------------------ the timeline
    pub fn timeline(&mut self, ui: &mut Ui, r0: Rect) {
        ui.drawn.insert("timeline");
        let bar = Rect::new(r0.x, r0.y + r0.h - BAR_H, r0.w, BAR_H);
        let r = Rect::new(r0.x, r0.y, r0.w, r0.h - BAR_H);
        let x0 = r.x + HEAD_W;
        let cw = (r.w - HEAD_W).max(10.0);
        let fps = self.proj.fps as f64;
        let total = self.total_frames();
        let inp = ui.inp.clone();
        let content = Rect::new(x0, r.y, cw, r.h);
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
        let video_end_f = self.proj.video_clips.iter().map(|c| (c.start + c.len) as f32).fold(0.0, f32::max);
        let span = (total as f32).max(audio_end_f).max(video_end_f) * self.ppf + 200.0;
        self.tl_scroll = self.tl_scroll.clamp(0.0, (span - cw).max(0.0));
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
        // lanes
        let ry = r.y;
        let vy = ry + RULER_H;
        let cy = vy + VIDEO_H;
        let sy = cy + CAM_H;
        let py = sy + SCENE_H;
        let ly = py + PANEL_H;
        let ty0 = ly + LAYER_H + 2.0;
        let mut cmd: Option<Cmd> = None;

        // ---- header column
        draw_rectangle(r.x, r.y, HEAD_W, r.h, C_HEADER);
        draw_line(x0, r.y, x0, r.y + r.h, 1.0, C_BORDER);
        let tc = timecode(self.frame, self.proj.fps);
        ui.text_bold(&tc, r.x + 8.0, ry + 14.0, 13.0, Color::new(0.3, 0.85, 0.95, 1.0));
        ui.text(&timecode(total, self.proj.fps), r.x + 8.0, ry + 26.0, 10.0, C_DIM);
        for y in [vy, cy, sy, py, ly, ty0 - 2.0] {
            draw_line(r.x, y, r.x + r.w, y, 1.0, Color::new(0.16, 0.16, 0.16, 1.0));
        }
        ui.text("V1", r.x + 8.0, vy + 16.0, 12.0, if self.tl.video_visible { C_TEXT } else { C_DIM });
        if ui.icon_button_col("tl_vvis", Rect::new(r.x + HEAD_W - 48.0, vy + 2.0, 20.0, 20.0), if self.tl.video_visible { Icon::Eye } else { Icon::EyeOff }, "Show / hide the video track", false, if self.tl.video_visible { C_TEXT } else { C_DIM }) {
            self.tl.video_visible = !self.tl.video_visible;
        }
        if ui.icon_button_col("tl_vlock", Rect::new(r.x + HEAD_W - 26.0, vy + 2.0, 20.0, 20.0), if self.tl.video_locked { Icon::Lock } else { Icon::Unlock }, "Lock / unlock the video track", false, if self.tl.video_locked { C_YELLOW } else { C_DIM }) {
            self.tl.video_locked = !self.tl.video_locked;
        }
        ui.text("Camera", r.x + 8.0, cy + 13.0, 11.0, C_TEXT);
        ui.text("Storyboard", r.x + 8.0, sy + 12.0, 11.0, C_DIM);
        // < + > buttons for keys
        let kb = |x: f32, y: f32| Rect::new(x, y + 1.0, 16.0, 16.0);
        for (lane_y, camera) in [(cy, true), (ly, false)] {
            let bx = r.x + HEAD_W - 54.0;
            let pre = if camera { "tl_cam" } else { "tl_lay" };
            if ui.button(&format!("{pre}_prev"), kb(bx, lane_y), "<", false) {
                self.jump_key(camera, false);
            }
            if ui.button(&format!("{pre}_add"), kb(bx + 17.0, lane_y), "+", false) {
                cmd = Some(if camera { Cmd::CamKeyCurrent } else { Cmd::LayerKeyAdd });
            }
            if ui.button(&format!("{pre}_next"), kb(bx + 34.0, lane_y), ">", false) {
                self.jump_key(camera, true);
            }
        }
        if let Some(pr) = self.proj.find(self.sel) {
            let seq = pr.seq + 1;
            let scene = self.proj.sequences[pr.seq].scenes[pr.scene].name.clone();
            for (k, (label, val)) in [("Seq.:", seq.to_string()), ("Scene:", scene), ("Panel:", (pr.panel + 1).to_string())].iter().enumerate() {
                let yy = py + 14.0 + k as f32 * 15.0;
                ui.text(label, r.x + 14.0, yy, 11.0, C_DIM);
                ui.text(val, r.x + 58.0, yy, 11.0, Color::new(0.3, 0.85, 0.95, 1.0));
            }
        }
        let lname = self.panel().layer(self.layer).map(|l| l.name.clone()).unwrap_or_default();
        let lt = ui.fit(&format!("L: {lname}"), 11.0, HEAD_W - 62.0);
        ui.text(&lt, r.x + 8.0, ly + 13.0, 11.0, C_TEXT);

        ui.clip(Some(content));
        // ---- ruler with act / sequence tags and the sequence bar
        draw_rectangle(x0, ry, cw, RULER_H, Color::new(0.2, 0.2, 0.2, 1.0));
        let step_s = [0.25f64, 0.5, 1.0, 2.0, 5.0, 10.0, 30.0, 60.0].iter().copied().find(|s| (s * fps) as f32 * ppf >= 72.0).unwrap_or(120.0);
        let first = (scroll / ppf / (step_s * fps) as f32).floor() as i64;
        let mut k = first;
        loop {
            let f = (k as f64 * step_s * fps) as f32;
            let x = fx(f);
            if x > x0 + cw {
                break;
            }
            draw_line(x, ry + 14.0, x, ry + 24.0, 1.0, C_DIM);
            let secs = k as f64 * step_s;
            let label = if step_s < 1.0 {
                format!("{:.2}s", secs)
            } else {
                timecode((secs * fps).round().max(0.0) as u32, self.proj.fps)
            };
            ui.text(&label, x + 3.0, ry + 23.0, 10.0, C_DIM);
            k += 1;
        }
        let mut sf = 0u32;
        let blue = Color::new(0.35, 0.5, 0.7, 1.0);
        for (si, s) in self.proj.sequences.iter().enumerate() {
            let len: u32 = s.scenes.iter().flat_map(|c| c.panels.iter()).map(|p| p.duration).sum();
            let (a, b) = (fx(sf as f32), fx((sf + len) as f32));
            draw_rectangle(a + 1.0, ry + RULER_H - 4.0, (b - a - 2.0).max(1.0), 3.5, blue);
            if si > 0 {
                // a new sequence starts here
                draw_circle(a, ry + RULER_H - 2.5, 3.5, WHITE);
            }
            let tag = if !s.act.is_empty() { s.act.clone() } else { s.name.clone() };
            let tw = ui.measure(&tag, 10.0) + 8.0;
            draw_rectangle(a + 2.0, ry + 1.0, tw, 11.0, Color::new(0.75, 0.75, 0.75, 1.0));
            ui.text(&tag, a + 6.0, ry + 10.0, 10.0, Color::new(0.1, 0.1, 0.1, 1.0));
            sf += len;
        }

        // ---- video track
        draw_rectangle(x0, vy, cw, VIDEO_H, Color::new(0.18, 0.18, 0.18, 1.0));
        let mut vrects: Vec<(Id, Rect)> = vec![];
        let vclips: Vec<VideoClip> = self.proj.video_clips.iter().map(|c| VideoClip { px: None, ..c.clone() }).collect();
        for c in &vclips {
            let cr = Rect::new(fx(c.start as f32), vy + 2.0, (c.len as f32 * ppf).max(3.0), VIDEO_H - 4.0);
            vrects.push((c.id, cr));
            let sel = self.sel_vclip == Some(c.id);
            draw_rectangle(cr.x, cr.y, cr.w, cr.h, Color::new(0.28, 0.45, 0.47, 1.0));
            if let Some(t) = self.vclip_texture(c.id) {
                let iw = (cr.h * c.w as f32 / c.h.max(1) as f32).min(cr.w);
                draw_texture_ex(&t, cr.x, cr.y, WHITE, DrawTextureParams { dest_size: Some(vec2(iw, cr.h)), ..Default::default() });
            }
            let t = ui.fit(&c.name, 11.0, (cr.w - 30.0).max(0.0));
            ui.text(&t, cr.x + (cr.h * 1.6).min(cr.w * 0.4) + 4.0, cr.y + 13.0, 11.0, WHITE);
            draw_rectangle_lines(cr.x, cr.y, cr.w, cr.h, if sel { 2.0 } else { 1.0 }, if sel { WHITE } else { C_BORDER });
            ui.rects.insert(format!("tl_vclip_{}", c.id), cr);
        }

        // ---- camera track, scenes, panels, transitions, layer track
        draw_rectangle(x0, cy, cw, CAM_H, Color::new(0.19, 0.19, 0.19, 1.0));
        draw_rectangle(x0, ly, cw, LAYER_H, Color::new(0.19, 0.19, 0.19, 1.0));
        let mut f = 0u32;
        let refs = self.proj.refs();
        let mut scene_start = 0u32;
        let mut budget = 2u32;
        let mut panel_rects: Vec<(Id, Rect)> = vec![];
        let mut scene_rects: Vec<(Id, Rect)> = vec![];
        let mut trans_rects: Vec<(Id, Rect)> = vec![];
        let mut key_hits: Vec<(Rect, u32)> = vec![];
        let layer_pos = self.panel().layers.iter().position(|l| l.id == self.layer).unwrap_or(0);
        let dark = Color::new(0.1, 0.1, 0.1, 1.0);
        for (i, pr) in refs.iter().enumerate() {
            let p = self.proj.panel_at(*pr).clone();
            let scene = self.proj.sequences[pr.seq].scenes[pr.scene].clone();
            let last_in_scene = pr.panel + 1 == scene.panels.len();
            if pr.panel == 0 {
                scene_start = f;
            }
            if last_in_scene {
                let sx0 = fx(scene_start as f32);
                let sx1 = fx((f + p.duration) as f32);
                let col = if pr.scene % 2 == 0 { Color::new(0.35, 0.33, 0.22, 1.0) } else { Color::new(0.25, 0.3, 0.36, 1.0) };
                let sr = Rect::new(sx0, sy + 1.0, sx1 - sx0 - 1.0, SCENE_H - 2.0);
                draw_rectangle(sr.x, sr.y, sr.w, sr.h, col);
                let name = format!("{} {}", if self.prefs.get(crate::prefs::Pref::Terminology) >= 0.5 { "Shot" } else { "Scene" }, scene.name);
                let t = ui.fit(&name, 11.0, (sr.w - 10.0).max(0.0));
                ui.text(&t, sx0 + 4.0, sy + 12.0, 11.0, C_TEXT);
                // the scene's end: drag to retime the whole scene
                draw_rectangle(sr.x + sr.w - 3.0, sr.y + 2.0, 2.0, sr.h - 4.0, Color::new(0.8, 0.8, 0.8, 0.7));
                scene_rects.push((scene.id, sr));
                ui.rects.insert(format!("tl_scene_{}", scene.id), sr);
            }
            let rr = Rect::new(fx(f as f32), py + 2.0, p.duration as f32 * ppf - 1.0, PANEL_H - 4.0);
            panel_rects.push((p.id, rr));
            if rr.x + rr.w >= x0 && rr.x <= x0 + cw {
                let selected = p.id == self.sel;
                draw_rectangle(rr.x, rr.y, rr.w, rr.h, if selected { Color::new(0.33, 0.33, 0.33, 1.0) } else { Color::new(0.24, 0.24, 0.24, 1.0) });
                let ih = rr.h - 16.0;
                let iw = (ih * self.proj.width as f32 / self.proj.height as f32).min(rr.w - 4.0);
                if iw > 8.0 {
                    if let Some(t) = self.thumb(p.id, &mut budget) {
                        draw_texture_ex(&t, rr.x + 2.0, rr.y + 2.0, WHITE, DrawTextureParams { dest_size: Some(vec2(iw, ih)), source: Some(Rect::new(0.0, 0.0, t.width() * (iw / (ih * self.proj.width as f32 / self.proj.height as f32)).min(1.0), t.height())), ..Default::default() });
                    }
                }
                let lbl = format!("{}  {}", i + 1, short_time(p.duration, self.proj.fps));
                let t = ui.fit(&lbl, 11.0, (rr.w - 6.0).max(0.0));
                ui.text(&t, rr.x + 3.0, rr.y + rr.h - 3.0, 11.0, C_TEXT);
                let in_range = !selected && self.panel_sel.contains(&p.id);
                draw_rectangle_lines(rr.x, rr.y, rr.w, rr.h, if selected || in_range { 2.0 } else { 1.0 }, if selected { C_RED } else if in_range { Color::new(0.98, 0.45, 0.25, 1.0) } else { C_BORDER });
                draw_rectangle(rr.x + rr.w - 3.0, rr.y + 4.0, 2.0, rr.h - 8.0, Color::new(0.6, 0.6, 0.6, 0.6));
                ui.rects.insert(format!("tl_panel_{i}"), rr);
            }
            // transition into this panel: a box with an X at its start
            if let Some(tr) = &p.transition {
                if i > 0 {
                    let tr_r = Rect::new(fx(f as f32) - 3.0, py + 6.0, (tr.frames as f32 * ppf).max(10.0), PANEL_H - 12.0);
                    let sel = self.sel_trans == Some(p.id);
                    draw_rectangle(tr_r.x, tr_r.y, tr_r.w, tr_r.h, Color::new(0.2, 0.75, 0.85, 0.85));
                    draw_line(tr_r.x, tr_r.y, tr_r.x + tr_r.w, tr_r.y + tr_r.h, 1.5, dark);
                    draw_line(tr_r.x + tr_r.w, tr_r.y, tr_r.x, tr_r.y + tr_r.h, 1.5, dark);
                    draw_rectangle_lines(tr_r.x, tr_r.y, tr_r.w, tr_r.h, if sel { 2.0 } else { 1.0 }, if sel { WHITE } else { dark });
                    trans_rects.push((p.id, tr_r));
                    ui.rects.insert(format!("tl_trans_{i}"), tr_r);
                }
            }
            // camera movement: a bar between the panel's keys, keys as diamonds
            if !p.camera_keys.is_empty() {
                let a = fx((f + p.camera_keys[0].frame) as f32);
                let b = fx((f + p.camera_keys[p.camera_keys.len() - 1].frame) as f32 + 1.0);
                draw_rectangle(a, cy + 3.0, (b - a).max(6.0), CAM_H - 6.0, dark);
                for k in &p.camera_keys {
                    let kx = fx((f + k.frame) as f32) + ppf / 2.0;
                    diamond(kx, cy + CAM_H / 2.0, 4.0, Color::new(0.85, 0.85, 0.85, 1.0));
                    key_hits.push((Rect::new(kx - 5.0, cy, 10.0, CAM_H), f + k.frame));
                }
            }
            // layer animation of the layer in the selected layer's place
            if let Some(l) = p.layers.get(layer_pos) {
                if l.animate && !l.keys.is_empty() {
                    let a = fx((f + l.keys[0].frame) as f32);
                    let b = fx((f + l.keys[l.keys.len() - 1].frame) as f32 + 1.0);
                    draw_rectangle(a, ly + 3.0, (b - a).max(6.0), LAYER_H - 6.0, dark);
                    for k in &l.keys {
                        let kx = fx((f + k.frame) as f32) + ppf / 2.0;
                        diamond(kx, ly + LAYER_H / 2.0, 4.0, C_YELLOW);
                        key_hits.push((Rect::new(kx - 5.0, ly, 10.0, LAYER_H), f + k.frame));
                    }
                }
            }
            f += p.duration;
        }
        let ex = fx(f as f32);
        draw_line(ex, sy, ex, r.y + r.h, 1.0, C_DIM);
        ui.clip(None);

        // ---- audio tracks
        let tracks_area = Rect::new(r.x, ty0, r.w, (r.y + r.h - ty0).max(0.0));
        let n_tracks = self.proj.audio_tracks.len();
        if n_tracks > 0 {
            self.sel_track = self.sel_track.min(n_tracks - 1);
        }
        let max_v = (n_tracks as f32 * TRACK_H - tracks_area.h).max(0.0);
        self.tl_vscroll = self.tl_vscroll.clamp(0.0, max_v);
        let vs = self.tl_vscroll;
        let mut clip_rects: Vec<(Id, usize, Rect)> = vec![];
        ui.clip(Some(tracks_area));
        for ti in 0..n_tracks {
            let y = ty0 + ti as f32 * TRACK_H - vs;
            let t = self.proj.audio_tracks[ti].clone();
            let t_sel = ti == self.sel_track;
            let head_r = Rect::new(r.x, y, HEAD_W, TRACK_H - 2.0);
            draw_rectangle(head_r.x, head_r.y, head_r.w, head_r.h, if t_sel { Color::new(0.16, 0.17, 0.19, 1.0) } else { Color::new(0.23, 0.23, 0.23, 1.0) });
            if t_sel {
                draw_rectangle(head_r.x, head_r.y, 3.0, head_r.h, C_ACCENT_HI);
            }
            ui.rects.insert(format!("tl_track_head_{ti}"), head_r);
            ui.rects.insert(format!("tl_track_{ti}"), Rect::new(x0, y, cw, TRACK_H - 2.0));
            // mute, solo, lock, name
            if ui.icon_button(&format!("tl_mute_{}", t.id), Rect::new(r.x + 4.0, y + 7.0, 22.0, 20.0), if t.muted { Icon::Mute } else { Icon::Sound }, "Mute / unmute track", t.muted) {
                self.checkpoint();
                self.proj.audio_tracks[ti].muted = !t.muted;
                self.touch();
            }
            let sr = Rect::new(r.x + 28.0, y + 7.0, 20.0, 20.0);
            let skey = format!("tl_solo_{}", t.id);
            let shov = ui.hover(hid(&skey), sr);
            draw_circle(sr.x + 10.0, sr.y + 10.0, 5.5, if t.solo { C_YELLOW } else if shov { C_TEXT } else { Color::new(0.45, 0.45, 0.45, 1.0) });
            ui.rects.insert(skey.clone(), sr);
            ui.tip(hid(&skey), "Solo: hear only soloed tracks");
            if ui.clicked(hid(&skey), sr) {
                self.proj.audio_tracks[ti].solo = !t.solo;
                self.touch();
            }
            if ui.icon_button_col(&format!("tl_tlock_{}", t.id), Rect::new(r.x + 50.0, y + 7.0, 20.0, 20.0), if t.locked { Icon::Lock } else { Icon::Unlock }, "Lock / unlock track", false, if t.locked { C_YELLOW } else { C_DIM }) {
                self.proj.audio_tracks[ti].locked = !t.locked;
                self.touch();
            }
            ui.text(&t.name, r.x + 76.0, y + 21.0, 12.0, if t_sel { WHITE } else { C_TEXT });
            draw_rectangle(x0, y, cw, TRACK_H - 2.0, if t_sel { Color::new(0.21, 0.22, 0.23, 1.0) } else { Color::new(0.19, 0.19, 0.19, 1.0) });
            if ui.clicked(hid(&format!("tl_tsel_{ti}")), head_r) {
                self.sel_track = ti;
            }
            ui.clip(Some(Rect::new(x0, ty0, cw, tracks_area.h)));
            for c in &t.clips {
                let cx = fx((c.start * fps) as f32);
                let cwid = (c.length() * fps) as f32 * ppf;
                let cr = Rect::new(cx, y + 2.0, cwid.max(2.0), TRACK_H - 6.0);
                clip_rects.push((c.id, ti, cr));
                if cr.x + cr.w < x0 || cr.x > x0 + cw {
                    continue;
                }
                let sel = self.sel_clip == Some(c.id);
                draw_rectangle(cr.x, cr.y, cr.w, cr.h, if t.muted { Color::new(0.25, 0.3, 0.28, 1.0) } else { Color::new(0.17, 0.42, 0.36, 1.0) });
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
                let vyy = cr.y + cr.h - (vol / 2.0) * cr.h;
                draw_line(cr.x, vyy, cr.x + cr.w, vyy, 1.5, C_YELLOW);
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

        // ---- save drop geometry for external drag & drop
        self.import_ui.tl_geom = Some(crate::import::TlDropGeom {
            content,
            x0,
            ty0,
            tracks_h: tracks_area.h,
            track_h: TRACK_H,
            tl_scroll: self.tl_scroll,
            tl_vscroll: self.tl_vscroll,
            ppf: self.ppf,
            panel_rects: panel_rects.clone(),
            vtrack_rect: Rect::new(x0, vy, cw, VIDEO_H),
        });

        // ---- bottom bar
        self.timeline_bar(ui, bar, x0, cw, span);

        // ---- interaction
        let tid = hid("timeline");
        let over_content = ui.over(content) && (ui.active == 0 || ui.active == tid);
        if over_content && ui.active == 0 {
            for (_, rr) in panel_rects.iter().chain(scene_rects.iter()) {
                if (inp.mouse.x - (rr.x + rr.w)).abs() < 5.0 && inp.mouse.y >= rr.y && inp.mouse.y <= rr.y + rr.h {
                    ui.want_cursor = miniquad::CursorIcon::EWResize;
                }
            }
        }
        // right-click: the Timeline menu (on a panel it selects that panel; on an audio track it selects that track)
        if ui.over(r) && inp.pressed[1] && ui.active == 0 && (over_content || inp.mouse.y >= ty0) {
            if let Some((id, _)) = panel_rects.iter().find(|(_, rr)| rr.contains(inp.mouse)) {
                self.select_panel(*id);
            }
            if inp.mouse.y >= ty0 && n_tracks > 0 {
                let ti = ((inp.mouse.y - ty0 + vs) / TRACK_H).floor() as isize;
                if ti >= 0 && (ti as usize) < n_tracks {
                    self.sel_track = ti as usize;
                }
            }
            ui.inp.pressed[1] = false;
            self.timeline_menu(inp.mouse);
        }
        // Space + left drag or middle-mouse drag: pan the Timeline horizontally and vertically
        if ui.over(r) && ui.active == 0 && (inp.pressed[2] || (inp.pressed[0] && self.space_down)) {
            ui.active = tid;
            if self.space_down {
                self.space_used = true;
            }
            ui.inp.pressed[0] = false;
            self.tl_drag = Some(TlDrag::Pan { x0: inp.mouse.x, y0: inp.mouse.y, s0: self.tl_scroll, v0: self.tl_vscroll });
        }
        if over_content && inp.pressed[0] && ui.active == 0 {
            ui.active = tid;
            ui.inp.pressed[0] = false;
            let m = inp.mouse;
            self.tl_drag = Some(TlDrag::Scrub);
            if m.y < vy {
                // ruler: scrub
            } else if m.y < cy {
                // video track
                self.sel_clip = None;
                self.sel_trans = None;
                match vrects.iter().rev().find(|(_, cr)| cr.contains(m)) {
                    Some((id, cr)) => {
                        self.sel_vclip = Some(*id);
                        if !self.tl.video_locked {
                            let c = self.proj.video_clips.iter().find(|c| c.id == *id).unwrap();
                            let kind = if (m.x - cr.x).abs() < 6.0 {
                                ClipDrag::TrimIn
                            } else if (m.x - (cr.x + cr.w)).abs() < 6.0 {
                                ClipDrag::TrimOut
                            } else {
                                ClipDrag::Move
                            };
                            let (s0, l0) = (c.start, c.len);
                            self.checkpoint();
                            self.tl_drag = Some(TlDrag::VClip { clip: *id, kind, x0: m.x, start0: s0, len0: l0 });
                        }
                    }
                    None => self.sel_vclip = None,
                }
            } else if m.y < sy || (m.y >= ly && m.y < ty0) {
                // camera / layer animation track: a key goes to its frame
                if let Some((_, gf)) = key_hits.iter().find(|(kr, _)| kr.contains(m)) {
                    let gf = *gf;
                    self.scrub_to(gf);
                    let (pid, start) = self.proj.panel_at_frame(gf);
                    self.select_panel(pid);
                    self.cam_sel = Some(gf - start);
                    self.tl_drag = None;
                }
            } else if m.y < py {
                // scene lane: its right edge retimes the scene
                if let Some((sid, sr)) = scene_rects.iter().find(|(_, sr)| (m.x - (sr.x + sr.w)).abs() < 5.0) {
                    let sid = *sid;
                    let _ = sr;
                    self.checkpoint();
                    self.tl_scene_durs = self.proj.sequences.iter().flat_map(|s| s.scenes.iter()).find(|c| c.id == sid).map(|c| c.panels.iter().map(|p| (p.id, p.duration)).collect()).unwrap_or_default();
                    let total0 = self.tl_scene_durs.iter().map(|d| d.1).sum();
                    self.tl_drag = Some(TlDrag::SceneEnd { scene: sid, x0: m.x, total0 });
                }
            } else if m.y < ly {
                // panels and transitions
                let mut hit = None;
                if let Some((pid, tr)) = trans_rects.iter().find(|(_, tr)| tr.contains(m)) {
                    self.sel_trans = Some(*pid);
                    self.sel_clip = None;
                    self.sel_vclip = None;
                    if (m.x - (tr.x + tr.w)).abs() < 5.0 {
                        let f0 = self.proj.panel(*pid).and_then(|p| p.transition.as_ref()).map(|t| t.frames).unwrap_or(1);
                        self.checkpoint();
                        self.tl_drag = Some(TlDrag::Trans { panel: *pid, f0, x0: m.x });
                    } else {
                        self.tl_drag = None;
                    }
                    hit = Some((*pid, None));
                }
                if hit.is_none() {
                    for (id, rr) in &panel_rects {
                        if (m.x - (rr.x + rr.w)).abs() < 5.0 && m.y >= rr.y {
                            hit = Some((*id, Some(true)));
                            break;
                        }
                    }
                }
                if hit.is_none() {
                    for (id, rr) in &panel_rects {
                        if rr.contains(m) {
                            hit = Some((*id, Some(false)));
                        }
                    }
                }
                match hit {
                    Some((id, Some(true))) => {
                        self.checkpoint();
                        let d = self.proj.panel(id).unwrap().duration;
                        self.tl_drag = Some(TlDrag::Resize { panel: id, dur0: d, x0: m.x });
                    }
                    Some((id, Some(false))) => {
                        if self.playing {
                            self.pause();
                        }
                        self.sel_trans = None;
                        if inp.shift {
                            // Shift / Ctrl+Shift click: every panel from the first one picked to this one
                            self.select_panel_range(id);
                        } else {
                            self.select_panel(id);
                            self.tl_drag = Some(TlDrag::MovePanel { panel: id, x0: m.x, moved: false });
                        }
                    }
                    _ => {}
                }
            } else {
                // audio clips / audio track row selection
                if n_tracks > 0 {
                    let ti = ((m.y - ty0 + vs) / TRACK_H).floor() as isize;
                    if ti >= 0 && (ti as usize) < n_tracks {
                        self.sel_track = ti as usize;
                    }
                }
                let mut hit = None;
                for (cid, ti, cr) in &clip_rects {
                    if cr.contains(m) && m.y >= ty0 {
                        hit = Some((*cid, *ti, *cr));
                    }
                }
                if let Some((cid, ti, cr)) = hit {
                    self.sel_track = ti;
                    self.sel_clip = Some(cid);
                    self.sel_vclip = None;
                    self.sel_trans = None;
                    let locked = self.proj.audio_tracks.iter().any(|t| t.locked && t.clips.iter().any(|c| c.id == cid));
                    if locked {
                        self.say("That track is locked");
                        self.tl_drag = None;
                    } else {
                        let c = self.proj.clip(cid).unwrap().clone();
                        let vyy = cr.y + cr.h - (c.volume / 2.0) * cr.h;
                        let kind = if (m.x - cr.x).abs() < 6.0 {
                            ClipDrag::TrimIn
                        } else if (m.x - (cr.x + cr.w)).abs() < 6.0 {
                            ClipDrag::TrimOut
                        } else if (m.y - vyy).abs() < 4.0 {
                            ClipDrag::Volume
                        } else {
                            ClipDrag::Move
                        };
                        self.checkpoint();
                        self.tl_drag = Some(TlDrag::Clip { clip: cid, kind, x0: m.x, start0: c.start, in0: c.trim_in, out0: c.trim_out, vol0: c.volume, y0: m.y });
                    }
                } else {
                    self.sel_clip = None;
                }
            }
        }
        if ui.active == tid {
            let m = inp.mouse;
            // panel edges (and the playhead) the clips snap to
            let edges: Vec<f32> = {
                let mut e = vec![0.0];
                let mut acc = 0u32;
                for p in self.proj.panels() {
                    acc += p.duration;
                    e.push(acc as f32);
                }
                e.push(self.frame as f32);
                e
            };
            let snap_frames = |f: f32| -> f32 {
                if let Some(e) = edges.iter().find(|e| ((*e - f) * ppf).abs() < 6.0) {
                    return *e;
                }
                f
            };
            match self.tl_drag {
                Some(TlDrag::Scrub) => {
                    let f = to_frame(m.x).floor() as u32;
                    if f != self.frame && self.tl.audio_scrub && !self.playing {
                        // Audio Scrubbing: a short bit of the sound at the new place
                        self.audio_req = Some(AudioReq::Snippet(self.proj.seconds(f)));
                    }
                    self.scrub_to(f);
                }
                Some(TlDrag::Resize { panel, dur0, x0: sx }) => {
                    let d = ((m.x - sx) / ppf).round() as i32;
                    let nd = (dur0 as i32 + d).max(1) as u32;
                    let old = self.proj.panel(panel).map(|p| p.duration).unwrap_or(nd);
                    if old != nd {
                        let end_before = self.proj.panel_start(panel) + old;
                        if let Some(p) = self.proj.panel_mut(panel) {
                            p.duration = nd;
                        }
                        if self.tl.animatic_mode {
                            // Animatic Editing Mode: everything after the panel moves with its end
                            self.ripple(end_before, nd as i64 - old as i64);
                        }
                        self.proj.update_linked_clips();
                        self.dirty = true;
                        self.changed_at = get_time();
                    }
                    ui.want_cursor = miniquad::CursorIcon::EWResize;
                }
                Some(TlDrag::SceneEnd { scene, x0: sx, total0 }) => {
                    let nt = ((total0 as f32 + (m.x - sx) / ppf).round() as i64).max(self.tl_scene_durs.len() as i64) as u32;
                    let k = nt as f32 / total0.max(1) as f32;
                    let durs = self.tl_scene_durs.clone();
                    let mut sum = 0u32;
                    for (n, (pid, d)) in durs.iter().enumerate() {
                        let nd = if n + 1 == durs.len() { (nt.saturating_sub(sum)).max(1) } else { ((*d as f32 * k).round() as u32).max(1) };
                        sum += nd;
                        if let Some(p) = self.proj.panel_mut(*pid) {
                            p.duration = nd;
                        }
                    }
                    let _ = scene;
                    self.proj.update_linked_clips();
                    self.dirty = true;
                    ui.want_cursor = miniquad::CursorIcon::EWResize;
                }
                Some(TlDrag::Trans { panel, f0, x0: sx }) => {
                    let nf = ((f0 as f32 + (m.x - sx) / ppf).round() as i64).max(1) as u32;
                    if let Some(p) = self.proj.panel_mut(panel) {
                        let dmax = p.duration.max(1);
                        if let Some(t) = p.transition.as_mut() {
                            t.frames = nf.min(dmax);
                        }
                    }
                    self.dirty = true;
                }
                Some(TlDrag::VClip { clip, kind, x0: sx, start0, len0 }) => {
                    let df = (m.x - sx) / ppf;
                    let snapping = self.tl.snapping;
                    if let Some(c) = self.proj.video_clips.iter_mut().find(|c| c.id == clip) {
                        match kind {
                            ClipDrag::Move => {
                                let mut s = (start0 as f32 + df).max(0.0);
                                if snapping {
                                    s = snap_frames(s);
                                }
                                c.start = s.round() as u32;
                            }
                            ClipDrag::TrimIn => {
                                let end = start0 + len0;
                                let mut s = (start0 as f32 + df).clamp(0.0, end as f32 - 1.0);
                                if snapping {
                                    s = snap_frames(s);
                                }
                                c.start = (s.round() as u32).min(end - 1);
                                c.len = end - c.start;
                            }
                            _ => {
                                let mut e = (start0 + len0) as f32 + df;
                                if snapping {
                                    e = snap_frames(e);
                                }
                                c.len = ((e.round() as i64 - start0 as i64).max(1)) as u32;
                            }
                        }
                    }
                    self.dirty = true;
                }
                Some(TlDrag::MovePanel { panel, x0: sx, moved }) => {
                    let mv = moved || (m.x - sx).abs() > 6.0;
                    self.tl_drag = Some(TlDrag::MovePanel { panel, x0: sx, moved: mv });
                    if mv {
                        let target = panel_rects.iter().filter(|(id, _)| *id != panel).filter(|(_, rr)| rr.x + rr.w / 2.0 < m.x).count();
                        let others: Vec<&(Id, Rect)> = panel_rects.iter().filter(|(id, _)| *id != panel).collect();
                        let mx = if target < others.len() { others[target].1.x } else { others.last().map(|o| o.1.x + o.1.w).unwrap_or(x0) };
                        draw_rectangle(mx - 1.5, py, 3.0, PANEL_H, C_ACCENT_HI);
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
                    let snapping = self.tl.snapping;
                    let snap = |t: f64| if !snapping || inp.alt { t } else { (snap_frames((t * fps) as f32) as f64).round() / fps };
                    let src_len = self.proj.clip(clip).and_then(|c| self.proj.source(c.source)).map(|s| s.seconds()).unwrap_or(0.0);
                    let target_track = (((m.y - ty0 + vs) / TRACK_H).floor().max(0.0) as usize).min(n_tracks.saturating_sub(1));
                    if let Some(c) = self.proj.clip_mut(clip) {
                        match kind {
                            ClipDrag::Move => c.start = snap((start0 + dt).max(0.0)),
                            ClipDrag::TrimIn => {
                                let ni = snap((in0 + dt).clamp(0.0, out0 - 1.0 / fps));
                                c.trim_in = ni;
                                c.start = (start0 + (ni - in0)).max(0.0);
                            }
                            ClipDrag::TrimOut => c.trim_out = snap((out0 + dt).clamp(in0 + 1.0 / fps, src_len)),
                            ClipDrag::Volume => {
                                let h = TRACK_H - 6.0;
                                c.volume = (vol0 + (y0 - m.y) / h * 2.0).clamp(0.0, 2.0);
                            }
                        }
                    }
                    if kind == ClipDrag::Move {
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
                            if ct != target_track && target_track < n_tracks && !self.proj.audio_tracks[target_track].locked {
                                let pos = self.proj.audio_tracks[ct].clips.iter().position(|c| c.id == clip).unwrap();
                                let c = self.proj.audio_tracks[ct].clips.remove(pos);
                                self.proj.audio_tracks[target_track].clips.push(c);
                            }
                        }
                    }
                    self.dirty = true;
                    self.changed_at = get_time();
                }
                Some(TlDrag::Pan { x0, y0, s0, v0 }) => {
                    self.tl_scroll = (s0 - (m.x - x0)).max(0.0);
                    self.tl_vscroll = (v0 - (m.y - y0)).max(0.0);
                    ui.want_cursor = miniquad::CursorIcon::Move;
                }
                _ => {}
            }
            if !inp.down[0] && !inp.down[2] {
                if let Some(TlDrag::Clip { clip, kind: ClipDrag::Move, .. }) = self.tl_drag {
                    if self.tl.overwrite {
                        self.overwrite_under(clip);
                    }
                }
                if matches!(self.tl_drag, Some(TlDrag::Resize { .. }) | Some(TlDrag::Clip { .. }) | Some(TlDrag::VClip { .. }) | Some(TlDrag::Trans { .. }) | Some(TlDrag::SceneEnd { .. })) {
                    self.touch();
                }
                self.tl_drag = None;
            }
        }
        if let Some(c) = cmd {
            self.run(c);
        }
    }

    /// Animatic Editing Mode: sounds and pictures after `from` move by `delta` frames.
    fn ripple(&mut self, from: u32, delta: i64) {
        let fps = self.proj.fps as f64;
        let from_s = from as f64 / fps;
        for t in self.proj.audio_tracks.iter_mut() {
            for c in t.clips.iter_mut() {
                if c.linked_panel.is_none() && c.start >= from_s - 1e-6 {
                    c.start = (c.start + delta as f64 / fps).max(0.0);
                }
            }
        }
        for c in self.proj.video_clips.iter_mut() {
            if c.start >= from {
                c.start = (c.start as i64 + delta).max(0) as u32;
            }
        }
    }

    /// Overwrite Clips: a dropped sound clip replaces what it covers on its track.
    fn overwrite_under(&mut self, clip: Id) {
        let Some(ti) = self.proj.audio_tracks.iter().position(|t| t.clips.iter().any(|c| c.id == clip)) else { return };
        let me = self.proj.clip(clip).cloned().unwrap();
        let (a, b) = (me.start, me.start + me.length());
        let changed = crate::import::overwrite_track_range(&mut self.proj.audio_tracks[ti].clips, Some(clip), a, b);
        if changed > 0 {
            self.say(format!("The clip overwrote {changed} clip{} under it", if changed == 1 { "" } else { "s" }));
        }
    }

    /// The bar under the timeline.
    fn timeline_bar(&mut self, ui: &mut Ui, bar: Rect, x0: f32, cw: f32, span: f32) {
        draw_rectangle(bar.x, bar.y, bar.w, bar.h, C_HEADER);
        draw_line(bar.x, bar.y, bar.x + bar.w, bar.y, 1.0, C_BORDER);
        let b = |x: f32| Rect::new(x, bar.y + 2.0, 22.0, 20.0);
        let mut x = bar.x + 6.0;
        let toggle = |ui: &mut Ui, key: &str, icon: Icon, tip: &str, v: &mut bool, x: &mut f32| {
            if ui.icon_button(key, b(*x), icon, tip, *v) {
                *v = !*v;
            }
            *x += 24.0;
        };
        let mut o = self.tl.clone();
        toggle(ui, "tl_scrub", Icon::Sound, "Audio Scrubbing: hear the sound while dragging the playhead", &mut o.audio_scrub, &mut x);
        toggle(ui, "tl_snap", Icon::Snap, "Snapping: clips snap to frames, panel edges and the playhead", &mut o.snapping, &mut x);
        toggle(ui, "tl_overwrite", Icon::Overwrite, "Overwrite Clips: a dropped sound clip replaces what it covers", &mut o.overwrite, &mut x);
        toggle(ui, "tl_animatic", Icon::AnimaticMode, "Animatic Editing Mode: retiming a panel moves the sounds and pictures after it", &mut o.animatic_mode, &mut x);
        self.tl = o;
        if ui.icon_button("tl_menu", b(x), Icon::TimelineMenu, "Timeline menu", false) {
            self.timeline_menu(vec2(x, bar.y - 330.0));
        }
        x += 30.0;
        if ui.icon_button("tl_resetzoom", b(x), Icon::ZoomIn, "Reset zoom: fit the whole animatic", false) {
            self.timeline_fit(bar.w);
        }
        x += 26.0;
        let mut lz = self.ppf.ln();
        if ui.slider("tl_zoom_slider", Rect::new(x, bar.y + 3.0, 110.0, 18.0), &mut lz, (0.3f32).ln(), (40.0f32).ln()) {
            // zoom around the playhead
            let f = self.frame as f32;
            let px = f * self.ppf - self.tl_scroll;
            self.ppf = lz.exp().clamp(0.3, 40.0);
            self.tl_scroll = (f * self.ppf - px).max(0.0);
        }
        // horizontal scrollbar under the tracks
        let sb = Rect::new(x0.max(x + 120.0), bar.y + 8.0, (bar.x + bar.w - 8.0 - x0.max(x + 120.0)).max(20.0), 8.0);
        draw_rectangle(sb.x, sb.y, sb.w, sb.h, Color::new(0.18, 0.18, 0.18, 1.0));
        let frac = (cw / span).clamp(0.05, 1.0);
        let tw = sb.w * frac;
        let maxs = (span - cw).max(1.0);
        let tx = sb.x + (self.tl_scroll / maxs).clamp(0.0, 1.0) * (sb.w - tw);
        let thumb = Rect::new(tx, sb.y, tw, sb.h);
        draw_rectangle(thumb.x, thumb.y, thumb.w, thumb.h, C_HOVER);
        ui.rects.insert("tl_scrollbar".into(), thumb);
        let sid = hid("tl_scrollbar");
        if ui.clicked(sid, thumb) {
            self.tl_drag = Some(TlDrag::ScrollBar { x0: ui.inp.mouse.x, s0: self.tl_scroll });
        }
        if let Some(TlDrag::ScrollBar { x0: mx0, s0 }) = self.tl_drag {
            if ui.inp.down[0] {
                let d = (ui.inp.mouse.x - mx0) / (sb.w - tw).max(1.0) * maxs;
                self.tl_scroll = (s0 + d).clamp(0.0, maxs);
            } else {
                self.tl_drag = None;
            }
        }
    }
}
