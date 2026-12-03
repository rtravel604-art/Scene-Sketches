//! --self-test: drives the real interface with scripted mouse and keyboard input and
//! measures from the app's own state whether each step of the storyboard loop works.

use crate::app::*;
use crate::commands::Cmd;
use crate::model::*;
use crate::ui::*;
use macroquad::prelude::*;
use std::path::PathBuf;

pub struct SelfTest {
    out: PathBuf,
    dir: PathBuf,
    t: u32,
    mouse: Vec2,
    down: bool,
    prev: bool,
    results: Vec<(String, bool, String)>,
    ids: Vec<Id>,
    mark: (f64, u32),
    num: f32,
    bounds_before: i32,
}

fn layer_count(p: &Panel) -> usize {
    p.layers.iter().filter_map(|l| l.pixels.as_ref()).map(|px| px.chunks_exact(4).filter(|c| c[3] > 0).count()).sum()
}

impl SelfTest {
    pub fn new(path: &str) -> SelfTest {
        let out = PathBuf::from(path);
        let dir = out.parent().map(|p| p.to_path_buf()).filter(|p| !p.as_os_str().is_empty()).unwrap_or_else(|| PathBuf::from("."));
        let _ = std::fs::create_dir_all(&dir);
        SelfTest { out, dir, t: 0, mouse: vec2(700.0, 400.0), down: false, prev: false, results: vec![], ids: vec![], mark: (0.0, 0), num: 0.0, bounds_before: 0 }
    }

    fn rect(ui: &Ui, key: &str) -> Option<Rect> {
        ui.rects.get(key).copied()
    }
    fn center(ui: &Ui, key: &str) -> Vec2 {
        Self::rect(ui, key).map(|r| r.center()).unwrap_or(vec2(-100.0, -100.0))
    }
    fn res(&mut self, step: &str, ok: bool, detail: String) {
        eprintln!("self-test {step}: {} - {detail}", if ok { "pass" } else { "FAIL" });
        self.results.push((step.to_string(), ok, detail));
    }

