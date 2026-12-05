//! Scene Sketches - a storyboard and animatic app.
//!
//! Options:
//!   --screenshot <file.png>   draw about 120 frames, save the window as PNG and exit
//!   --self-test <file.json>   drive the app with scripted input, check the core loop, write results and exit

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod animatic;
mod app;
mod audio;
mod camera;
mod camprops;
mod commands;
mod cutter;
mod contour;
mod display;
mod dock;
mod docking;
mod editops;
mod export;
mod export_extra;
mod exportui;
mod guides;
mod hires;
mod import;
mod layerbar;
mod io;
mod ltui;
mod model;
mod movie_enc;
mod movieui;
mod newlayer;
mod onion;
mod paintui;
mod pencil;
mod brush;
mod brushui;
mod pencilui;
mod prefs;
mod prefsui;
mod panels;
mod platform;
mod raster;
mod selecttool;
mod selftest;
mod side;
mod stagebar;
mod stage;
mod timeline;
mod toolbars;
mod toolprops;
mod ui;
mod vector;
mod welcome;
mod winviews;
mod workspaces;

use app::*;
use macroquad::audio::{PlaySoundParams, Sound, load_sound_from_bytes, play_sound, stop_sound};
use macroquad::prelude::*;
use panels::*;
use std::sync::atomic::{AtomicBool, Ordering};
use ui::*;

pub const APP_TITLE: &str = "Scene Sketches";
/// workspace to open at start (--workspace <name>)
pub static START_WS: std::sync::OnceLock<String> = std::sync::OnceLock::new();
pub static AUDIO_STARTED: AtomicBool = AtomicBool::new(false);

fn vector_pt(x: f32, y: f32) -> model::VPoint {
    vector::plain(x, y)
}

fn conf(samples: i32) -> Conf {
    Conf { window_title: APP_TITLE.to_string(), window_width: 1440, window_height: 900, window_resizable: true, high_dpi: false, sample_count: samples, ..Default::default() }
}

/// Lay out and draw one frame of the whole workspace.
fn frame(app: &mut App, ui: &mut Ui) {
    let (sw, sh) = (screen_width(), screen_height());
    clear_background(C_WINDOW);
    let bar_top = MENU_H + PROPS_H + TOOLBAR_H;
    let overlays_open = app.menu_open.is_some() || app.modal.is_some() || app.ctx_menu.is_some() || app.prefs_open || app.fe_open || app.new_layer_dlg.is_some() || app.spread_dlg.is_some() || app.tb_manager.is_some() || app.shortcuts_dlg.is_some() || app.proj_dlg.is_some() || app.find_dlg || app.brush_props_open || app.movie_open() || app.export_modal_open() || app.import_ui.is_open() || app.welcome.open;
    ui.tooltips = app.prefs.on(prefs::Pref::Tooltips);

    if !overlays_open {
        app.shortcuts(ui);
    }
    // files dropped on the window: projects open, images import as layers, sounds go onto tracks
    if !ui.inp.files.is_empty() {
        let dropped = ui.inp.files.clone();
        app.handle_dropped_files(&dropped, ui.inp.mouse);
    }

    if app.docking.layout.chrome {
        app.menu_bar(ui);
        app.main_toolbar(ui);
    }
    // stage and every dockable view
    app.workspace(ui);

    // overlays, top-most last
    ui.in_overlay = true;
    app.docking_overlay(ui);
    app.grid_overlay(ui, Rect::new(0.0, bar_top, sw, sh - bar_top));
    app.context_overlay(ui);
    app.picker_overlay(ui);
    app.function_editor_overlay(ui);
    app.new_layer_overlay(ui);
    app.spread_overlay(ui);
    app.paste_special_overlay(ui);
    app.onion_expand_overlay(ui);
    app.toolbar_manager_overlay(ui);
    app.shortcuts_overlay(ui);
    app.project_props_overlay(ui);
    app.find_captions_overlay(ui);
    app.brush_props_overlay(ui);
    app.movie_export_overlay(ui);
    app.extended_export_overlays(ui);
    app.import_overlays(ui);
    app.welcome_overlay(ui);
    app.prefs_overlay(ui);
    app.menu_overlay(ui);
    app.modal_overlay(ui);
    ui.in_overlay = false;
    ui.draw_tooltip();
}

struct Player {
    sound: Option<Sound>,
}

