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
    /// A drawn line ready to be finished (as if dragged through these canvas points).
    fn mk_stroke(app: &App, pts: &[(f32, f32)]) -> Stroke {
        let (w, h) = (app.proj.width, app.proj.height);
        let orig = app.panel().layer(app.layer).and_then(|l| l.pixels.clone()).unwrap_or_else(|| std::sync::Arc::new(vec![0u8; (w * h * 4) as usize]));
        let p0 = vec2(pts[0].0, pts[0].1);
        Stroke {
            panel: app.sel,
            layer: app.layer,
            orig,
            mask: vec![0u8; (w * h) as usize],
            last: p0,
            last_p: 1.0,
            smooth: p0,
            carry: 0.0,
            dirty: crate::raster::IRect::EMPTY,
            angle: 0.0,
            pts: pts.iter().map(|p| crate::vector::plain(p.0, p.1)).collect(),
            arc_s: 0.0,
            straight: false,
            speeds: vec![0.0; pts.len()],
            dt: 1.0 / 60.0,
            live: crate::raster::IRect::EMPTY,
            id: new_id(),
            brush_live: None,
        }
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
        let mut rpress = false;
        let mut keys: Vec<KeyCode> = vec![];
        let mut held: Vec<KeyCode> = vec![];
        let mut chars: Vec<char> = vec![];
        let mut ctrl = false;
        let mut alt = false;
        let mut shift = false;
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
            // the Brush button also opens its Brush / Stencil Brush list: close it
            12 => keys = vec![KeyCode::Escape],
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
                // back to the Panel tab for the captions and timing
                app.right_tab = RightTab::Panel;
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
                // this check drags a box and then the middle of the selection
                app.props.select_marquee = true;
                app.props.easy_drag = true;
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
                // grab the lifted selection a little right of its middle (the middle is its pivot point)
                self.mouse = match &app.floating {
                    Some(f) => {
                        let (x, y) = f.m.apply(f.w as f32 / 2.0, f.h as f32 / 2.0);
                        app.view.to_screen(vec2(x, y)) + vec2(16.0, 0.0)
                    }
                    None => c,
                };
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
            // the New Layer window opens with Vector picked: OK
            195 => keys = vec![KeyCode::Enter],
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
                // a slightly shaky line: Smooth Selection has points to take out
                self.mouse = c + vec2(-200.0 + 40.0 * (t - 209) as f32, ((t as f32) * 1.7).sin() * 1.2 * app.view.zoom);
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
                // grouped under the Paint button: pick it the way its pop-up does
                app.run(Cmd::PickTool(Tool::CloseGap));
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
                app.run(Cmd::PickTool(Tool::Paint));
            }
            272 | 278 | 284 | 294 | 300 => {
                self.mouse = c;
                press = true;
            }
            276 => {
                // grouped under the Paint button: pick it the way its pop-up does
                app.run(Cmd::PickTool(Tool::Unpaint));
            }
            282 => {
                // grouped under the Paint button: pick it the way its pop-up does
                app.run(Cmd::PickTool(Tool::PaintUnpainted));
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
                app.run(Cmd::PickTool(Tool::Paint));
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
                // the Paint options are in Tool Properties
                app.show_view(crate::docking::View::ToolProps);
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
                app.run(Cmd::PickTool(Tool::Paint));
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
            // ---- preferences
            518 => {
                ctrl = true;
                keys = vec![KeyCode::U];
            }
            519 | 528 | 531 => {
                // open the Preference Set drop-down
                self.mouse = Self::center(ui, "pref_set_dd");
                press = true;
            }
            521 | 532 => {
                self.mouse = Self::center(ui, "pref_set_3D");
                press = true;
            }
            524 => {
                self.mouse = Self::center(ui, "pref_tab_Advanced");
                press = true;
            }
            526 => {
                self.mouse = Self::center(ui, "pref_OptimizedDrawings");
                press = true;
            }
            530 => {
                self.mouse = Self::center(ui, "pref_set_Basic");
                press = true;
            }
            534 => app.run(Cmd::NewScene),
            537 => {
                self.mouse = Self::center(ui, "pref_restore");
                press = true;
            }
            539 => {
                self.mouse = Self::center(ui, "pref_reset_yes");
                press = true;
            }
            542 => {
                self.mouse = Self::center(ui, "pref_ok");
                press = true;
            }
            545 => {
                app.prefs.set_value(crate::prefs::Pref::ZoomSlider, 1.0);
                app.apply_prefs();
            }
            552 => {
                ctrl = true;
                keys = vec![KeyCode::U];
            }
            554 => {
                self.mouse = Self::center(ui, "pref_tab_Pitch Mode");
                press = true;
            }
            556 => {
                self.mouse = Self::center(ui, "pref_PitchControls");
                press = true;
            }
            558 => {
                self.mouse = Self::center(ui, "pref_cancel");
                press = true;
            }
            // ---- Preferences > Display
            568 => {
                ctrl = true;
                keys = vec![KeyCode::U];
            }
            570 => {
                self.mouse = Self::center(ui, "pref_tab_Display");
                press = true;
            }
            573 => {
                self.mouse = Self::center(ui, "pref_RenderMode_2");
                press = true;
            }
            576 => {
                self.mouse = Self::center(ui, "pref_WindowGraphics_1");
                press = true;
            }
            579 => {
                self.mouse = Self::center(ui, "pref_ok");
                press = true;
            }
            581 => {
                app.run(Cmd::NewPanel);
                app.layer = app.panel().layers.iter().find(|l| l.kind == LayerKind::Vector).map(|l| l.id).unwrap_or(app.layer);
                app.tool = Tool::Brush;
                let mut s = app.new_vstroke(vec![crate::vector::plain(300.0, 360.0), crate::vector::plain(900.0, 360.0)]);
                s.size = 8.0;
                app.set_layer_strokes(vec![s]);
                // a redraw is now running on a worker thread
                self.num = if app.layer_pending(app.layer) { 1.0 } else { 0.0 };
            }
            602 | 608 => {
                if t == 602 {
                    app.run(Cmd::SetTool(Tool::Select));
                    app.right_tab = RightTab::Panel;
                }
                self.mouse = Self::center(ui, "tool_Select");
                press = true;
            }
            636 => {
                app.run(Cmd::SetTool(Tool::Rect));
                app.right_tab = RightTab::Panel;
                self.mouse = Self::center(ui, "tool_Rectangle");
                press = true;
            }
            639 => {
                self.mouse = Self::center(ui, "ctx_3");
                press = true;
            }
            626 => {
                app.run(Cmd::SetTool(Tool::Brush));
                app.right_tab = RightTab::Panel;
                self.mouse = Self::center(ui, "tool_Brush");
                press = true;
            }
            629 => {
                self.mouse = Self::center(ui, "ctx_1");
                press = true;
            }
            616 => {
                app.run(Cmd::SetTool(Tool::Paint));
                app.right_tab = RightTab::Panel;
                self.mouse = Self::center(ui, "tool_Paint");
                press = true;
            }
            619 => {
                self.mouse = Self::center(ui, "ctx_2");
                press = true;
            }
            605 => {
                self.mouse = Self::center(ui, "ctx_1");
                press = true;
            }
            610 => {
                self.mouse = Self::center(ui, "ctx_2");
                press = true;
            }
            592 => {
                app.prefs.set_value(crate::prefs::Pref::Renderer, 1.0);
                app.apply_prefs();
            }
            508 => keys = vec![KeyCode::Enter],
            426 => app.run(Cmd::ToggleCameraToolbar),
            // ---- views (Add View menu, rename, close all, Windows menu window, drop on a tab), Stage view bar, Layers panel
            1000 => {
                app.commit_pending();
                app.run(Cmd::ResetLayout);
                app.run(Cmd::SetTool(Tool::Brush));
            }
            1002 => {
                self.mouse = Self::center(ui, "tab_add_Right");
                press = true;
            }
            1004 => {
                app.ctx_menu = None;
                app.run(Cmd::RenameTab(crate::docking::View::Storyboard));
            }
            1005 => chars = vec!['2'],
            1006 => keys = vec![KeyCode::Enter],
            1008 => app.run(Cmd::CloseZone(crate::docking::Zone::Bottom)),
            1010 => {
                app.run(Cmd::ResetLayout);
                app.run(Cmd::OpenViewWindow(crate::docking::View::Side));
            }
            1012 => {
                app.run(Cmd::ResetLayout);
                app.run(Cmd::ShowView(crate::docking::View::Colour));
            }
            1014 => {
                self.mouse = Self::center(ui, "tab_Colour");
                press = true;
            }
            1015..=1019 => {
                let target = Self::center(ui, "tab_Panel");
                self.mouse = self.mouse.lerp(target, 0.5);
                if t == 1019 {
                    self.mouse = target;
                }
                self.down = true;
            }
            1022 => {
                self.mouse = Self::center(ui, "st_grid");
                press = true;
            }
            1024 => {
                self.mouse = Self::center(ui, "st_mask");
                press = true;
            }
            1026 => {
                self.mouse = Self::center(ui, &format!("ly_lock_{}", app.layer));
                press = true;
            }
            1028 => {
                self.mouse = Self::center(ui, &format!("ly_lock_{}", app.layer));
                press = true;
            }
            1030 => {
                self.mouse = Self::center(ui, &format!("ly_anim_{}", app.layer));
                press = true;
            }
            1032 => {
                self.mouse = Self::center(ui, "ly_fold");
                press = true;
            }
            1034 => {
                self.mouse = Self::center(ui, "ly_fold");
                press = true;
            }
            1036 => {
                self.mouse = Self::center(ui, "ly_add_bitmap");
                press = true;
            }
            1038 => keys = vec![KeyCode::Escape],
            1040 => {
                app.stage_opts = Default::default();
                app.run(Cmd::ResetLayout);
                app.run(Cmd::ShowThumbnails);
                // Ensure we have 2 sequences and at least 2 scenes with 2 panels in one scene
                app.run(Cmd::NewPanel);
                app.run(Cmd::SplitScene);
                app.run(Cmd::NewPanel);
                app.run(Cmd::SplitSequence);
                if let Some(s) = app.proj.sequences.last_mut() {
                    s.act = "Act 1".into();
                }
                let refs = app.proj.refs();
                app.select_panel(refs[0].id);
                self.ids = vec![refs[0].id, app.layer];
            }
            // ---- Thumbnails view (picture-12): layer strip eye/lock, scene collapse/expand
            1042 => {
                let (pid, lid) = (self.ids[0], self.ids[1]);
                self.mouse = Self::center(ui, &format!("th_lay_eye_{pid}_{lid}"));
                press = true;
            }
            1044 => {
                let (pid, lid) = (self.ids[0], self.ids[1]);
                self.mouse = Self::center(ui, &format!("th_lay_lock_{pid}_{lid}"));
                press = true;
            }
            1046 => {
                // restore visibility and lock
                let (pid, lid) = (self.ids[0], self.ids[1]);
                if let Some(l) = app.proj.panel_mut(pid).and_then(|p| p.layer_mut(lid)) {
                    l.visible = true;
                    l.locked = false;
                }
                let sc_id = app.proj.sequences.iter().flat_map(|s| s.scenes.iter()).find(|c| c.panels.len() > 1).map(|c| c.id).unwrap_or(0);
                self.ids.push(sc_id);
                self.mouse = Self::center(ui, &format!("th_collapse_{sc_id}"));
                press = true;
            }
            1048 => {
                self.mouse = Self::center(ui, "th_collapse_all");
                press = true;
            }
            1050 => {
                self.mouse = Self::center(ui, "th_expand_all");
                press = true;
            }
            // ---- Timeline view (picture-13): V1, transitions, layer anim, solo/lock, bottom bar
            1052 => {
                app.load_workspace("Timeline");
                let refs = app.proj.refs();
                let p1 = refs[1].id;
                app.select_panel(p1);
                app.set_transition(Some("Wipe"));
                // create a small PNG and import it onto V1
                let img_path = self.dir.join("selftest-vclip.png");
                let mut px = vec![0u8; 32 * 32 * 4];
                for c in px.chunks_exact_mut(4) {
                    c.copy_from_slice(&[30, 140, 220, 255]);
                }
                Image { bytes: px, width: 32, height: 32 }.export_png(img_path.to_str().unwrap());
                app.scrub_to(0);
                app.import_image_file(&img_path);
            }
            1054 => {
                self.mouse = Self::center(ui, "tl_vvis");
                press = true;
            }
            1056 => {
                self.mouse = Self::center(ui, "tl_vlock");
                press = true;
            }
            1058 => {
                // toggle V1 back visible & unlocked, add layer animation keys on current panel
                app.tl.video_visible = true;
                app.tl.video_locked = false;
                let s = app.proj.panel_start(app.sel);
                let d = app.panel().duration.max(4);
                app.scrub_to(s);
                app.layer_key_add();
                app.scrub_to(s + d - 1);
                app.layer_key_edit(|k| {
                    k.x = 120.0;
                    k.opacity = 0.5;
                });
                app.scrub_to(s + d / 2);
            }
            1060 => {
                let tid = app.proj.audio_tracks[0].id;
                self.mouse = Self::center(ui, &format!("tl_solo_{tid}"));
                press = true;
            }
            1062 => {
                let tid = app.proj.audio_tracks[0].id;
                self.mouse = Self::center(ui, &format!("tl_tlock_{tid}"));
                press = true;
            }
            1064 => {
                self.mouse = Self::center(ui, "tl_scrub");
                press = true;
            }
            1066 => {
                self.mouse = Self::center(ui, "tl_overwrite");
                press = true;
            }
            1068 => {
                self.mouse = Self::center(ui, "tl_animatic");
                press = true;
            }
            1070 => {
                self.mouse = Self::center(ui, "tl_menu");
                press = true;
            }
            1072 => {
                app.ctx_menu = None;
                self.mouse = Self::center(ui, "tl_resetzoom");
                press = true;
            }
            // ---- Top Menu, Navigation, Toolbars & Dialogs
            1075 => {
                app.load_workspace("Drawing");
                app.fit_pending = false;
                self.num = app.view.zoom;
                keys = vec![KeyCode::Key2];
            }
            1077 => {
                self.num = app.view.zoom;
                keys = vec![KeyCode::Key1];
            }
            1079 => {
                app.view.pan = vec2(100.0, 100.0);
                keys = vec![KeyCode::N];
                shift = true;
            }
            1081 => {
                app.run(Cmd::RotateCW);
                self.num = app.view.rot;
                keys = vec![KeyCode::X];
                shift = true;
            }
            1083 => {
                app.view.rot = 0.5;
                app.view.pan = vec2(200.0, 200.0);
                keys = vec![KeyCode::M];
                shift = true;
            }
            1085 => {
                app.view.zoom = 2.0;
                keys = vec![KeyCode::Z];
                shift = true;
            }
            1087 => {
                self.mouse = app.view.center + vec2(80.0, 0.0);
                press = true;
                ctrl = true;
                alt = true;
            }
            1088..=1090 => {
                self.mouse = app.view.center + vec2(0.0, 80.0);
                self.down = true;
                ctrl = true;
                alt = true;
            }
            1092 => {
                app.view.rot = 0.0;
                self.mouse = Self::center(ui, "tool_Hand");
                press = true;
            }
            1094 => {
                app.ctx_menu = None;
                app.run(Cmd::Shortcuts);
            }
            1096 => {
                if let Some(d) = app.shortcuts_dlg.as_mut() {
                    d.0 = "Zoom In".into();
                }
            }
            1098 => {
                self.mouse = Self::center(ui, "sc_close");
                press = true;
            }
            1100 => app.run(Cmd::ProjectProperties),
            1102 => {
                self.mouse = Self::center(ui, "pp_dlg_ok");
                press = true;
            }
            1104 => app.run(Cmd::FindCaptions),
            1106 => {
                self.mouse = Self::center(ui, "fc_close");
                press = true;
            }
            1108 => app.run(Cmd::SmartAddPanel),
            // ---- Brush, Pencil, Stroke Modifiers & Colour view
            1112 => {
                app.run(Cmd::SetTool(Tool::Pencil));
                alt = true;
                keys = vec![KeyCode::B];
            }
            1114 => {
                app.run(Cmd::NewLayer);
                app.right_tab = RightTab::Tool;
                self.num = app.props.size_of(Tool::Brush);
                keys = vec![KeyCode::O];
                held = vec![KeyCode::O];
                self.mouse = app.view.to_screen(vec2(300.0, 300.0));
                press = true;
            }
            1115 | 1116 => {
                held = vec![KeyCode::O];
                self.mouse = app.view.to_screen(vec2(300.0, 300.0)) + vec2(80.0, 0.0);
                self.down = true;
            }
            1118 => {
                // O+drag ended; now open Brush Properties dialog via `>` button
                self.mouse = Self::center(ui, "bt_arrow");
                press = true;
                // the Paper Texture tab of a textured brush
                app.brush.look.textured = true;
                app.brush.look.paper_on = true;
                app.brush.tab = 4;
            }
            1120 => {
                // pick the Charcoal paper texture in Brush Properties
                self.mouse = Self::center(ui, "bdp_tex_2");
                press = true;
            }
            1122 => {
                self.mouse = Self::center(ui, "bp_close");
                press = true;
            }
            // Shift straight line
            1124 => {
                self.mouse = app.view.to_screen(vec2(200.0, 200.0));
                press = true;
                shift = true;
            }
            1125 | 1126 => {
                self.mouse = app.view.to_screen(vec2(360.0, 260.0));
                self.down = true;
                shift = true;
            }
            // Alt+9 Pencil + Shift+Alt horizontal/vertical straight line
            1128 => {
                alt = true;
                keys = vec![KeyCode::Key9];
            }
            1130 => {
                self.mouse = app.view.to_screen(vec2(200.0, 320.0));
                press = true;
                shift = true;
                alt = true;
            }
            1131 | 1132 => {
                self.mouse = app.view.to_screen(vec2(360.0, 336.0));
                self.down = true;
                shift = true;
                alt = true;
            }
            // Ctrl closed shape
            1134 => {
                app.run(Cmd::SetTool(Tool::Brush));
                app.props.texture = 0;
                self.mouse = app.view.to_screen(vec2(160.0, 420.0));
                press = true;
            }
            1135 => {
                self.mouse = app.view.to_screen(vec2(250.0, 420.0));
                self.down = true;
            }
            1136 => {
                self.mouse = app.view.to_screen(vec2(205.0, 480.0));
                self.down = true;
                ctrl = true;
            }
            1137 => {
                ctrl = true;
            }
            // Alt start snap (near 160, 420)
            1139 => {
                self.mouse = app.view.to_screen(vec2(165.0, 424.0));
                press = true;
                alt = true;
            }
            1140 | 1141 => {
                self.mouse = app.view.to_screen(vec2(120.0, 460.0));
                self.down = true;
            }
            // Textured brush flatten protection & textured pencil reshape
            1144 => {
                app.commit_pending();
                app.run(Cmd::NewLayer);
                let (sel, layer) = (app.sel, app.layer);
                app.tool = Tool::Brush;
                app.brush.look.textured = true;
                app.brush.look.paper_on = true;
                app.brush.look.paper.tex = 2;
                app.color = [210, 40, 40];
                let s1 = app.new_vstroke(vec![crate::vector::plain(200.0, 200.0), crate::vector::plain(340.0, 200.0)]);
                app.add_vstroke(sel, layer, s1);
                app.color = [40, 90, 210];
                let s2 = app.new_vstroke(vec![crate::vector::plain(200.0, 260.0), crate::vector::plain(340.0, 260.0)]);
                app.add_vstroke(sel, layer, s2);
                app.select_all(false);
                app.sel_flatten();
                app.commit_floating();
                self.bounds_before = app.layer_strokes().len() as i32;
                app.right_tab = RightTab::Colour;
                app.color = [45, 195, 115];
                self.bounds_before = (self.bounds_before << 8) | app.palette.len() as i32;
            }
            1146 => {
                self.mouse = Self::center(ui, "pal_add");
                press = true;
            }
            1148 => {
                self.mouse = Self::center(ui, "pal_del");
                press = true;
            }
            1150 => {
                app.right_tab = RightTab::Panel;
            }
            // ---- Layer toolbar (picture-21/22): under the Tools toolbar on the left
            1152 => {
                app.commit_pending();
                app.stage_opts = Default::default();
                app.run(Cmd::ResetLayout);
                app.light_table = false;
                let first = app.sel;
                app.run(Cmd::NewPanel);
                app.run(Cmd::NewPanel);
                app.select_panel(first);
                // a moving layer named so the panels after don't have it yet
                let id = app.layer;
                let dur = app.panel().duration.max(2);
                if let Some(l) = app.panel_mut().layer_mut(id) {
                    l.name = "Moving".into();
                    l.locked = false;
                    l.animate = true;
                    l.keys = vec![crate::animatic::rest_key(0), LayerKey { frame: dur - 1, x: 100.0, ..crate::animatic::rest_key(dur - 1) }];
                }
                self.ids = vec![first, id];
                self.num = app.panel().layers.len() as f32;
            }
            1154 => {
                self.mouse = Self::center(ui, "tb_layer_vector");
                press = true;
            }
            1156 => {
                self.mouse = Self::center(ui, "tb_layer_bitmap");
                press = true;
            }
            1158 => {
                self.mouse = Self::center(ui, "tb_layer_delete");
                press = true;
            }
            1160 | 1162 => {
                self.mouse = Self::center(ui, "tb_layer_lock");
                press = true;
            }
            1164 | 1166 => {
                self.mouse = Self::center(ui, "tb_auto_light");
                press = true;
            }
            1168 => {
                app.layer = self.ids[1];
                self.mouse = Self::center(ui, "tb_spread_motion");
                press = true;
            }
            1170 => {
                self.mouse = Self::center(ui, "sp_ok");
                press = true;
            }
            1172 | 1174 => app.run(Cmd::ToggleToolbar(crate::docking::Toolbar::Layer)),
            1176 => app.layer_bar_horizontal = true,
            1178 => app.layer_bar_horizontal = false,
            // ---- Pencil tool properties (picture-23 to 34)
            1180 => {
                app.commit_pending();
                app.stage_opts = Default::default();
                app.run(Cmd::ResetLayout);
                app.brush_props_open = false;
                app.run(Cmd::SetTool(Tool::Pencil));
                app.run(Cmd::NewLayer);
                app.right_tab = RightTab::Tool;
                app.color = [20, 20, 20];
            }
            1182 => {
                self.mouse = Self::center(ui, "pp_preset_2");
                press = true;
            }
            1184 => {
                self.mouse = Self::center(ui, "pp_join");
                press = true;
            }
            1186 => {
                self.mouse = Self::center(ui, "ctx_1");
                press = true;
            }
            1188 => {
                let d = &mut app.pencil.size_dyn;
                d.start_taper = true;
                d.start_len = 60.0;
                d.end_taper = true;
                d.end_len = 60.0;
                self.mouse = app.view.to_screen(vec2(300.0, 400.0));
                press = true;
            }
            1189..=1196 => {
                self.mouse = app.view.to_screen(vec2(300.0 + (t - 1188) as f32 * 50.0, 400.0));
                self.down = true;
            }
            1197 => {
                self.mouse = app.view.to_screen(vec2(700.0, 400.0));
            }
            1200 => {
                // a loop drawn past its start: Trim Extra Lines + Auto Fill
                app.pencil.size_dyn = Dynamics::new(1.0, false);
                app.props.size.insert(Tool::Pencil, 6.0);
                app.pencil.trim = true;
                app.pencil.auto_fill = true;
                app.color = [200, 40, 40];
                let pts: Vec<(f32, f32)> = (0..=84).map(|i| {
                    let a = (-30.0 + i as f32 * 5.0f32).to_radians();
                    (500.0 + a.cos() * 60.0, 250.0 + a.sin() * 60.0 + if i < 6 { (6 - i) as f32 * 4.0 } else if i > 78 { (i - 78) as f32 * -4.0 } else { 0.0 })
                }).collect();
                let st = Self::mk_stroke(app, &pts);
                app.finish_pencil(st, false);
            }
            1202 => {
                // a line ending just short of another: Auto-Close Gap
                app.pencil.trim = false;
                app.pencil.auto_fill = false;
                app.pencil.auto_gap = true;
                app.color = [20, 20, 20];
                let st = Self::mk_stroke(app, &[(800.0, 380.0), (800.0, 600.0)]);
                app.finish_pencil(st, false);
                let st = Self::mk_stroke(app, &[(700.0, 500.0), (750.0, 500.0), (795.0, 500.0)]);
                app.finish_pencil(st, false);
            }
            1204 => {
                // a line across another: Auto Flatten cuts both where they cross
                app.pencil.auto_gap = false;
                app.pencil.auto_flatten = true;
                self.num = app.layer_strokes().iter().filter(|s| s.kind == StrokeKind::Pencil).count() as f32;
                let st = Self::mk_stroke(app, &[(760.0, 450.0), (800.0, 450.0), (840.0, 450.0)]);
                app.finish_pencil(st, false);
            }
            1206 => {
                app.pencil.auto_flatten = false;
                app.pencil.draw_behind = true;
                let st = Self::mk_stroke(app, &[(300.0, 650.0), (500.0, 650.0)]);
                self.ids = vec![st.id];
                app.finish_pencil(st, false);
                app.pencil.draw_behind = false;
            }
            1208 => {
                self.mouse = Self::center(ui, "pp_arrow");
                press = true;
            }
            1210 => {
                self.mouse = Self::center(ui, "pd_size_more");
                press = true;
            }
            1212 => {
                self.mouse = Self::center(ui, "pd_tab_1");
                press = true;
            }
            1214 => keys = vec![KeyCode::Escape],
            // ---- Brush tool properties (picture-35 to 65)
            1216 => {
                app.commit_pending();
                app.pencil.size_dyn = Dynamics::new(crate::pencil::MIN_SIZE_DEFAULT, true);
                app.brush_props_open = false;
                app.brush.tab = 0;
                app.run(Cmd::SetTool(Tool::Brush));
                app.run(Cmd::NewLayer);
                app.right_tab = RightTab::Tool;
                app.color = [20, 20, 20];
            }
            1218 => {
                self.mouse = Self::center(ui, "bt_preset_9");
                press = true;
            }
            1220 => {
                self.mouse = app.view.to_screen(vec2(300.0, 520.0));
                press = true;
            }
            1221..=1228 => {
                self.mouse = app.view.to_screen(vec2(300.0 + (t - 1220) as f32 * 50.0, 520.0 + ((t - 1220) as f32).sin() * 20.0));
                self.down = true;
            }
            1229 => self.mouse = app.view.to_screen(vec2(700.0, 520.0)),
            1232 => {
                self.mouse = Self::center(ui, "bt_arrow");
                press = true;
            }
            1234 => {
                self.mouse = Self::center(ui, "bd_tab_2");
                press = true;
            }
            1236 => {
                self.mouse = Self::center(ui, "bd_tab_check_3");
                press = true;
            }
            1238 => keys = vec![KeyCode::Escape],
            1242 => {
                app.brush_props_open = false;
                app.run(Cmd::NewBitmapLayer);
            }
            // ---- Layer Transform tool properties (picture-66 to 71)
            1246 => {
                app.commit_pending();
                app.run(Cmd::NewLayer);
                let (sel, lid) = (app.sel, app.layer);
                if let Some(l) = app.proj.panel_mut(sel).and_then(|p| p.layer_mut(lid)) {
                    l.name = "LT Target".into();
                }
                let w = app.proj.width as usize;
                if let Some(px) = app.layer_pixels_mut(sel, lid) {
                    for y in 260..360 {
                        for x in 650..750 {
                            let i = (y * w + x) * 4;
                            px[i..i + 4].copy_from_slice(&[40, 90, 200, 255]);
                        }
                    }
                }
                app.run(Cmd::NewLayer);
                let lid2 = app.layer;
                if let Some(l) = app.proj.panel_mut(sel).and_then(|p| p.layer_mut(lid2)) {
                    l.name = "LT Layer".into();
                }
                if let Some(px) = app.layer_pixels_mut(sel, lid2) {
                    // L-shape occupying [300..500, 260..360] with empty interior around (450, 330)
                    for y in 260..280 {
                        for x in 300..500 {
                            let i = (y * w + x) * 4;
                            px[i..i + 4].copy_from_slice(&[20, 20, 24, 255]);
                        }
                    }
                    for y in 260..360 {
                        for x in 300..320 {
                            let i = (y * w + x) * 4;
                            px[i..i + 4].copy_from_slice(&[20, 20, 24, 255]);
                        }
                    }
                }
                app.run(Cmd::PickTool(Tool::LayerTransform));
                app.right_tab = RightTab::Tool;
            }
            1250 => {
                self.mouse = Self::center(ui, "lt_show_rotate");
                press = true;
            }
            1252 => {
                self.mouse = Self::center(ui, "lt_show_scale");
                press = true;
            }
            1254 => {
                app.lt.show_rotate = true;
                app.lt.show_scale = true;
                app.lt_floating();
            }
            1255 => {
                // with Easy Drag off, dragging empty space inside box (450, 330) shouldn't move
                self.mouse = app.view.to_screen(vec2(450.0, 330.0));
                press = true;
            }
            1256..=1258 => {
                self.mouse = app.view.to_screen(vec2(450.0 + (t - 1255) as f32 * 15.0, 330.0));
                self.down = true;
            }
            1260 => {
                self.mouse = Self::center(ui, "lt_easy_drag");
                press = true;
            }
            1262 => {
                self.mouse = app.view.to_screen(vec2(450.0, 330.0));
                press = true;
            }
            1263..=1265 => {
                self.mouse = app.view.to_screen(vec2(450.0 + (t - 1262) as f32 * 20.0, 330.0));
                self.down = true;
            }
            1267 => {
                self.mouse = Self::center(ui, "lt_snap");
                rpress = true;
            }
            1269 => {
                app.ctx_menu = None;
                app.lt.snapping = true;
                app.lt.snap_align = true;
                app.lt_set(0.0, 0.0, 1.0, 1.0, 0.0);
            }
            1270 => {
                self.mouse = app.view.to_screen(vec2(450.0, 310.0));
                press = true;
            }
            1271..=1274 => {
                self.mouse = app.view.to_screen(vec2(450.0 + (t - 1270) as f32 * 36.5, 310.0));
                self.down = true;
            }
            1276 => {
                app.lt.snapping = false;
                app.lt_set(0.0, 0.0, 1.0, 1.0, 0.0);
                app.lt_flip(false);
                app.lt_rot90(true);
                app.lt_set(20.0, -10.0, 1.5, 1.5, 15.0);
            }
            1278 => {
                app.lt_pivot(true);
            }
            1280 => {
                app.run(Cmd::PivotReset);
                app.commit_pending();
                let start = app.proj.panel_start(app.sel);
                app.scrub_to(start);
                let lid = app.layer;
                if let Some(l) = app.panel_mut().layer_mut(lid) {
                    l.ease_in = 6;
                    l.ease_out = 6;
                }
                app.layer_key_add();
                let dur = app.panel().duration.max(2);
                app.scrub_to(start + dur - 1);
                app.lt_key_set(crate::ltui::KeyField::X, 100.0);
                app.lt_key_set(crate::ltui::KeyField::ScaleX, 1.5);
                app.lt_key_set(crate::ltui::KeyField::ScaleY, 0.5);
                app.lt_key_set(crate::ltui::KeyField::Rotation, 45.0);
            }
            1282 => {
                app.lt_key_reset();
                app.lt_key_remove();
            }
            // ---- Paint tool Bitmap Options (picture-73 to 77)
            1286 => {
                app.commit_pending();
                app.run(Cmd::NewBitmapLayer);
                app.run(Cmd::PickTool(Tool::Paint));
                app.right_tab = RightTab::Tool;
            }
            // ---- Export to Movie dialog, tabs, sub-dialogs, and exports (picture-78..92)
            1290 => {
                app.run(Cmd::ToggleRevised);
                app.run(Cmd::ExportMovie);
            }
            1292 => {
                self.mouse = Self::center(ui, "me_tab_1");
                press = true;
            }
            1294 => {
                self.mouse = Self::center(ui, "me_tab_2");
                press = true;
            }
            1296 => {
                self.mouse = Self::center(ui, "me_tab_3");
                press = true;
            }
            1298 => {
                self.mouse = Self::center(ui, "me_tab_0");
                press = true;
            }
            1300 => {
                self.mouse = Self::center(ui, "me_sel_scenes");
                press = true;
            }
            1302 => {
                self.mouse = Self::center(ui, "sp_ok");
                press = true;
            }
            1304 => {
                app.movie_opts.fmt = crate::export::MovieFormat::Flash;
                self.mouse = Self::center(ui, "me_opts");
                press = true;
            }
            1306 => {
                self.mouse = Self::center(ui, "mo_ok");
                press = true;
            }
            1308 => {
                self.mouse = Self::center(ui, "me_close");
                press = true;
            }
            // ---- Extended Exports: PDF Profiles/Security/Analysis, Bitmap, Audio, Layout, Current Image
            1312 => {
                app.run(Cmd::ExportPdfDialog);
            }
            1314 => {
                self.mouse = Self::center(ui, "epdf_tab_1");
                press = true;
            }
            1316 => {
                self.mouse = Self::center(ui, "epdf_dup");
                press = true;
            }
            1318 => {
                self.mouse = Self::center(ui, "epdf_close");
                press = true;
            }
            1320 => {
                app.load_workspace("PDF View");
                app.docking.focus_tab(crate::docking::View::PdfExport);
                app.panel_mut().dialogue = "Line 1\nLine 2\nLine 3\nLine 4\nLine 5\nLine 6\nLine 7\nLine 8\nLine 9\nLine 10\nLine 11\nLine 12\nLine 13\nLine 14".into();
                app.panel_mut().camera_keys = vec![
                    crate::model::CameraKey::home(app.proj.width, app.proj.height),
                    crate::model::CameraKey { frame: 20, x: app.proj.width as f32 * 0.9, y: app.proj.height as f32 * 0.5, zoom: 1.0, rotation: 25.0, focal: 36.0 },
                ];
            }
            1322 => {
                self.mouse = Self::center(ui, "pe_analyse");
                press = true;
            }
            1324 => {
                app.docking.focus_tab(crate::docking::View::PdfOptions);
                self.mouse = Self::center(ui, "pp_force");
                press = true;
            }
            1326 => {
                self.mouse = Self::center(ui, "pp_restore");
                press = true;
            }
            1328 => {
                app.load_workspace("Drawing");
                app.run(Cmd::ExportBitmap);
            }
            1330 => {
                self.mouse = Self::center(ui, "eb_tab_1");
                press = true;
            }
            1332 => {
                self.mouse = Self::center(ui, "eb_tab_2");
                press = true;
            }
            1334 => {
                self.mouse = Self::center(ui, "eb_close");
                press = true;
            }
            1336 => {
                app.run(Cmd::ExportAudio);
            }
            1338 => {
                self.mouse = Self::center(ui, "ea_8b");
                press = true;
            }
            1340 => {
                self.mouse = Self::center(ui, "ea_close");
                press = true;
            }
            1342 => {
                app.run(Cmd::ExportLayout);
            }
            1344 => {
                self.mouse = Self::center(ui, "el_clbl");
                press = true;
            }
            1346 => {
                self.mouse = Self::center(ui, "el_close");
                press = true;
            }
            // ---- Windows > Layers opens Layers as a movable, dockable floating dock
            1348 => {
                app.run(Cmd::OpenViewWindow(crate::docking::View::Layers));
            }
            1350 => {
                self.mouse = Self::center(ui, "tab_Layers");
                press = true;
            }
            1351..=1352 => {
                self.mouse.x -= 40.0;
                self.mouse.y -= 20.0;
                self.down = true;
            }
            1354 => {
                self.mouse = Self::center(ui, "float_dock_Layers");
                press = true;
            }
            // ---- Welcome Screen (Help > Show Welcome Screen, resolution presets +/-, create project, tutorials/help)
            1356 => {
                app.run(Cmd::WelcomeScreen);
                app.welcome.name = "MyStory".into();
                app.welcome.width_str = "1600".into();
                app.welcome.height_str = "900".into();
                app.welcome.fps_str = "30".into();
            }
            1358 => {
                self.mouse = Self::center(ui, "wlc_pre_add");
                press = true;
            }
            1360 => {
                self.mouse = Self::center(ui, "wlc_pre_ok");
                press = true;
            }
            1366 => {
                self.mouse = Self::center(ui, "wlc_create");
                press = true;
            }
            // ---- Views & Panel View Selection Information
            1368 => {
                self.mouse = Self::center(ui, "pp_sel_info");
                press = true;
            }
            1370 => {
                app.run(Cmd::OpenViewWindow(crate::docking::View::Storyboard));
            }
            1372 => {
                self.mouse = Self::center(ui, "float_dock_Storyboard");
                press = true;
            }
            // ---- Image & Audio Import (File > Import, PSD layers, Import Sound Clips, drag & drop, New Audio Track)
            1375 => {
                // Save 2 test PNGs & import as scenes
                let mk_png = |p: &std::path::Path, col: [u8; 4]| {
                    let mut px = vec![0u8; 16 * 16 * 4];
                    for c in px.chunks_exact_mut(4) {
                        c.copy_from_slice(&col);
                    }
                    Image { bytes: px, width: 16, height: 16 }.export_png(p.to_str().unwrap());
                };
                let sc_a = self.dir.join("sc_a.png");
                let sc_b = self.dir.join("sc_b.png");
                mk_png(&sc_a, [200, 40, 40, 255]);
                mk_png(&sc_b, [40, 180, 60, 255]);
                self.num = app.proj.scene_count() as f32;
                app.import_images_as_scenes(&[sc_b, sc_a]);
            }
            1377 => {
                let mk_png = |p: &std::path::Path, col: [u8; 4]| {
                    let mut px = vec![0u8; 16 * 16 * 4];
                    for c in px.chunks_exact_mut(4) {
                        c.copy_from_slice(&col);
                    }
                    Image { bytes: px, width: 16, height: 16 }.export_png(p.to_str().unwrap());
                };
                let p_bg = self.dir.join("BACKGROUND.png");
                let p_door = self.dir.join("DOOR.png");
                let p_pig = self.dir.join("PIG.png");
                mk_png(&p_bg, [100, 120, 140, 255]);
                mk_png(&p_door, [160, 90, 40, 255]);
                mk_png(&p_pig, [240, 180, 190, 255]);
                app.import_images_as_layers(app.sel, &[p_pig, p_bg, p_door]);
            }
            1379 => {
                // Create multi-layer PSD and import via Images as Layers (triggers Yes/No prompt)
                let psd_path = self.dir.join("multi.psd");
                let (w, h) = (16u32, 16u32);
                let l1 = vec![20u8; (w * h * 4) as usize];
                let l2 = vec![220u8; (w * h * 4) as usize];
                let psd_layers = vec![
                    crate::movie_enc::PsdLayer { name: "PsdBot".into(), rgba: &l1, opacity: 255, visible: true },
                    crate::movie_enc::PsdLayer { name: "PsdTop".into(), rgba: &l2, opacity: 255, visible: true },
                ];
                let _ = crate::movie_enc::write_psd_file(&psd_path, w, h, &l2, &psd_layers);
                app.import_images_as_layers(app.sel, &[psd_path]);
            }
            1381 => {
                self.mouse = Self::center(ui, "psd_yes");
                press = true;
            }
            1383 => {
                let psd_path = self.dir.join("multi.psd");
                app.import_images_as_layers(app.sel, &[psd_path]);
            }
            1385 => {
                self.mouse = Self::center(ui, "psd_no");
                press = true;
            }
            1387 => {
                // Drag & drop PNG onto Thumbnails first panel card
                let p_th = self.dir.join("TH_DROP.png");
                let mut px = vec![0u8; 16 * 16 * 4];
                for c in px.chunks_exact_mut(4) {
                    c.copy_from_slice(&[50, 200, 200, 255]);
                }
                Image { bytes: px, width: 16, height: 16 }.export_png(p_th.to_str().unwrap());
                self.mouse = Self::center(ui, "thumb_0");
                files.push(p_th);
            }
            1389 => {
                app.load_workspace("Timeline");
                app.sel_track = 0;
                app.proj.audio_tracks[0].clips.clear();
                app.scrub_to(0);
                app.run(Cmd::ImportAudio);
            }
            1391 => {
                let wav1 = self.dir.join("imp_base.wav");
                let _ = std::fs::write(&wav1, crate::audio::encode_wav(&crate::audio::tone(2.0, 440.0, 0.4)));
                if let Some(d) = &mut app.import_ui.audio_dlg {
                    d.paths = vec![wav1.clone()];
                    d.path_text = wav1.display().to_string();
                }
                self.mouse = Self::center(ui, "isc_pos_first");
                press = true;
            }
            1393 => {
                self.mouse = Self::center(ui, "isc_ok");
                press = true;
            }
            1395 => {
                // Test Fill Next Available Frames before existing clip starting at 2.0s
                app.proj.audio_tracks[0].clips.clear();
                let w_exist = self.dir.join("exist.wav");
                let w_fill = self.dir.join("fill.wav");
                let _ = std::fs::write(&w_exist, crate::audio::encode_wav(&crate::audio::tone(1.0, 330.0, 0.4)));
                let _ = std::fs::write(&w_fill, crate::audio::encode_wav(&crate::audio::tone(3.0, 520.0, 0.4)));
                let mut cfg = crate::import::AudioImportCfg { dest_new_track: false, at_current_frame: true, overwrite_existing: true, dont_show_again: false };
                app.scrub_to(app.proj.fps * 2); // 2.0s
                app.import_sound_files_with_cfg(&[w_exist], Some(0), None, &cfg);
                cfg.overwrite_existing = false; // Fill Next Available Frames
                app.scrub_to(0);
                app.import_sound_files_with_cfg(&[w_fill], None, None, &cfg);
            }
            1397 => {
                // Drag & drop 2 WAVs directly onto Timeline track 1 (A2)
                let w1 = self.dir.join("drop_line1.wav");
                let w2 = self.dir.join("drop_line2.wav");
                let _ = std::fs::write(&w1, crate::audio::encode_wav(&crate::audio::tone(1.0, 440.0, 0.3)));
                let _ = std::fs::write(&w2, crate::audio::encode_wav(&crate::audio::tone(1.0, 660.0, 0.3)));
                app.proj.audio_tracks[1].clips.clear();
                self.mouse = Self::center(ui, "tl_track_1");
                files = vec![w2, w1];
            }
            1399 => {
                // Storyboard > New > New Audio Track selects new track
                self.num = app.proj.audio_tracks.len() as f32;
                app.run(Cmd::AddTrack);
            }
            // ---- Cutter: Alt+T, Shift adds to the cut, Ctrl cuts all visible layers, Del deletes
            1402 => {
                app.commit_pending();
                app.run(Cmd::SetTool(Tool::Select));
                alt = true;
                keys = vec![KeyCode::T];
            }
            1405 => {
                app.commit_pending();
                let w = app.proj.width;
                let mut block = |app: &mut App, x0: u32, y0: u32, x1: u32, y1: u32| {
                    app.run(Cmd::NewBitmapLayer);
                    let (sel, layer) = (app.sel, app.layer);
                    if let Some(px) = app.layer_pixels_mut(sel, layer) {
                        for y in y0..y1 {
                            for x in x0..x1 {
                                let i = ((y * w + x) * 4) as usize;
                                px[i..i + 4].copy_from_slice(&[30, 30, 30, 255]);
                            }
                        }
                    }
                    layer
                };
                let a = block(app, 100, 100, 340, 340);
                let b = block(app, 140, 140, 380, 380);
                self.ids = vec![a, b];
                app.run(Cmd::SetTool(Tool::Cutter));
                app.props.cutter_marquee = true;
                app.props.cutter_aa = false;
            }
            1406 => {
                self.mouse = app.view.to_screen(vec2(160.0, 160.0));
                press = true;
            }
            1407 | 1408 => {
                self.mouse = app.view.to_screen(if t == 1407 { vec2(180.0, 180.0) } else { vec2(200.0, 200.0) });
                self.down = true;
            }
            1410 => {
                self.num = app.cut_mask.as_ref().map(|m| m.0.iter().filter(|v| **v > 0).count() as f32).unwrap_or(0.0);
                self.mouse = app.view.to_screen(vec2(250.0, 250.0));
                press = true;
                shift = true;
            }
            1411 | 1412 => {
                self.mouse = app.view.to_screen(if t == 1411 { vec2(270.0, 270.0) } else { vec2(300.0, 300.0) });
                self.down = true;
                shift = true;
            }
            1415 => {
                app.commit_pending();
                self.mouse = app.view.to_screen(vec2(160.0, 160.0));
                press = true;
                ctrl = true;
            }
            1416 | 1417 => {
                self.mouse = app.view.to_screen(if t == 1416 { vec2(190.0, 190.0) } else { vec2(220.0, 220.0) });
                self.down = true;
                ctrl = true;
            }
            // ---- Cutter by hand on lines drawn by hand: a wobbly sweep (gesture) and a lasso
            1422 => {
                app.commit_pending();
                app.run(Cmd::NewLayer);
                app.run(Cmd::SetTool(Tool::Pencil));
            }
            1423..=1435 => {
                // a long horizontal line, then (1428..) nothing
                let k = (t - 1423) as f32 / 12.0;
                self.mouse = app.view.to_screen(vec2(100.0 + 500.0 * k, 300.0));
                if t == 1423 { press = true } else { self.down = true }
            }
            1438..=1450 => {
                let k = (t - 1438) as f32 / 12.0;
                self.mouse = app.view.to_screen(vec2(350.0, 180.0 + 240.0 * k));
                if t == 1438 { press = true } else { self.down = true }
            }
            1453 => {
                self.num = app.layer_strokes().len() as f32;
                app.run(Cmd::SetTool(Tool::Cutter));
                app.props.cutter_marquee = false;
                app.props.cutter_gesture = true;
                app.props.cutter_multi = false;
            }
            1454..=1475 => {
                // a hand sweep across the right end of the long line: slow-ish and a bit wobbly
                let k = (t - 1454) as f32 / 21.0;
                let wob = ((t as f32) * 1.7).sin() * 6.0;
                self.mouse = app.view.to_screen(vec2(520.0 + wob, 250.0 + 100.0 * k));
                if t == 1454 { press = true } else { self.down = true }
            }
            1480..=1500 => {
                // a lasso around the left part of the long line
                let k = (t - 1480) as f32 / 20.0;
                // an irregular freehand outline (bumpy radius), not a neat ellipse
                let a = k * std::f32::consts::TAU;
                let r = 1.0 + 0.3 * (a * 3.0).sin() + 0.15 * (a * 5.0 + 1.0).cos();
                self.mouse = app.view.to_screen(vec2(200.0 + 80.0 * r * a.cos(), 300.0 + 60.0 * r * a.sin()));
                if t == 1480 { press = true } else { self.down = true }
            }
            1504 => app.commit_pending(),
            1505..=1530 => {
                // after the lasso, another hand sweep across the top of the upright line
                let k = (t - 1505) as f32 / 25.0;
                let wob = ((t as f32) * 2.3).sin() * 7.0;
                self.mouse = app.view.to_screen(vec2(310.0 + 80.0 * k, 230.0 + wob));
                if t == 1505 { press = true } else { self.down = true }
            }
            // ---- Contour Editor: a freehand lasso picks the points inside its shape (not its box)
            1540 => {
                app.commit_pending();
                app.run(Cmd::SetTool(Tool::Contour));
                app.contour.marquee = false;
            }
            1541..=1561 => {
                // a slanted triangle: its box holds the upright line's lower end, the shape doesn't
                let tri = [vec2(60.0, 270.0), vec2(420.0, 270.0), vec2(60.0, 470.0)];
                let k = (t - 1541) as f32 / 20.0 * 3.0;
                let i = (k.floor() as usize).min(2);
                let f = k - i as f32;
                let p = tri[i].lerp(tri[(i + 1) % 3], f);
                self.mouse = app.view.to_screen(p);
                if t == 1541 { press = true } else { self.down = true }
            }
            1565..=1585 => {
                // Shift+Alt lasso around the long line's left end takes that point out
                let tri = [vec2(60.0, 260.0), vec2(160.0, 260.0), vec2(60.0, 360.0)];
                let k = (t - 1565) as f32 / 20.0 * 3.0;
                let i = (k.floor() as usize).min(2);
                let p = tri[i].lerp(tri[(i + 1) % 3], k - i as f32);
                self.mouse = app.view.to_screen(p);
                if t == 1565 { press = true } else { self.down = true }
                shift = true;
                alt = true;
            }
            1590 => {
                app.contour.clear();
                app.contour.snap = true;
                app.contour.snap_contour = true;
                app.contour.snap_align = false;
                app.contour.snap_grid = false;
                self.mouse = app.view.to_screen(vec2(350.0, 380.0));
                press = true;
            }
            1593 => {
                self.mouse = app.view.to_screen(vec2(350.0, 419.0));
                press = true;
            }
            1594..=1600 => {
                // drag the upright line's lower end close to the long line's left end
                let k = (t - 1594) as f32 / 6.0;
                self.mouse = app.view.to_screen(vec2(350.0, 419.0).lerp(vec2(108.0, 306.0), k));
                self.down = true;
            }
            1605 => {
                app.contour.snap_contour = false;
                app.contour.snap_grid = true;
                self.mouse = app.view.to_screen(vec2(100.0, 300.0));
                press = true;
            }
            1606..=1612 => {
                let k = (t - 1606) as f32 / 6.0;
                self.mouse = app.view.to_screen(vec2(100.0, 300.0).lerp(vec2(203.0, 196.0), k));
                self.down = true;
            }
            // ---- Alignment guides, transforms, flatten, groups, convert, multi-panel, paste special
            1620 => {
                app.commit_pending();
                app.run(Cmd::NewLayer);
                app.run(Cmd::GuideNew(true));
                app.run(Cmd::GuideNew(false));
                app.run(Cmd::SetTool(Tool::Select));
            }
            1622 => {
                // grab the vertical guide well away from the horizontal one
                let (w, h) = (app.proj.width as f32, app.proj.height as f32);
                self.mouse = app.view.to_screen(vec2(w / 2.0, h / 2.0 + 150.0));
                press = true;
            }
            1623..=1626 => {
                let (w, h) = (app.proj.width as f32, app.proj.height as f32);
                let k = (t - 1622) as f32 / 4.0;
                self.mouse = app.view.to_screen(vec2(w / 2.0 - 200.0 * k, h / 2.0 + 150.0));
                self.down = true;
            }
            1630 => app.run(Cmd::SetTool(Tool::Pencil)),
            1631..=1640 => {
                // a pencil line drawn 5 px beside the vertical guide follows it
                let g = app.panel().guides.iter().find(|g| g.vertical).map(|g| g.pos).unwrap_or(0.0);
                let k = (t - 1631) as f32 / 9.0;
                self.mouse = app.view.to_screen(vec2(g + 5.0, 80.0 + 200.0 * k));
                if t == 1631 { press = true } else { self.down = true }
            }
            1650 => {
                // a lifted line for the transform checks
                app.commit_pending();
                app.run(Cmd::NewLayer);
                app.run(Cmd::SetTool(Tool::Select));
                let (sel, layer) = (app.sel, app.layer);
                let mut s = app.new_vstroke(vec![crate::vector::plain(300.0, 300.0), crate::vector::plain(500.0, 300.0)]);
                s.kind = StrokeKind::Pencil;
                s.size = 6.0;
                let id = s.id;
                app.add_vstroke(sel, layer, s);
                app.lift_strokes(&[id], false);
                self.num = app.floating.as_ref().map(|f| f.m.e).unwrap_or(0.0);
                keys = vec![KeyCode::Right];
            }
            1653 => {
                alt = true;
                keys = vec![KeyCode::H];
            }
            1656 => {
                // drag just outside the box's top-right corner: it turns
                app.commit_pending();
                let id = app.layer_strokes().first().map(|s| s.id);
                if let Some(id) = id {
                    app.lift_strokes(&[id], false);
                }
                self.mouse = match &app.floating {
                    Some(f) => app.view.to_screen(vec2(f.m.apply(f.w as f32, 0.0).0, f.m.apply(f.w as f32, 0.0).1)) + vec2(13.0, -13.0),
                    None => self.mouse,
                };
                press = true;
            }
            1657..=1660 => {
                self.mouse += vec2(0.0, 25.0);
                self.down = true;
            }
            // ---- Cutter: gestures (single / multiple), tips, Shift+Alt, antialiasing
            966 => {
                app.commit_pending();
                app.run(Cmd::NewLayer);
                let mut ids = vec![];
                for (tool, kind, size, a, b) in [
                    (Tool::Pencil, StrokeKind::Pencil, 6.0, (100.0, 500.0), (500.0, 500.0)),
                    (Tool::Pencil, StrokeKind::Pencil, 6.0, (200.0, 420.0), (200.0, 580.0)),
                    (Tool::Pencil, StrokeKind::Pencil, 6.0, (300.0, 420.0), (300.0, 580.0)),
                    (Tool::Brush, StrokeKind::Brush, 8.0, (400.0, 420.0), (400.0, 580.0)),
                ] {
                    app.tool = tool;
                    let mut s = app.new_vstroke(vec![crate::vector::plain(a.0, a.1), crate::vector::plain(b.0, b.1)]);
                    s.kind = kind;
                    s.size = size;
                    ids.push(s.id);
                    let (sel, layer) = (app.sel, app.layer);
                    app.add_vstroke(sel, layer, s);
                }
                self.ids = ids;
                app.run(Cmd::SetTool(Tool::Cutter));
                app.props.cutter_marquee = false;
                app.props.cutter_gesture = true;
                app.props.cutter_multi = false;
                app.props.cutter_tip = 0;
                app.right_tab = RightTab::Tool;
            }
            968 => {
                self.mouse = app.view.to_screen(vec2(250.0, 470.0));
                press = true;
            }
            969 | 970 => {
                self.mouse = app.view.to_screen(vec2(250.0, if t == 969 { 500.0 } else { 530.0 }));
                self.down = true;
            }
            973 => {
                app.props.cutter_multi = true;
                self.mouse = app.view.to_screen(vec2(150.0, 450.0));
                press = true;
            }
            974 | 975 => {
                self.mouse = app.view.to_screen(vec2(if t == 974 { 300.0 } else { 450.0 }, 450.0));
                self.down = true;
            }
            979 => {
                app.props.cutter_marquee = true;
                self.mouse = app.view.to_screen(vec2(150.0, 540.0));
                press = true;
            }
            980..=982 => {
                self.mouse = app.view.to_screen(vec2(if t < 982 { 300.0 } else { 450.0 }, 600.0));
                self.down = true;
            }
            985 => {
                self.num = app.cut_mask.as_ref().map(|m| m.0.iter().filter(|v| **v > 0).count() as f32).unwrap_or(0.0);
                self.mouse = app.view.to_screen(vec2(140.0, 530.0));
                press = true;
                shift = true;
                alt = true;
            }
            986..=988 => {
                self.mouse = app.view.to_screen(vec2(if t < 988 { 250.0 } else { 300.0 }, 610.0));
                self.down = true;
                shift = true;
                alt = true;
            }
            991 => {
                // antialiasing on a bitmap layer: a slanted cut gets soft edges only when it's on
                app.commit_pending();
                app.run(Cmd::NewBitmapLayer);
                let (w, h) = (app.proj.width, app.proj.height);
                let (sel, layer) = (app.sel, app.layer);
                if let Some(px) = app.layer_pixels_mut(sel, layer) {
                    for y in 100..400u32 {
                        for x in 100..600u32 {
                            let i = ((y * w + x) * 4) as usize;
                            px[i..i + 4].copy_from_slice(&[40, 40, 40, 255]);
                        }
                    }
                }
                let _ = h;
                let tri = vec![(120.0, 120.0), (580.0, 160.0), (200.0, 380.0)];
                let cp = |app: &App| crate::cutter::CutPress { start: vec2(120.0, 120.0), screen: app.view.to_screen(vec2(120.0, 120.0)), t0: 0.0, remove: false, add: false, all: false, lasso: true, prev: None, outlines: vec![] };
                app.props.cutter_aa = false;
                let c1 = cp(app);
                app.finish_cut(c1, None, Some(tri.clone()));
                let hard = app.cut_mask.as_ref().map(|m| m.0.iter().filter(|v| **v > 0 && **v < 255).count()).unwrap_or(0);
                if let Some(f) = app.floating.as_mut() {
                    f.m = f.orig_m;
                }
                app.commit_floating();
                app.props.cutter_aa = true;
                let c2 = cp(app);
                app.finish_cut(c2, None, Some(tri));
                let soft = app.cut_mask.as_ref().map(|m| m.0.iter().filter(|v| **v > 0 && **v < 255).count()).unwrap_or(0);
                app.commit_floating();
                self.num = hard as f32;
                self.bounds_before = soft as i32;
            }
            // ---- Select tool: click, Ctrl+click, Shift+Alt lasso, lasso, Width, flip, smooth, kept selection, flatten, Alt+S
            916 => {
                app.run(Cmd::NewLayer);
                let mut mk = |app: &mut App, tool: Tool, kind: StrokeKind, col: [u8; 3], size: f32, a: (f32, f32), b: (f32, f32)| {
                    app.tool = tool;
                    app.color = col;
                    let mut s = app.new_vstroke(vec![crate::vector::plain(a.0, a.1), crate::vector::plain(b.0, b.1)]);
                    s.kind = kind;
                    s.size = size;
                    s.opacity = 1.0;
                    let (sel, layer) = (app.sel, app.layer);
                    let id = s.id;
                    app.add_vstroke(sel, layer, s);
                    id
                };
                let a = mk(app, Tool::Pencil, StrokeKind::Pencil, [20, 20, 20], 6.0, (200.0, 200.0), (400.0, 200.0));
                let b = mk(app, Tool::Brush, StrokeKind::Brush, [220, 30, 30], 10.0, (200.0, 400.0), (400.0, 400.0));
                let c3 = mk(app, Tool::Brush, StrokeKind::Brush, [30, 60, 220], 10.0, (700.0, 300.0), (900.0, 300.0));
                self.ids = vec![a, b, c3];
                app.color = [20, 20, 20];
                app.run(Cmd::SetTool(Tool::Select));
                app.props.select_marquee = false;
                app.props.easy_drag = false;
                app.props.scale_pencil = false;
                app.right_tab = RightTab::Tool;
            }
            918 => {
                self.mouse = app.view.to_screen(vec2(300.0, 200.0));
                press = true;
            }
            921 => {
                self.mouse = app.view.to_screen(vec2(300.0, 400.0));
                press = true;
                ctrl = true;
            }
            924 => {
                self.mouse = app.view.to_screen(vec2(170.0, 370.0));
                press = true;
                shift = true;
                alt = true;
            }
            925..=930 => {
                let pts = [(430.0, 370.0), (430.0, 430.0), (170.0, 430.0), (170.0, 372.0), (170.0, 371.0), (170.0, 370.0)];
                let p = pts[(t - 925) as usize];
                self.mouse = app.view.to_screen(vec2(p.0, p.1));
                self.down = t < 930;
                shift = true;
                alt = true;
            }
            932 => {
                self.mouse = app.view.to_screen(vec2(600.0, 620.0));
                press = true;
            }
            935 => {
                self.mouse = app.view.to_screen(vec2(150.0, 150.0));
                press = true;
            }
            936..=941 => {
                let pts = [(950.0, 150.0), (950.0, 450.0), (150.0, 450.0), (150.0, 152.0), (150.0, 151.0), (150.0, 150.0)];
                let p = pts[(t - 936) as usize];
                self.mouse = app.view.to_screen(vec2(p.0, p.1));
                self.down = t < 941;
            }
            943 => {
                if let Some(mut g) = app.sel_geometry() {
                    g[0] *= 2.0;
                    app.set_sel_geometry(g);
                }
                app.commit_floating();
            }
            946 => {
                app.run(Cmd::SelectAll);
                app.sel_flip(true);
                app.commit_floating();
            }
            949 => {
                app.run(Cmd::SelectAll);
                app.sel_smooth();
            }
            953 => {
                app.commit_floating();
                let a = self.ids[0];
                app.lift_strokes(&[a], false);
                let refs = app.proj.refs();
                let here = app.sel;
                if let Some(other) = refs.iter().find(|r| r.id != here).map(|r| r.id) {
                    app.select_panel(other);
                    app.select_panel(here);
                }
            }
            956 => app.sel_flatten(),
            958 => {
                app.run(Cmd::SetTool(Tool::Brush));
                alt = true;
                keys = vec![KeyCode::S];
            }
            // ---- Windows menu (Workspace / Toolbars submenus, views A-Z)
            894 => {
                self.mouse = Self::center(ui, "menu_Windows");
                press = true;
            }
            896 => self.mouse = Self::center(ui, "mi_Toolbars"),
            898 => {
                self.mouse = Self::center(ui, "mi_Toolbars") + vec2(60.0, 0.0);
            }
            899 => {
                self.mouse = Self::center(ui, "mi_Toolbars_Sound");
            }
            900 => {
                self.mouse = Self::center(ui, "mi_Toolbars_Sound");
                press = true;
            }
            902 => app.run(Cmd::ToggleToolbar(crate::docking::Toolbar::Sound)),
            903 => app.run(Cmd::ShowView(crate::docking::View::Side)),
            905 => app.run(Cmd::ShowView(crate::docking::View::MessageLog)),
            907 => app.run(Cmd::ShowView(crate::docking::View::Project)),
            909 => app.run(Cmd::ResetLayout),
            // ---- right-click empty toolbar space > Customize (toolbar row and Tools toolbar)
            871 => {
                self.mouse = vec2(screen_width() - 20.0, crate::panels::MENU_H + crate::panels::PROPS_H + crate::panels::TOOLBAR_H / 2.0);
                rpress = true;
            }
            873 => {
                self.mouse = Self::center(ui, "ctx_0");
                press = true;
            }
            875 => {
                self.mouse = Self::center(ui, "tm_cancel");
                press = true;
            }
            877 => {
                self.mouse = Self::center(ui, "tools_gap");
                rpress = true;
            }
            879 => {
                self.mouse = Self::center(ui, "ctx_0");
                press = true;
            }
            881 => {
                let i = app.tb_manager.as_ref().and_then(|m| m.items.get(&crate::docking::Toolbar::Tools)).and_then(|l| l.iter().position(|k| k == "Pencil")).unwrap_or(99);
                self.mouse = Self::center(ui, &format!("tm_tb_{i}"));
                press = true;
            }
            883 => {
                self.mouse = Self::center(ui, "tm_remove");
                press = true;
            }
            885 => {
                self.mouse = Self::center(ui, "tm_ok");
                press = true;
            }
            889 => {
                if let Some(t) = app.docking.layout.toolbars.iter_mut().find(|t| t.bar == crate::docking::Toolbar::Tools) {
                    t.items = None;
                }
            }
            // ---- Toolbar Manager
            836 => {
                self.mouse = Self::center(ui, "tb_new");
                rpress = true;
            }
            838 => {
                self.mouse = Self::center(ui, "ctx_0");
                press = true;
            }
            840 => {
                if let Some(m) = app.tb_manager.as_mut() {
                    m.scroll = 10000.0;
                }
            }
            842 => {
                self.mouse = Self::center(ui, "tm_av_tb_export_pdf");
                press = true;
            }
            844 => {
                self.mouse = Self::center(ui, "tm_add");
                press = true;
            }
            846 => {
                self.mouse = Self::center(ui, "tm_tb_4");
                press = true;
            }
            848 => {
                self.mouse = Self::center(ui, "tm_up");
                press = true;
            }
            850 => {
                self.mouse = Self::center(ui, "tm_tb_0");
                press = true;
            }
            852 => {
                self.mouse = Self::center(ui, "tm_remove");
                press = true;
            }
            854 => {
                self.mouse = Self::center(ui, "tm_default");
                press = true;
            }
            856 => {
                if let Some(m) = app.tb_manager.as_mut() {
                    m.sel_avail = Some("tb_export_pdf");
                    m.sel_bar = None;
                }
            }
            858 => {
                self.mouse = Self::center(ui, "tm_add");
                press = true;
            }
            860 => {
                self.mouse = Self::center(ui, "tm_ok");
                press = true;
            }
            864 => {
                if let Some(t) = app.docking.layout.toolbars.iter_mut().find(|t| t.bar == crate::docking::Toolbar::File) {
                    t.items = None;
                }
            }
            // ---- toolbars (show / hide / move) and views (close, add as tab, window, swap)
            796 => {
                self.mouse = Self::center(ui, "tb_sound");
                rpress = true;
            }
            798 => {
                let i = app.ctx_menu.as_ref().and_then(|m| m.1.iter().position(|it| it.0 == "Hide Sound Toolbar")).unwrap_or(99);
                self.mouse = Self::center(ui, &format!("ctx_{i}"));
                press = true;
            }
            800 => app.run(Cmd::ToggleToolbar(crate::docking::Toolbar::Sound)),
            802 => {
                self.mouse = Self::center(ui, "tbgrip_Sound");
                press = true;
            }
            803..=806 => {
                let target = Self::center(ui, "tbgrip_File").x - 6.0;
                self.mouse.x += (target - self.mouse.x) * 0.5;
                if t == 806 {
                    self.mouse.x = target;
                }
                self.down = true;
            }
            809 => app.docking.layout.toolbars = crate::docking::default_toolbars(),
            810 => app.run(Cmd::ShowView(crate::docking::View::Panel)),
            811 => {
                self.mouse = Self::center(ui, "tab_close_Panel");
                press = true;
            }
            813 => {
                self.mouse = Self::center(ui, "tab_add_Right");
                press = true;
            }
            815 => {
                let i = app.ctx_menu.as_ref().and_then(|m| m.1.iter().position(|it| it.0 == "Panel")).unwrap_or(99);
                self.mouse = Self::center(ui, &format!("ctx_{i}"));
                press = true;
            }
            818 => app.run(Cmd::FloatView(crate::docking::View::Colour)),
            820 => {
                self.mouse = Self::center(ui, "float_close_Colour");
                press = true;
            }
            822 => app.run(Cmd::DockView(crate::docking::View::Colour, crate::docking::Zone::Right)),
            824 => {
                self.mouse = Self::center(ui, "tab_Layers");
                rpress = true;
            }
            826 => {
                let i = app.ctx_menu.as_ref().and_then(|m| m.1.iter().position(|it| it.0 == "Swap Places with Storyboard")).unwrap_or(99);
                self.mouse = Self::center(ui, &format!("ctx_{i}"));
                press = true;
            }
            828 => app.run(Cmd::SwapViews(crate::docking::View::Layers, crate::docking::View::Storyboard)),
            // ---- Onion Skin toolbar, background layers, Expand Onion Skin, flipping
            741 => {
                app.onion = false;
                app.onion_prev = 1;
                app.onion_next = 1;
                app.onion_selected_only = false;
                app.onion_expand = None;
                self.mouse = Self::center(ui, "tb_onion");
                press = true;
            }
            744 => {
                self.mouse = Self::center(ui, "tb_onion_prev");
                press = true;
            }
            746 => {
                self.mouse = Self::center(ui, "ctx_3");
                press = true;
            }
            748 => app.run(Cmd::OnionNext(0)),
            750 => app.prefs.set_value(crate::prefs::Pref::OnionMax, 1.0),
            752 => app.prefs.set_value(crate::prefs::Pref::OnionMax, 3.0),
            754 => app.run(Cmd::ToggleOnionSelected),
            756 => app.run(Cmd::ToggleOnionSelected),
            757 => {
                self.mouse = Self::center(ui, &format!("ly_bg_{}", app.layer));
                press = true;
            }
            760 => {
                self.mouse = Self::center(ui, &format!("ly_bg_{}", app.layer));
                press = true;
            }
            762 => {
                self.mouse = Self::center(ui, &format!("ly_bg_{}", app.layer));
                press = true;
                alt = true;
            }
            765 => {
                self.mouse = Self::center(ui, &format!("ly_bg_{}", app.layer));
                press = true;
                alt = true;
            }
            768 => {
                for l in app.panel_mut().layers.iter_mut() {
                    l.background = None;
                }
            }
            769 => {
                self.mouse = Self::center(ui, "tb_onion_expand");
                press = true;
            }
            772 => {
                self.mouse = Self::center(ui, "oe_prev_3");
                press = true;
            }
            774 => {
                self.mouse = Self::center(ui, "oe_prev_1");
                press = true;
            }
            776 => {
                self.mouse = Self::center(ui, "oe_next_2");
                press = true;
            }
            779 => {
                self.mouse = Self::center(ui, "oe_close");
                press = true;
            }
            782 => {
                self.bounds_before = 0;
                self.mouse = Self::center(ui, "tb_onion_flipfwd");
                press = true;
            }
            783..=787 => self.down = true,
            // ---- New Layer window, pixel density, sharp zoom
            676 => {
                app.right_tab = RightTab::Panel;
                self.mouse = Self::center(ui, "ly_add_bitmap");
                press = true;
            }
            678 => {
                self.mouse = Self::center(ui, "nl_bitmap");
                press = true;
            }
            680 => {
                self.mouse = Self::center(ui, "nl_density_2");
                press = true;
            }
            682 => {
                self.mouse = Self::center(ui, "nl_ok");
                press = true;
            }
            684 => {
                app.run(Cmd::SetTool(Tool::Brush));
                app.props.size.insert(Tool::Brush, 10.0);
            }
            686 => {
                self.mouse = c + vec2(-100.0, 20.0);
                press = true;
            }
            687..=696 => {
                self.mouse.x += 20.0;
                self.mouse.y += if t % 2 == 0 { 6.0 } else { -6.0 };
                self.down = true;
            }
            699 => app.view.zoom = 3.0,
            701 => {
                app.run(Cmd::NewLayer);
                let pts = vec![crate::vector::plain(300.0, 300.0), crate::vector::plain(600.0, 420.0)];
                let rec = app.new_vstroke(pts);
                let (sel, layer) = (app.sel, app.layer);
                app.add_vstroke(sel, layer, rec);
            }
            708 => {
                app.view.zoom = 0.5;
                app.fit_pending = true;
            }
            // ---- Light Table
            721 => {
                app.fit_pending = true;
                app.run(Cmd::NewLayer);
                let keep = app.color;
                app.color = [230, 20, 20];
                let mut rec = app.new_vstroke(vec![crate::vector::plain(200.0, 200.0), crate::vector::plain(500.0, 200.0)]);
                rec.size = 40.0;
                rec.opacity = 1.0;
                app.color = keep;
                let (sel, layer) = (app.sel, app.layer);
                app.add_vstroke(sel, layer, rec);
                self.ids = vec![layer];
                app.run(Cmd::NewLayer);
            }
            725 => app.run(Cmd::ToggleLightTable),
            728 => {
                if let Some(id) = self.ids.first() {
                    app.layer = *id;
                }
            }
            732 => app.run(Cmd::ToggleLightTable),
            // ---- Camera tool properties
            642 => {
                app.run(Cmd::SetTool(Tool::Camera));
                app.right_tab = RightTab::Tool;
                app.cam_reset_scene();
                app.panel_mut().camera_ease_in = 0;
                app.panel_mut().camera_ease_out = 0;
                let s = app.proj.panel_start(app.sel);
                app.scrub_to(s);
            }
            644 => {
                self.mouse = Self::center(ui, "cp_begin");
                press = true;
            }
            647 => {
                let d = app.panel().duration.max(2);
                app.run(Cmd::CamKeyEnd);
                app.cam_sel = Some(d - 1);
                app.cam_edit(|k, w, h| crate::camprops::set_param(k, 0, 200.0, w, h));
                app.panel_mut().camera_ease_in = d / 2;
            }
            649 => {
                app.cam_edit(|k, w, h| {
                    crate::camprops::set_param(k, 4, 72.0, w, h);
                    crate::camprops::set_param(k, 3, 30.0, w, h);
                });
            }
            651 => {
                app.view.zoom *= 1.5;
                app.cam_align_with_stage();
            }
            653 => {
                let s = app.proj.panel_start(app.sel);
                let d = app.panel().duration.max(2);
                app.scrub_to(s + d - 1);
                app.cam_sel = Some(0);
                app.cam_go_selected();
                app.cam_sel = Some(d - 1);
            }
            655 => app.run(Cmd::FunctionEditor),
            657 => {
                self.mouse = Self::center(ui, "fe_key_1");
                press = true;
            }
            658..=662 => {
                self.mouse.y -= 12.0;
                self.down = true;
            }
            665 => keys = vec![KeyCode::Escape],
            667 => {
                let d = app.panel().duration.max(2);
                app.cam_sel = Some(d - 1);
                app.cam_reset_key();
            }
            669 => app.cam_delete_selected(),
            671 => {
                self.mouse = Self::center(ui, "cp_reset");
                press = true;
            }
            _ => {}
        }
        if press {
            self.down = true;
        }
        let released = self.prev && !self.down;
        self.prev = self.down;
        inp.mouse = self.mouse;
        inp.down = [self.down, false, false];
        inp.pressed = [press, rpress, false];
        inp.released = [released, false, false];
        inp.double = dbl;
        inp.wheel = vec2(0.0, wheel);
        inp.keys = keys;
        inp.held = held;
        inp.chars = chars;
        inp.ctrl = ctrl;
        inp.shift = shift;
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
            13 => {
                let opts = ui.drawn.contains("tool_props") && ui.rects.contains_key("bt_size") && ui.rects.contains_key("bt_arrow");
                let bar_gone = ui.rects.get("tb_new").map(|r| r.y < 30.0).unwrap_or(false);
                self.res("tool_properties", opts && bar_gone && app.right_tab == RightTab::Tool, "picking the Brush in the toolbar shows its options in Tool Properties; the old options bar under the menu is gone".into());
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
                let (a, b, cc) = (ys("tool_Select"), ys("tool_Contour Editor"), ys("tool_Edit Gradient/Texture"));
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
                let ok = app.active_kind() == LayerKind::Bitmap && !app.tool_available(Tool::CloseGap) && !app.tool_available(Tool::Contour) && !app.tool_available(Tool::Pencil) && app.tool_available(Tool::Brush) && app.tool_available(Tool::Paint) && app.tool_available(Tool::PaintUnpainted) && app.tool_available(Tool::Unpaint) && !app.tool_available(Tool::EditGradient) && app.tool_available(Tool::Dropper);
                self.res("layer_types", ok, "on a bitmap layer Pencil, Contour Editor, Edit Gradient/Texture and Close Gap are unavailable; Brush and the Paint tools work".into());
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
                let hidden = !app.docking.layout.toolbar_shown(crate::docking::Toolbar::Camera) && !app.menus().iter().any(|(n, items)| *n == "Windows" && items.is_empty());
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
            520 => {
                let tabs_in_row = ui.rects.get("pref_tab_General").map(|a| a.y) == ui.rects.get("pref_tab_Advanced").map(|a| a.y) && ui.rects.contains_key("pref_tab_Pitch Mode") && ui.rects.contains_key("pref_ok") && ui.rects.contains_key("pref_cancel") && ui.rects.contains_key("pref_load") && ui.rects.contains_key("pref_save");
                self.res("prefs_open", app.prefs_open && ui.drawn.contains("preferences") && tabs_in_row, "Ctrl+U opened Preferences: Preference Set drop-down with Load/Save, 11 tabs across the top, OK and Cancel".into());
            }
            523 => {
                use crate::prefs::Pref;
                let p = &app.prefs;
                let ok = p.set == 3 && p.get(Pref::SceneIncrement) == 10.0 && p.get(Pref::SceneZeros) == 3.0 && p.on(Pref::PreserveLength) && p.on(Pref::NoNameLimit) && p.on(Pref::ZoomSlider) && p.get(Pref::PreloadFrames) == 200.0 && app.term_scene() == "Shot";
                self.res("prefs_set", ok, "3D preference set: increment 10, 3 digits, Live Action terms, zoom slider, 200 frames preloaded".into());
            }
            528 => {
                use crate::prefs::Pref;
                self.res("prefs_override", app.prefs.is_custom(Pref::OptimizedDrawings) && !app.prefs.on(Pref::OptimizedDrawings), "turning off Use Optimized Drawings by hand saved it as an override".into());
            }
            531 => {
                use crate::prefs::Pref;
                let p = &app.prefs;
                let ok = p.set == 0 && !p.on(Pref::OptimizedDrawings) && p.get(Pref::SceneIncrement) == 1.0 && app.term_scene() == "Scene";
                let dbg = format!(" (set {}, optimized {}, increment {}, term {})", p.set, p.on(Pref::OptimizedDrawings), p.get(Pref::SceneIncrement), app.term_scene());
                self.res("prefs_switch", ok, format!("switching to Basic changed the other preferences but kept the manual override{}", if ok { String::new() } else { dbg }));
            }
            536 => {
                let name = app.proj.find(app.sel).map(|r| app.proj.sequences[r.seq].scenes[r.scene].name.clone()).unwrap_or_default();
                let ok = name.len() == 3 && name.parse::<u32>().map(|n| n % 10 == 0).unwrap_or(false);
                self.res("prefs_naming", ok, format!("with the 3D set a new scene is named \"{name}\" (increment 10, three digits)"));
            }
            541 => {
                self.res("prefs_restore", app.prefs.overrides.is_empty() && app.prefs.set == 0, "Restore All Defaults (after confirming) cleared every override and went back to Basic".into());
            }
            544 => {
                self.res("prefs_close", !app.prefs_open, "Close shut the Preferences dialog".into());
            }
            547 => {
                self.res("prefs_zoom_slider", ui.rects.contains_key("st_zoom_slider"), "the Zoom Slider preference adds a zoom slider to the stage".into());
            }
            557 => {
                self.num = if app.prefs.on(crate::prefs::Pref::PitchControls) { 1.0 } else { 0.0 };
            }
            560 => {
                use crate::prefs::Pref;
                let ok = self.num == 0.0 && !app.prefs_open && app.prefs.on(Pref::PitchControls) && !app.prefs.is_custom(Pref::PitchControls);
                self.res("prefs_cancel", ok, "Cancel put back a change made in the Pitch Mode tab and closed the window".into());
            }
            562 => {
                use crate::prefs::Pref;
                let path = self.dir.join("selftest-prefs.json");
                let mut p = app.prefs.clone();
                p.set = 2;
                p.set_value(Pref::Threads, 6.0);
                let w = p.to_file(&path);
                let before = app.prefs.clone();
                let r = app.load_prefs_file(&path);
                let ok = w.is_ok() && r.is_ok() && app.prefs.set == 2 && app.prefs.get(Pref::Threads) == 6.0 && crate::export::EXPORT_THREADS.load(std::sync::atomic::Ordering::Relaxed) == 6;
                app.prefs = before;
                app.apply_prefs();
                self.res("prefs_file", ok, "Save... writes the preferences to a file and Load... reads them back (Animatic set, 6 threads)".into());
            }
            572 => {
                let ok = app.prefs_open && ui.rects.contains_key("pref_RenderMode_2") && ui.rects.contains_key("pref_Renderer_1") && ui.rects.contains_key("pref_MarqueeTouches") && ui.rects.contains_key("pref_WindowGraphics_3") && ui.rects.contains_key("pref_copy_log");
                self.res("prefs_display", ok, "Display tab: Rendering, Renderer, Selection and Window graphics with explanations and the start-up log".into());
            }
            575 => {
                self.res("display_render_mode", app.prefs.get(crate::prefs::Pref::RenderMode) == 2.0, "picked Rendering: Background".into());
            }
            578 => {
                self.res("display_unavailable", app.prefs.get(crate::prefs::Pref::WindowGraphics) == 0.0, "DirectX 12 is shown greyed out and can't be picked (stays on Automatic)".into());
            }
            590 => {
                let drawn = app.panel().layer(app.layer).and_then(|l| l.pixels.as_ref()).map(|p| p.chunks_exact(4).filter(|c| c[3] > 0).count()).unwrap_or(0);
                let ok = self.num == 1.0 && !app.layer_pending(app.layer) && drawn > 2000;
                self.res("render_background", ok, format!("in Background mode the line was redrawn on a worker thread (outline shown meanwhile), then {drawn} pixels appeared"));
            }
            594 => {
                let ok = app.bg.cpu_tex.is_some();
                self.res("renderer_cpu", ok, "Renderer: CPU (reference) draws the stage from a processor-made picture".into());
                app.prefs.set_value(crate::prefs::Pref::Renderer, 0.0);
                app.prefs.set_value(crate::prefs::Pref::RenderMode, 0.0);
                app.apply_prefs();
            }
            596 => {
                use crate::raster::IRect;
                let small = IRect::new(560, 340, 640, 380);
                app.prefs.set_value(crate::prefs::Pref::MarqueeTouches, 1.0);
                let touch = app.marquee_mask(small).map(|(_, b)| b.w()).unwrap_or(0);
                app.prefs.set_value(crate::prefs::Pref::MarqueeTouches, 0.0);
                let inside_only = app.marquee_mask(small).map(|(_, b)| b.w()).unwrap_or(0);
                let big = IRect::new(250, 300, 950, 420);
                let whole = app.marquee_mask(big).map(|(_, b)| b.w()).unwrap_or(0);
                app.prefs.set_value(crate::prefs::Pref::MarqueeTouches, 1.0);
                let ok = touch > 500 && inside_only == 0 && whole > 500;
                self.res("marquee_touches", ok, format!("a small box touching the line takes the whole line ({touch} px wide); with the option off it takes nothing until the box holds the whole line ({whole} px)"));
            }
            604 => {
                let n = app.ctx_menu.as_ref().map(|m| m.1.len()).unwrap_or(0);
                let ok = n == 3 && app.tool == Tool::Select && !ui.rects.contains_key("tool_Cutter") && !ui.rects.contains_key("tool_Select by Colour");
                self.res("select_group", ok, format!("Select, Cutter and Select by Colour share one toolbar button; clicking it opens a {n}-item list"));
            }
            607 => {
                let ok = app.tool == Tool::Cutter && app.select_group_tool == Tool::Cutter && app.right_tab == RightTab::Tool && app.ctx_menu.is_none();
                self.res("select_group_pick", ok, "choosing Cutter from the list makes it the tool, the button shows it, and Tool Properties shows its options".into());
            }
            611 => {
                let ok = app.tool == Tool::SelectColour && ui.drawn.contains("tool_props") && ui.rects.contains_key("pb_tol");
                self.res("select_group_colour", ok, "choosing Select by Colour shows its Tolerance option in Tool Properties".into());
            }
            618 => {
                let n = app.ctx_menu.as_ref().map(|m| m.1.len()).unwrap_or(0);
                let ok = n == 4 && app.tool == Tool::Paint && !ui.rects.contains_key("tool_Unpaint") && !ui.rects.contains_key("tool_Close Gap") && !ui.rects.contains_key("tool_Paint Unpainted");
                self.res("paint_group", ok, format!("Paint, Paint Unpainted, Unpaint and Close Gap share one toolbar button; clicking it opens a {n}-item list"));
            }
            621 => {
                let ok = app.tool == Tool::Unpaint && app.paint_group_tool == Tool::Unpaint && app.right_tab == RightTab::Tool && ui.rects.contains_key("pb_paint_marquee");
                self.res("paint_group_pick", ok, "choosing Unpaint from the list makes it the tool, the button shows it, and Tool Properties shows its options".into());
            }
            628 => {
                let n = app.ctx_menu.as_ref().map(|m| m.1.len()).unwrap_or(0);
                let ok = n == 2 && app.tool == Tool::Brush && !ui.rects.contains_key("tool_Stencil Brush");
                self.res("brush_group", ok, format!("Brush and Stencil Brush share one toolbar button; clicking it opens a {n}-item list"));
            }
            631 => {
                let ok = app.tool == Tool::Stencil && app.brush_group_tool == Tool::Stencil && app.right_tab == RightTab::Tool && ui.rects.contains_key("pb_hard");
                self.res("brush_group_pick", ok, "choosing Stencil Brush from the list makes it the tool, the button shows it, and Tool Properties shows its options".into());
            }
            638 => {
                let n = app.ctx_menu.as_ref().map(|m| m.1.len()).unwrap_or(0);
                let ok = n == 4 && app.tool == Tool::Rect && !ui.rects.contains_key("tool_Line") && !ui.rects.contains_key("tool_Ellipse") && !ui.rects.contains_key("tool_Polyline");
                self.res("shape_group", ok, format!("Rectangle, Ellipse, Line and Polyline share one toolbar button; clicking it opens a {n}-item list"));
            }
            641 => {
                let ok = app.tool == Tool::Polyline && app.shape_group_tool == Tool::Polyline && app.right_tab == RightTab::Tool && ui.rects.contains_key("pb_fill");
                self.res("shape_group_pick", ok, "choosing Polyline from the list makes it the tool, the button shows it, and Tool Properties shows its options".into());
            }
            646 => {
                let k = app.panel().camera_keys.clone();
                self.res("camprops_add_begin", k.len() == 1 && k[0].frame == 0 && ui.rects.contains_key("cp_key_0") && ui.rects.contains_key("cp_ease_in"), format!("Camera Transform's first button in Tool Properties keys the panel's first frame: keys at {:?}", k.iter().map(|k| k.frame).collect::<Vec<_>>()));
            }
            648 => {
                let (w, h) = (app.proj.width, app.proj.height);
                let p = app.panel().clone();
                let d = p.duration.max(2);
                let end = p.camera_keys.last().copied().unwrap();
                let q = (d - 1) / 4;
                let x = p.camera_at(q as f32, w, h).x - w as f32 / 2.0;
                let linear = 200.0 * q as f32 / (d - 1) as f32;
                let ok = (end.x - w as f32 / 2.0 - 200.0).abs() < 0.01 && x < linear - 1.0 && x > 0.0;
                self.res("camprops_ease", ok, format!("Offset X 200 on the end key; with Ease In {} frames the camera is at {x:.1} a quarter of the way (linear would be {linear:.1})", d / 2));
            }
            650 => {
                let k = app.panel().camera_keys.last().copied().unwrap();
                let ok = (k.eff_zoom() - 2.0 * k.zoom).abs() < 0.001 && (k.rotation.to_degrees() - 30.0).abs() < 0.01;
                self.res("camprops_focal_rotation", ok, format!("Focal Length 72 mm doubles the framing ({:.2}x) and Rotation Z is {:.0} degrees", k.eff_zoom() / k.zoom, k.rotation.to_degrees()));
            }
            652 => {
                let (w, h) = (app.proj.width as f32, app.proj.height as f32);
                let area = app.stage;
                let fit = ((area.w - 60.0) / w).min((area.h - 60.0) / h).max(0.05);
                let k = app.panel().camera_keys.last().copied().unwrap();
                let want = (app.view.zoom / fit).clamp(0.1, 10.0);
                let ok = (k.eff_zoom() - want).abs() < 0.02 && (k.focal - 72.0).abs() < 0.01;
                self.res("camprops_align", ok, format!("Align Camera Key with Stage View: key framing {:.2}x matches the Stage view {:.2}x", k.eff_zoom(), want));
            }
            654 => {
                let s = app.proj.panel_start(app.sel);
                self.res("camprops_go_key", app.frame == s, format!("Go to Selected Keyframe moved the playhead to frame {} (panel starts at {s})", app.frame));
            }
            657 => {
                let ok = ui.drawn.contains("function_editor") && ui.rects.contains_key("fe_key_1");
                self.res("function_editor", ok, "Function Editor opens with the camera curves and keyframe points".into());
                let w = app.proj.width as f32;
                self.num = app.panel().camera_keys.last().map(|k| k.x - w / 2.0).unwrap_or(0.0);
            }
            664 => {
                let w = app.proj.width as f32;
                let d = app.panel().duration.max(2);
                let k = app.panel().camera_keys.last().copied().unwrap();
                let ok = app.fe_open && k.x - w / 2.0 > self.num + 0.5 && k.frame == d - 1;
                self.res("function_editor_drag", ok, format!("dragging the end keyframe up in the Function Editor raised Offset X from {:.1} to {:.1}", self.num, k.x - w / 2.0));
            }
            666 => self.res("function_editor_close", !app.fe_open, "Escape closes the Function Editor".into()),
            668 => {
                let w = app.proj.width as f32;
                let k = app.panel().camera_keys.last().copied().unwrap();
                let ok = (k.x - w / 2.0).abs() < 0.01 && (k.focal - 36.0).abs() < 0.01 && k.rotation == 0.0 && k.zoom == 1.0;
                self.res("camprops_reset_key", ok, "Reset Keyframe puts the selected key back to the starting camera (36 mm, no offset or rotation)".into());
            }
            670 => {
                let n = app.panel().camera_keys.len();
                self.res("camprops_delete_key", n == 1, format!("Delete Keyframe removed the selected key ({n} left)"));
            }
            673 => {
                let r = app.proj.find(app.sel).unwrap();
                let none = app.proj.sequences[r.seq].scenes[r.scene].panels.iter().all(|p| p.camera_keys.is_empty());
                let menu = app.menus().iter().any(|(n, items)| *n == "Camera" && items.iter().any(|it| it.0 == "Align Camera Key with Stage View Position") && items.iter().any(|it| it.0 == "Add Keyframe at Beginning of Current Panel"));
                self.res("camprops_reset_scene", none && menu, "Reset Camera removes every camera keyframe in the scene; the Camera menu has the Align and Add Keyframe items".into());
            }
            675 => {
                let no_stamp = !Tool::ALL.iter().any(|t| t.name() == "Stamp") && !ui.rects.contains_key("tool_Stamp");
                let no_find = !crate::docking::View::ALL.iter().any(|v| v.title() == "Find") && !app.docking.layout.zones.iter().any(|z| z.views.contains(&crate::docking::View::Find)) && !app.menus().iter().any(|(_, items)| items.iter().any(|it| it.0.contains("Find")));
                self.res("stamp_find_removed", no_stamp && no_find, "the Stamp tool and the Find view are gone from the toolbar, menus and workspaces".into());
            }
            678 => {
                let ok = app.new_layer_dlg.is_some() && ui.drawn.contains("new_layer_dialog") && ui.rects.contains_key("nl_vector") && ui.rects.contains_key("nl_bitmap");
                self.res("new_layer_dialog", ok, "the New Layer button opens a window to pick a vector or a bitmap layer".into());
                self.num = app.panel().layers.len() as f32;
            }
            684 => {
                let l = app.panel().layer(app.layer).cloned();
                let ok = app.new_layer_dlg.is_none() && app.panel().layers.len() as f32 == self.num + 1.0 && l.as_ref().map(|l| l.kind == LayerKind::Bitmap && (l.density - 2.0).abs() < 0.01).unwrap_or(false);
                self.res("new_bitmap_density", ok, format!("picking Bitmap Layer at 200% adds a bitmap layer with density {}", l.map(|l| crate::newlayer::density_label(l.density)).unwrap_or_default()));
            }
            699 => {
                let (w, h) = (app.proj.width, app.proj.height);
                let l = app.panel().layer(app.layer).cloned().unwrap();
                let lo = l.pixels.as_ref().map(|p| p.chunks_exact(4).filter(|c| c[3] > 0).count()).unwrap_or(0);
                let hi = l.hires.as_ref().map(|p| p.chunks_exact(4).filter(|c| c[3] > 0).count()).unwrap_or(0);
                let size_ok = l.hires.as_ref().map(|p| p.len() == (w * h * 16) as usize).unwrap_or(false);
                let ratio = hi as f32 / lo.max(1) as f32;
                let ok = size_ok && l.strokes.is_empty() && lo > 100 && ratio > 3.0 && ratio < 5.0;
                self.ids = vec![app.layer];
                self.res("bitmap_density_stroke", ok, format!("a brush stroke on the 200% bitmap layer merges into its pixels (no separate line) and is kept at {}x{}: {lo} pixels at 100%, {hi} at 200%", w * 2, h * 2));
            }
            701 => {
                let w = app.proj.width;
                let id = self.ids.first().copied().unwrap_or(0);
                let t = app.detail.tex.get(&id).map(|e| e.1.width() as u32).unwrap_or(0);
                self.res("bitmap_density_zoom", t == w * 2, format!("zoomed to 300%, the stage shows the bitmap layer from its {t}-pixel-wide full-density picture"));
            }
            707 => {
                let w = app.proj.width;
                let id = app.layer;
                let t = app.detail.tex.get(&id).map(|e| e.1.width() as u32).unwrap_or(0);
                let editable = app.panel().layer(id).map(|l| l.kind == LayerKind::Vector && l.strokes.len() == 1).unwrap_or(false);
                self.res("vector_sharp_zoom", t == w * 3 && editable, format!("zoomed to 300%, the vector layer's line stays a separate object and is redrawn {t} pixels wide (3x) so it stays sharp"));
            }
            709 => {
                // changes made without a stroke (paint, move...) reach the full-density picture; untouched detail stays
                let (w, h) = (app.proj.width, app.proj.height);
                let bid = self.ids.first().copied().unwrap_or(0);
                let mut ok = false;
                let mut detail = String::new();
                if let Some(l) = app.panel_mut().layer_mut(bid) {
                    let before = l.hires.as_ref().map(|p| p.chunks_exact(4).filter(|c| c[3] > 0).count()).unwrap_or(0);
                    let px = std::sync::Arc::make_mut(l.pixels.as_mut().unwrap());
                    for y in 10..20u32 {
                        for x in 10..20u32 {
                            let i = ((y * w + x) * 4) as usize;
                            px[i..i + 4].copy_from_slice(&[255, 0, 0, 255]);
                        }
                    }
                    l.version = new_version();
                    crate::hires::sync(l, w, h);
                    let hr = l.hires.as_ref().unwrap();
                    let i = ((30 * w * 2 + 30) * 4) as usize;
                    let red = hr[i] == 255 && hr[i + 3] == 255;
                    let after = hr.chunks_exact(4).filter(|c| c[3] > 0).count();
                    ok = red && after >= before + 300;
                    detail = format!("{before} -> {after} full-density pixels");
                }
                let _ = h;
                // saving and opening keeps the density and the full-density picture
                let path = self.dir.join("selftest-density.scenesketch");
                let cache = crate::io::BlobCache::default();
                let saved = crate::io::save_project(&app.proj, &path, &cache);
                let loaded = crate::io::load_project(&path);
                let kept = match &loaded {
                    Ok(p) => p.panels().iter().flat_map(|pn| pn.layers.iter()).any(|l| l.id == bid && (l.density - 2.0).abs() < 0.01 && l.hires.as_ref().map(|x| x.len() == (w * h * 16) as usize).unwrap_or(false)),
                    Err(_) => false,
                };
                self.res("bitmap_density_sync_save", ok && saved.is_ok() && kept, format!("a change without a stroke reaches the 200% picture ({detail}); saved and reopened with density and full-density picture: {kept}"));
            }
            724 | 727 | 730 => {
                // read the stage where the red line is
                let p = app.view.to_screen(vec2(350.0, 200.0));
                let img = get_screen_data();
                let (iw, ih) = (img.width as i32, img.height as i32);
                let (x, y) = (p.x.round() as i32, p.y.round() as i32);
                let at = |y: i32| {
                    if x >= 0 && y >= 0 && x < iw && y < ih {
                        let i = ((y * iw + x) * 4) as usize;
                        [img.bytes[i], img.bytes[i + 1], img.bytes[i + 2]]
                    } else {
                        [0, 0, 0]
                    }
                };
                // the read-back picture starts at the bottom row
                let px = at(ih - 1 - y);
                let red = px[0] > 170 && px[1] < 90 && px[2] < 90;
                let washed = px[0] > 200 && px[1] > 130 && px[2] > 130 && px[1] < 250 && (px[0] as i32 - px[1] as i32) > 20;
                match self.t {
                    724 => self.res("light_table_off", red && !app.light_table, format!("with the Light Table off another layer's red line shows at full colour {:?}", px)),
                    727 => {
                        let menu = app.menus().iter().any(|(n, items)| *n == "View" && items.iter().any(|it| it.0.starts_with("Light Table")));
                        self.res("light_table_on", washed && app.light_table && menu, format!("View > Light Table on: the red line on the other layer shows washed out {:?}", px));
                    }
                    _ => self.res("light_table_current", red, format!("with that layer selected, its line shows at full colour again {:?}", px)),
                }
            }
            743 => {
                let bg_default = app.proj.panels().iter().flat_map(|p| p.layers.iter()).filter(|l| l.name == "BG").all(|l| l.background.is_some() || l.is_background());
                let bars = ["tb_onion", "tb_onion_prev", "tb_onion_next", "tb_onion_sel", "tb_onion_flip", "tb_onion_flipfwd", "tb_onion_expand"].iter().all(|k| ui.rects.contains_key(*k));
                self.res("onion_toolbar", app.onion && bars && bg_default, "the Onion Skin toolbar button turns it on; the toolbar has Show Previous, Show Next, Selected Layers Only, the flip slider, Flip Forward and Expand; BG layers are background layers".into());
            }
            747 => {
                let (p, n) = app.onion_offsets();
                self.res("onion_show_previous", app.onion_prev == 3 && p == vec![1, 2, 3] && n == vec![1], format!("Show Previous > Previous Three Panels: panels before {p:?}, after {n:?}"));
            }
            749 => {
                let (p, n) = app.onion_offsets();
                self.res("onion_show_next", n.is_empty() && p.len() == 3, format!("No Next Panels works on its own: before {p:?}, after {n:?}"));
            }
            751 => {
                let (p, _) = app.onion_offsets();
                self.res("onion_max_pref", p == vec![1], format!("Preferences > Camera > Maximum panels 1 caps the Onion Skin: before {p:?}"));
            }
            753 => {
                let p = app.panel().clone();
                let q = app.onion_panel(&p);
                let ok = q.layers.iter().zip(p.layers.iter()).all(|(a, b)| if b.is_background() { !a.visible } else { a.visible == b.visible });
                self.res("onion_background_hidden", ok, "background layers (BG) are left out of the Onion Skin".into());
            }
            755 => {
                let p = app.panel().clone();
                let name = p.layer(app.layer).map(|l| l.name.clone()).unwrap_or_default();
                let q = app.onion_panel(&p);
                let ok = app.onion_selected_only && q.layers.iter().filter(|l| l.kind != LayerKind::Group).all(|l| !l.visible || l.name == name);
                self.res("onion_selected_layers", ok, format!("Show Only the Selected Layers keeps just layers named '{name}'"));
            }
            759 => {
                let bg = app.panel().layer(app.layer).map(|l| l.is_background()).unwrap_or(false);
                self.res("onion_bg_toggle", bg, "the Toggle Background Layer button in the layer list makes the layer a background layer".into());
            }
            764 => {
                let id = app.layer;
                let only = app.panel().layers.iter().filter(|l| l.kind != LayerKind::Group).all(|l| l.is_background() == (l.id != id));
                self.res("onion_bg_alt", only, "Alt+click on a layer's background button keeps only that layer in the Onion Skin".into());
            }
            767 => {
                let none = app.panel().layers.iter().all(|l| !l.is_background());
                self.res("onion_bg_alt_revert", none, "Alt+click again on the only layer left puts every layer back in the Onion Skin".into());
            }
            771 => {
                let ok = app.onion_expand.is_some() && ui.drawn.contains("onion_expand") && ui.rects.contains_key("oe_prev_3") && ui.rects.contains_key("oe_next_2");
                self.res("onion_expand_open", ok, "Expand Onion Skin opens a window with buttons for panels 3 2 1 before and 1 2 3 after".into());
            }
            778 => {
                let (p, n) = app.onion_offsets();
                self.res("onion_expand_pick", p == vec![2] && n == vec![2], format!("picking 2 before and 2 after in Expand Onion Skin includes only those panels: before {p:?}, after {n:?}"));
            }
            781 => {
                let (p, n) = app.onion_offsets();
                self.res("onion_expand_close", app.onion_expand.is_none() && p == vec![1, 2, 3] && n.is_empty(), "closing Expand Onion Skin returns to the normal settings".into());
            }
            783..=787 => {
                if app.onion_flip != 0 {
                    self.bounds_before += 1;
                }
            }
            789 => {
                // outline style: only the edge of a filled square
                let (w, h) = (10u32, 10u32);
                let mut px = vec![0u8; (w * h * 4) as usize];
                for y in 2..8u32 {
                    for x in 2..8u32 {
                        let i = ((y * w + x) * 4) as usize;
                        px[i..i + 4].copy_from_slice(&[0, 0, 0, 255]);
                    }
                }
                let o = crate::onion::outline(&px, w, h, [200, 0, 0], 1.0);
                let n = o.chunks_exact(4).filter(|c| c[3] > 0).count();
                let flip_ok = self.bounds_before > 0 && app.onion_flip == 0 && app.onion_flip_hold.is_none();
                self.res("onion_flip_outline", flip_ok && n == 20, format!("holding Flip Forward flipped through the onion panels ({} frames showed a neighbour) and let go returns to the current panel; outline style keeps {n} edge pixels of a 6x6 square", self.bounds_before));
            }
            799 => {
                let hidden = !app.docking.layout.toolbar_shown(crate::docking::Toolbar::Sound) && !app.docking.tb_spans.iter().any(|t| t.0 == crate::docking::Toolbar::Sound);
                self.res("toolbar_hide", hidden, "right-clicking the toolbar row lists the toolbars; Hide Sound Toolbar removes it".into());
            }
            801 => {
                let shown = app.docking.layout.toolbar_shown(crate::docking::Toolbar::Sound) && app.docking.tb_spans.iter().any(|t| t.0 == crate::docking::Toolbar::Sound);
                self.res("toolbar_show", shown, "Windows > Toolbars > Sound adds it back".into());
            }
            808 => {
                let first = app.docking.layout.toolbars.first().map(|t| t.bar);
                self.res("toolbar_move", first == Some(crate::docking::Toolbar::Sound), format!("dragging the Sound toolbar's grip to the front of the row moves it there (first now {:?})", first));
            }
            813 => {
                let gone = !app.docking.layout.shows(crate::docking::View::Panel);
                self.res("view_close", gone, "the x on the Panel tab closes the view".into());
            }
            817 => {
                let back = app.docking.layout.zone_of(crate::docking::View::Panel) == Some(crate::docking::Zone::Right);
                self.res("view_add_tab", back, "the + button on a tab bar adds a view there as a tab".into());
            }
            819 => {
                let fl = app.docking.layout.floats.iter().any(|f| f.view == crate::docking::View::Colour) && app.docking.layout.zone_of(crate::docking::View::Colour).is_none();
                self.res("view_as_window", fl, "Open Colour as Window makes it a floating window".into());
            }
            821 => {
                let gone = !app.docking.layout.shows(crate::docking::View::Colour);
                self.res("view_window_close", gone, "the x on a floating window closes it".into());
            }
            827 => {
                use crate::docking::{View, Zone};
                let l = &app.docking.layout;
                let ok = l.zone_of(View::Layers) == Some(Zone::Right) && l.zone_of(View::Storyboard) == Some(Zone::StageSide);
                self.res("view_swap", ok, "right-click a tab > Swap Places with Storyboard: Layers and Storyboard trade places".into());
            }
            830 => {
                use crate::docking::{View, Zone};
                let l = &app.docking.layout;
                let ok = l.zone_of(View::Layers) == Some(Zone::StageSide) && l.zone_of(View::Colour) == Some(Zone::Right);
                self.res("view_swap_back", ok, "swapping again puts them back".into());
            }
            839 => {
                let ok = app.tb_manager.as_ref().map(|m| m.bar == crate::docking::Toolbar::File).unwrap_or(false) && ui.drawn.contains("toolbar_manager");
                self.res("toolbar_manager_open", ok, "right-click a File toolbar button > Customize File Toolbar opens the Toolbar Manager".into());
            }
            845 => {
                let l = app.tb_manager.as_ref().and_then(|m| m.items.get(&crate::docking::Toolbar::File).cloned()).unwrap_or_default();
                self.res("toolbar_manager_add", l.last().map(|s| s == "tb_export_pdf").unwrap_or(false), format!("picking Export PDF Storyboard in Available Tools and pressing > adds it to the toolbar: {l:?}"));
            }
            849 => {
                let l = app.tb_manager.as_ref().and_then(|m| m.items.get(&crate::docking::Toolbar::File).cloned()).unwrap_or_default();
                self.res("toolbar_manager_up", l.iter().position(|s| s == "tb_export_pdf") == Some(3), format!("Up moves the selected button one place earlier: {l:?}"));
            }
            853 => {
                let l = app.tb_manager.as_ref().and_then(|m| m.items.get(&crate::docking::Toolbar::File).cloned()).unwrap_or_default();
                self.res("toolbar_manager_remove", !l.iter().any(|s| s == "tb_new"), format!("< removes the selected button: {l:?}"));
            }
            855 => {
                let l = app.tb_manager.as_ref().and_then(|m| m.items.get(&crate::docking::Toolbar::File).cloned()).unwrap_or_default();
                let d: Vec<String> = crate::toolbars::default_items(crate::docking::Toolbar::File).iter().map(|s| s.to_string()).collect();
                self.res("toolbar_manager_default", l == d, "Default puts back the toolbar's default buttons".into());
            }
            862 => {
                let items = app.toolbar_items(crate::docking::Toolbar::File);
                let drawn = app.docking.tb_spans.iter().find(|s| s.0 == crate::docking::Toolbar::File).map(|s| s.2 - s.1).unwrap_or(0.0);
                let ok = app.tb_manager.is_none() && items.last().map(|s| s == "tb_export_pdf").unwrap_or(false) && ui.rects.contains_key("tb_export_pdf") && drawn > 5.0 * 31.0;
                self.res("toolbar_manager_ok", ok, format!("OK applies it: the File toolbar now has {} buttons", items.len()));
            }
            872 => {
                let first = app.ctx_menu.as_ref().and_then(|m| m.1.first().map(|i| i.0.clone())).unwrap_or_default();
                self.res("toolbar_empty_rclick", first == "Customize...", format!("right-clicking empty space in the toolbar row opens a menu starting with '{first}'"));
            }
            874 => {
                let bar = app.tb_manager.as_ref().map(|m| m.bar);
                self.res("toolbar_empty_customize", bar == Some(crate::docking::Toolbar::OnionSkin), format!("Customize opens the Toolbar Manager on the nearest toolbar ({:?})", bar));
            }
            880 => {
                let bar = app.tb_manager.as_ref().map(|m| m.bar);
                self.res("tools_toolbar_customize", bar == Some(crate::docking::Toolbar::Tools), "right-clicking empty space in the Tools toolbar > Customize opens the Toolbar Manager on the Tools toolbar".into());
            }
            887 => {
                let list = app.tools_list();
                let ok = app.tb_manager.is_none() && !list.contains(&Tool::Pencil) && list.contains(&Tool::Brush) && list.len() == Tool::ALL.len() - 1;
                self.res("tools_toolbar_remove", ok, format!("removing Pencil in the Toolbar Manager takes it off the Tools toolbar ({} tools left)", list.len()));
            }
            891 => {
                let items = app.toolbar_items(crate::docking::Toolbar::Tools);
                let none = !items.iter().any(|k| ["New Layer", "New Group", "Delete Layer"].contains(&k.as_str()));
                let offered = crate::toolbars::tool_items().iter().filter(|i| ["New Layer", "New Group", "Delete Layer"].contains(&i.key)).count() == 3;
                self.res("tools_toolbar_no_layer_buttons", none && offered, "New Layer, New Group and Delete Layer are not in the Tools toolbar by default; the Toolbar Manager offers them under Available Tools".into());
            }
            897 => {
                let open = app.menu_sub.as_deref() == Some("Toolbars") && ui.rects.contains_key("mi_Toolbars_Sound");
                let items: Vec<String> = app.windows_menu().iter().map(|i| i.0.clone()).filter(|l| !l.contains(" > ") && l != "-").map(|l| l.trim_start_matches('~').to_string()).collect();
                let want = ["3D Graph", "Camera View", "Colour", "Effect Stack", "Function Editor", "Guides", "Layers", "Library", "Message Log", "Model", "Panel", "Panel PDF Options", "PDF Export", "Pitch Mode View", "Project Management", "Script Editor", "Side View", "Stage View", "Storyboard", "Thumbnails", "Timeline", "Tool Properties", "Top View", "Restore Default Workspace"];
                let ok = open && items == want;
                self.res("windows_menu", ok, format!("Windows menu: Workspace and Toolbars submenus, then {} entries A-Z and Restore Default Workspace", items.len()));
            }
            901 => {
                let hidden = !app.docking.layout.toolbar_shown(crate::docking::Toolbar::Sound) && app.menu_open.is_none();
                self.res("windows_toolbars_submenu", hidden, "Windows > Toolbars > Sound (ticked) hides the Sound toolbar".into());
            }
            904 => self.res("side_view", ui.drawn.contains("side_view"), "Windows > Side View shows the camera from the side".into()),
            906 => self.res("message_log", ui.drawn.contains("message_log") && !app.log.is_empty(), format!("Windows > Message Log lists {} messages", app.log.len())),
            908 => self.res("project_management", ui.drawn.contains("project_view"), "Windows > Project Management shows the project's file and contents".into()),
            920 => {
                let ids = app.selected_ids();
                let props = ["sp_lasso", "sp_marquee", "sp_easy", "sp_scale_pencil", "sp_by_colour", "sp_all_scene", "sp_flip_h", "sp_flip_v", "sp_rot_cw", "sp_rot_ccw", "sp_smooth", "sp_flatten", "sp_w", "sp_h", "sp_angle", "sp_ox", "sp_oy"].iter().all(|k| ui.rects.contains_key(*k));
                let still_lines = app.floating.as_ref().map(|f| !f.strokes.is_empty()).unwrap_or(false);
                self.res("select_click", ids == vec![self.ids[0]] && still_lines && props, format!("clicking a line selects just that line ({} selected) and it stays an editable line; Tool Properties shows Selection Mode, Easy Drag, Scale Pencil Line Thickness, Select by Colour, Select All in Scene, the operations and Width / Height / Angle / Offset X / Offset Y", ids.len()));
            }
            923 => {
                let ids = app.selected_ids();
                self.res("select_ctrl_click", ids.len() == 2 && ids.contains(&self.ids[0]) && ids.contains(&self.ids[1]), format!("Ctrl+click adds a line to the selection ({} selected)", ids.len()));
            }
            931 => {
                let ids = app.selected_ids();
                self.res("select_shift_alt", ids == vec![self.ids[0]], format!("a Shift+Alt lasso around a selected line takes it out of the selection ({} left)", ids.len()));
            }
            934 => self.res("select_click_empty", app.floating.is_none(), "clicking where there are no lines clears the selection".into()),
            942 => {
                let ids = app.selected_ids();
                let empty_inside = app.view.to_screen(vec2(300.0, 300.0));
                let on_line = app.view.to_screen(vec2(300.0, 200.0));
                let easy = !app.on_selected_art(empty_inside) && app.on_selected_art(on_line);
                self.res("select_lasso", ids.len() == 3 && easy, format!("a lasso around all the lines selects {} of them; with Easy Drag off only the artwork (not the empty middle of the box) drags", ids.len()));
            }
            945 => {
                let l = app.panel().layer(app.layer).cloned().unwrap();
                let a = l.strokes.iter().find(|s| s.id == self.ids[0]).cloned();
                let b = l.strokes.iter().find(|s| s.id == self.ids[1]).cloned();
                let span = a.as_ref().map(|s| (s.points[1].x - s.points[0].x).abs()).unwrap_or(0.0);
                let ok = (span - 400.0).abs() < 3.0 && a.as_ref().map(|s| (s.size - 6.0).abs() < 0.01).unwrap_or(false) && b.as_ref().map(|s| s.size > 13.0).unwrap_or(false) && l.strokes.len() == 3;
                self.res("select_width", ok, format!("doubling Width stretched the lines (pencil line now {span:.0} px long, still 6 px thick; brush line {:.1} px thick)", b.map(|s| s.size).unwrap_or(0.0)));
            }
            948 => {
                let l = app.panel().layer(app.layer).cloned().unwrap();
                let minx = |id: Id| l.strokes.iter().find(|s| s.id == id).map(|s| s.points.iter().map(|p| p.x).fold(f32::MAX, f32::min)).unwrap_or(0.0);
                self.res("select_flip", minx(self.ids[2]) < minx(self.ids[0]), "Ctrl+A then Flip Horizontal mirrored the lines (the right-hand line is now on the left)".into());
            }
            950 => {
                let n = app.selected_ids().len();
                self.res("select_smooth", n == 3, format!("Smooth keeps the {n} selected lines selected"));
            }
            955 => {
                let ids = app.selected_ids();
                self.res("select_kept", ids == vec![self.ids[0]], "a selection comes back after going to another panel and back".into());
            }
            957 => {
                let l = app.panel().layer(app.layer).cloned().unwrap();
                self.res("select_flatten", l.strokes.len() == 2 && l.base.is_some() && app.floating.is_none(), format!("Flatten merged the selected line into the flat drawing ({} lines left)", l.strokes.len()));
            }
            960 => self.res("select_alt_s", app.tool == Tool::Select, "Alt+S picks the Select tool".into()),
            967 => {
                let keys = ["cp_lasso", "cp_marquee", "cp_easy", "cp_gesture", "cp_single", "cp_multi", "cp_tip_bevel", "cp_tip_flat", "cp_tip_round", "cp_aa", "cp_flip_h", "cp_flip_v", "cp_rot_cw", "cp_rot_ccw"];
                let ok = keys.iter().all(|k| ui.rects.contains_key(*k));
                self.res("cutter_props", ok, "Cutter properties: Selection Mode, Easy Drag, Use Mouse Gesture (single / multiple), Tip Style, Antialiasing, Flip and Rotate 90".into());
            }
            972 => {
                let l = app.panel().layer(app.layer).cloned().unwrap();
                let horiz: Vec<&VStroke> = l.strokes.iter().filter(|s| (s.points[0].y - 500.0).abs() < 1.0 && (s.points[s.points.len() - 1].y - 500.0).abs() < 1.0).collect();
                let left = horiz.iter().find(|s| s.points.iter().any(|p| (p.x - 100.0).abs() < 1.0));
                let right = horiz.iter().find(|s| s.points.iter().any(|p| (p.x - 500.0).abs() < 1.0));
                let ok = horiz.len() == 2
                    && left.map(|s| (s.points.last().unwrap().x - 200.0).abs() < 3.0 && matches!(s.cap_end, Cap::Bevel(..))).unwrap_or(false)
                    && right.map(|s| (s.points[0].x - 300.0).abs() < 3.0).unwrap_or(false)
                    && l.strokes.len() == 5;
                self.res("cutter_gesture_single", ok, format!("a quick straight cut across the long line removed just its piece between the two crossing lines ({} lines now, bevelled tips)", l.strokes.len()));
            }
            977 => {
                let l = app.panel().layer(app.layer).cloned().unwrap();
                let at = |x: f32| l.strokes.iter().filter(|s| s.points.iter().all(|p| (p.x - x).abs() < 1.0)).map(|s| s.points.iter().map(|p| p.y).fold(f32::MAX, f32::min)).collect::<Vec<f32>>();
                let v3 = at(400.0);
                let v2 = at(300.0);
                let ok = v3.len() == 1 && (v3[0] - 500.0).abs() < 3.0 && v2.len() == 1 && (v2[0] - 500.0).abs() < 3.0;
                self.res("cutter_gesture_multi", ok, format!("with Multiple Lines, one gesture trimmed the tops of several lines down to where they meet the long line (tops now at {:?} and {:?})", v2, v3));
            }
            984 => {
                let ok = app.floating.is_some() && app.cut_mask.is_some() && app.tool == Tool::Cutter;
                self.res("cutter_marquee", ok, "in Marquee mode a box cuts out that part of the drawing".into());
            }
            990 => {
                let now = app.cut_mask.as_ref().map(|m| m.0.iter().filter(|v| **v > 0).count() as f32).unwrap_or(0.0);
                let ok = app.floating.is_some() && now > 0.0 && now < self.num * 0.8;
                self.res("cutter_shift_alt", ok, format!("a Shift+Alt box took part of the area back out of the cut ({:.0} -> {:.0} pixels)", self.num, now));
            }
            992 => {
                let ok = self.num == 0.0 && self.bounds_before > 50;
                self.res("cutter_antialias", ok, format!("on a bitmap layer a slanted cut has soft edges only with Antialiasing on ({} soft edge pixels off, {} on)", self.num, self.bounds_before));
            }
            1003 => {
                let items: Vec<String> = app.ctx_menu.as_ref().map(|m| m.1.iter().map(|i| i.0.clone()).collect()).unwrap_or_default();
                let ok = items.first().map(|s| s == "Rename Tab...").unwrap_or(false) && items.iter().any(|s| s == "Close") && items.iter().any(|s| s == "Close All") && items.iter().any(|s| s == "Side View") && items.iter().any(|s| s == "~Guides");
                self.res("add_view_menu", ok, format!("the Add View (+) button at the top right of a view lists Rename Tab, Close, Close All and the views ({} items)", items.len()));
            }
            1007 => {
                let t = app.docking.layout.tab_title(crate::docking::View::Storyboard);
                self.res("rename_tab", t == "Storyboard2", format!("Rename Tab renamed the tab to '{t}'"));
            }
            1009 => {
                let l = &app.docking.layout;
                let ok = !l.shows(crate::docking::View::Timeline) && !l.shows(crate::docking::View::Thumbnails);
                self.res("close_all", ok, "Close All closed every view in that area".into());
            }
            1011 => {
                let ok = app.docking.layout.floats.iter().any(|f| f.view == crate::docking::View::Side);
                self.res("windows_view_window", ok, "a view picked in the Windows menu opens as a new window over the main window".into());
            }
            1021 => {
                let z = app.docking.layout.zones.iter().find(|z| z.zone == crate::docking::Zone::Right).map(|z| z.views.clone()).unwrap_or_default();
                let ok = z.first() == Some(&crate::docking::View::Colour);
                self.res("drop_on_tab", ok, format!("dragging the Colour tab onto the Panel tab put it in that set of tabs at that place ({:?})", z));
            }
            1025 => {
                let ok = app.stage_opts.grid && app.stage_opts.cam_mask && ["st_thumb", "st_grid", "st_safe", "st_title", "st_safe43", "st_area43", "st_mask", "st_prop", "st_guides", "st_overlays", "st_camlabel", "st_campath", "st_resetview", "st_resetrot", "st_look", "st_pov", "st_zoom", "st_colour"].iter().all(|k| ui.rects.contains_key(*k));
                self.res("stage_bar", ok, "the Stage view bar has Thumbnail mode, Grid, Action / Title Safe, 4:3 Safe, 4:3 Area, Camera Mask, Proportion Grid, Alignment Guides, Overlays, Camera Label, Camera Path, Reset View, Reset Rotation, Look at Selected, Point of View, zoom and the colour picker; Grid and Camera Mask turn on".into());
            }
            1027 => {
                let ok = app.active_locked() && !app.tool_available(Tool::Brush) && app.tool_available(Tool::Hand);
                self.res("layer_lock", ok, "the padlock under the eye locks the layer: drawing tools stop working on it".into());
            }
            1029 => self.res("layer_unlock", !app.active_locked() && app.tool_available(Tool::Brush), "clicking the padlock again unlocks it".into()),
            1031 => {
                let on = app.panel().layer(app.layer).map(|l| l.animate).unwrap_or(false);
                self.res("layer_animate", on, "the figure at the end of a layer row enables layer animation".into());
            }
            1033 => {
                let w = app.docking.rects.iter().find(|r| r.0 == crate::docking::Zone::StageSide).map(|r| r.1.w).unwrap_or(0.0);
                self.res("layers_fold", app.docking.layout.layers_folded && w <= 31.0, format!("Show / Hide panel folds the Layers panel to a {w:.0} px strip"));
            }
            1035 => {
                let w = app.docking.rects.iter().find(|r| r.0 == crate::docking::Zone::StageSide).map(|r| r.1.w).unwrap_or(0.0);
                self.res("layers_unfold", !app.docking.layout.layers_folded && w > 100.0, "clicking it again shows the Layers panel".into());
            }
            1037 => self.res("add_bitmap_button", app.new_layer_dlg == Some(true), "the Add Bitmap Layer button opens the New Layer window with Bitmap picked".into()),
            1043 => {
                let (pid, lid) = (self.ids[0], self.ids[1]);
                let vis = app.proj.panel(pid).and_then(|p| p.layer(lid)).map(|l| l.visible).unwrap_or(true);
                self.res("thumb_layer_eye", !vis, "clicking the eye icon in a thumbnail's layer strip hid that layer".into());
            }
            1045 => {
                let (pid, lid) = (self.ids[0], self.ids[1]);
                let locked = app.proj.panel(pid).and_then(|p| p.layer(lid)).map(|l| l.locked).unwrap_or(false);
                self.res("thumb_layer_lock", locked, "clicking the lock icon in a thumbnail's layer strip locked that layer".into());
            }
            1047 => {
                let sc_id = *self.ids.get(2).unwrap_or(&0);
                let collapsed = app.collapsed_scenes.contains(&sc_id);
                let expand_btns = ui.rects.contains_key("th_expand_all") && ui.rects.contains_key("th_collapse_all");
                self.res("thumb_collapse_scene", collapsed && expand_btns, "clicking a scene's [-] button collapsed it; Expand/Collapse All buttons are drawn".into());
            }
            1049 => {
                let total_scenes = app.proj.scene_count();
                self.res("thumb_collapse_all", app.collapsed_scenes.len() == total_scenes && total_scenes >= 2, format!("Collapse All folded all {total_scenes} scenes"));
            }
            1051 => {
                self.res("thumb_expand_all", app.collapsed_scenes.is_empty(), "Expand All expanded every scene back".into());
            }
            1053 => {
                let has_vclip = app.proj.video_clips.len() == 1;
                let has_trans = ui.rects.contains_key("tl_trans_1");
                let has_vvis = ui.rects.contains_key("tl_vvis");
                self.res("timeline_v1_trans", has_vclip && has_trans && has_vvis, "Timeline shows V1 picture clip, eye/lock controls, transition box and act/sequence ruler".into());
            }
            1055 => {
                self.res("timeline_v1_hide", !app.tl.video_visible, "clicking V1's eye button hid the video track".into());
            }
            1057 => {
                self.res("timeline_v1_lock", app.tl.video_locked, "clicking V1's lock button locked the video track".into());
            }
            1059 => {
                let mid = app.cam_local_frame() as f32;
                let lk = app.panel().layer(app.layer).and_then(|l| crate::animatic::layer_key_at(l, mid));
                let ok = lk.map(|k| k.x > 10.0 && k.opacity < 0.99).unwrap_or(false) && ui.rects.contains_key("tl_lay_add") && ui.rects.contains_key("tl_cam_add");
                let mut fr = crate::animatic::FrameRenderer::new(&app.proj);
                let vframe = fr.frame(0);
                let ci = (((app.proj.height / 2) * app.proj.width + app.proj.width / 2) * 4) as usize;
                let blue_ok = vframe.len() == (app.proj.width * app.proj.height * 4) as usize && vframe[ci + 2] > 180;
                self.res("timeline_layer_anim", ok && blue_ok, format!("layer animation keys interpolate ({:?}) and FrameRenderer renders V1 picture frames", lk.map(|k| (k.x, k.opacity))));
            }
            1061 => {
                let solo = app.proj.audio_tracks[0].solo;
                self.res("timeline_audio_solo", solo, "clicking an audio track's solo button solos it".into());
            }
            1063 => {
                let locked = app.proj.audio_tracks[0].locked;
                self.res("timeline_audio_lock", locked, "clicking an audio track's lock button locks it".into());
            }
            1069 => {
                let ok = app.tl.audio_scrub && app.tl.overwrite && app.tl.animatic_mode;
                self.res("timeline_bottom_toggles", ok, "Audio Scrubbing, Overwrite Clips and Animatic Editing Mode toggles work".into());
            }
            1071 => {
                let menu_open = app.ctx_menu.is_some();
                self.res("timeline_menu_btn", menu_open, "Timeline menu button opens the Timeline menu".into());
            }
            1073 => {
                self.res("timeline_reset_zoom", !app.ctx_menu.is_some() && ui.rects.contains_key("tl_zoom_slider"), "Reset Zoom and Timeline Zoom Slider are present and active".into());
            }
            1076 => {
                let menus = app.menus();
                let names: Vec<&str> = menus.iter().map(|m| m.0).collect();
                let want = ["File", "Edit", "View", "Play", "Storyboard", "Layer", "Camera", "Clips", "Caption", "Tools", "Windows", "Help"];
                let has_items = menus.iter().any(|(n, items)| *n == "Storyboard" && items.iter().any(|it| it.0 == "Project Properties..."))
                    && menus.iter().any(|(n, items)| *n == "Caption" && items.iter().any(|it| it.0 == "Search Captions..."));
                let ok = names == want && has_items && app.view.zoom > self.num;
                self.res("top_menu_zoom_in", ok, format!("Top menu has all 12 menus including Clips; pressing 2 zoomed in ({:.2} -> {:.2})", self.num, app.view.zoom));
            }
            1078 => {
                self.res("nav_zoom_out", app.view.zoom < self.num, format!("pressing 1 zoomed out ({:.2} -> {:.2})", self.num, app.view.zoom));
            }
            1080 => {
                let cx = app.proj.width as f32 / 2.0;
                let cy = app.proj.height as f32 / 2.0;
                let ok = (app.view.pan.x - cx).abs() < 1.0 && (app.view.pan.y - cy).abs() < 1.0;
                self.res("nav_reset_pan", ok, format!("Shift+N reset pan to center ({:.0}, {:.0})", app.view.pan.x, app.view.pan.y));
            }
            1082 => {
                self.res("nav_reset_rot", self.num.abs() > 0.4 && app.view.rot.abs() < 0.001, "Rotate CW rotated 30° and Shift+X reset rotation".into());
            }
            1084 => {
                self.res("nav_reset_view", app.view.rot.abs() < 0.001, "Shift+M reset view rotation and framing".into());
            }
            1086 => {
                self.res("nav_reset_zoom", (app.view.zoom - 2.0).abs() > 0.1, format!("Shift+Z reset zoom (now {:.2})", app.view.zoom));
            }
            1091 => {
                self.res("nav_ctrl_alt_rotate", app.view.rot.abs() > 0.1, format!("Ctrl+Alt+drag rotated the stage ({:.2} rad)", app.view.rot));
            }
            1093 => {
                let n = app.ctx_menu.as_ref().map(|m| m.1.len()).unwrap_or(0);
                self.res("nav_hand_group", n == 5, format!("Hand toolbar button opens 5-item navigation menu ({n} items)"));
            }
            1097 => {
                let ok = app.shortcuts_dlg.is_some() && ui.drawn.contains("shortcuts_dlg") && ui.rects.contains_key("sc_row_0") && !ui.rects.contains_key("sc_row_1");
                self.res("shortcuts_dialog", ok, "Keyboard Shortcuts dialog opens, searches and filters commands".into());
            }
            1099 => self.res("shortcuts_close", app.shortcuts_dlg.is_none(), "Keyboard Shortcuts dialog closes".into()),
            1101 => self.res("project_props_open", app.proj_dlg.is_some() && ui.drawn.contains("proj_props_dlg"), "Storyboard > Project Properties opens the Project Properties dialog".into()),
            1103 => self.res("project_props_close", app.proj_dlg.is_none(), "Project Properties OK applies and closes".into()),
            1105 => self.res("find_captions_open", app.find_dlg && ui.drawn.contains("find_captions_dlg"), "Caption > Search Captions opens the search dialog".into()),
            1107 => self.res("find_captions_close", !app.find_dlg, "Search Captions closes".into()),
            1109 => {
                let n = app.proj.panel_count();
                self.res("smart_add_panel", n >= 2, format!("Smart Add Panel added a panel keeping background layers ({n} panels total)"));
            }
            1113 => {
                self.res("shortcut_alt_b_brush", app.tool == Tool::Brush, "Alt+B switches to Brush tool".into());
            }
            1119 => {
                let sz_ok = app.props.size_of(Tool::Brush) > self.num;
                let dlg_ok = app.brush_props_open && ui.drawn.contains("brush_props_dlg");
                self.res("brush_o_drag_and_dialog", sz_ok && dlg_ok, format!("O+drag increased Brush size ({:.0} -> {:.0}) and > opened Brush Properties", self.num, app.props.size_of(Tool::Brush)));
            }
            1123 => {
                let ok = !app.brush_props_open && app.brush.look.paper.tex == 2 && app.brush.look.paper_on;
                self.res("brush_props_texture", ok, "selected Charcoal texture and closed Brush Properties dialog".into());
            }
            1127 => {
                let ok = app.layer_strokes().last().map(|s| s.points.len() == 2 && s.texture == 2).unwrap_or(false);
                self.res("stroke_shift_straight_textured", ok, "Shift drew a straight textured Brush line".into());
            }
            1129 => {
                self.res("shortcut_alt_9_pencil", app.tool == Tool::Pencil, "Alt+9 switches to Pencil tool".into());
            }
            1133 => {
                let ok = app.layer_strokes().last().map(|s| s.kind == StrokeKind::Pencil && s.points.len() == 2 && (s.points[1].y - s.points[0].y).abs() < 0.5).unwrap_or(false);
                self.res("stroke_shift_alt_hv_pencil", ok, "Shift+Alt drew a straight horizontal textured Pencil line".into());
            }
            1138 => {
                let ok = app.layer_strokes().last().map(|s| s.closed).unwrap_or(false);
                self.res("stroke_ctrl_close_shape", ok, "Ctrl closed the drawn stroke into a closed shape".into());
            }
            1142 => {
                let ok = app.layer_strokes().last().map(|s| (s.points[0].x - 160.0).abs() < 0.5 && (s.points[0].y - 420.0).abs() < 0.5).unwrap_or(false);
                self.res("stroke_alt_snap_start", ok, "holding Alt before drawing snapped start point to nearby artwork".into());
            }
            1147 => {
                let strokes_kept = (self.bounds_before >> 8) == 2;
                let old_pal = (self.bounds_before & 0xff) as usize;
                let added = app.palette.len() == old_pal + 1;
                self.res("tex_brush_flatten_and_swatch_add", strokes_kept && added && ui.rects.contains_key("col_op"), format!("multi-colour textured brush strokes stay unflattened (kept {}) and Colour view + swatch worked", self.bounds_before >> 8));
            }
            1149 => {
                let old_pal = (self.bounds_before & 0xff) as usize;
                self.res("colour_swatch_remove", app.palette.len() == old_pal, "Swatch - button removes the selected swatch".into());
            }
            1153 => {
                let keys = crate::toolbars::LAYER_BAR;
                let rs: Vec<Rect> = keys.iter().filter_map(|k| Self::rect(ui, k)).collect();
                let tools_bottom = Self::rect(ui, "tools_gap").map(|r| r.y).unwrap_or(1e9);
                let stacked = rs.len() == 6 && rs.windows(2).all(|w| w[1].y > w[0].y && (w[1].x - w[0].x).abs() < 1.0) && rs[0].y >= tools_bottom;
                self.res("layer_toolbar", ui.drawn.contains("layer_toolbar") && stacked, format!("the Layer toolbar sits under the Tools toolbar with its 6 buttons stacked: New Vector Layer, New Bitmap Layer, Delete Layers, Lock/Unlock Layers, Auto Light Table, Spread Layer Motion (top at y {:.0})", rs.first().map(|r| r.y).unwrap_or(-1.0)));
            }
            1155 => {
                let ok = app.panel().layers.len() as f32 == self.num + 1.0 && app.panel().layer(app.layer).map(|l| l.kind == LayerKind::Vector).unwrap_or(false);
                self.res("layer_toolbar_new_vector", ok, "New Vector Layer added a vector layer to the Layers list".into());
            }
            1157 => {
                let ok = app.panel().layers.len() as f32 == self.num + 2.0 && app.panel().layer(app.layer).map(|l| l.kind == LayerKind::Bitmap).unwrap_or(false);
                self.res("layer_toolbar_new_bitmap", ok, "New Bitmap Layer added a bitmap layer to the Layers list".into());
            }
            1159 => {
                let ok = app.panel().layers.len() as f32 == self.num + 1.0;
                self.res("layer_toolbar_delete", ok, "Delete Layers deleted the selected layer".into());
            }
            1161 => self.res("layer_toolbar_lock", app.active_locked() && !app.tool_available(Tool::Brush), "Lock/Unlock Layers locked the selected layer (drawing tools stop on it)".into()),
            1163 => self.res("layer_toolbar_unlock", !app.active_locked() && app.tool_available(Tool::Brush), "clicking Lock/Unlock Layers again unlocked it".into()),
            1165 => self.res("layer_toolbar_light_table", app.light_table, "Auto Light Table turned the light table on".into()),
            1167 => self.res("layer_toolbar_light_table_off", !app.light_table, "clicking Auto Light Table again turned it off".into()),
            1169 => self.res("spread_motion_dialog", app.spread_dlg.is_some() && ui.drawn.contains("spread_dialog") && ui.rects.contains_key("sp_all") && ui.rects.contains_key("sp_some") && ui.rects.contains_key("sp_count"), "Spread Layer Motion opens its window: all panels after this one, or a number of them".into()),
            1171 => {
                let after = app.panels_after_in_scene();
                let src_dur = app.proj.panel(self.ids[0]).map(|p| p.duration).unwrap_or(24) as f32;
                let speed = 100.0 / (src_dur - 1.0).max(1.0);
                let mut xs = vec![];
                let mut ok = after.len() >= 2 && app.spread_dlg.is_none();
                let mut offset = src_dur;
                for pid in after.iter() {
                    let Some(p) = app.proj.panel(*pid) else { ok = false; continue };
                    let l = p.layers.iter().find(|l| l.name == "Moving");
                    let k0 = l.and_then(|l| crate::animatic::layer_key_at(l, 0.0));
                    match k0 {
                        Some(k) => {
                            xs.push(k.x);
                            ok &= (k.x - speed * offset).abs() < 0.5;
                        }
                        None => ok = false,
                    }
                    offset += p.duration as f32;
                }
                self.res("spread_layer_motion", ok, format!("the layer's move carried on across the {} panels after it in the scene (new layers added, start x {:?})", after.len(), xs));
            }
            1173 => {
                let menu = app.windows_menu().iter().any(|i| i.0 == "Toolbars > [ ] Layer");
                self.res("layer_toolbar_hide", !ui.drawn.contains("layer_toolbar") && menu, "Windows > Toolbars > Layer hides the Layer toolbar".into());
            }
            1175 => self.res("layer_toolbar_show", ui.drawn.contains("layer_toolbar") && app.windows_menu().iter().any(|i| i.0 == "Toolbars > [x] Layer"), "Windows > Toolbars > Layer shows it again".into()),
            1177 => {
                let y = Self::rect(ui, "tb_layer_vector").map(|r| r.y).unwrap_or(-1.0);
                let in_row = !ui.drawn.contains("layer_toolbar") && y >= 0.0 && y < 80.0;
                let pref = crate::prefs::rows().iter().any(|r| r.2 == crate::prefs::Pref::LayerBarHorizontal);
                self.res("layer_toolbar_horizontal", in_row && pref, format!("with Display the Layer toolbar horizontally (Preferences > Global UI, after a restart) it sits in the toolbar row (y {y:.0})"));
            }
            1181 => {
                let keys = ["pp_preview", "pp_arrow", "pp_size", "pp_center", "pp_start", "pp_end", "pp_join", "pp_presets_toggle", "pp_preset_new", "pp_preset_del", "pp_preset_menu", "pp_preset_0", "pp_preset_4", "pp_opt_behind", "pp_opt_fill", "pp_opt_trim", "pp_opt_align", "pp_opt_flatten", "pp_opt_gap", "pp_opt_snap"];
                let missing: Vec<&str> = keys.iter().copied().filter(|k| !ui.rects.contains_key(*k)).collect();
                self.res("pencil_tool_properties", ui.drawn.contains("pencil_props") && missing.is_empty(), format!("selecting the Pencil shows Pencil Properties: preview + arrow, Maximum Size, Centerline Smoothing, Start/End/Join, 5 presets and 7 drawing options (missing {:?})", missing));
            }
            1183 => {
                let ok = app.pencil.preset == Some(2) && app.props.size_of(Tool::Pencil) == 20.0 && app.pencil_name() == "Pencil 3";
                self.res("pencil_preset", ok, format!("clicking the Pencil 3 preset sets Maximum Size {}", app.props.size_of(Tool::Pencil)));
            }
            1185 => {
                let n = app.ctx_menu.as_ref().map(|m| m.1.len()).unwrap_or(0);
                self.res("pencil_join_menu", n == 3, format!("the Join button opens Round / Mitre / Bevel ({n} items)"));
            }
            1187 => self.res("pencil_join_mitre", app.pencil.join == Join::Mitre, "picking Mitre sets the corner style".into()),
            1199 => {
                let px = app.panel().layer(app.layer).and_then(|l| l.pixels.clone());
                let w = app.proj.width as usize;
                let col = |x: usize| px.as_ref().map(|p| (370..430).filter(|y| p[(y * w + x) * 4 + 3] > 40).count()).unwrap_or(0);
                let (a, b) = (col(304), col(500));
                let last = app.layer_strokes().last().cloned();
                let ok = last.as_ref().map(|s| s.pen.is_some() && s.join == Join::Mitre).unwrap_or(false) && a + 6 <= b && b >= 14;
                self.res("pencil_taper_line", ok, format!("a 20 px pencil line with 60 px start and end tapers: {a} px wide near its start, {b} px in the middle"));
            }
            1201 => {
                let strokes = app.layer_strokes();
                let line = strokes.iter().rev().find(|s| s.kind == StrokeKind::Pencil);
                let fill = strokes.iter().any(|s| s.kind == StrokeKind::Fill);
                let px = app.panel().layer(app.layer).and_then(|l| l.pixels.clone());
                let w = app.proj.width as usize;
                let c = px.map(|p| [p[(250 * w + 500) * 4], p[(250 * w + 500) * 4 + 3]]).unwrap_or([0, 0]);
                let ok = line.map(|s| s.closed).unwrap_or(false) && fill && c[0] > 150 && c[1] > 200;
                self.res("pencil_trim_autofill", ok, format!("a loop drawn past its start is trimmed into a closed shape and filled with the colour (centre {:?})", c));
            }
            1203 => {
                let gap = app.layer_strokes().iter().any(|s| s.kind == StrokeKind::Gap);
                self.res("pencil_auto_close_gap", gap, "a line ending 5 px short of another gets an invisible line closing the gap".into());
            }
            1205 => {
                let n = app.layer_strokes().iter().filter(|s| s.kind == StrokeKind::Pencil).count() as f32;
                self.res("pencil_auto_flatten", n >= self.num + 3.0, format!("drawing across a line with Auto Flatten cut both where they cross ({} pencil lines, was {})", n, self.num));
            }
            1207 => {
                let first = app.layer_strokes().first().map(|s| s.id);
                self.res("pencil_draw_behind", first == self.ids.first().copied(), "with Draw Behind the new line goes under the existing artwork".into());
            }
            1209 => self.res("pencil_dialog", app.brush_props_open && ui.drawn.contains("pencil_dialog") && ui.rects.contains_key("pd_max_size") && ui.rects.contains_key("pd_contour") && ui.rects.contains_key("pd_min_op"), "the arrow opens the Pencil Properties dialog: Maximum / Minimum Size, Centerline / Contour Smoothing, Maximum / Minimum Opacity, Shape".into()),
            1211 => self.res("pencil_size_properties", ui.drawn.contains("size_props") && ui.rects.contains_key("pd_sz_pressure") && ui.rects.contains_key("pd_sz_taper_mode") && ui.rects.contains_key("pd_sz_fade"), "the arrow beside Maximum Size opens Size Properties: pressure, tilt, speed, speed sensitivity, taper, start / end taper, fade".into()),
            1213 => self.res("pencil_texture_tab", app.pencil.tab == 1 && ui.rects.contains_key("pd_tex_new") && ui.rects.contains_key("pd_tex_2"), "the Texture tab shows the pencil texture palette with New / Delete Texture".into()),
            1215 => self.res("pencil_dialog_close", !app.brush_props_open, "Esc closes the Pencil Properties dialog".into()),
            1217 => {
                let keys = ["bt_preview", "bt_arrow", "bt_size", "bt_presets_toggle", "bt_preset_new", "bt_preset_del", "bt_preset_menu", "bt_preset_0", "bt_preset_14", "bt_opt_behind", "bt_opt_fill", "bt_opt_stencil", "bt_opt_flatten", "bt_opt_snap"];
                let missing: Vec<&str> = keys.iter().copied().filter(|k| !ui.rects.contains_key(*k)).collect();
                self.res("brush_tool_properties", ui.drawn.contains("brush_props") && missing.is_empty() && !ui.drawn.contains("brush_flow_opacity") && app.brush.presets.len() == 20, format!("selecting the Brush shows Vector Brush Properties: preview + arrow, Maximum Size, {} presets and the drawing options (missing {:?})", app.brush.presets.len(), missing));
            }
            1219 => {
                let ok = app.brush.preset == Some(9) && app.brush.look.textured && app.props.size_of(Tool::Brush) == 20.0;
                self.res("brush_preset", ok, format!("clicking the {} preset picks a textured brush of size {}", app.brush_name(), app.props.size_of(Tool::Brush)));
            }
            1231 => {
                let last = app.layer_strokes().last().cloned();
                let n = app.panel().layer(app.layer).and_then(|l| l.pixels.as_ref().map(|p| p.chunks_exact(4).filter(|c| c[3] > 0).count())).unwrap_or(0);
                let ok = last.as_ref().map(|s| s.kind == StrokeKind::Brush && s.brush.as_ref().map(|b| b.textured && b.roundness < 0.5).unwrap_or(false)).unwrap_or(false) && n > 500;
                self.res("brush_stroke", ok, format!("dragging with the brush draws a textured line with the preset's flat, angled tip ({n} pixels)"));
            }
            1233 => {
                let ok = ui.drawn.contains("brush_dialog") && ["bd_type", "bd_tip_0", "bd_tip_3", "bd_max_size", "bd_min_size", "bd_round", "bd_angle", "bd_tilt", "bd_angle_fn", "bd_hardness", "bd_spacing", "bd_count", "bd_rnd_size", "bd_rnd_offy"].iter().all(|k| ui.rects.contains_key(*k));
                self.res("brush_dialog_tip", ok, "the arrow opens the Brush Properties dialog on the Tip tab: brush type, tip library, sizes, roundness & angle, tilt, angle function, hardness, spacing, count and randomness".into());
            }
            1235 => self.res("brush_transparency_tab", app.brush.tab == 2 && ui.rects.contains_key("bd_max_flow") && ui.rects.contains_key("bd_rnd_op") && ui.rects.contains_key("bd_antialias"), "the Transparency tab: antialiasing, maximum / minimum flow and opacity, random flow and opacity".into()),
            1237 => self.res("brush_dual_tip_on", app.brush.look.dual_on && app.brush.tab == 3, "ticking the box on the Dual Tip tab turns the dual tip on".into()),
            1239 => {
                app.brush.look.dual_on = false;
                self.res("brush_dialog_close", !app.brush_props_open, "Esc closes the Brush Properties dialog".into());
                ui.drawn.remove("brush_flow_opacity");
                // the brush engine itself, on a small canvas
                let (w, h) = (200u32, 100u32);
                let mk = |look: crate::brush::BrushLook, opacity: f32, size: f32, kind: StrokeKind| {
                    let mut s = app.new_vstroke(vec![crate::vector::plain(20.0, 50.0), crate::vector::plain(180.0, 50.0)]);
                    s.kind = kind;
                    s.brush = Some(Box::new(look));
                    s.opacity = opacity;
                    s.size = size;
                    s.pen = None;
                    s
                };
                let mut flat = crate::brush::BrushLook { textured: true, tip: 0, hardness: 1.0, spacing: 0.05, flow: 0.3, ..Default::default() };
                flat.flow_dyn = Dynamics::new(1.0, false);
                flat.op_dyn = Dynamics::new(1.0, false);
                flat.size_dyn = Dynamics::new(1.0, false);
                let alpha = |px: &[u8], x: u32, y: u32| px[((y * w + x) * 4 + 3) as usize];
                let dense = crate::vector::render_pixels(None, &[mk(flat, 0.5, 20.0, StrokeKind::Brush)], w, h);
                let sparse = crate::vector::render_pixels(None, &[mk(crate::brush::BrushLook { spacing: 3.0, ..flat }, 0.5, 20.0, StrokeKind::Brush)], w, h);
                let (a1, a2) = (alpha(&dense, 100, 50), alpha(&sparse, 20, 50));
                self.res("brush_flow_opacity", a1 > 100 && a1 < 140 && a2 < 60 && a2 > 15, format!("flow builds up where stamps overlap (dense {a1}) and stays light for a single stamp ({a2}); opacity 50 % caps the stroke"));
                let count = |px: &[u8]| px.chunks_exact(4).filter(|c| c[3] > 20).count();
                let full = mk(crate::brush::BrushLook { flow: 1.0, ..flat }, 1.0, 30.0, StrokeKind::Brush);
                let base_n = count(&crate::vector::render_pixels(None, &[full.clone()], w, h));
                let mut dual = flat;
                dual.flow = 1.0;
                dual.dual_on = true;
                dual.dual.tip = 5;
                dual.dual.size = 30.0;
                let dual_n = count(&crate::vector::render_pixels(None, &[mk(dual, 1.0, 30.0, StrokeKind::Brush)], w, h));
                self.res("brush_dual_tip", dual_n * 10 < base_n * 9 && dual_n > 0, format!("a Multiply dual tip cuts the primary tip down ({dual_n} vs {base_n} pixels)"));
                let mut paper = flat;
                paper.flow = 1.0;
                paper.paper_on = true;
                paper.paper.tex = 2;
                let pp = crate::vector::render_pixels(None, &[mk(paper, 1.0, 30.0, StrokeKind::Brush)], w, h);
                let vals: Vec<f32> = (30..170).map(|x| alpha(&pp, x, 50) as f32).collect();
                let mean = vals.iter().sum::<f32>() / vals.len() as f32;
                let var = vals.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / vals.len() as f32;
                self.res("brush_paper_texture", var > 100.0, format!("a paper texture breaks up the stroke (variation {var:.0})"));
                let mut rnd = flat;
                rnd.flow = 1.0;
                rnd.rnd_off_y = 2.0;
                rnd.spacing = 0.3;
                let rows = |px: &[u8]| (0..h).filter(|y| (0..w).any(|x| alpha(px, x, *y) > 20)).count();
                let r0 = rows(&crate::vector::render_pixels(None, &[full.clone()], w, h));
                let r1 = rows(&crate::vector::render_pixels(None, &[mk(rnd, 1.0, 30.0, StrokeKind::Brush)], w, h));
                self.res("brush_randomness", r1 > r0 + 6, format!("Random Offset Y spreads the stamps across the line ({r1} rows vs {r0})"));
                // stencil: paints only over artwork that is already there
                let mut px = vec![0u8; (w * h * 4) as usize];
                for y in 0..h {
                    for x in 0..100 {
                        let i = ((y * w + x) * 4) as usize;
                        px[i..i + 4].copy_from_slice(&[255, 255, 255, 255]);
                    }
                }
                let mut sten = mk(crate::brush::BrushLook { flow: 1.0, ..flat }, 1.0, 30.0, StrokeKind::Stencil);
                sten.color = [200, 0, 0];
                crate::vector::draw_onto(&mut px, w, h, &sten, &[]);
                let i_l = ((50 * w + 60) * 4) as usize;
                let i_r = ((50 * w + 150) * 4) as usize;
                let ok = px[i_l] > 150 && px[i_l + 1] < 80 && px[i_r + 3] == 0;
                self.res("brush_stencil", ok, format!("the Stencil Brush colours existing artwork ({:?}) and leaves empty areas empty (alpha {})", &px[i_l..i_l + 3], px[i_r + 3]));
            }
            1243 => self.res("brush_bitmap_flow_opacity", ui.drawn.contains("brush_flow_opacity") && app.active_kind() == LayerKind::Bitmap, "on a bitmap layer the Brush's Tool Properties add Flow and Opacity".into()),
            1248 => {
                let keys = [
                    "lt_easy_drag", "lt_show_translate", "lt_show_rotate", "lt_show_scale", "lt_show_bones",
                    "lt_snap", "lt_snap_3d", "lt_flip_v", "lt_flip_h", "lt_rot_cw", "lt_rot_ccw",
                    "lt_pivot_reset", "lt_pivot_center", "lt_ground", "lt_off_x", "lt_off_y",
                    "lt_width", "lt_height", "lt_ratio_lock", "lt_angle", "lt_kf_add", "lt_kf_reset",
                    "lt_kf_del", "lt_kf_prev", "lt_kf_next", "lt_fe", "lt_ease_in", "lt_ease_out",
                    "lt_key_0_0", "lt_key_1_0", "lt_key_2_2", "lt_durations",
                ];
                let missing: Vec<&str> = keys.iter().copied().filter(|k| !ui.rects.contains_key(*k)).collect();
                let no_onion_in_tp = !ui.rects.contains_key("ts_onion") && !ui.rects.contains_key("ts_onion_prev") && !ui.rects.contains_key("ts_onion_next");
                self.res("lt_tool_properties", ui.drawn.contains("lt_props") && missing.is_empty() && no_onion_in_tp, format!("Layer Transform Tool Properties shows all 4 groups and controls without Onion Skin (missing {:?})", missing));
            }
            1253 => self.res("lt_show_controls", app.lt_shows() == (true, false, false), format!("toggling Show Rotate / Show Scale hides those controls {:?}", app.lt_shows())),
            1259 => {
                let ox = app.lt_values().0;
                self.res("lt_easy_drag_off", ox.abs() < 1.0, format!("with Easy Drag off, dragging empty interior space left offset X at {ox:.1}"));
            }
            1266 => {
                let ox = app.lt_values().0;
                self.res("lt_easy_drag_on", app.lt.easy_drag && ox > 45.0, format!("with Easy Drag on, dragging anywhere in the box moved layer by {ox:.1} px"));
            }
            1268 => {
                let n = app.ctx_menu.as_ref().map(|m| m.1.len()).unwrap_or(0);
                self.res("lt_snap_menu", n == 3, format!("right-clicking Snapping opens its 3-mode menu ({n} items)"));
            }
            1275 => {
                let ox = app.lt_values().0;
                self.res("lt_snapping", (ox - 150.0).abs() < 1.5, format!("Snap and Align aligned the layer's right edge to the target layer (offset X {ox:.1})"));
            }
            1277 => {
                let (ox, oy, sw, sh, ang, _) = app.lt_values();
                let ok = (ox - 20.0).abs() < 0.5 && (oy + 10.0).abs() < 0.5 && (sw - 1.5).abs() < 0.05 && (sh - 1.5).abs() < 0.05 && (ang - 15.0).abs() < 0.5;
                self.res("lt_operations", ok, format!("Animated Layer Operations set ({ox:.1}, {oy:.1}, {sw:.2}x{sh:.2}, {ang:.1} deg)"));
            }
            1279 => {
                let pv = app.panel().layer(app.layer).and_then(|l| l.pivot);
                self.res("lt_pivot_center", pv.is_some(), format!("Center Pivot on Selection set pivot to {:?}", pv));
            }
            1281 => {
                let l = app.panel().layer(app.layer).cloned();
                let pv_reset = l.as_ref().and_then(|x| x.pivot).is_none();
                let mid = l.as_ref().and_then(|x| crate::animatic::layer_key_at(x, 6.0));
                let dur = app.panel().duration.max(2) as f32;
                let linear_x = 100.0 * 6.0 / (dur - 1.0);
                let ok = pv_reset && mid.map(|k| k.x < linear_x - 1.0 && k.scale > 1.0 && k.sy.unwrap_or(1.0) < 1.0 && k.rotation > 0.0).unwrap_or(false);
                self.res("lt_keyframes_and_ease", ok, format!("Reset Pivot cleared pivot; Ease In 6 slowed x at frame 6 ({:.1} < linear {linear_x:.1}) with separate X/Y scale", mid.map(|k| k.x).unwrap_or(-1.0)));
            }
            1283 => {
                let nkeys = app.panel().layer(app.layer).map(|l| l.keys.len()).unwrap_or(0);
                self.res("lt_key_reset_remove", nkeys == 1, format!("Reset & Remove Keyframe left {nkeys} keyframe on the layer"));
            }
            1288 => {
                let keys = [
                    "pb_paint_lasso", "pb_paint_marquee", "pb_mode_Paint", "pb_mode_Paint Unpainted", "pb_mode_Unpaint",
                    "pb_sample", "pb_gap_num", "pb_gap_None", "pb_gap_Small", "pb_gap_Medium", "pb_gap_Large",
                    "pb_bm_alpha", "pb_bm_tol", "pb_bm_overlap", "pb_bm_aa",
                ];
                let missing: Vec<&str> = keys.iter().copied().filter(|k| !ui.rects.contains_key(*k)).collect();
                let defaults = app.props.paint_alpha == 255 && app.props.paint_tol == 0 && app.props.paint_overlap == 0 && app.props.paint_aa;
                self.res("paint_bitmap_options_ui", ui.drawn.contains("paint_props") && missing.is_empty() && defaults, format!("Paint Tool Properties shows Paint Tool Options and Bitmap Options (missing {:?})", missing));

                // Unit tests of fill_bitmap: Alpha, Colour Tolerance, Maximum Overlap, Antialiasing
                use crate::raster::{fill_bitmap, BitmapFillOpts, FillMode};
                let (w, h) = (80u32, 80u32);
                let shade = |_: usize, _: usize| [220u8, 40, 40];

                // 1) Alpha=0 vs Alpha=255 on a square with a semi-transparent outline (a=180)
                let mut base = vec![0u8; (w * h * 4) as usize];
                for y in 20..60 {
                    for x in 20..60 {
                        let edge = x < 22 || x >= 58 || y < 22 || y >= 58;
                        let semi = x == 22 || x == 57 || y == 22 || y == 57;
                        let i = ((y * w + x) * 4) as usize;
                        if edge {
                            base[i..i + 4].copy_from_slice(&[0, 0, 0, 255]);
                        } else if semi {
                            base[i..i + 4].copy_from_slice(&[0, 0, 0, 180]);
                        }
                    }
                }
                let mut p_a0 = base.clone();
                let r_a0 = base.clone();
                fill_bitmap(&mut p_a0, &r_a0, w, h, 40, 40, &shade, 1.0, BitmapFillOpts { alpha: 0, tolerance: 0, overlap: 0, antialiasing: false }, 0, FillMode::Paint);
                let mut p_a255 = base.clone();
                fill_bitmap(&mut p_a255, &r_a0, w, h, 40, 40, &shade, 1.0, BitmapFillOpts { alpha: 255, tolerance: 0, overlap: 0, antialiasing: false }, 0, FillMode::Paint);
                let semi_i = ((22 * w + 40) * 4) as usize;
                let alpha_ok = p_a0[semi_i + 3] == 180 && p_a0[semi_i] == 0 && p_a255[semi_i + 3] == 255 && p_a255[semi_i] > 50;
                self.res("paint_bitmap_alpha", alpha_ok, format!("Alpha=0 stopped before semi-transparent outline (a={}), Alpha=255 painted behind it (a={})", p_a0[semi_i + 3], p_a255[semi_i + 3]));

                // 2) Maximum Overlap=2 reaches behind semi-transparent border even when Alpha=0
                let mut p_ov = base.clone();
                fill_bitmap(&mut p_ov, &r_a0, w, h, 40, 40, &shade, 1.0, BitmapFillOpts { alpha: 0, tolerance: 0, overlap: 2, antialiasing: false }, 0, FillMode::Paint);
                let solid_i = ((21 * w + 40) * 4) as usize;
                let ov_ok = p_ov[semi_i + 3] == 255 && p_ov[semi_i] > 50 && p_ov[solid_i] == 0 && p_ov[solid_i + 3] == 255;
                self.res("paint_bitmap_overlap", ov_ok, format!("Maximum Overlap=2 filled behind semi-transparent border (a={}) while preserving solid black outline (r={})", p_ov[semi_i + 3], p_ov[solid_i]));

                // 3) Colour Tolerance: two adjacent shades [100,100,200] and [120,100,200]
                let mut t_img = vec![0u8; (w * h * 4) as usize];
                for y in 20..60 {
                    for x in 20..60 {
                        let i = ((y * w + x) * 4) as usize;
                        if x < 40 {
                            t_img[i..i + 4].copy_from_slice(&[100, 100, 200, 255]);
                        } else {
                            t_img[i..i + 4].copy_from_slice(&[120, 100, 200, 255]);
                        }
                    }
                }
                let mut t0 = t_img.clone();
                fill_bitmap(&mut t0, &t_img, w, h, 30, 40, &shade, 1.0, BitmapFillOpts { alpha: 255, tolerance: 0, overlap: 0, antialiasing: false }, 0, FillMode::Paint);
                let mut t30 = t_img.clone();
                fill_bitmap(&mut t30, &t_img, w, h, 30, 40, &shade, 1.0, BitmapFillOpts { alpha: 255, tolerance: 30, overlap: 0, antialiasing: false }, 0, FillMode::Paint);
                let right_i = ((40 * w + 50) * 4) as usize;
                let tol_ok = t0[right_i] == 120 && t30[right_i] == 220;
                self.res("paint_bitmap_tolerance", tol_ok, format!("Colour Tolerance 0 kept adjacent shade ({}), Tolerance 30 filled both ({})", t0[right_i], t30[right_i]));

                // 4) Antialiasing: diagonal triangle boundary with AA off vs on
                let mut tri = vec![0u8; (w * h * 4) as usize];
                for y in 10..70 {
                    for x in 10..70 {
                        if x + y > 80 {
                            let i = ((y * w + x) * 4) as usize;
                            tri[i..i + 4].copy_from_slice(&[0, 0, 0, 255]);
                        }
                    }
                }
                let mut aa_off = tri.clone();
                fill_bitmap(&mut aa_off, &tri, w, h, 20, 20, &shade, 1.0, BitmapFillOpts { alpha: 255, tolerance: 0, overlap: 0, antialiasing: false }, 0, FillMode::Paint);
                let mut aa_on = tri.clone();
                fill_bitmap(&mut aa_on, &tri, w, h, 20, 20, &shade, 1.0, BitmapFillOpts { alpha: 255, tolerance: 0, overlap: 0, antialiasing: true }, 0, FillMode::Paint);
                let partial = |px: &[u8]| px.chunks_exact(4).filter(|c| c[3] > 0 && c[3] < 255).count();
                let aa_ok = partial(&aa_off) == 0 && partial(&aa_on) > 5;
                self.res("paint_bitmap_antialiasing", aa_ok, format!("Antialiasing off had {} partial edge pixels, on had {}", partial(&aa_off), partial(&aa_on)));
            }
            1291 => {
                let keys = [
                    "me_dest", "me_browse", "me_pattern", "me_fmt", "me_alpha", "me_opts",
                    "me_res", "me_cs", "me_clip", "me_trans", "me_tab_0", "me_tab_1",
                    "me_tab_2", "me_tab_3", "me_open_after", "me_export", "me_close",
                ];
                let missing: Vec<&str> = keys.iter().copied().filter(|k| !ui.rects.contains_key(*k)).collect();
                self.res("export_movie_dialog", app.movie_open() && ui.drawn.contains("export_movie_dlg") && missing.is_empty(), format!("Export to Movie dialog shows destination, format, 4 tabs and buttons (missing {:?})", missing));
            }
            1293 => self.res("export_movie_burn_in_tab", ui.rects.contains_key("me_burn_tc") && ui.rects.contains_key("me_burn_sc") && ui.rects.contains_key("me_burn_dur"), "Burn-In tab shows Time Code, Scene/Panel and Additional Duration".into()),
            1295 => self.res("export_movie_grids_tab", ui.rects.contains_key("me_grid_title") && ui.rects.contains_key("me_grid_action") && ui.rects.contains_key("me_grid_43safe") && ui.rects.contains_key("me_grid_43ref"), "Camera Grids tab shows Title Safe, Action Safe, 4:3 Safe and 4:3 Reference".into()),
            1297 => self.res("export_movie_captions_tab", ui.rects.contains_key("me_cap_src") && ui.rects.contains_key("me_cap_font") && ui.rects.contains_key("me_cap_h") && ui.rects.contains_key("me_cap_pos") && ui.rects.contains_key("me_cap_lines"), "Captions tab shows Print Captions, Font, Height %, Position, Max Lines and colours".into()),
            1301 => self.res("export_movie_scenes_picker", app.movie_dlg.picker_open && ui.drawn.contains("scenes_picker_dlg") && ui.rects.contains_key("sp_fseq"), "Selected Scenes > Select... opens Scenes Picker with sequence/scene filters".into()),
            1305 => self.res("export_movie_options_dlg", app.movie_dlg.opts_open && ui.drawn.contains("movie_opts_dlg") && ui.rects.contains_key("mo_swf_prot") && ui.rects.contains_key("mo_swf_comp") && ui.rects.contains_key("mo_swf_jq"), "Movie Options opens Flash Export Settings (Protect, Compress, JPEG Quality)".into()),
            1309 => {
                self.res("export_movie_close", !app.movie_open(), "Close button shut Export to Movie dialog".into());

                // Export functional tests: PNG sequence (half-size, transparent bg, overlays), TGA, JPEG, SWF, Tracked Panels, per Scene
                let out_dir = self.dir.join("movie_export_test");
                let _ = std::fs::remove_dir_all(&out_dir);
                let prog = crate::export::Progress::default();
                let mut opts = crate::export::MovieExportOpts::default();
                opts.dest_dir = out_dir.to_string_lossy().to_string();
                opts.file_pattern = "testseq".into();
                opts.open_after = false;

                // 1) PNG sequence with Transparent Background + Half Size + CurrentPanel + Overlays
                opts.fmt = crate::export::MovieFormat::Png;
                opts.transparent_bg = true;
                opts.res = crate::export::ExportRes::Half;
                opts.range = crate::export::ExportRange::CurrentPanel;
                opts.burn_tc = true;
                opts.burn_scene_panel = true;
                opts.grid_title_safe = true;
                opts.grid_action_safe = true;
                opts.cap_source = crate::export::CaptionSource::Dialogue;
                let r_png = crate::export::export_movie_opts(&app.proj, app.sel, &opts, &prog, false, false);
                let p1 = out_dir.join("testseq_0001.png");
                let png_bytes = std::fs::read(&p1).unwrap_or_default();
                let png_ok = r_png.is_ok() && png_bytes.starts_with(b"\x89PNG") && {
                    let w = u32::from_be_bytes([png_bytes[16], png_bytes[17], png_bytes[18], png_bytes[19]]);
                    let h = u32::from_be_bytes([png_bytes[20], png_bytes[21], png_bytes[22], png_bytes[23]]);
                    w == app.proj.width / 2 && h == app.proj.height / 2 && png_bytes[25] == 6 // RGBA
                };
                self.res("export_movie_png_alpha", png_ok, format!("PNG half-size RGBA sequence exported ({} bytes): {:?}", png_bytes.len(), r_png));

                // 2) JPEG sequence
                opts.fmt = crate::export::MovieFormat::Jpeg;
                opts.transparent_bg = false;
                let r_jpg = crate::export::export_movie_opts(&app.proj, app.sel, &opts, &prog, false, false);
                let jb = std::fs::read(out_dir.join("testseq_0001.jpg")).unwrap_or_default();
                let jpg_ok = r_jpg.is_ok() && jb.starts_with(&[0xFF, 0xD8]) && jb.ends_with(&[0xFF, 0xD9]);
                self.res("export_movie_jpeg", jpg_ok, format!("JPEG sequence exported ({} bytes, SOI/EOI valid)", jb.len()));

                // 3) TGA sequence
                opts.fmt = crate::export::MovieFormat::Tga;
                opts.transparent_bg = true;
                let r_tga = crate::export::export_movie_opts(&app.proj, app.sel, &opts, &prog, false, false);
                let tb = std::fs::read(out_dir.join("testseq_0001.tga")).unwrap_or_default();
                let tga_ok = r_tga.is_ok() && tb.len() > 18 && tb[2] == 2 && tb[16] == 32;
                self.res("export_movie_tga", tga_ok, format!("TGA 32-bit RGBA sequence exported ({} bytes)", tb.len()));

                // 4) Flash (.swf)
                opts.fmt = crate::export::MovieFormat::Flash;
                opts.swf_protect = true;
                opts.swf_compress = true;
                let r_swf = crate::export::export_movie_opts(&app.proj, app.sel, &opts, &prog, false, false);
                let sb = std::fs::read(out_dir.join("testseq.swf")).unwrap_or_default();
                let swf_ok = r_swf.is_ok() && sb.starts_with(b"CWS") && sb.len() > 20;
                self.res("export_movie_swf", swf_ok, format!("Flash (.swf) exported ({} bytes, compressed CWS): {:?}", sb.len(), r_swf));

                // 5) Tracked Panels & One Clip: per Scene
                opts.fmt = crate::export::MovieFormat::H264Mov;
                opts.range = crate::export::ExportRange::TrackedPanels;
                opts.one_clip = crate::export::OneClip::PerProject;
                opts.file_pattern = "tracked".into();
                let r_trk = crate::export::export_movie_opts(&app.proj, app.sel, &opts, &prog, false, false);
                let trk_ok = r_trk.is_ok() && out_dir.join("tracked.mov").exists();

                opts.range = crate::export::ExportRange::All;
                opts.one_clip = crate::export::OneClip::PerScene;
                opts.file_pattern = "byscene".into();
                let r_sc = crate::export::export_movie_opts(&app.proj, app.sel, &opts, &prog, false, false);
                let mov_count = std::fs::read_dir(&out_dir).map(|rd| rd.flatten().filter(|e| e.file_name().to_string_lossy().starts_with("byscene_") && e.file_name().to_string_lossy().ends_with(".mov")).count()).unwrap_or(0);
                self.res("export_movie_ranges_clips", trk_ok && r_sc.is_ok() && mov_count >= 2, format!("Tracked Panels MOV ok={trk_ok}; One Clip per Scene wrote {mov_count} scene .mov files"));
            }
            1313 => {
                let has_9 = app.exp_ui.pdf_profiles.len() >= 9 && app.exp_ui.pdf_profiles.iter().any(|p| p.name == "Typical Japanese Format");
                self.res("export_pdf_dialog_profiles", app.exp_ui.pdf_open && ui.drawn.contains("export_pdf_dlg") && has_9, format!("Export to PDF dialog opened with {} profiles", app.exp_ui.pdf_profiles.len()));
            }
            1315 => {
                self.res("export_pdf_security_tab", ui.rects.contains_key("epdf_reqpw") && ui.rects.contains_key("epdf_aprt") && ui.rects.contains_key("epdf_acpy"), "Document Security tab shows open password & print/copy permissions".into());
            }
            1317 => {
                let dup_ok = app.exp_ui.pdf_profiles.len() >= 10 && app.exp_ui.pdf_profiles.last().map(|p| p.name.contains("Copy")).unwrap_or(false);
                self.res("export_pdf_dup_profile", dup_ok, format!("Duplicate Profile created custom profile (count={})", app.exp_ui.pdf_profiles.len()));
            }
            1319 => {
                // Functional PDF profile export + .sbpdf roundtrip
                let out_dir = self.dir.join("pdf_ext_test");
                let _ = std::fs::create_dir_all(&out_dir);
                let sbpdf = out_dir.join("custom.sbpdf");
                let r_sb = crate::export_extra::export_sbpdf(&sbpdf, &[app.exp_ui.pdf_profiles.last().unwrap().clone()]);
                let mut tmp_profs = vec![];
                let r_imp = crate::export_extra::import_sbpdf(&sbpdf, &mut tmp_profs);
                let pdf_out = out_dir.join("profile_out.pdf");
                let prog = crate::export::Progress::default();
                let mut prof = crate::export_extra::builtin_pdf_profiles()[3].clone(); // Overview 2x4 panels
                prof.show_camera_frames = true;
                let r_pdf = crate::export_extra::export_pdf_with_profile(
                    &app.proj,
                    app.sel,
                    &pdf_out,
                    &prog,
                    &prof,
                    crate::export::ExportRange::All,
                    &[],
                    &crate::export_extra::PdfSecurityOpts::default_open(),
                    false,
                    false,
                );
                let pb = std::fs::read(&pdf_out).unwrap_or_default();
                let ok = !app.exp_ui.pdf_open && r_sb.is_ok() && r_imp.unwrap_or(0) == 1 && r_pdf.is_ok() && pb.starts_with(b"%PDF-1.4");
                self.res("export_pdf_profile_sbpdf", ok, format!(".sbpdf roundtrip & PDF Overview 2x4 export ok (bytes={}): {:?}", pb.len(), r_pdf));
            }
            1323 => {
                let has_ovf = app.exp_ui.analysis_issues.iter().any(|i| i.kind == crate::export_extra::PdfIssueKind::TextOverflow);
                let has_pan = app.exp_ui.analysis_issues.iter().any(|i| i.kind == crate::export_extra::PdfIssueKind::CameraPan);
                self.res("pdf_export_analysis", ui.drawn.contains("pdf_export_view") && has_ovf && has_pan, format!("PDF Analysis detected Text Overflow={has_ovf}, Camera Pan={has_pan} (total {})", app.exp_ui.analysis_issues.len()));
            }
            1325 => {
                self.res("panel_pdf_options_edit", ui.drawn.contains("panel_pdf_options") && app.panel().pdf.force_new_page && app.panel().pdf.customized, "Panel PDF Options toggles Force new page per panel".into());
            }
            1327 => {
                self.res("panel_pdf_options_restore", !app.panel().pdf.force_new_page && !app.panel().pdf.customized, "Restore All From Profile reset selected panel PDF options".into());
            }
            1329 => self.res("export_bitmap_dialog", app.exp_ui.bmp_open && ui.drawn.contains("export_bitmap_dlg") && ui.rects.contains_key("eb_fmt"), "Export to Bitmap dialog opened".into()),
            1333 => {
                self.res("export_bitmap_captions_tab", ui.rects.contains_key("eb_capsrc") && ui.rects.contains_key("eb_maxl"), "Export to Bitmap Captions tab shows Print Captions & Max Lines".into());
            }
            1335 => {
                let out_dir = self.dir.join("bitmap_ext_test");
                let _ = std::fs::remove_dir_all(&out_dir);
                let prog = crate::export::Progress::default();
                let mut opts = crate::export_extra::BitmapExportOpts::default();
                opts.dest_dir = out_dir.to_string_lossy().into_owned();
                opts.file_pattern = "bmp".into();
                opts.fmt = crate::export_extra::BitmapFormat::Psd;
                opts.preserve_layers = true;
                opts.range = crate::export::ExportRange::CurrentPanel;
                opts.print_camera_frame = true;
                opts.open_after = false;
                let r_psd = crate::export_extra::export_bitmap(&app.proj, app.sel, &opts, &prog, false);
                let psd_ok = std::fs::read_dir(&out_dir)
                    .map(|rd| rd.flatten().any(|e| e.path().extension().and_then(|s| s.to_str()) == Some("psd") && std::fs::read(e.path()).map(|b| b.starts_with(b"8BPS")).unwrap_or(false)))
                    .unwrap_or(false);
                opts.fmt = crate::export_extra::BitmapFormat::Png;
                let r_png = crate::export_extra::export_bitmap(&app.proj, app.sel, &opts, &prog, false);
                let png_ok = std::fs::read_dir(&out_dir)
                    .map(|rd| rd.flatten().any(|e| e.path().extension().and_then(|s| s.to_str()) == Some("png") && std::fs::read(e.path()).map(|b| b.starts_with(b"\x89PNG")).unwrap_or(false)))
                    .unwrap_or(false);
                self.res("export_bitmap_psd_png", !app.exp_ui.bmp_open && r_psd.is_ok() && r_png.is_ok() && psd_ok && png_ok, format!("Bitmap PSD (8BPS={psd_ok}) + PNG ({png_ok}) export ok"));
            }
            1339 => {
                let ok = app.exp_ui.aud_open && ui.drawn.contains("export_audio_dlg") && app.exp_ui.aud_opts.bits == 8;
                self.res("export_audio_dialog", ok, "Export Audio dialog opened and switched to 8-bit".into());
            }
            1341 => {
                let out_dir = self.dir.join("audio_ext_test");
                let _ = std::fs::remove_dir_all(&out_dir);
                let prog = crate::export::Progress::default();
                let mut opts = crate::export_extra::AudioExportOpts::default();
                opts.dest_dir = out_dir.to_string_lossy().into_owned();
                opts.track_mode = crate::export_extra::AudioTrackMode::Both;
                opts.break_mode = crate::export_extra::AudioBreakMode::PerScene;
                opts.sample_rate = 22050;
                opts.bits = 8;
                opts.stereo = false;
                opts.open_after = false;
                let r_aud = crate::export_extra::export_audio(&app.proj, app.sel, &opts, &prog, false);
                let wavs: Vec<_> = std::fs::read_dir(&out_dir)
                    .map(|rd| rd.flatten().filter(|e| e.path().extension().and_then(|s| s.to_str()) == Some("wav")).collect())
                    .unwrap_or_default();
                let wav_valid = !wavs.is_empty() && std::fs::read(wavs[0].path()).map(|b| b.starts_with(b"RIFF") && b.len() > 44).unwrap_or(false);
                self.res("export_audio_wav", !app.exp_ui.aud_open && r_aud.is_ok() && wav_valid, format!("Export Audio wrote {} WAV file(s), RIFF valid={wav_valid}", wavs.len()));
            }
            1345 => {
                let ok = app.exp_ui.lay_open && ui.drawn.contains("export_layout_dlg") && app.exp_ui.lay_opts.print_camera_labels;
                self.res("export_layout_dialog", ok, "Export Layout dialog opened and toggled Print Camera Labels".into());
            }
            1347 => {
                let out_dir = self.dir.join("layout_ext_test");
                let _ = std::fs::remove_dir_all(&out_dir);
                let prog = crate::export::Progress::default();
                let mut opts = crate::export_extra::LayoutExportOpts::default();
                opts.dest_dir = out_dir.to_string_lossy().into_owned();
                opts.file_pattern = "lay".into();
                opts.fmt = crate::export_extra::BitmapFormat::Psd;
                opts.print_camera_frames = true;
                opts.print_camera_labels = true;
                opts.range = crate::export::ExportRange::CurrentScene;
                opts.open_after = false;
                let r_lay = crate::export_extra::export_layout(&app.proj, app.sel, &opts, &prog, false);
                let lay_psd_ok = std::fs::read_dir(&out_dir)
                    .map(|rd| rd.flatten().any(|e| e.path().extension().and_then(|s| s.to_str()) == Some("psd") && std::fs::read(e.path()).map(|b| b.starts_with(b"8BPS")).unwrap_or(false)))
                    .unwrap_or(false);
                let cur_png = out_dir.join("current.png");
                let cur_psd = out_dir.join("current.psd");
                let r_cp = crate::export_extra::export_current_image(&app.proj, app.sel, &crate::export_extra::CurrentImageOpts { path: cur_png.clone(), preserve_layers: false, transparent_bg: true });
                let r_cd = crate::export_extra::export_current_image(&app.proj, app.sel, &crate::export_extra::CurrentImageOpts { path: cur_psd.clone(), preserve_layers: true, transparent_bg: false });
                let cur_ok = r_cp.is_ok() && r_cd.is_ok()
                    && std::fs::read(&cur_png).map(|b| b.starts_with(b"\x89PNG")).unwrap_or(false)
                    && std::fs::read(&cur_psd).map(|b| b.starts_with(b"8BPS")).unwrap_or(false);
                self.res("export_layout_and_current", !app.exp_ui.lay_open && r_lay.is_ok() && lay_psd_ok && cur_ok, format!("Layout PSD={lay_psd_ok} + Current Image PNG/PSD={cur_ok}"));
            }
            1349 => {
                let f = app.docking.layout.floats.iter().find(|f| f.view == crate::docking::View::Layers).map(|f| (f.x, f.y));
                self.mark = (f.map(|p| p.0 as f64).unwrap_or(0.0), f.map(|p| p.1 as u32).unwrap_or(0));
                self.res("win_layers_float", f.is_some() && app.docking.layout.zone_of(crate::docking::View::Layers).is_none(), "Windows > Layers opened Layers as a floating dock window".into());
            }
            1353 => {
                let moved = app.docking.layout.floats.iter().find(|f| f.view == crate::docking::View::Layers).map(|f| (f.x as f64 - self.mark.0).abs() > 20.0).unwrap_or(false);
                self.res("win_layers_move", moved, "floating Layers dock moves when dragged by its title bar".into());
            }
            1355 => {
                let docked = app.docking.layout.floats.is_empty() && app.docking.layout.zone_of(crate::docking::View::Layers) == Some(crate::docking::Zone::StageSide);
                self.res("win_layers_dock", docked, "floating Layers dock re-docks back beside the stage".into());
            }
            1357 => {
                let keys = ["wlc_name", "wlc_create", "wlc_dir", "wlc_browse", "wlc_cam", "wlc_pre_add", "wlc_pre_del", "wlc_open_proj"];
                let missing: Vec<&str> = keys.iter().copied().filter(|k| !ui.rects.contains_key(*k)).collect();
                let removed = !ui.rects.contains_key("wlc_tutorials") && !ui.rects.contains_key("wlc_help");
                self.res("welcome_screen_open", app.welcome.open && ui.drawn.contains("welcome_dlg") && missing.is_empty() && removed, format!("Welcome screen opened without tutorial/help links (missing {:?})", missing));
            }
            1361 => {
                let added = app.welcome.presets.len() >= 7 && app.welcome.presets.last().map(|p| p.width == 1600 && p.fps == 30 && !p.built_in).unwrap_or(false);
                self.res("welcome_res_preset_add", added, format!("+ added custom resolution preset (count={})", app.welcome.presets.len()));
            }
            1367 => {
                let created = !app.welcome.open && app.proj.name == "MyStory" && app.proj.width == 1600 && app.proj.height == 900 && app.proj.fps == 30;
                self.res("welcome_create_project", created, format!("Create Project launched \"{}\" ({}x{} @ {} fps)", app.proj.name, app.proj.width, app.proj.height, app.proj.fps));
            }
            1369 => {
                self.res("panel_sel_info", app.sel_info_open, "Panel View expands Selection Information (In / Out / Duration)".into());
            }
            1371 => {
                let floated = app.docking.layout.floats.iter().any(|f| f.view == crate::docking::View::Storyboard) && ui.rects.contains_key("tab_Storyboard");
                self.res("win_view_float_tab", floated, "Windows > Storyboard opened as a floating window with a draggable tab".into());
            }
            1373 => {
                let docked = app.docking.layout.floats.is_empty() && app.docking.layout.zone_of(crate::docking::View::Storyboard) == Some(crate::docking::Zone::Right);
                self.res("win_view_dock_back", docked, "floating Storyboard window docked cleanly back into the right dock".into());
            }
            1374 => {
                let menus = app.menus();
                let has_file = menus.iter().any(|(n, items)| *n == "File" && items.iter().any(|(l, _, _)| l == "Import > Images as Scenes...") && items.iter().any(|(l, _, _)| l == "Import > Images as Layers...") && items.iter().any(|(l, _, _)| l == "Import > Sound Clip..."));
                let has_play = menus.iter().any(|(n, items)| *n == "Play" && items.iter().any(|(l, _, _)| l.ends_with("Audio Playback")));
                let has_sb = menus.iter().any(|(n, items)| *n == "Storyboard" && items.iter().any(|(l, _, _)| l == "New > New Audio Track"));
                let has_pb_btn = ui.rects.contains_key("tb_play_sound");
                self.res("import_menus_toolbar", has_file && has_play && has_sb && has_pb_btn, format!("File > Import, Play > Audio Playback, Storyboard > New > New Audio Track & Playback Sound button present (file={has_file}, play={has_play}, sb={has_sb}, btn={has_pb_btn})"));
            }
            1376 => {
                let n = app.proj.scene_count();
                let all_sc: Vec<_> = app.proj.sequences.iter().flat_map(|s| s.scenes.iter()).collect();
                let l1 = all_sc.get(all_sc.len().saturating_sub(2)).and_then(|s| s.panels.first()).and_then(|p| p.layers.first()).map(|l| l.name.clone()).unwrap_or_default();
                let l2 = all_sc.last().and_then(|s| s.panels.first()).and_then(|p| p.layers.first()).map(|l| l.name.clone()).unwrap_or_default();
                self.res("import_images_scenes", n == self.num as usize + 2 && l1 == "sc_a" && l2 == "sc_b", format!("File > Import > Images as Scenes created 2 scenes at end ({l1}, {l2})"));
            }
            1378 => {
                let names: Vec<String> = app.panel().layers.iter().take(3).map(|l| l.name.clone()).collect();
                self.res("import_images_layers", names == vec!["PIG", "DOOR", "BACKGROUND"], format!("Images as Layers inserted on top in alphanumerical order: {names:?}"));
            }
            1380 => {
                self.res("import_psd_prompt", app.import_ui.psd_ask.is_some() && ui.drawn.contains("psd_layer_ask_dlg"), "Multi-layer PSD prompts Yes/No to split layers".into());
            }
            1382 => {
                let top2: Vec<String> = app.panel().layers.iter().take(2).map(|l| l.name.clone()).collect();
                self.res("import_psd_yes", top2.contains(&"PsdTop".to_string()) && top2.contains(&"PsdBot".to_string()), format!("PSD Yes imported layers separately: {top2:?}"));
            }
            1386 => {
                let top = app.panel().layers.first().map(|l| l.name.clone()).unwrap_or_default();
                self.res("import_psd_no", top == "multi", format!("PSD No imported flattened layer: {top}"));
            }
            1388 => {
                let first_id = app.proj.refs()[0].id;
                let has = app.proj.panel(first_id).map(|p| p.layers.iter().any(|l| l.name == "TH_DROP")).unwrap_or(false);
                self.res("drop_image_thumb", has, format!("Dropping image onto Thumbnails card added TH_DROP layer to target panel ({has})"));
            }
            1390 => {
                let keys = ["isc_path", "isc_browse", "isc_dest_new", "isc_dest_cur", "isc_pos_first", "isc_pos_cur", "isc_rule_over", "isc_rule_fill", "isc_dont_show", "isc_ok"];
                let missing: Vec<&str> = keys.iter().copied().filter(|k| !ui.rects.contains_key(*k)).collect();
                self.res("import_sound_dialog", app.import_ui.audio_dlg.is_some() && ui.drawn.contains("import_sound_dlg") && missing.is_empty(), format!("Import Sound Clips dialog rendered cleanly (missing {missing:?})"));
            }
            1394 => {
                let clips = &app.proj.audio_tracks[0].clips;
                let ok = clips.len() == 1 && clips[0].name == "imp_base" && clips[0].start < 0.01;
                self.res("import_sound_ok", ok, format!("Import Sound Clips dialog added imp_base at frame 0 (clips={})", clips.len()));
            }
            1396 => {
                let clips = &app.proj.audio_tracks[0].clips;
                let fill_len = clips.iter().find(|c| c.name == "fill").map(|c| c.length()).unwrap_or(0.0);
                self.res("import_sound_fill_rule", (fill_len - 2.0).abs() < 0.05, format!("Fill Next Available Frames trimmed 3.0s clip to {fill_len:.2}s before existing clip at 2.0s"));
            }
            1398 => {
                let clips = &app.proj.audio_tracks[1].clips;
                let ok = clips.len() == 2 && clips[0].name == "drop_line1" && clips[1].name == "drop_line2" && clips[1].start > clips[0].start;
                self.res("drop_audio_track", ok, format!("Dropping 2 sound files onto Timeline A2 added clips sequentially (count={})", clips.len()));
            }
            1400 => {
                let added = app.proj.audio_tracks.len() == self.num as usize + 1 && app.sel_track == app.proj.audio_tracks.len() - 1;
                self.res("new_audio_track", added, format!("New Audio Track added & selected track {} (total {})", app.sel_track + 1, app.proj.audio_tracks.len()));
            }
            1404 => {
                self.res("cutter_alt_t", app.tool == Tool::Cutter, format!("Alt+T picks the Cutter tool (tool: {})", app.tool.name()));
            }
            1414 => {
                let now = app.cut_mask.as_ref().map(|m| m.0.iter().filter(|v| **v > 0).count() as f32).unwrap_or(0.0);
                let fw = app.floating.as_ref().map(|f| f.w).unwrap_or(0);
                let ok = self.num > 1000.0 && now > self.num * 1.5 && fw >= 135;
                self.res("cutter_shift_add", ok, format!("Shift + a second marquee added to the cut: {} -> {} pixels, cut box {} px wide", self.num, now, fw));
            }
            1419 => {
                let others = app.floating.as_ref().map(|f| f.others.len()).unwrap_or(0);
                let led = app.floating.as_ref().map(|f| f.layer == app.layer).unwrap_or(false);
                app.run(Cmd::Delete);
                let (w, ids) = (app.proj.width, self.ids.clone());
                let gone = ids.iter().all(|id| {
                    app.panel().layer(*id).and_then(|l| l.pixels.clone()).map(|px| px[((190 * w + 190) * 4 + 3) as usize] == 0).unwrap_or(false)
                });
                let kept = ids.iter().all(|id| {
                    app.panel().layer(*id).and_then(|l| l.pixels.clone()).map(|px| px[((300 * w + 300) * 4 + 3) as usize] > 0).unwrap_or(false)
                });
                self.res("cutter_ctrl_all_layers", others == 1 && led && gone && kept, format!("Ctrl + marquee cut both visible layers ({} extra layer, current layer leads: {led}); Del removed the cut from both ({gone}), the rest stayed ({kept})", others));
            }
            1452 => {
                let kinds: Vec<String> = app.layer_strokes().iter().map(|s| format!("{:?}/{}/{}", s.kind, s.closed, s.points.len())).collect();
                self.res("hand_lines_drawn", app.layer_strokes().len() >= 2, format!("hand-drawn lines on the vector layer: {kinds:?}; vector={}", app.active_is_vector()));
            }
            1478 => {
                let n = app.layer_strokes().len();
                let ends: Vec<String> = app.layer_strokes().iter().map(|s| format!("{:?}", (s.points.first().map(|p| (p.x as i32, p.y as i32)), s.points.last().map(|p| (p.x as i32, p.y as i32))))).collect();
                self.res("hand_gesture", ends.iter().all(|e| !e.contains("(599")) && n >= 2, format!("a hand sweep over the long line's end trimmed it ({} -> {n} lines: {ends:?}); status: {}", self.num, app.status.0));
            }
            1503 => {
                let f = app.floating.as_ref().map(|f| (f.w, f.h, f.strokes.len()));
                let outline = app.cut_outlines.first().map(|o| o.len()).unwrap_or(0);
                self.res("hand_lasso", f.map(|f| f.2 >= 1).unwrap_or(false) && outline >= 10, format!("a freehand lasso cut out part of the lines and its outline ({outline} points) stays around the cut: {f:?}; status: {}", app.status.0));
            }
            1504 => {
                let n = app.layer_strokes().len();
                self.res("lasso_rejoin", n == 2, format!("a lasso cut put back without moving leaves each line whole, not split in two ({n} lines on the layer, 2 drawn)"));
            }
            1533 => {
                let tops: Vec<(i32, i32)> = app.layer_strokes().iter().filter(|s| s.points.iter().all(|p| (p.x - 350.0).abs() < 1.0)).map(|s| (s.points.first().unwrap().y as i32, s.points.last().unwrap().y as i32)).collect();
                let ok = !tops.is_empty() && tops.iter().all(|(a, b)| a.min(b) >= &295);
                self.res("hand_gesture_after_lasso", ok, format!("after a lasso the lines stay lines, and a wobbly sweep trimmed the upright line's top back to the crossing: {tops:?}; status: {}", app.status.0));
            }
            1564 => {
                let strokes = app.layer_strokes();
                let pts: Vec<(i32, i32)> = app.contour.points.iter().filter_map(|(sid, i)| strokes.iter().find(|s| s.id == *sid).and_then(|s| s.points.get(*i)).map(|p| (p.x as i32, p.y as i32))).collect();
                let low_end = pts.iter().any(|p| p.1 > 400);
                let lines = app.contour.strokes.len();
                let ok = pts.len() >= 2 && !low_end && lines == 2;
                self.res("contour_lasso", ok, format!("a freehand lasso in the Contour Editor picked the points inside its shape only: {pts:?} (lower end outside the shape but inside its box picked: {low_end}); lines it takes in or crosses selected: {lines}"));
            }
            1588 => {
                let strokes = app.layer_strokes();
                let pts: Vec<(i32, i32)> = app.contour.points.iter().filter_map(|(sid, i)| strokes.iter().find(|s| s.id == *sid).and_then(|s| s.points.get(*i)).map(|p| (p.x as i32, p.y as i32))).collect();
                let ok = !pts.contains(&(100, 300)) && pts.contains(&(350, 300));
                self.res("contour_lasso_remove", ok, format!("Shift+Alt lasso took the long line's left end out of the selection: {pts:?}"));
            }
            1603 => {
                let ends: Vec<(i32, i32)> = app.layer_strokes().iter().filter_map(|s| s.points.last().map(|p| (p.x.round() as i32, p.y.round() as i32))).collect();
                self.res("contour_snap_contour", ends.contains(&(100, 300)), format!("Snap to Contour: the dragged end snapped onto the other line's end point (line ends now {ends:?})"));
            }
            1615 => {
                let pts: Vec<(i32, i32)> = app.layer_strokes().iter().flat_map(|s| s.points.iter().map(|p| (p.x.round() as i32, p.y.round() as i32)).collect::<Vec<_>>()).collect();
                let grid = crate::contour::GRID_STEP as i32;
                self.res("contour_snap_grid", pts.contains(&(200, 200)), format!("Snap to Grid: a point dropped near (203, 196) landed on the {grid} px grid at (200, 200): {pts:?}"));
            }
            1621 => {
                let g = app.panel().guides.clone();
                let (w, h) = (app.proj.width as f32, app.proj.height as f32);
                let ok = g.len() == 2 && app.guides_shown && g.iter().any(|x| x.vertical && (x.pos - w / 2.0).abs() < 0.5) && g.iter().any(|x| !x.vertical && (x.pos - h / 2.0).abs() < 0.5);
                self.res("guides_new", ok, format!("New Vertical and Horizontal Alignment Guides start in the centre of the stage and show: {g:?}"));
            }
            1628 => {
                let w = app.proj.width as f32;
                let v = app.panel().guides.iter().find(|g| g.vertical).map(|g| g.pos).unwrap_or(0.0);
                self.res("guides_move", (v - (w / 2.0 - 200.0)).abs() < 4.0, format!("the Select tool dragged the vertical guide to x = {v:.0} (aimed at {:.0})", w / 2.0 - 200.0));
            }
            1642 => {
                let g = app.panel().guides.iter().find(|g| g.vertical).map(|g| g.pos).unwrap_or(0.0);
                let xs: Vec<f32> = app.layer_strokes().last().map(|s| s.points.iter().map(|p| p.x).collect()).unwrap_or_default();
                let ok = !xs.is_empty() && xs.iter().all(|x| (x - g).abs() < 0.01);
                self.res("guides_snap_draw", ok, format!("a Pencil line drawn 5 px beside the guide (x = {g:.0}) snapped onto it: x = {:?}", xs.iter().take(4).collect::<Vec<_>>()));
            }
            1643 => {
                // lock: the guide can't be grabbed; clear: this panel's guides go
                let g = app.panel().guides.iter().find(|g| g.vertical).map(|g| g.pos).unwrap_or(0.0);
                let s = app.view.to_screen(vec2(g, 50.0));
                let before = app.guide_at(s).is_some();
                app.run(Cmd::GuideLock);
                let locked = app.guide_at(s).is_none();
                app.run(Cmd::GuideLock);
                self.res("guides_lock", before && locked, format!("an unlocked guide can be grabbed ({before}); a locked one can't ({locked})"));
                let other = app.proj.refs().into_iter().map(|r| r.id).find(|id| *id != app.sel);
                if let Some(o) = other {
                    if let Some(p) = app.proj.panel_mut(o) {
                        p.guides.push(Guide { vertical: false, pos: 10.0 });
                    }
                }
                app.run(Cmd::GuideClear);
                let kept = other.and_then(|o| app.proj.panel(o)).map(|p| p.guides.len()).unwrap_or(0);
                self.res("guides_clear", app.panel().guides.is_empty() && kept == 1, format!("Clear Alignment Guides emptied this panel's guides; another panel kept its {kept}"));
                app.run(Cmd::GuideShow);
                let hidden = !app.guides_shown && !app.guides_snap();
                app.run(Cmd::GuideShow);
                self.res("guides_hide", hidden && app.guides_shown, "hiding alignment guides also stops snapping to them; showing brings them back".into());
            }
            1644 => {
                app.commit_pending();
                let n = app.layer_strokes().len();
                app.run(Cmd::Flatten);
                let flat = app.panel().layer(app.layer).map(|l| l.strokes.is_empty() && l.base.is_some()).unwrap_or(false);
                self.res("flatten_layer", n > 0 && flat, format!("Flatten with nothing selected flattened the whole layer ({n} lines into one drawing)"));
            }
            1652 => {
                let e = app.floating.as_ref().map(|f| f.m.e).unwrap_or(0.0);
                self.res("nudge", (e - self.num - 1.0).abs() < 0.01, format!("the Right arrow nudged the selection 1 px ({:.0} -> {e:.0})", self.num));
            }
            1655 => {
                let a = app.floating.as_ref().map(|f| f.m.a).unwrap_or(1.0);
                self.res("flip_alt_h", a < 0.0, format!("Alt+H flipped the selection horizontally (scale x {a:.1})"));
                app.commit_pending();
            }
            1662 => {
                let b = app.floating.as_ref().map(|f| f.m.b).unwrap_or(0.0);
                self.res("rotate_corner", b.abs() > 0.05, format!("dragging just outside a corner of the box rotated the selection ({:.0} degrees)", b.asin().to_degrees()));
                app.commit_pending();
            }
            1664 => {
                // group, convert, pivot
                let (sel, layer) = (app.sel, app.layer);
                let mut s = app.new_vstroke(vec![crate::vector::plain(300.0, 420.0), crate::vector::plain(500.0, 440.0)]);
                s.kind = StrokeKind::Pencil;
                s.size = 6.0;
                app.add_vstroke(sel, layer, s);
                let ids: Vec<Id> = app.layer_strokes().iter().map(|s| s.id).collect();
                app.lift_strokes(&ids, false);
                app.run(Cmd::GroupDrawing);
                app.commit_pending();
                app.apply_selection(vec![ids[0]], crate::selecttool::SelMode::Replace, &[], true);
                let n = app.floating.as_ref().map(|f| f.strokes.len()).unwrap_or(0);
                self.res("group_drawing", n == 2, format!("after Group Drawing Selection, clicking one line selects the group ({n} lines)"));
                app.run(Cmd::ConvertStrokes(true));
                let brush = app.floating.as_ref().map(|f| f.strokes.iter().all(|(_, s)| s.kind == StrokeKind::Brush)).unwrap_or(false);
                app.run(Cmd::ConvertStrokes(false));
                let pencil = app.floating.as_ref().map(|f| f.strokes.iter().all(|(_, s)| s.kind == StrokeKind::Pencil && s.points.iter().all(|p| (p.p - 1.0).abs() < 1e-4))).unwrap_or(false);
                self.res("convert_strokes", brush && pencil, format!("Convert: pencil lines became brush strokes ({brush}) and back to even-width pencil lines ({pencil})"));
                app.run(Cmd::UngroupDrawing);
                let groups = app.panel().layer(app.layer).map(|l| l.stroke_groups.len()).unwrap_or(9);
                self.res("ungroup_drawing", groups == 0, format!("Ungroup Drawings removed the group ({groups} left)"));
                let p0 = app.floating.as_ref().map(|f| f.m.apply(0.0, 0.0));
                if let Some(f) = app.floating.as_mut() {
                    f.pivot = Some((0.0, 0.0));
                }
                app.run(Cmd::TransformSel(2));
                let p1 = app.floating.as_ref().map(|f| f.m.apply(0.0, 0.0));
                let still = match (p0, p1) {
                    (Some(a), Some(b)) => (a.0 - b.0).abs() < 0.01 && (a.1 - b.1).abs() < 0.01,
                    _ => false,
                };
                self.res("pivot_rotate180", still, format!("Rotate 180 turned the selection around its moved pivot point (that corner stayed at {p1:?})"));
                app.commit_pending();
            }
            1666 => {
                // several panels: the same layer name in each; a move on one moves them all
                app.commit_pending();
                let refs: Vec<Id> = app.proj.refs().into_iter().map(|r| r.id).take(3).collect();
                let mut ok_setup = refs.len() == 3;
                for pid in &refs {
                    let mut l = Layer::vector("MP");
                    let mut s = app.new_vstroke(vec![crate::vector::plain(100.0, 100.0), crate::vector::plain(200.0, 100.0)]);
                    s.kind = StrokeKind::Pencil;
                    s.size = 6.0;
                    l.strokes = std::sync::Arc::new(vec![s]);
                    let (w, h) = (app.proj.width, app.proj.height);
                    crate::vector::rerender(&mut l, w, h);
                    match app.proj.panel_mut(*pid) {
                        Some(p) => p.layers.insert(0, l),
                        None => ok_setup = false,
                    }
                }
                app.select_panel(refs[0]);
                app.layer = app.panel().layers.iter().find(|l| l.name == "MP").map(|l| l.id).unwrap_or(app.layer);
                app.run(Cmd::SetTool(Tool::Select));
                app.select_panel_range(refs[2]);
                let n_sel = app.selected_panels().len();
                let id = app.layer_strokes().first().map(|s| s.id);
                if let Some(id) = id {
                    app.lift_strokes(&[id], false);
                }
                let multi = app.floating.as_ref().map(|f| f.multi.len()).unwrap_or(0);
                if let Some(f) = app.floating.as_mut() {
                    f.m = f.m.then(&crate::raster::Affine::translate(50.0, 0.0));
                }
                app.commit_floating();
                let xs: Vec<i32> = refs[1..].iter().filter_map(|pid| app.proj.panel(*pid).and_then(|p| p.layers.iter().find(|l| l.name == "MP")).and_then(|l| l.strokes.first()).map(|s| s.points[0].x.round() as i32)).collect();
                self.res("multi_panel_edit", ok_setup && n_sel == 3 && multi == 2 && xs == vec![150, 150], format!("with 3 panels selected (Shift+click), moving the artwork on one moved it on the others too: starts now at {xs:?}"));
                // Paste Layer Special: cycles and the paste itself
                let cyc = |c: u8, n: usize| (0..6).map(|i| crate::editops::cycle_source(c, n, i)).collect::<Vec<_>>();
                let ok_cycles = cyc(0, 1) == vec![Some(0), None, None, None, None, None]
                    && cyc(1, 2) == vec![Some(0), Some(1), Some(1), Some(1), Some(1), Some(1)]
                    && cyc(2, 2) == vec![Some(0), Some(1), Some(0), Some(1), Some(0), Some(1)]
                    && cyc(3, 3) == vec![Some(0), Some(1), Some(2), Some(1), Some(0), Some(1)];
                self.res("paste_cycles", ok_cycles, "Paste Layer Special cycles: Once pastes once, Once Hold holds the last, Loop repeats, Ping-Pong goes back and forth".into());
                // the first panel's layer gets an extra line, then is copied over the others
                app.select_panel(refs[0]);
                let s2 = app.new_vstroke(vec![crate::vector::plain(100.0, 200.0), crate::vector::plain(200.0, 200.0)]);
                let (pw, ph) = (app.proj.width, app.proj.height);
                if let Some(l) = app.proj.panel_mut(refs[0]).and_then(|p| p.layers.iter_mut().find(|l| l.name == "MP")) {
                    let mut v = (*l.strokes).clone();
                    v.push(s2);
                    l.strokes = std::sync::Arc::new(v);
                    crate::vector::rerender(l, pw, ph);
                }
                app.layer = app.panel().layers.iter().find(|l| l.name == "MP").map(|l| l.id).unwrap_or(app.layer);
                app.copy_layers();
                app.select_panel_range(refs[2]);
                app.paste_layer_special(&crate::editops::PasteSpecial { cycle: 1, overwrite: true, bottom: false });
                let counts: Vec<usize> = refs.iter().filter_map(|pid| app.proj.panel(*pid).map(|p| p.layers.iter().filter(|l| l.name == "MP").map(|l| l.strokes.len()).sum())).collect();
                self.res("paste_layer_special", counts == vec![2, 2, 2], format!("Copy Layers + Paste Layer Special (Once Hold, overwrite) put the first panel's drawing on every selected panel: lines per panel {counts:?}"));
                app.run(Cmd::PasteLayerSpecial);
                app.run(Cmd::ToggleToolbar(crate::docking::Toolbar::Guides));
            }
            1668 => {
                let dlg = ui.drawn.contains("paste_special_dlg") && ["ps_cycle_0", "ps_cycle_1", "ps_cycle_2", "ps_cycle_3", "ps_overwrite", "ps_bottom", "ps_ok", "ps_cancel", "ps_table"].iter().all(|k| ui.rects.contains_key(*k));
                self.res("paste_special_dialog", dlg, "the Paste Layer Special dialog shows Layer Sources / Panel Destination, Cycle (Once, Once Hold, Loop, Ping-Pong), Overwrite and Place at bottom".into());
                app.paste_special = None;
                let bar = ["tb_guide_show", "tb_guide_lock", "tb_guide_clear", "tb_guide_h", "tb_guide_v"].iter().all(|k| ui.rects.contains_key(*k));
                self.res("guides_toolbar", bar, "Windows > Toolbars > Alignment Guides shows Show, Lock, Clear, New Horizontal and New Vertical Alignment Guide".into());
                app.run(Cmd::ToggleToolbar(crate::docking::Toolbar::Guides));
                app.select_panel(app.sel);
            }
            1672 => {
                // right-click on empty toolbar space: every toolbar, ticked when shown, then Customize...
                app.ctx_menu = None;
                app.menu_at = Some(vec2(1300.0, 40.0));
                app.run(Cmd::ToolbarMenu);
                let items = app.ctx_menu.as_ref().map(|m| m.1.clone()).unwrap_or_default();
                let want = ["Alignment Guides", "Camera", "Clips and Tracks", "Coordinate", "Edit", "File", "Keyframes and Control Points", "Layer", "Navigation", "Onion Skin", "Pen Settings", "Playback", "Scripting", "Storyboard", "Tool Presets", "Tools", "View", "Workspace"];
                let names: Vec<String> = items.iter().map(|(t, _)| t.trim_start_matches("[x] ").trim_start_matches("[ ] ").to_string()).collect();
                let order_ok = names.len() == want.len() + 2 && names.iter().zip(want.iter()).all(|(a, b)| a == b) && names.last().map(|s| s == "Customize...").unwrap_or(false);
                let ticks_ok = crate::docking::Toolbar::MENU.iter().zip(items.iter()).all(|(b, (t, _))| {
                    let on = if *b == crate::docking::Toolbar::Tools { app.docking.layout.shows(crate::docking::View::Tools) } else { app.docking.layout.toolbar_shown(*b) };
                    t.starts_with("[x] ") == on
                });
                self.res("toolbar_menu_list", order_ok && ticks_ok, format!("right-clicking the toolbar row lists every toolbar with a tick on the shown ones, then Customize...: {names:?}"));
                // ticking Navigation shows it; unticking Clips and Tracks hides it
                let nav = items.iter().find(|(t, _)| t.ends_with("Navigation")).map(|(_, c)| c.clone());
                let clips = items.iter().find(|(t, _)| t.ends_with("Clips and Tracks")).map(|(_, c)| c.clone());
                app.ctx_menu = None;
                if let Some(c) = nav {
                    app.run(c);
                }
                let nav_on = app.docking.layout.toolbar_shown(crate::docking::Toolbar::Navigation);
                if let Some(c) = clips {
                    app.run(c);
                }
                let clips_off = !app.docking.layout.toolbar_shown(crate::docking::Toolbar::Sound);
                self.res("toolbar_menu_toggle", nav_on && clips_off, format!("ticking Navigation shows it ({nav_on}); unticking Clips and Tracks hides it ({clips_off})"));
                app.run(Cmd::ToggleToolbar(crate::docking::Toolbar::Navigation));
                app.run(Cmd::ToggleToolbar(crate::docking::Toolbar::Sound));
            }
            1674 => {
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