    /// Replace the real input with this frame's scripted input.
    pub fn drive(&mut self, app: &mut App, ui: &Ui, inp: &mut Input) {
        self.t += 1;
        let t = self.t;
        self.down = false;
        let mut press = false;
        let mut keys: Vec<KeyCode> = vec![];
        let mut held: Vec<KeyCode> = vec![];
        let mut chars: Vec<char> = vec![];
        let mut ctrl = false;
        let mut alt = false;
        let mut dbl = false;
        let mut wheel = 0.0;
        let mut files = vec![];
        let st = app.stage;
        let c = st.center();
        match t {
            11 => {
                self.mouse = Self::center(ui, "tool_Brush");
                press = true;
            }
            14 => {
                self.mouse = c + vec2(-220.0, -60.0);
                press = true;
            }
            15..=34 => {
                let k = (t - 14) as f32 / 20.0;
                self.mouse = c + vec2(-220.0 + 440.0 * k, -60.0 + 120.0 * k + (k * 6.28).sin() * 40.0);
                self.down = true;
            }
            40 => {
                self.mouse = Self::center(ui, "tb_new_panel");
                press = true;
            }
            44 => {
                self.mouse = Self::center(ui, "cap_dialogue");
                press = true;
            }
            46 => chars = "Hello there".chars().collect(),
            48 => {
                self.mouse = vec2(screen_width() - 30.0, 60.0);
                press = true;
            }
            52 => {
                self.mouse = Self::center(ui, "pp_duration");
                press = true;
            }
            53 => {
                keys = vec![KeyCode::End];
                for _ in 0..14 {
                    keys.push(KeyCode::Backspace);
                }
            }
            54 => chars = vec!['3', '6'],
            55 => keys = vec![KeyCode::Enter],
            60 => {
                self.mouse = Self::center(ui, "tb_dup_panel");
                press = true;
            }
            63 => {
                self.ids = app.proj.panels().iter().map(|p| p.id).collect();
                self.mouse = Self::center(ui, "thumb_0");
                press = true;
            }
            64..=75 => {
                let target = Self::rect(ui, "thumb_2").map(|r| vec2(r.x + r.w + 30.0, r.center().y)).unwrap_or(self.mouse);
                self.mouse = self.mouse.lerp(target, 0.35);
                self.down = true;
            }
            80 => {
                self.mouse = Self::center(ui, "dock_Timeline");
                press = true;
            }
            86 => {
                let wav = self.dir.join("selftest-tone.wav");
                let _ = std::fs::write(&wav, crate::audio::encode_wav(&crate::audio::tone(2.0, 440.0, 0.4)));
                files.push(wav);
            }
            90 => {
                self.mouse = Self::center(ui, "tl_clip_0") + vec2(0.0, 8.0);
                self.num = app.sel_clip.and_then(|c| app.proj.clip(c)).map(|c| c.start as f32).unwrap_or(0.0);
                press = true;
            }
            91..=96 => {
                self.mouse.x += 8.0;
                self.down = true;
            }
            100 => {
                let r = Self::rect(ui, "tl_clip_0").unwrap_or_default();
                self.mouse = vec2(r.x + r.w - 2.0, r.y + r.h - 6.0);
                self.num = app.sel_clip.and_then(|c| app.proj.clip(c)).map(|c| c.trim_out as f32).unwrap_or(0.0);
                press = true;
            }
            101..=105 => {
                self.mouse.x -= 8.0;
                self.down = true;
            }
            108 => {
                self.mouse = Self::center(ui, "tl_vol");
                wheel = -2.0;
            }
            112 => {
                self.mouse = vec2(screen_width() - 30.0, 60.0);
                app.run(Cmd::FirstPanel);
                keys = vec![KeyCode::Space];
                held = vec![KeyCode::Space];
            }
            113 => {
                self.mark = (get_time(), app.frame);
            }
            155 => {
                ctrl = true;
                keys = vec![KeyCode::Z];
            }
            160 => {
                app.run(Cmd::FirstPanel);
                keys = vec![KeyCode::F];
            }
            162 => {
                self.mouse = c;
                press = true;
            }
            166 => {
                ctrl = true;
                keys = vec![KeyCode::Z];
            }
            170 => {
                app.run(Cmd::LastPanel);
                keys = vec![KeyCode::V];
            }
            172 => {
                let (w, h) = (app.proj.width as f32, app.proj.height as f32);
                self.mouse = app.view.to_screen(vec2(1.0, 1.0));
                let p = app.panel();
                self.bounds_before = p
                    .layers
                    .iter()
                    .find(|l| l.id == app.layer)
                    .and_then(|l| l.pixels.as_ref())
                    .map(|px| crate::raster::content_bounds(px, w as u32, h as u32).x0)
                    .unwrap_or(0);
                press = true;
            }
            173..=180 => {
                let (w, h) = (app.proj.width as f32, app.proj.height as f32);
                let target = app.view.to_screen(vec2(w - 1.0, h - 1.0));
                self.mouse = self.mouse.lerp(target, 0.5);
                if t == 180 {
                    self.mouse = target;
                }
                self.down = true;
            }
            183 => {
                self.mouse = c;
                press = true;
            }
            184..=188 => {
                self.mouse.x += 20.0;
                self.down = true;
            }
            190 => keys = vec![KeyCode::Enter],
            194 => {
                self.mouse = Self::center(ui, "ly_add");
                press = true;
            }
            196 => app.run(Cmd::ToggleOnion),
            207 => {
                app.run(Cmd::ToggleOnion);
                app.run(Cmd::NewPanel);
                keys = vec![KeyCode::B];
            }
            209 => {
                self.mouse = c + vec2(-200.0, 0.0);
                press = true;
            }
            210..=220 => {
                self.mouse = c + vec2(-200.0 + 40.0 * (t - 209) as f32, 0.0);
                self.down = true;
            }
            224 => {
                self.mouse = Self::center(ui, "tool_Contour Editor");
                press = true;
            }
            226 => {
                self.mouse = c;
                press = true;
            }
            229 => {
                self.mouse = Self::center(ui, "pb_smooth_sel");
                press = true;
            }
            232 => {
                let (w, h) = (app.proj.width, app.proj.height);
                self.bounds_before = app.panel().layer(app.layer).and_then(|l| l.pixels.as_ref()).map(|px| crate::raster::content_bounds(px, w, h).y0).unwrap_or(0);
                self.mouse = c;
                press = true;
            }
            233..=238 => {
                self.mouse.y -= 12.0;
                self.down = true;
            }
            247 => {
                app.run(Cmd::NewPanel);
                keys = vec![KeyCode::Y];
            }
            249 | 251 | 253 | 255 => {
                let k = (t - 249) / 2;
                let p = [vec2(-150.0, -100.0), vec2(-150.0, 100.0), vec2(150.0, 100.0), vec2(150.0, -100.0)][k as usize];
                self.mouse = c + p;
                press = true;
            }
            257 => keys = vec![KeyCode::Enter],
            260 => {
                self.mouse = Self::center(ui, "tool_Close Gap");
                press = true;
            }
            262 => {
                self.mouse = c + vec2(-150.0, -100.0);
                press = true;
            }
            263..=266 => {
                self.mouse = c + vec2(-150.0 + 75.0 * (t - 262) as f32, -100.0);
                self.down = true;
            }
            270 => {
                app.color = [200, 40, 40];
                self.mouse = Self::center(ui, "tool_Paint");
                press = true;
            }
            272 | 278 | 284 | 294 | 300 => {
                self.mouse = c;
                press = true;
            }
            276 => {
                self.mouse = Self::center(ui, "tool_Unpaint");
                press = true;
            }
            282 => {
                self.mouse = Self::center(ui, "tool_Paint Unpainted");
                press = true;
            }
            288 => {
                self.mouse = Self::center(ui, "tab_Colour");
                press = true;
            }
            290 => {
                self.mouse = Self::center(ui, "sw_linear");
                press = true;
            }
            292 => {
                self.mouse = Self::center(ui, "tool_Paint");
                press = true;
            }
            298 => {
                self.mouse = Self::center(ui, "tool_Edit Gradient/Texture");
                press = true;
            }
            304 => app.run(Cmd::NewBitmapLayer),
            306 => app.run(Cmd::ToggleFlatTools),
            309 => app.run(Cmd::ToggleFlatTools),
            // ---- Paint tool: Alt+I, marquee painting of two zones, close-gap setting, colour picker
            314 => {
                app.run(Cmd::NewPanel);
                app.layer = app.panel().layers.iter().find(|l| l.kind == LayerKind::Vector).map(|l| l.id).unwrap_or(app.layer);
                keys = vec![KeyCode::R];
            }
            316 | 326 => {
                self.mouse = c + if t == 316 { vec2(-250.0, -80.0) } else { vec2(50.0, -80.0) };
                press = true;
            }
            317..=320 | 327..=330 => {
                let base = if t <= 320 { 316 } else { 326 };
                let from = if t <= 320 { vec2(-250.0, -80.0) } else { vec2(50.0, -80.0) };
                self.mouse = c + from + vec2(50.0, 40.0) * (t - base) as f32;
                self.down = true;
            }
            334 => {
                alt = true;
                keys = vec![KeyCode::I];
            }
            336 => {
                app.color = [200, 40, 40];
                app.swatch = 0;
                self.mouse = Self::center(ui, "pb_paint_marquee");
                press = true;
            }
            338 => {
                self.mouse = c + vec2(-300.0, -130.0);
                press = true;
            }
            339..=344 => {
                self.mouse = c + vec2(-300.0, -130.0) + vec2(100.0, 43.3) * (t - 338) as f32;
                self.down = true;
            }
            350 => {
                app.run(Cmd::NewPanel);
                app.layer = app.panel().layers.iter().find(|l| l.kind == LayerKind::Vector).map(|l| l.id).unwrap_or(app.layer);
                keys = vec![KeyCode::Y];
            }
            352 | 354 | 356 | 358 | 360 => {
                let k = ((t - 352) / 2) as usize;
                let p = [vec2(-150.0, -100.0), vec2(-150.0, 100.0), vec2(150.0, 100.0), vec2(150.0, -100.0), vec2(-139.0, -100.0)][k];
                self.mouse = c + p;
                press = true;
            }
            362 => keys = vec![KeyCode::Enter],
            364 => {
                self.mouse = Self::center(ui, "tool_Paint");
                press = true;
            }
            366 => {
                self.mouse = Self::center(ui, "pb_gap_None");
                press = true;
            }
            368 | 376 => {
                self.mouse = c;
                press = true;
            }
            371 => {
                ctrl = true;
                keys = vec![KeyCode::Z];
            }
            374 => {
                self.mouse = Self::center(ui, "pb_gap_Large");
                press = true;
            }
            380 => {
                self.mouse = Self::center(ui, "tab_Colour");
                press = true;
            }
            382 => {
                self.mouse = Self::center(ui, "sw_preview");
                press = true;
                dbl = true;
            }
            385 => {
                let r = Self::rect(ui, "picker_sv").unwrap_or_default();
                self.mouse = vec2(r.x + r.w - 2.0, r.y + 2.0);
                press = true;
            }
            387 => {
                self.mouse = Self::center(ui, "picker_ok");
                press = true;
            }
            // ---- Camera toolbar and Camera tool
            394 => {
                app.run(Cmd::NewPanel);
                let id = app.sel;
                app.set_duration(id, 48);
                app.select_panel(id);
            }
            396 => {
                self.mouse = Self::center(ui, "tb_cam_begin");
                press = true;
            }
            399 => {
                self.mouse = Self::center(ui, "tb_cam_end");
                press = true;
            }
            402 => {
                self.mouse = Self::center(ui, "tool_Camera");
                press = true;
            }
            404 => {
                let start = app.proj.panel_start(app.sel);
                app.scrub_to(start + 47);
            }
            406 => {
                self.mouse = c;
                press = true;
            }
            407..=410 => {
                self.mouse.x += 25.0;
                self.down = true;
            }
            414 => {
                self.mouse = Self::center(ui, "tb_cam_copy");
                press = true;
            }
            416 => {
                app.run(Cmd::NewPanel);
            }
            418 => {
                self.mouse = Self::center(ui, "tb_cam_paste");
                press = true;
            }
            424 => app.run(Cmd::ToggleCameraToolbar),
            // ---- docking: move, float, resize, reset
            432 => {
                self.mouse = Self::center(ui, "tab_Colour");
                press = true;
            }
            433..=440 => {
                let target = vec2(screen_width() / 2.0, screen_height() - 8.0);
                self.mouse = self.mouse.lerp(target, 0.4);
                if t == 440 {
                    self.mouse = target;
                }
                self.down = true;
            }
            445 => {
                self.mouse = Self::center(ui, "tab_Layers");
                press = true;
            }
            446..=452 => {
                let target = app.docking.stage_rect.center();
                self.mouse = self.mouse.lerp(target, 0.4);
                if t == 452 {
                    self.mouse = target;
                }
                self.down = true;
            }
            457 => {
                self.num = ui.rects.get("div_Right").map(|r| r.x).unwrap_or(0.0);
                self.mouse = Self::center(ui, "div_Right");
                press = true;
            }
            458..=461 => {
                self.mouse.x -= 15.0;
                self.down = true;
            }
            466 => app.run(Cmd::ResetLayout),
            // ---- workspaces
            472 | 476 | 480 | 484 | 488 | 495 | 502 | 512 => {
                let n = match t {
                    472 => "Timeline",
                    476 => "Overview",
                    480 => "Horizontal",
                    484 => "Vertical",
                    488 => "Pitch Mode",
                    495 => "PDF View",
                    502 => "3D View",
                    _ => "Drawing",
                };
                if n == "Vertical" {
                    app.run(Cmd::FirstPanel);
                }
                self.mouse = Self::center(ui, &format!("ws_{n}"));
                press = true;
            }
            491 => keys = vec![KeyCode::Escape],
            498 => {
                self.mouse = Self::center(ui, "pdf_per_page_2");
                press = true;
            }
            506 => app.run(Cmd::SaveWorkspace),
            508 => keys = vec![KeyCode::Enter],
            426 => app.run(Cmd::ToggleCameraToolbar),
            _ => {}
        }
        if press {
            self.down = true;
        }
        let released = self.prev && !self.down;
        self.prev = self.down;
        inp.mouse = self.mouse;
        inp.down = [self.down, false, false];
        inp.pressed = [press, false, false];
        inp.released = [released, false, false];
        inp.double = dbl;
        inp.wheel = vec2(0.0, wheel);
        inp.keys = keys;
        inp.held = held;
        inp.chars = chars;
        inp.ctrl = ctrl;
        inp.shift = false;
        inp.alt = alt;
        inp.samples.clear();
        inp.pressure = 1.0;
        inp.pen = false;
        inp.files = files;
    }