impl Player {
    async fn handle(&mut self, app: &mut App) {
        let Some(req) = app.audio_req.take() else { return };
        if let Some(s) = self.sound.take() {
            stop_sound(&s);
        }
        if let AudioReq::Start(t) = req {
            if !app.playing || !audio::has_audio(&app.proj) || !app.prefs.on(prefs::Pref::PlaySound) {
                return;
            }
            let end = app.proj.seconds(app.proj.total_frames()).max(audio::audio_end(&app.proj));
            if end <= t {
                return;
            }
            let mix = audio::mixdown(&app.proj, t, end);
            let wav = audio::encode_wav(&mix);
            if let Ok(s) = load_sound_from_bytes(&wav).await {
                play_sound(&s, PlaySoundParams { looped: false, volume: 1.0 });
                // restart the picture clock at the moment the sound starts, so both stay in step
                app.play_t0 = get_time();
                app.play_f0 = (t * app.proj.fps as f64).round() as u32;
                self.sound = Some(s);
                AUDIO_STARTED.store(true, Ordering::SeqCst);
            }
        }
        if let AudioReq::Snippet(t) = req {
            // Audio Scrubbing: a short bit of the sound where the playhead was dragged to
            if app.playing || !audio::has_audio(&app.proj) || !app.prefs.on(prefs::Pref::PlaySound) {
                return;
            }
            let mix = audio::mixdown(&app.proj, t, t + 0.12);
            if mix.iter().all(|v| v.abs() < 1e-4) {
                return;
            }
            let wav = audio::encode_wav(&mix);
            if let Ok(s) = load_sound_from_bytes(&wav).await {
                play_sound(&s, PlaySoundParams { looped: false, volume: 1.0 });
                self.sound = Some(s);
            }
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut shot: Option<String> = None;
    let mut test: Option<String> = None;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--screenshot" if i + 1 < args.len() => {
                shot = Some(args[i + 1].clone());
                i += 1;
            }
            "--self-test" if i + 1 < args.len() => {
                test = Some(args[i + 1].clone());
                i += 1;
            }
            "--workspace" if i + 1 < args.len() => {
                let _ = START_WS.set(args[i + 1].clone());
                i += 1;
            }
            _ => {}
        }
        i += 1;
    }
    if shot.is_some() || test.is_some() {
        platform::remember_foreground();
    }
    // Full Scene Antialiasing is read at start (changing it needs a relaunch)
    // Window graphics: pick the way to open the window (a safer one if the last start failed)
    let samples = if shot.is_none() && test.is_none() { display::startup_plan(&prefs::Prefs::load()) } else { 1 };
    macroquad::Window::from_config(conf(samples), amain(shot, test));
}

