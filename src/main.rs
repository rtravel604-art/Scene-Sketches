//! Scene Sketches - a storyboard and animatic app.
//!
//! Options:
//!   --screenshot <file.png>   draw about 120 frames, save the window as PNG and exit
//!   --self-test <file.json>   drive the app with scripted input, check the core loop, write results and exit
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
mod app;
mod audio;
mod camera;
mod commands;
mod contour;
mod dock;
mod docking;
mod export;
mod io;
mod model;
mod paintui;
mod panels;
mod platform;
mod raster;
mod selftest;
mod side;
mod stage;
mod ui;
mod vector;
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

fn conf() -> Conf {
    Conf { window_title: APP_TITLE.to_string(), window_width: 1440, window_height: 900, window_resizable: true, high_dpi: false, ..Default::default() }
}

/// Lay out and draw one frame of the whole workspace.
fn frame(app: &mut App, ui: &mut Ui) {
    let (sw, sh) = (screen_width(), screen_height());
    clear_background(C_WINDOW);
    let bar_top = MENU_H + PROPS_H + TOOLBAR_H;
    let overlays_open = app.menu_open.is_some() || app.modal.is_some() || app.ctx_menu.is_some();

    if !overlays_open {
        app.shortcuts(ui);
    }
    // files dropped on the window: projects open, sounds are imported
    for f in ui.inp.files.clone() {
        let ext = f.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        if ext == "scenesketch" || ext == "inkreel" {
            app.open_path(&f);
        } else {
            app.import_sound_file(&f);
        }
    }

    if app.docking.layout.chrome {
        app.menu_bar(ui);
        app.props_bar(ui);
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
            if !app.playing || !audio::has_audio(&app.proj) {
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
    macroquad::Window::from_config(conf(), amain(shot, test));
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
    if let Some(ws) = START_WS.get() {
        app.docking.pending = Some(ws.clone());
    }
    let mut ui = Ui::new();
    let mut gather = InputGather::new();
    let mut player = Player { sound: None };
    let mut tester = test.as_ref().map(|p| selftest::SelfTest::new(p));
    prevent_quit();
    let mut n: u64 = 0;
    loop {
        n += 1;
        if n == 2 {
            platform::install();
            if mode != RunMode::Normal {
                platform::send_to_back();
            }
        }
        app.tex.frame = n;
        let mut inp = gather.gather();
        if let Some(t) = &mut tester {
            t.drive(&mut app, &ui, &mut inp);
        }
        ui.begin(inp);
        app.tick_playback();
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