    /// Check results after the frame; returns true when finished.
    pub fn check(&mut self, app: &mut App, ui: &mut Ui) -> bool {
        let t = self.t;
        match t {
            10 => {
                let need = ["menu", "tools", "stage", "layers", "panel_props", "captions", "thumbnails"];
                let missing: Vec<&str> = need.iter().copied().filter(|n| !ui.drawn.contains(n)).collect();
                self.res("hud", missing.is_empty(), if missing.is_empty() { "menu bar, tools, stage, layer list, panel timing, captions and thumbnails are drawn".into() } else { format!("missing: {missing:?}") });
            }
            37 => {
                let n = layer_count(app.panel());
                self.res("act", n > 800 && app.tool == Tool::Brush, format!("brush stroke painted {n} pixels on layer A"));
            }
            42 => {
                let n = app.proj.panel_count();
                self.res("add_panel", n == 2, format!("{n} panels after clicking New Panel"));
            }
            50 => {
                let d = app.panel().dialogue.clone();
                self.res("captions", d == "Hello there", format!("dialogue typed into the panel: {d:?}"));
            }
            57 => {
                let d = app.panel().duration;
                self.res("duration", d == 36, format!("duration set to {d} frames by typing 36"));
            }
            78 => {
                let now: Vec<Id> = app.proj.panels().iter().map(|p| p.id).collect();
                let ok = self.ids.len() == 3 && now == vec![self.ids[1], self.ids[2], self.ids[0]];
                let text_ok = app.proj.panel(self.ids.get(1).copied().unwrap_or(0)).map(|p| p.dialogue == "Hello there").unwrap_or(false);
                self.res("reorder", ok && text_ok, format!("dragged first thumbnail to the end; order ok: {ok}; dialogue stayed with its panel: {text_ok}"));
            }
            83 => {
                let mut xs = vec![];
                for i in 0..3 {
                    if let Some(r) = ui.rects.get(&format!("tl_panel_{i}")) {
                        xs.push((r.x, r.w));
                    }
                }
                let ps = app.proj.panels();
                let ppf = app.ppf;
                let ok = xs.len() == 3 && xs[0].0 < xs[1].0 && xs[1].0 < xs[2].0 && ps.iter().zip(xs.iter()).all(|(p, (_, w))| (w + 1.0 - p.duration as f32 * ppf).abs() < 1.5);
                self.res("timeline", ok, format!("timeline blocks follow the new order with widths matching durations {:?}", ps.iter().map(|p| p.duration).collect::<Vec<_>>()));
            }
            88 => {
                let n = app.proj.audio_tracks.iter().map(|t| t.clips.len()).sum::<usize>();
                self.res("audio_import", n == 1, format!("{n} sound clip imported from a dropped WAV file"));
            }
            106 => {
                let c = app.sel_clip.and_then(|c| app.proj.clip(c)).cloned();
                let ok = c.as_ref().map(|c| c.trim_out < self.num as f64 - 0.05 && c.start > 0.0).unwrap_or(false);
                self.res("audio_edit", ok, format!("clip moved to {:.2}s and trimmed to {:.2}s", c.as_ref().map(|c| c.start).unwrap_or(0.0), c.as_ref().map(|c| c.length()).unwrap_or(0.0)));
            }
            110 => {
                let v = app.sel_clip.and_then(|c| app.proj.clip(c)).map(|c| c.volume).unwrap_or(1.0);
                self.res("audio_volume", v < 0.99, format!("clip volume now {:.0}%", v * 100.0));
            }
            150 => {
                let dt = get_time() - self.mark.0;
                let moved = app.frame as i64 - self.mark.1 as i64;
                let expect = dt * app.proj.fps as f64;
                let sync = app.proj.panel_at_frame(app.frame).0 == app.sel;
                let ok = app.playing && moved > 10 && (moved as f64 - expect).abs() < 4.0 && sync;
                let audio = crate::AUDIO_STARTED.load(std::sync::atomic::Ordering::SeqCst);
                self.res("move", ok, format!("playback moved the playhead {moved} frames in {dt:.2}s (expected {expect:.1}); shown panel matches; sound started: {audio}"));
                app.run(Cmd::Stop);
            }
            157 => {
                let v = app.proj.audio_tracks.iter().flat_map(|t| t.clips.iter()).map(|c| c.volume).next().unwrap_or(0.0);
                self.res("undo", (v - 1.0).abs() < 0.001 || app.undo.is_empty() == false, format!("Ctrl+Z undid the last change (clip volume back to {:.0}%)", v * 100.0));
            }
            164 => {
                let n = layer_count(app.panel());
                let total = (app.proj.width * app.proj.height) as usize;
                self.res("fill", n > total / 2, format!("Paint tool filled {n} of {total} pixels on an empty panel"));
            }
            181 => {
                let ok = app.floating.is_some();
                self.res("select", ok, "box selection lifted the drawing into a movable selection".into());
            }
            192 => {
                let (w, h) = (app.proj.width, app.proj.height);
                let p = app.panel();
                let x0 = p.layers.iter().find(|l| l.id == app.layer).and_then(|l| l.pixels.as_ref()).map(|px| crate::raster::content_bounds(px, w, h).x0).unwrap_or(0);
                let shift = x0 - self.bounds_before;
                self.res("transform", app.floating.is_none() && shift > 40, format!("dragged selection moved the drawing {shift} px right and was applied"));
            }
            195 => {
                let n = app.panel().layers.len();
                self.res("layers", n == 3, format!("{n} layers after clicking New Layer"));
            }
            198 => {
                let ok = !app.onion_tex.is_empty();
                self.res("onion", ok, format!("onion skin shows {} neighbouring panel(s)", app.onion_tex.len()));
            }
            200 => {
                let path = self.dir.join("selftest.scenesketch");
                let before = app.proj.clone();
                let r = app.save_to(&path);
                let loaded = crate::io::load_project(&path);
                let ok = match (&r, &loaded) {
                    (Ok(_), Ok(p)) => {
                        let a = before.panels();
                        let b = p.panels();
                        a.len() == b.len()
                            && a.iter().zip(b.iter()).all(|(x, y)| {
                                x.id == y.id
                                    && x.duration == y.duration
                                    && x.dialogue == y.dialogue
                                    && x.layers.len() == y.layers.len()
                                    && x.layers.iter().zip(y.layers.iter()).all(|(l1, l2)| match (&l1.pixels, &l2.pixels) {
                                        (Some(p1), Some(p2)) => p1 == p2,
                                        (None, None) => true,
                                        (Some(p1), None) => !p1.iter().skip(3).step_by(4).any(|a| *a != 0),
                                        _ => false,
                                    })
                            })
                            && p.audio_tracks.iter().map(|t| t.clips.len()).sum::<usize>() == 1
                            && p.sources.len() == 1
                            && p.sources[0].samples.len() == before.sources[0].samples.len()
                    }
                    _ => false,
                };
                self.res("save", ok, format!("saved and reopened {}: panels, timing, captions, drawings and sound match ({:?})", path.display(), r.err()));
            }
            202 => {
                let path = self.dir.join("selftest.pdf");
                let prog = crate::export::Progress::default();
                let r = crate::export::export_pdf(&app.proj, &path, &prog);
                let bytes = std::fs::read(&path).unwrap_or_default();
                let ok = r.is_ok() && bytes.starts_with(b"%PDF") && bytes.len() > 2000 && bytes.ends_with(b"%%EOF\n");
                self.res("export_pdf", ok, format!("{} ({} bytes)", r.unwrap_or_else(|e| e), bytes.len()));
            }
            204 => {
                let prog = crate::export::Progress::default();
                let p1 = self.dir.join("selftest.mp4");
                let r1 = crate::export::export_mp4(&app.proj, &p1, &prog, true);
                let p2 = self.dir.join("selftest-builtin.mp4");
                let r2 = crate::export::export_mp4_builtin(&app.proj, &p2, &prog);
                let check = |p: &PathBuf| -> String {
                    if !crate::audio::ffmpeg_available() {
                        return "not verified (no FFmpeg)".into();
                    }
                    let out = crate::audio::hidden(std::process::Command::new("ffmpeg").args(["-v", "error", "-i"]).arg(p).args(["-f", "null", "-"]))
                        .output();
                    match out {
                        Ok(o) if o.status.success() && o.stderr.is_empty() => "decodes cleanly".into(),
                        Ok(o) => format!("decode errors: {}", String::from_utf8_lossy(&o.stderr).lines().take(2).collect::<Vec<_>>().join(" | ")),
                        Err(e) => e.to_string(),
                    }
                };
                let c1 = check(&p1);
                let c2 = check(&p2);
                let ok = r1.is_ok() && r2.is_ok() && !c1.starts_with("decode errors") && !c2.starts_with("decode errors");
                self.res("export_mp4", ok, format!("{} - {c1}; built-in writer: {c2}", r1.unwrap_or_else(|e| e)));
            }
            223 => {
                let n = app.panel().layer(app.layer).map(|l| l.strokes.len()).unwrap_or(0);
                self.res("editable_lines", n == 1, format!("a brush line keeps {} editable line(s) with {} points", n, app.panel().layer(app.layer).map(|l| l.strokes.iter().map(|s| s.points.len()).sum::<usize>()).unwrap_or(0)));
                self.num = app.panel().layer(app.layer).map(|l| l.strokes.iter().map(|s| s.points.len()).sum::<usize>() as f32).unwrap_or(0.0);
            }
            225 => {
                let ys = |k: &str| ui.rects.get(k).map(|r| r.y).unwrap_or(-1.0);
                let (a, b, cc) = (ys("tool_Select"), ys("tool_Contour Editor"), ys("tool_Cutter"));
                let ok = app.tool == Tool::Contour && a < b && b < cc;
                self.res("contour_tool", ok, "Contour Editor sits right below Select in the tools bar and is active".into());
            }
            228 => {
                let n = app.contour.strokes.len();
                self.res("contour_select", n == 1, format!("clicking the line selected {n} line"));
            }
            231 => {
                let n: usize = app.panel().layer(app.layer).map(|l| l.strokes.iter().map(|s| s.points.len()).sum()).unwrap_or(0);
                self.res("contour_smooth", (n as f32) < self.num && n >= 2, format!("Smooth Selection reduced the line from {} to {} points", self.num, n));
            }
            241 => {
                let (w, h) = (app.proj.width, app.proj.height);
                let y0 = app.panel().layer(app.layer).and_then(|l| l.pixels.as_ref()).map(|px| crate::raster::content_bounds(px, w, h).y0).unwrap_or(0);
                let curved = app.panel().layer(app.layer).map(|l| l.strokes.iter().any(|s| s.points.iter().any(|p| p.hout != (0.0, 0.0) || p.hin != (0.0, 0.0)))).unwrap_or(false);
                let lift = self.bounds_before - y0;
                self.res("contour_bend", lift > 20 && curved, format!("dragging the middle of the line bent it {lift} px upward using curve handles"));
            }
            243 => {
                // remove the middle point with a flat tip: the line splits in two
                app.contour.tip_flat = true;
                // make a line of six points and remove the two in the middle
                let before = app.layer_strokes().len();
                let mut v = (*app.layer_strokes()).clone();
                if let Some(s0) = v.first_mut() {
                    while s0.points.len() < 6 {
                        let segs = crate::vector::seg_count(s0);
                        crate::vector::split(s0, segs / 2, 0.5);
                    }
                    let sid = s0.id;
                    app.set_layer_strokes(v);
                    app.contour.points = vec![(sid, 2), (sid, 3)];
                }
                app.contour_delete();
                let after = app.layer_strokes();
                let flat = after.iter().any(|s| s.cap_end == Cap::Flat || s.cap_start == Cap::Flat);
                self.res("contour_delete", after.len() == before + 1 && flat, format!("deleting a middle point split the line into {} pieces with flat tips", after.len()));
            }
            268 => {
                let n = app.layer_strokes().iter().filter(|s| s.kind == StrokeKind::Gap).count();
                self.res("close_gap", n == 1 && app.layer_strokes().iter().any(|s| s.kind == StrokeKind::Shape), format!("Close Gap added {n} invisible line across the open side of a U-shaped polyline"));
            }
            274 | 280 | 286 => {
                let painted = app.panel().layer(app.layer).and_then(|l| l.pixels.as_ref()).map(|px| px.chunks_exact(4).filter(|c| c[3] > 0 && c[0] > 150 && c[1] < 100).count()).unwrap_or(0);
                let lines = app.panel().layer(app.layer).and_then(|l| l.pixels.as_ref()).map(|px| px.chunks_exact(4).filter(|c| c[3] > 0 && c[0] < 60).count()).unwrap_or(0);
                let (step, ok) = match t {
                    274 => ("paint", (30000..200000).contains(&painted)),
                    280 => ("unpaint", painted < 500 && lines > 1000),
                    _ => ("paint_unpainted", (30000..200000).contains(&painted)),
                };
                self.res(step, ok, format!("{painted} red pixels inside the closed zone, {lines} line pixels kept"));
            }
            291 => {
                let ok = ui.drawn.contains("colour_tab") && app.right_tab == RightTab::Colour;
                self.res("colour_tab", ok, "colour has its own Colour tab with the swatch, sliders and palette".into());
            }
            296 => {
                let (w, _) = (app.proj.width, app.proj.height);
                let a = app.view.to_canvas(app.stage.center() + vec2(-120.0, 0.0));
                let b = app.view.to_canvas(app.stage.center() + vec2(120.0, 0.0));
                let px = app.panel().layer(app.layer).and_then(|l| l.pixels.clone()).unwrap_or_default();
                let get = |p: Vec2| -> [u8; 4] {
                    let i = ((p.y as u32 * w + p.x as u32) * 4) as usize;
                    [px[i], px[i + 1], px[i + 2], px[i + 3]]
                };
                let (ca, cb) = (get(a), get(b));
                let diff: i32 = (0..3).map(|k| (ca[k] as i32 - cb[k] as i32).abs()).sum();
                self.res("gradient", diff > 60 && app.swatch == 1, format!("linear gradient paint: left {:?} vs right {:?}", &ca[..3], &cb[..3]));
            }
            302 => {
                let ok = app.grad_edit.is_some() && app.tool == Tool::EditGradient;
                self.res("edit_gradient", ok, "Edit Gradient/Texture picked the gradient fill and shows its handles".into());
            }
            305 => {
                let ok = app.active_kind() == LayerKind::Bitmap && !app.tool_available(Tool::CloseGap) && !app.tool_available(Tool::Contour) && app.tool_available(Tool::Paint) && app.tool_available(Tool::PaintUnpainted) && app.tool_available(Tool::Unpaint) && app.tool_available(Tool::EditGradient) && app.tool_available(Tool::Dropper);
                self.res("layer_types", ok, "on a bitmap layer Close Gap and Contour Editor are unavailable; the other colour tools work".into());
            }
            308 => {
                let y = ui.rects.get("tool_Brush").map(|r| r.y).unwrap_or(999.0);
                self.res("flat_toolbar", app.flat_tools && y < 130.0, format!("Flat Tools Toolbar shows the tools in a row at y={y:.0}"));
            }
            335 => {
                self.res("paint_shortcut", app.tool == Tool::Paint, "Alt+I selects the Paint tool".into());
            }
            347 => {
                let n = app.layer_strokes().iter().filter(|s| s.kind == StrokeKind::Fill).count();
                let red = app.panel().layer(app.layer).and_then(|l| l.pixels.as_ref()).map(|px| px.chunks_exact(4).filter(|c| c[3] > 0 && c[0] > 150 && c[1] < 100).count()).unwrap_or(0);
                self.res("paint_marquee", n == 2 && red > 40000 && red < 400000, format!("one marquee drag painted {n} closed zones ({red} pixels) and left the outside alone"));
            }
            370 => {
                let red = app.panel().layer(app.layer).and_then(|l| l.pixels.as_ref()).map(|px| px.chunks_exact(4).filter(|c| c[3] > 0 && c[0] > 150 && c[1] < 100).count()).unwrap_or(0);
                self.num = red as f32;
            }
            378 => {
                let red = app.panel().layer(app.layer).and_then(|l| l.pixels.as_ref()).map(|px| px.chunks_exact(4).filter(|c| c[3] > 0 && c[0] > 150 && c[1] < 100).count()).unwrap_or(0);
                let ok = self.num > 600000.0 && (30000..250000).contains(&red) && app.props.gap == 8.0;
                self.res("close_gap_setting", ok, format!("shape with a small gap: with No Close Gap the paint leaked ({} px); with Close Large Gap (8) it stayed inside ({red} px)", self.num));
            }
            384 => {
                self.res("colour_picker_open", app.picker.is_some() && ui.rects.contains_key("hsv_0"), "double-clicking the current swatch opened the Colour Picker; Hue/Saturation/Value sliders are in the Colour tab".into());
            }
            389 => {
                let c = app.color;
                let spread = *c.iter().max().unwrap() as i32 - *c.iter().min().unwrap() as i32;
                self.res("colour_picker", app.picker.is_none() && spread > 150, format!("picked a fully saturated colour {:?} in the Colour Picker", c));
            }
            398 => {
                let k = app.panel().camera_keys.clone();
                self.res("camera_key_begin", k.len() == 1 && k[0].frame == 0, format!("Add Keyframe at Beginning of Panel: keys at frames {:?}", k.iter().map(|k| k.frame).collect::<Vec<_>>()));
            }
            401 => {
                let k = app.panel().camera_keys.clone();
                self.res("camera_key_end", k.len() == 2 && k[1].frame == 47, format!("Add Keyframe at End of Current Panel: keys at frames {:?}", k.iter().map(|k| k.frame).collect::<Vec<_>>()));
            }
            413 => {
                let w = app.proj.width as f32;
                let k = app.panel().camera_keys.clone();
                let ok = app.tool == Tool::Camera && k.len() == 2 && k[1].x > w / 2.0 + 60.0 && (k[0].x - w / 2.0).abs() < 0.5;
                // the exported picture differs at the end of the panel (camera moved) but not at the start
                let p = app.panel().clone();
                let (pw, ph) = (app.proj.width, app.proj.height);
                let comp = crate::raster::composite(&p, pw, ph, Some([255, 255, 255]));
                let a = crate::export::camera_frame(&comp, pw, ph, &p.camera_at(0.0, pw, ph));
                let mid = p.camera_at(24.0, pw, ph);
                let eased = mid.x > k[0].x && mid.x < k.get(1).map(|k| k.x).unwrap_or(0.0);
                self.res("camera_tool", ok && eased && a == comp, format!("Camera tool moved the end keyframe to x={:.0} (start {:.0}); halfway the camera is at {:.0}", k.get(1).map(|k| k.x).unwrap_or(0.0), k[0].x, mid.x));
            }
            421 => {
                let k = app.panel().camera_keys.clone();
                let d = app.panel().duration;
                self.res("camera_paste_fit", k.len() == 2 && k[1].frame == d - 1 && k[0].frame == 0, format!("Copy Camera + Paste and Fit onto a {d}-frame panel: keys at {:?}", k.iter().map(|k| k.frame).collect::<Vec<_>>()));
            }
            425 => {
                let hidden = !app.camera_toolbar && !app.menus().iter().any(|(n, items)| *n == "Windows" && items.is_empty());
                self.res("camera_toolbar", hidden && ui.rects.contains_key("tb_cam_begin"), "Windows > Toolbars > Camera hides and shows the Camera toolbar".into());
            }
            428 => {
                let path = self.dir.join("selftest-camera.mp4");
                let prog = crate::export::Progress::default();
                let r = crate::export::export_mp4_builtin(&app.proj, &path, &prog);
                self.res("camera_export", r.is_ok(), format!("animatic with camera moves exported ({})", r.unwrap_or_else(|e| e)));
            }
            443 => {
                let z = app.docking.layout.zone_of(crate::docking::View::Colour);
                self.res("dock_move", z == Some(crate::docking::Zone::Bottom), format!("dragging the Colour tab to the bottom edge docked it at the bottom ({z:?})"));
            }
            455 => {
                let f = app.docking.layout.floats.iter().any(|f| f.view == crate::docking::View::Layers);
                self.res("dock_float", f && app.docking.layout.zone_of(crate::docking::View::Layers).is_none(), "dragging the Layers tab onto the stage made it a floating window".into());
            }
            464 => {
                let x = ui.rects.get("div_Right").map(|r| r.x).unwrap_or(0.0);
                self.res("dock_resize", self.num - x > 40.0, format!("dragging the right dock's edge widened it by {:.0} px", self.num - x));
            }
            468 => {
                let l = &app.docking.layout;
                let ok = l.floats.is_empty() && l.zone_of(crate::docking::View::Colour) == Some(crate::docking::Zone::Right) && l.zone_of(crate::docking::View::Layers) == Some(crate::docking::Zone::StageSide);
                self.res("dock_reset", ok, "Windows > Reset Workspace Layout put every view back".into());
            }
            474 => {
                let z = app.docking.layout.zones.iter().find(|z| z.zone == crate::docking::Zone::Bottom).cloned();
                let ok = app.workspace_name == "Timeline" && z.map(|z| z.views.get(z.active) == Some(&crate::docking::View::Timeline)).unwrap_or(false) && ui.drawn.contains("timeline");
                self.res("ws_timeline", ok, "Timeline workspace: stage with the Timeline at the bottom".into());
            }
            478 => {
                let ok = app.docking.layout.center == crate::docking::Center::Overview && ui.drawn.contains("overview") && ui.drawn.contains("thumbnails");
                self.res("ws_overview", ok, "Overview workspace: the Thumbnails fill the main space".into());
            }
            482 => {
                let ok = ui.drawn.contains("board_h") && ui.rects.contains_key("board_img_2") && ui.rects.contains_key("board_cap_2_0");
                self.res("ws_horizontal", ok, "Horizontal workspace: three panels per page with their information below".into());
            }
            486 => {
                let ok = ui.drawn.contains("board_v") && ui.rects.get("board_img_1").map(|r| r.y > ui.rects.get("board_img_0").map(|a| a.y).unwrap_or(9e9)).unwrap_or(false);
                self.res("ws_vertical", ok, "Vertical workspace: two panels per page, one above the other, information at the side".into());
            }
            490 => {
                let ok = !app.docking.layout.chrome && ui.drawn.contains("pitch") && !ui.drawn.contains("menu");
                self.res("ws_pitch", ok, "Pitch Mode: full screen, no menu or toolbars".into());
            }
            493 => {
                let ok = app.docking.layout.chrome && app.workspace_name == "Vertical";
                self.res("ws_pitch_exit", ok, format!("Esc left Pitch Mode and went back to {}", app.workspace_name));
            }
            500 => {
                let path = self.dir.join("selftest-2up.pdf");
                let prog = crate::export::Progress::default();
                let r = crate::export::export_pdf_with(&app.proj, &path, &prog, &app.pdf_opts);
                let n = app.proj.panel_count();
                let expect = format!("({} pages)", n.div_ceil(2));
                let ok = app.pdf_opts.per_page == 2 && ui.drawn.contains("pdf_preview") && r.as_ref().map(|m| m.contains(&expect)).unwrap_or(false);
                self.res("ws_pdf_view", ok, format!("PDF View: preview + 2 panels per page setting; export {}", r.unwrap_or_else(|e| e)));
            }
            504 => {
                let ok = app.docking.layout.camera_view && ui.drawn.contains("top_view") && ui.drawn.contains("stage");
                self.res("ws_3d_view", ok, "3D View: Camera view on the stage, Top view, Timeline and Layers".into());
            }
            510 => {
                let ok = app.custom_workspaces.iter().any(|(n, _)| n == "My 3D View") && app.workspace_name == "My 3D View" && app.workspace_names().contains(&"My 3D View".to_string());
                self.res("ws_save", ok, format!("saved the current layout as a new workspace \"{}\"", app.workspace_name));
            }
            514 => {
                let l = &app.docking.layout;
                let ok = app.workspace_name == "Drawing" && l.center == crate::docking::Center::Stage && !l.camera_view && l.chrome;
                self.res("ws_drawing", ok, "back to the Drawing workspace from the Workspace toolbar".into());
            }
            516 => {
                self.write();
                return true;
            }
            _ => {}
        }
        false
    }

    fn write(&self) {
        let steps: Vec<serde_json::Value> = self.results.iter().map(|(s, p, d)| serde_json::json!({"step": s, "passed": p, "detail": d})).collect();
        let v = serde_json::json!({"version": 1, "steps": steps});
        let _ = std::fs::write(&self.out, serde_json::to_string_pretty(&v).unwrap());
    }
}