async fn amain(shot: Option<String>, test: Option<String>) {
    let mode = if shot.is_some() {
        RunMode::Screenshot
    } else if test.is_some() {
        RunMode::SelfTest
    } else {
        RunMode::Normal
    };
    let mut app = App::new(mode);
    app.apply_prefs();
    if let Some(ws) = START_WS.get() {
        app.welcome.open = false;
        if ws == "Welcome" {
            app.open_welcome_screen();
        } else if ws == "Tool Properties" {
            app.right_tab = RightTab::Tool;
        } else if ws == "Layer Transform" {
            app.run(commands::Cmd::PickTool(app::Tool::LayerTransform));
        } else if ws == "Paint Tool" {
            app.run(commands::Cmd::NewBitmapLayer);
            app.run(commands::Cmd::PickTool(app::Tool::Paint));
        } else if ws == "Export Movie" {
            app.open_movie_dialog();
        } else if ws == "Export PDF" {
            app.open_pdf_export_dialog();
        } else if ws == "Export Bitmap" {
            app.open_bitmap_export_dialog();
        } else if ws == "Export Audio" {
            app.open_audio_export_dialog();
        } else if ws == "Export Layout" {
            app.open_layout_export_dialog();
        } else if ws == "PDF Export" {
            app.load_workspace("PDF View");
            app.docking.focus_tab(crate::docking::View::PdfExport);
        } else if ws == "Onion Skin" || ws == "Onion Expand" {
            // four panels with a ball moving right; the third one selected, 2 before and 1 after
            for k in 0..4 {
                if k > 0 {
                    app.run(commands::Cmd::NewPanel);
                }
                let sel = app.sel;
                let lid = app.panel().layers.iter().find(|l| l.name == "A").map(|l| l.id).unwrap_or(app.layer);
                app.layer = lid;
                app.color = [20, 20, 20];
                let cx = 360.0 + k as f32 * 170.0;
                let mut rec = app.new_vstroke((0..=24).map(|i| {
                    let a = i as f32 / 24.0 * std::f32::consts::TAU;
                    vector_pt(cx + a.cos() * 70.0, 330.0 + a.sin() * 70.0 - (k as f32 * 0.8).sin() * 80.0)
                }).collect());
                rec.size = 10.0;
                app.add_vstroke(sel, lid, rec);
            }
            let refs = app.proj.refs();
            let third = refs[refs.len() - 2].id;
            app.select_panel(third);
            app.onion = true;
            app.onion_prev = 2;
            app.onion_next = 1;
            if ws == "Onion Expand" {
                app.open_onion_expand();
                if let Some(e) = app.onion_expand.as_mut() {
                    e.pos = vec2(380.0, 470.0);
                }
            }
        } else if ws == "Windows Menu" || ws == "View Submenu" {
            let (name, sub) = if ws == "Windows Menu" { ("Windows", "Toolbars") } else { ("View", "Onion Skin") };
            app.menu_open = app.menus().iter().position(|m| m.0 == name);
            app.menu_sub = Some(sub.to_string());
        } else if ws == "Cutter Tool" {
            // a grid of lines with one overshoot trimmed by a cutter gesture
            let (sel, lid) = (app.sel, app.layer);
            for (a, b) in [((300.0, 300.0), (980.0, 300.0)), ((300.0, 460.0), (980.0, 460.0)), ((420.0, 220.0), (420.0, 540.0)), ((640.0, 220.0), (640.0, 540.0)), ((860.0, 220.0), (860.0, 540.0))] {
                app.tool = app::Tool::Pencil;
                let mut s = app.new_vstroke(vec![vector_pt(a.0, a.1), vector_pt(b.0, b.1)]);
                s.kind = model::StrokeKind::Pencil;
                s.size = 12.0;
                app.add_vstroke(sel, lid, s);
            }
            app.cut_gesture(vec2(530.0, 260.0), vec2(530.0, 340.0));
            app.props.cutter_multi = true;
            app.cut_gesture(vec2(380.0, 250.0), vec2(900.0, 250.0));
            app.run(commands::Cmd::SetTool(app::Tool::Cutter));
            app.right_tab = RightTab::Tool;
        } else if ws == "Alignment Guides" {
            // two guides, the Alignment Guides toolbar, and a selected line with its pivot point
            let (sel, lid) = (app.sel, app.layer);
            app.tool = app::Tool::Pencil;
            let mut s = app.new_vstroke(vec![vector_pt(300.0, 300.0), vector_pt(980.0, 520.0)]);
            s.kind = model::StrokeKind::Pencil;
            s.size = 12.0;
            let id = s.id;
            app.add_vstroke(sel, lid, s);
            app.run(commands::Cmd::GuideNew(true));
            app.run(commands::Cmd::GuideNew(false));
            app.run(commands::Cmd::ToggleToolbar(docking::Toolbar::Guides));
            app.run(commands::Cmd::SetTool(app::Tool::Select));
            app.lift_strokes(&[id], false);
            app.right_tab = RightTab::Tool;
        } else if ws == "Contour Editor" {
            // two lines, one selected with its points, grid snapping shown
            let (sel, lid) = (app.sel, app.layer);
            let mut ids = vec![];
            for (a, b) in [((300.0, 300.0), (980.0, 300.0)), ((640.0, 220.0), (640.0, 540.0))] {
                app.tool = app::Tool::Pencil;
                let mut s = app.new_vstroke(vec![vector_pt(a.0, a.1), vector_pt(b.0, b.1)]);
                s.kind = model::StrokeKind::Pencil;
                s.size = 12.0;
                ids.push(s.id);
                app.add_vstroke(sel, lid, s);
            }
            app.run(commands::Cmd::SetTool(app::Tool::Contour));
            app.contour.panel = app.sel;
            app.contour.layer = app.layer;
            app.contour.strokes = vec![ids[0]];
            app.contour.points = vec![(ids[0], 1)];
            app.contour.snap_grid = true;
            app.right_tab = RightTab::Tool;
        } else if ws == "Select Tool" {
            // three lines, two of them selected, Select tool properties showing
            let (sel, lid) = (app.sel, app.layer);
            let mut ids = vec![];
            for (k, (col, a, b)) in [([20u8, 20, 20], (300.0, 260.0), (560.0, 300.0)), ([210, 40, 40], (300.0, 380.0), (600.0, 420.0)), ([40, 70, 210], (760.0, 300.0), (980.0, 330.0))].iter().enumerate() {
                app.color = *col;
                app.tool = if k == 0 { app::Tool::Pencil } else { app::Tool::Brush };
                let mut s = app.new_vstroke((0..=10).map(|i| {
                    let t = i as f32 / 10.0;
                    vector_pt(a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t + (t * 6.28).sin() * 20.0)
                }).collect());
                s.size = 10.0;
                ids.push(s.id);
                app.add_vstroke(sel, lid, s);
            }
            app.color = [20, 20, 20];
            app.run(commands::Cmd::SetTool(app::Tool::Select));
            app.right_tab = RightTab::Tool;
            app.lift_strokes(&ids[..2], false);
        } else if ws == "New Views" {
            app.say("Opened the Side View, Message Log and Project Management views");
            app.show_view(docking::View::Project);
            app.show_view(docking::View::MessageLog);
            app.float_view(docking::View::Side);
        } else if ws == "Add View" {
            // the Add View (+) menu of the right-hand views, Grid and Proportion Grid on
            app.menu_at = Some(vec2(1218.0, 84.0));
            app.add_view_menu(docking::Zone::Right);
            app.stage_opts.grid = true;
            app.stage_opts.prop_grid = true;
        } else if ws == "Pencil Tool" || ws == "Pencil Dialog" || ws == "Brush Tool" || ws == "Brush Dialog" || ws == "Brush Dual" {
            // Tool Properties of the Pencil / Brush, a line drawn with it, or its Properties dialog
            let pencil = ws.starts_with("Pencil");
            app.run(commands::Cmd::SetTool(if pencil { app::Tool::Pencil } else { app::Tool::Brush }));
            app.right_tab = RightTab::Tool;
            if !pencil {
                app.apply_brush_preset_new(10);
            }
            app.color = [20, 20, 20];
            if ws.ends_with("Dialog") || ws == "Brush Dual" {
                app.brush_props_open = true;
                if ws == "Brush Dual" {
                    app.brush.look.dual_on = true;
                    app.brush.tab = 3;
                }
                if pencil {
                    app.pencil.popup = Some(false);
                }
            }
        } else if ws == "Tools Manager" {
            app.open_toolbar_manager(docking::Toolbar::Tools);
        } else if ws == "Toolbar Manager" {
            app.open_toolbar_manager(docking::Toolbar::Storyboard);
            if let Some(m) = app.tb_manager.as_mut() {
                m.sel_bar = Some(6);
                m.sel_avail = Some("tb_export_pdf");
            }
        } else if ws == "View Menu" {
            // Colour opened as a window, and the right-click menu of the Layers tab
            app.float_view(docking::View::Colour);
            app.menu_at = Some(vec2(870.0, 84.0));
            app.view_menu(docking::View::Layers);
        } else if ws == "Light Table" {
            // a drawing on BG and one on A, A selected, Light Table on
            let sel = app.sel;
            let ids: Vec<model::Id> = app.panel().layers.iter().map(|l| l.id).collect();
            for (k, id) in ids.iter().enumerate() {
                app.layer = *id;
                app.color = if k == 0 { [200, 30, 30] } else { [30, 60, 200] };
                let y0 = 260.0 + k as f32 * 160.0;
                let mut rec = app.new_vstroke((0..30).map(|i| vector_pt(300.0 + i as f32 * 22.0, y0 + (i as f32 * 0.5).sin() * 60.0)).collect());
                rec.size = 14.0;
                app.add_vstroke(sel, *id, rec);
            }
            app.color = [0, 0, 0];
            app.layer = ids[0];
            app.light_table = true;
        } else if ws == "New Layer" {
            app.new_density = 2.0;
            app.new_layer_dlg = Some(true);
        } else if ws == "Sharp Zoom" {
            // a vector line and a 200 % bitmap line side by side, zoomed in
            let (sel, w, h) = (app.sel, app.proj.width as f32, app.proj.height as f32);
            app.run(commands::Cmd::NewLayer);
            let mut rec = app.new_vstroke((0..12).map(|i| vector_pt(w / 2.0 - 60.0 + i as f32 * 4.0, h / 2.0 - 40.0 + (i as f32 * 0.9).sin() * 18.0)).collect());
            rec.size = 6.0;
            let lid = app.layer;
            app.add_vstroke(sel, lid, rec.clone());
            app.new_density = 2.0;
            app.run(commands::Cmd::NewBitmapLayer);
            let bid = app.layer;
            for p in rec.points.iter_mut() {
                p.y += 50.0;
            }
            let (pw, ph) = (app.proj.width, app.proj.height);
            if let Some(l) = app.proj.panel_mut(sel).and_then(|p| p.layer_mut(bid)) {
                let px = std::sync::Arc::make_mut(l.pixels.get_or_insert_with(|| std::sync::Arc::new(vec![0u8; (pw * ph * 4) as usize])));
                vector::draw_onto(px, pw, ph, &rec, &[]);
                hires::add_stroke(l, pw, ph, &rec);
            }
            app.fit_pending = false;
            app.view.zoom = 6.0;
            app.view.pan = vec2(w / 2.0 - 20.0, h / 2.0);
        } else if ws == "Camera" || ws == "Function Editor" {
            // the Camera tool's properties (and its Function Editor) with a sample camera move
            app.right_tab = RightTab::Tool;
            app.run(commands::Cmd::SetTool(Tool::Camera));
            app.run(commands::Cmd::CamKeyBegin);
            let d = app.panel().duration.max(2);
            app.frame = app.proj.panel_start(app.sel) + d - 1;
            app.cam_edit(|k, w, h| {
                camprops::set_param(k, 0, 160.0, w, h);
                camprops::set_param(k, 2, 3.0, w, h);
                camprops::set_param(k, 3, 8.0, w, h);
            });
            app.panel_mut().camera_ease_in = 6;
            app.panel_mut().camera_ease_out = 6;
            app.fe_open = ws == "Function Editor";
        } else if let Some(rest) = ws.strip_prefix("Preferences") {
            app.open_prefs();
            // "Preferences:Advanced" opens that tab
            let tab = rest.trim_start_matches(':');
            if let Some(i) = prefs::TABS.iter().position(|t| *t == tab) {
                app.prefs_tab = i;
            }
        } else {
            app.docking.pending = Some(ws.clone());
        }
    }
    let mut ui = Ui::new();
    let mut gather = InputGather::new();
    let mut player = Player { sound: None };
    let mut tester = test.as_ref().map(|p| selftest::SelfTest::new(p));
    prevent_quit();
    let mut n: u64 = 0;
    loop {
        n += 1;
        if n == 3 {
            app.bg.gpu = display::gl_renderer();
        }
        if n == 30 && mode == RunMode::Normal {
            display::startup_ok(&app.bg.gpu);
        }
        app.poll_background();
        app.poll_detail();
        if n == 2 {
            platform::install();
            if mode != RunMode::Normal {
                platform::send_to_back();
            }
        }
        app.tex.frame = n;
        app.tex.uploads = 0;
        let mut inp = gather.gather();
        if let Some(t) = &mut tester {
            t.drive(&mut app, &ui, &mut inp);
        }
        ui.begin(inp);
        app.tick_playback();
        app.sync_prefs();
        app.preload();
        frame(&mut app, &mut ui);
        ui.end();
        player.handle(&mut app).await;
        app.autosave_tick();
        if let Some(t) = &mut tester {
            if t.check(&mut app, &mut ui) {
                break;
            }
        }
        if let Some(path) = &shot {
            if n >= 120 {
                let img = get_screen_data();
                let mut flipped = img.bytes.clone();
                for px in flipped.chunks_exact_mut(4) {
                    px[3] = 255;
                }
                let out = Image { bytes: flipped, width: img.width, height: img.height };
                if let Some(dir) = std::path::Path::new(path).parent() {
                    let _ = std::fs::create_dir_all(dir);
                }
                out.export_png(path);
                break;
            }
        }
        if is_quit_requested() || app.quit {
            app.save_now_blocking();
            app.save_layout();
            break;
        }
        next_frame().await;
    }
    if let Some(s) = player.sound.take() {
        stop_sound(&s);
    }
    std::process::exit(0);
}
