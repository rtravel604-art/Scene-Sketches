//! Extended exporters & PDF profile/analysis system:
//! - PDF Layout Profiles (`pdfoptions.xml` + `.sbpdf` import/export), Document Security, Analysis, and per-panel PDF export
//! - Export Bitmap (`.jpg`, `.tga`, `.psd` layered, `.png`)
//! - Export Audio (`.wav`, per-track/merged, break per project/scene/sequence/act, rate/depth/channels)
//! - Export Layout (`.psd`/`.tga`/`.jpg`/`.png`, per-layer or combined, camera frames & labels)
//! - Export Current Image (`.tga`, `.jpg`, `.psd`, `.png`)

use crate::audio;
use crate::export::{self, ColourSpace, ExportRange, Pdf, Progress, pdf_str, text_w, wrap};
use crate::model::{CameraKey, Id, Panel, PanelPdfOverride, Project, Scene, timecode};
use crate::movie_enc::{self, PsdLayer};
use crate::raster;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::Ordering;

pub(crate) fn open_path_in_shell(target: &Path, allow_open: bool) {
    if !allow_open {
        return;
    }
    #[cfg(windows)]
    let _ = Command::new("cmd").arg("/C").arg("start").arg("").arg(target).spawn();
}

pub(crate) fn sanitize_stem(s: &str) -> String {
    let t: String = s.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect();
    if t.is_empty() { "export".into() } else { t }
}

pub(crate) fn default_docs_dir() -> String {
    std::env::var("USERPROFILE").map(|u| format!("{u}\\Documents")).unwrap_or_else(|_| ".".into())
}

// ================================================================ SHARED RGBA / CAMERA DRAWING

fn set_px(rgba: &mut [u8], w: u32, h: u32, x: i32, y: i32, col: [u8; 4]) {
    if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 {
        return;
    }
    let i = ((y as u32 * w + x as u32) * 4) as usize;
    let a = col[3] as f32 / 255.0;
    let inv = 1.0 - a;
    rgba[i] = (rgba[i] as f32 * inv + col[0] as f32 * a).round().clamp(0.0, 255.0) as u8;
    rgba[i + 1] = (rgba[i + 1] as f32 * inv + col[1] as f32 * a).round().clamp(0.0, 255.0) as u8;
    rgba[i + 2] = (rgba[i + 2] as f32 * inv + col[2] as f32 * a).round().clamp(0.0, 255.0) as u8;
    rgba[i + 3] = rgba[i + 3].max(col[3]);
}

fn draw_line_rgba(rgba: &mut [u8], w: u32, h: u32, x0: f32, y0: f32, x1: f32, y1: f32, col: [u8; 4], thick: i32) {
    let steps = ((x1 - x0).abs().max((y1 - y0).abs()).ceil() as i32).max(1);
    for s in 0..=steps {
        let t = s as f32 / steps as f32;
        let cx = (x0 + (x1 - x0) * t).round() as i32;
        let cy = (y0 + (y1 - y0) * t).round() as i32;
        for dy in -thick / 2..=(thick - 1) / 2 {
            for dx in -thick / 2..=(thick - 1) / 2 {
                set_px(rgba, w, h, cx + dx, cy + dy, col);
            }
        }
    }
}

fn camera_corners(w: f32, h: f32, cam: &CameraKey) -> [(f32, f32); 4] {
    let hw = (w * 0.5) / cam.eff_zoom();
    let hh = (h * 0.5) / cam.eff_zoom();
    let ang = cam.rotation.to_radians();
    let (ca, sa) = (ang.cos(), ang.sin());
    let (cx, cy) = (cam.x, cam.y);
    let corners = [(-hw, -hh), (hw, -hh), (hw, hh), (-hw, hh)];
    corners.map(|(px, py)| (cx + px * ca - py * sa, cy + px * sa + py * ca))
}

fn draw_camera_quad(rgba: &mut [u8], w: u32, h: u32, corners: [(f32, f32); 4], col: [u8; 4], label: Option<&str>, font: Option<&fontdue::Font>) {
    for i in 0..4 {
        let a = corners[i];
        let b = corners[(i + 1) % 4];
        draw_line_rgba(rgba, w, h, a.0, a.1, b.0, b.1, col, 2);
    }
    if let Some(lbl) = label {
        let x = (corners[0].0.round() as i32).clamp(2, (w as i32 - 20).max(2));
        let y = (corners[0].1.round() as i32).clamp(2, (h as i32 - 20).max(2));
        movie_enc::draw_label_on_rgba(rgba, w, h, font, lbl, x, y, 16.0, [255, 255, 255], Some([col[0], col[1], col[2], 230]));
    }
}

fn draw_camera_path(rgba: &mut [u8], w: u32, h: u32, keys: &[CameraKey], sx: f32, sy: f32) {
    if keys.len() < 2 {
        return;
    }
    let pts: Vec<(f32, f32)> = keys.iter().map(|k| (k.x * sx, k.y * sy)).collect();
    for pair in pts.windows(2) {
        draw_line_rgba(rgba, w, h, pair[0].0, pair[0].1, pair[1].0, pair[1].1, [70, 150, 240, 220], 2);
    }
}

/// Drawable layer images of a panel in bottom-to-top render order.
fn render_panel_layers_rgba(panel: &Panel, w: u32, h: u32) -> Vec<(String, u8, bool, Vec<u8>)> {
    let mut out = vec![];
    for &(li, eff_op) in &panel.render_stack() {
        let l = &panel.layers[li];
        if let Some(px) = &l.pixels {
            if px.len() == (w * h * 4) as usize {
                out.push((l.name.clone(), (eff_op.clamp(0.0, 1.0) * 255.0).round() as u8, l.visible, px.as_ref().clone()));
            }
        }
    }
    out
}

fn composite_white_or_alpha(panel: &Panel, w: u32, h: u32, transparent: bool) -> Vec<u8> {
    raster::composite(panel, w, h, if transparent { None } else { Some([255, 255, 255]) })
}

fn write_image_by_ext(path: &Path, rgba: &[u8], w: u32, h: u32, transparent: bool, psd_layers: &[PsdLayer<'_>]) -> Result<(), String> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("png").to_ascii_lowercase();
    match ext.as_str() {
        "jpg" | "jpeg" => movie_enc::write_jpeg_file(path, rgba, w, h, 92),
        "tga" => movie_enc::write_tga_file(path, rgba, w, h, transparent),
        "psd" => movie_enc::write_psd_file(path, w, h, rgba, psd_layers),
        _ => movie_enc::write_png_file(path, rgba, w, h, transparent),
    }
}

// ================================================================ RANGE HELPERS

struct SelectedPanelInfo<'a> {
    seq_idx: usize,
    scene: &'a Scene,
    panel_idx: usize,
    panel: &'a Panel,
    global_start_frame: u32,
}

fn collect_panels<'a>(p: &'a Project, sel_panel: Id, range: ExportRange, selected_scenes: &[Id]) -> Vec<SelectedPanelInfo<'a>> {
    let cur_scene_id = p.scene_of(sel_panel).map(|s| s.id);
    let mut out = vec![];
    let mut gf = 0u32;
    for (seq_idx, seq) in p.sequences.iter().enumerate() {
        for sc in &seq.scenes {
            for (pi, pn) in sc.panels.iter().enumerate() {
                let keep = match range {
                    ExportRange::All => true,
                    ExportRange::SelectedScenes => selected_scenes.contains(&sc.id),
                    ExportRange::CurrentScene => Some(sc.id) == cur_scene_id,
                    ExportRange::CurrentPanel => pn.id == sel_panel,
                    ExportRange::TrackedPanels => pn.revised,
                };
                if keep {
                    out.push(SelectedPanelInfo {
                        seq_idx,
                        scene: sc,
                        panel_idx: pi,
                        panel: pn,
                        global_start_frame: gf,
                    });
                }
                gf += pn.duration;
            }
        }
    }
    out
}

// ================================================================ EXPORT BITMAP

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BitmapFormat {
    Jpeg,
    Targa,
    Psd,
    Png,
}

impl BitmapFormat {
    pub const ALL: [BitmapFormat; 4] = [BitmapFormat::Jpeg, BitmapFormat::Targa, BitmapFormat::Psd, BitmapFormat::Png];
    pub fn label(self) -> &'static str {
        match self {
            BitmapFormat::Jpeg => "Jpeg (*.jpg)",
            BitmapFormat::Targa => "Targa (*.tga)",
            BitmapFormat::Psd => "Photoshop (*.psd)",
            BitmapFormat::Png => "Portable Network Graphics (*.png)",
        }
    }
    pub fn ext(self) -> &'static str {
        match self {
            BitmapFormat::Jpeg => "jpg",
            BitmapFormat::Targa => "tga",
            BitmapFormat::Psd => "psd",
            BitmapFormat::Png => "png",
        }
    }
    pub fn supports_alpha(self) -> bool {
        !matches!(self, BitmapFormat::Jpeg)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BitmapRes {
    Full,
    Half,
    Quarter,
    Double,
    Custom,
}

impl BitmapRes {
    pub const ALL: [BitmapRes; 5] = [BitmapRes::Full, BitmapRes::Half, BitmapRes::Quarter, BitmapRes::Double, BitmapRes::Custom];
    pub fn label(self, pw: u32, ph: u32) -> String {
        match self {
            BitmapRes::Full => format!("Full Size ({pw} x {ph})"),
            BitmapRes::Half => format!("Half Size ({} x {})", (pw / 2).max(16), (ph / 2).max(16)),
            BitmapRes::Quarter => format!("Quarter Size ({} x {})", (pw / 4).max(16), (ph / 4).max(16)),
            BitmapRes::Double => format!("Double Size ({} x {})", (pw * 2).min(4096), (ph * 2).min(4096)),
            BitmapRes::Custom => "Custom Size".into(),
        }
    }
    pub fn dims(self, pw: u32, ph: u32, cw: u32, ch: u32) -> (u32, u32) {
        match self {
            BitmapRes::Full => (pw, ph),
            BitmapRes::Half => ((pw / 2).max(16), (ph / 2).max(16)),
            BitmapRes::Quarter => ((pw / 4).max(16), (ph / 4).max(16)),
            BitmapRes::Double => ((pw * 2).min(4096), (ph * 2).min(4096)),
            BitmapRes::Custom => (cw.clamp(16, 4096), ch.clamp(16, 4096)),
        }
    }
}

#[derive(Clone, Debug)]
pub struct BitmapExportOpts {
    pub dest_dir: String,
    pub file_pattern: String,
    pub fmt: BitmapFormat,
    pub preserve_layers: bool,
    pub res: BitmapRes,
    pub custom_w: u32,
    pub custom_h: u32,
    pub zoom_pct: u32,
    pub colour_space: ColourSpace,
    pub transparent_bg: bool,
    pub print_camera_frame: bool,
    pub print_all_camera_frames: bool,
    pub rectify_static_camera: bool,
    pub include_camera_path: bool,
    pub allow_camera_scaling: bool,
    pub maintain_size_through_scene: bool,
    pub expand_to_scene_camera: bool,
    pub expand_to_artwork: bool,
    pub expand_pct: u32,
    pub export_all_snapshots: bool,
    pub snapshot_pattern: String,
    pub range: ExportRange,
    pub selected_scenes: Vec<Id>,
    pub burn_scene_panel: bool,
    pub cap_source: export::CaptionSource,
    pub cap_font: String,
    pub cap_height_pct: u32,
    pub cap_pos: export::CaptionPos,
    pub cap_max_lines: u32,
    pub cap_text_color: [u8; 3],
    pub cap_use_bg: bool,
    pub cap_bg_color: [u8; 3],
    pub open_after: bool,
}

impl Default for BitmapExportOpts {
    fn default() -> Self {
        Self {
            dest_dir: default_docs_dir(),
            file_pattern: String::new(),
            fmt: BitmapFormat::Jpeg,
            preserve_layers: true,
            res: BitmapRes::Full,
            custom_w: 1920,
            custom_h: 1080,
            zoom_pct: 85,
            colour_space: ColourSpace::Project,
            transparent_bg: true,
            print_camera_frame: true,
            print_all_camera_frames: false,
            rectify_static_camera: false,
            include_camera_path: true,
            allow_camera_scaling: true,
            maintain_size_through_scene: false,
            expand_to_scene_camera: false,
            expand_to_artwork: false,
            expand_pct: 10,
            export_all_snapshots: false,
            snapshot_pattern: "-#".into(),
            range: ExportRange::All,
            selected_scenes: vec![],
            burn_scene_panel: false,
            cap_source: export::CaptionSource::None,
            cap_font: "Arial".into(),
            cap_height_pct: 3,
            cap_pos: export::CaptionPos::BottomCentre,
            cap_max_lines: 2,
            cap_text_color: [255, 255, 255],
            cap_use_bg: true,
            cap_bg_color: [0, 0, 0],
            open_after: true,
        }
    }
}

pub fn export_bitmap(p: &Project, sel_panel: Id, opts: &BitmapExportOpts, prog: &Progress, allow_open: bool) -> Result<String, String> {
    let items = collect_panels(p, sel_panel, opts.range, &opts.selected_scenes);
    if items.is_empty() {
        return Err("No panels in selected Export Range".into());
    }
    prog.total.store(items.len() as u32, Ordering::Relaxed);
    let dest = PathBuf::from(&opts.dest_dir);
    std::fs::create_dir_all(&dest).map_err(|e| format!("Can't create folder {}: {e}", dest.display()))?;

    let (base_w, base_h) = opts.res.dims(p.width, p.height, opts.custom_w, opts.custom_h);
    let alpha = opts.transparent_bg && opts.fmt.supports_alpha();
    let font = movie_enc::load_export_font(&opts.cap_font);
    let prefix = if opts.file_pattern.trim().is_empty() { sanitize_stem(&p.name) } else { sanitize_stem(opts.file_pattern.trim()) };
    let mut count = 0usize;

    for item in items {
        let pn = item.panel;
        let (pw, ph) = (p.width, p.height);
        let static_cam = pn.camera_keys.len() == 1;
        let use_rectified = opts.rectify_static_camera && static_cam;

        let mut comp = composite_white_or_alpha(pn, pw, ph, alpha);
        if use_rectified {
            comp = export::camera_frame(&comp, pw, ph, &pn.camera_keys[0]);
        }

        // Compute scale factor honoring camera scaling + zoom level
        let min_cam_scale = pn.camera_keys.iter().map(|k| k.eff_zoom()).fold(1.0f32, f32::min).clamp(0.25, 2.0);
        let cam_mul = if opts.allow_camera_scaling && min_cam_scale > 1.0 { min_cam_scale } else { 1.0 };
        let zoom_mul = (opts.zoom_pct.clamp(10, 400) as f32 / 85.0).clamp(0.25, 2.5);
        let (rw, rh) = (
            ((base_w as f32 * cam_mul * zoom_mul).round() as u32).clamp(16, 4096),
            ((base_h as f32 * cam_mul * zoom_mul).round() as u32).clamp(16, 4096),
        );

        let mut out_rgba = movie_enc::resize_rgba(&comp, pw, ph, rw, rh);

        // Prepare PSD layers when PSD + Preserve Layers
        let mut owned_layers: Vec<(String, u8, bool, Vec<u8>)> = vec![];
        if opts.fmt == BitmapFormat::Psd && opts.preserve_layers {
            if !alpha {
                owned_layers.push(("Background".into(), 255, true, vec![255u8; (rw * rh * 4) as usize]));
            }
            for (name, op, vis, lpx) in render_panel_layers_rgba(pn, pw, ph) {
                let mut lbuf = lpx;
                if use_rectified {
                    lbuf = export::camera_frame(&lbuf, pw, ph, &pn.camera_keys[0]);
                }
                let scaled = movie_enc::resize_rgba(&lbuf, pw, ph, rw, rh);
                owned_layers.push((name, op, vis, scaled));
            }
        }

        // Camera frame layer / overlay
        let mut cam_layer = if opts.fmt == BitmapFormat::Psd && opts.preserve_layers && opts.print_camera_frame && !pn.camera_keys.is_empty() {
            Some(vec![0u8; (rw * rh * 4) as usize])
        } else {
            None
        };
        if !use_rectified && !pn.camera_keys.is_empty() && (opts.print_camera_frame || opts.print_all_camera_frames || opts.include_camera_path) {
            let sx = rw as f32 / pw as f32;
            let sy = rh as f32 / ph as f32;
            let target = cam_layer.as_deref_mut().unwrap_or(&mut out_rgba);
            if opts.print_all_camera_frames {
                for (ki, k) in pn.camera_keys.iter().enumerate() {
                    let mut ks = k.clone();
                    ks.x *= sx;
                    ks.y *= sy;
                    let col = if ki == 0 { [50, 200, 90, 240] } else if ki + 1 == pn.camera_keys.len() { [230, 70, 70, 240] } else { [70, 140, 245, 240] };
                    draw_camera_quad(target, rw, rh, camera_corners(rw as f32, rh as f32, &ks), col, None, None);
                }
            } else if opts.print_camera_frame {
                let first = &pn.camera_keys[0];
                let mut f1 = first.clone();
                f1.x *= sx;
                f1.y *= sy;
                draw_camera_quad(target, rw, rh, camera_corners(rw as f32, rh as f32, &f1), [50, 200, 90, 240], None, None);
                if pn.camera_keys.len() > 1 {
                    let last = pn.camera_keys.last().unwrap();
                    let mut f2 = last.clone();
                    f2.x *= sx;
                    f2.y *= sy;
                    draw_camera_quad(target, rw, rh, camera_corners(rw as f32, rh as f32, &f2), [230, 70, 70, 240], None, None);
                }
            }
            if opts.include_camera_path && pn.camera_keys.len() > 1 {
                draw_camera_path(target, rw, rh, &pn.camera_keys, sx, sy);
            }
        }
        if let Some(cl) = cam_layer {
            // Composite onto merged image too so PSD thumbnail matches
            for (d, s) in out_rgba.chunks_exact_mut(4).zip(cl.chunks_exact(4)) {
                if s[3] > 0 {
                    d.copy_from_slice(s);
                }
            }
            owned_layers.push(("Camera Move".into(), 255, true, cl));
        }

        // Burn-In & Captions
        if opts.burn_scene_panel || opts.cap_source != export::CaptionSource::None {
            let cap_txt = match opts.cap_source {
                export::CaptionSource::None => "",
                export::CaptionSource::Dialogue => pn.dialogue.as_str(),
                export::CaptionSource::ActionNotes => pn.action.as_str(),
                export::CaptionSource::Slugging => pn.slugging.as_str(),
                export::CaptionSource::Notes => pn.notes.as_str(),
            };
            let mut mopts = export::MovieExportOpts::default();
            mopts.burn_tc = false;
            mopts.burn_dur = false;
            mopts.burn_scene_panel = opts.burn_scene_panel;
            mopts.cap_source = opts.cap_source;
            mopts.cap_font = opts.cap_font.clone();
            mopts.cap_height_pct = opts.cap_height_pct;
            mopts.cap_pos = opts.cap_pos;
            mopts.cap_max_lines = opts.cap_max_lines;
            mopts.cap_text_color = opts.cap_text_color;
            mopts.cap_use_bg = opts.cap_use_bg;
            mopts.cap_bg_color = opts.cap_bg_color;
            let meta = movie_enc::FrameOverlayMeta {
                global_frame: item.global_start_frame,
                panel_elapsed: 0,
                scene_elapsed: 0,
                seq_elapsed: 0,
                fps: p.fps,
                scene_name: &item.scene.name,
                panel_num: item.panel_idx + 1,
                panel_count: item.scene.panels.len(),
                caption_text: cap_txt,
            };
            movie_enc::apply_frame_overlays(&mut out_rgba, rw, rh, &meta, &mopts, font.as_ref());
        }

        let psd_refs: Vec<PsdLayer<'_>> = owned_layers
            .iter()
            .map(|(n, op, vis, buf)| PsdLayer { name: n.clone(), rgba: buf.as_slice(), opacity: *op, visible: *vis })
            .collect();
        let fpath = dest.join(format!("{}-{}-{}.{}", prefix, sanitize_stem(&item.scene.name), item.panel_idx + 1, opts.fmt.ext()));
        write_image_by_ext(&fpath, &out_rgba, rw, rh, alpha, &psd_refs)?;
        count += 1;
        prog.done.fetch_add(1, Ordering::Relaxed);
    }

    open_path_in_shell(&dest, allow_open && opts.open_after);
    Ok(format!("Exported {} bitmap {} file{}", count, opts.fmt.ext().to_uppercase(), if count == 1 { "" } else { "s" }))
}

// ================================================================ EXPORT CURRENT IMAGE

#[derive(Clone, Debug)]
pub struct CurrentImageOpts {
    pub path: PathBuf,
    pub preserve_layers: bool,
    pub transparent_bg: bool,
}

pub fn export_current_image(p: &Project, panel_id: Id, opts: &CurrentImageOpts) -> Result<String, String> {
    let Some(panel) = p.panel(panel_id) else {
        return Err("No active panel selected".into());
    };
    let ext = opts.path.extension().and_then(|e| e.to_str()).unwrap_or("png").to_ascii_lowercase();
    let alpha = opts.transparent_bg && ext != "jpg" && ext != "jpeg";
    let rgba = composite_white_or_alpha(panel, p.width, p.height, alpha);
    let mut owned_layers: Vec<(String, u8, bool, Vec<u8>)> = vec![];
    if ext == "psd" && opts.preserve_layers {
        if !alpha {
            owned_layers.push(("Background".into(), 255, true, vec![255u8; (p.width * p.height * 4) as usize]));
        }
        owned_layers.extend(render_panel_layers_rgba(panel, p.width, p.height));
    }
    let psd_refs: Vec<PsdLayer<'_>> = owned_layers
        .iter()
        .map(|(n, op, vis, buf)| PsdLayer { name: n.clone(), rgba: buf.as_slice(), opacity: *op, visible: *vis })
        .collect();
    if let Some(par) = opts.path.parent() {
        let _ = std::fs::create_dir_all(par);
    }
    write_image_by_ext(&opts.path, &rgba, p.width, p.height, alpha, &psd_refs)?;
    Ok(format!("Current image saved: {}", opts.path.display()))
}

// ================================================================ EXPORT AUDIO (.WAV)

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AudioTrackMode {
    Individually,
    Merged,
    Both,
}

impl AudioTrackMode {
    pub const ALL: [AudioTrackMode; 3] = [AudioTrackMode::Individually, AudioTrackMode::Merged, AudioTrackMode::Both];
    pub fn label(self) -> &'static str {
        match self {
            AudioTrackMode::Individually => "Process Audio Tracks Individually",
            AudioTrackMode::Merged => "Merge All Audio Tracks",
            AudioTrackMode::Both => "Process Audio Tracks Individually and Merged",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AudioBreakMode {
    DontBreak,
    PerScene,
    PerSequence,
    PerAct,
}

impl AudioBreakMode {
    pub const ALL: [AudioBreakMode; 4] = [AudioBreakMode::DontBreak, AudioBreakMode::PerScene, AudioBreakMode::PerSequence, AudioBreakMode::PerAct];
    pub fn label(self) -> &'static str {
        match self {
            AudioBreakMode::DontBreak => "Don't Break Sounds",
            AudioBreakMode::PerScene => "Break Sound Per Scene",
            AudioBreakMode::PerSequence => "Break Sound Per Sequence",
            AudioBreakMode::PerAct => "Break Sound Per Act",
        }
    }
}

#[derive(Clone, Debug)]
pub struct AudioExportOpts {
    pub dest_dir: String,
    pub file_pattern: String,
    pub track_mode: AudioTrackMode,
    pub break_mode: AudioBreakMode,
    pub sample_rate: u32,
    pub bits: u16,
    pub stereo: bool,
    pub range: ExportRange,
    pub selected_scenes: Vec<Id>,
    pub open_after: bool,
}

impl Default for AudioExportOpts {
    fn default() -> Self {
        Self {
            dest_dir: default_docs_dir(),
            file_pattern: "%t-A%n.wav".into(),
            track_mode: AudioTrackMode::Merged,
            break_mode: AudioBreakMode::DontBreak,
            sample_rate: 48000,
            bits: 16,
            stereo: true,
            range: ExportRange::All,
            selected_scenes: vec![],
            open_after: true,
        }
    }
}

pub fn export_audio(p: &Project, sel_panel: Id, opts: &AudioExportOpts, prog: &Progress, allow_open: bool) -> Result<String, String> {
    if p.audio_tracks.is_empty() {
        return Err("No audio tracks in project".into());
    }
    let cur_scene_id = p.scene_of(sel_panel).map(|s| s.id);
    // Build time spans (label, from_sec, to_sec) inside selected range
    let mut scene_spans: Vec<(String, String, String, f64, f64)> = vec![];
    let mut gf = 0u32;
    for seq in &p.sequences {
        for sc in &seq.scenes {
            let start_f = gf;
            let dur: u32 = sc.panels.iter().map(|pn| pn.duration).sum();
            gf += dur;
            let keep = match opts.range {
                ExportRange::SelectedScenes => opts.selected_scenes.contains(&sc.id),
                ExportRange::CurrentScene => Some(sc.id) == cur_scene_id,
                _ => true,
            };
            if keep && dur > 0 {
                let act_name = if seq.act.trim().is_empty() { "Act1".into() } else { seq.act.clone() };
                scene_spans.push((act_name, seq.name.clone(), sc.name.clone(), p.seconds(start_f), p.seconds(start_f + dur)));
            }
        }
    }
    if scene_spans.is_empty() {
        return Err("Nothing in the chosen Export Range".into());
    }

    let spans: Vec<(String, f64, f64)> = match opts.break_mode {
        AudioBreakMode::DontBreak => {
            let from = scene_spans.iter().map(|s| s.3).fold(f64::MAX, f64::min);
            let to = scene_spans.iter().map(|s| s.4).fold(0.0, f64::max).max(if opts.range == ExportRange::All { audio::audio_end(p) } else { 0.0 });
            vec![("All".into(), from, to.max(from + 0.05))]
        }
        AudioBreakMode::PerScene => scene_spans.iter().map(|(_, _, sc, a, b)| (format!("Sc{}", sanitize_stem(sc)), *a, *b)).collect(),
        AudioBreakMode::PerSequence => {
            let mut v: Vec<(String, f64, f64)> = vec![];
            for (_, sq, _, a, b) in &scene_spans {
                let tag = format!("Seq{}", sanitize_stem(sq));
                if v.last().map(|x| x.0 == tag).unwrap_or(false) {
                    v.last_mut().unwrap().2 = *b;
                } else {
                    v.push((tag, *a, *b));
                }
            }
            v
        }
        AudioBreakMode::PerAct => {
            let mut v: Vec<(String, f64, f64)> = vec![];
            for (act, _, _, a, b) in &scene_spans {
                let tag = sanitize_stem(act);
                if v.last().map(|x| x.0 == tag).unwrap_or(false) {
                    v.last_mut().unwrap().2 = *b;
                } else {
                    v.push((tag, *a, *b));
                }
            }
            v
        }
    };

    let mut targets: Vec<(Option<usize>, String)> = vec![];
    if matches!(opts.track_mode, AudioTrackMode::Individually | AudioTrackMode::Both) {
        for (i, t) in p.audio_tracks.iter().enumerate() {
            targets.push((Some(i), sanitize_stem(&t.name)));
        }
    }
    if matches!(opts.track_mode, AudioTrackMode::Merged | AudioTrackMode::Both) {
        targets.push((None, "Mix".into()));
    }

    prog.total.store((spans.len() * targets.len()) as u32, Ordering::Relaxed);
    let dest = PathBuf::from(&opts.dest_dir);
    std::fs::create_dir_all(&dest).map_err(|e| format!("Can't create folder {}: {e}", dest.display()))?;
    let stem = opts.file_pattern.trim().trim_end_matches(".wav").replace("%t", &sanitize_stem(&p.name));
    let mut written = 0usize;

    for (ti, tname) in &targets {
        for (si, (seg, from, to)) in spans.iter().enumerate() {
            let mix = audio::mix_tracks(p, *ti, *from, *to);
            let wav = audio::encode_wav_fmt(&mix, opts.sample_rate, opts.bits, opts.stereo);
            let name = stem.replace("%n", &format!("{:02}", si + 1));
            let fname = if opts.break_mode == AudioBreakMode::DontBreak && targets.len() == 1 {
                format!("{}.wav", sanitize_stem(&name))
            } else if opts.break_mode == AudioBreakMode::DontBreak {
                format!("{}_{}.wav", sanitize_stem(&name), tname)
            } else if targets.len() == 1 {
                format!("{}_{}.wav", sanitize_stem(&name), seg)
            } else {
                format!("{}_{}_{}.wav", sanitize_stem(&name), tname, seg)
            };
            std::fs::write(dest.join(fname), wav).map_err(|e| format!("Can't write WAV: {e}"))?;
            written += 1;
            prog.done.fetch_add(1, Ordering::Relaxed);
        }
    }
    open_path_in_shell(&dest, allow_open && opts.open_after);
    Ok(format!("Exported {} WAV file{}", written, if written == 1 { "" } else { "s" }))
}

// ================================================================ EXPORT LAYOUT

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayoutBaseSize {
    Full,
    Half,
    Quarter,
}

impl LayoutBaseSize {
    pub const ALL: [LayoutBaseSize; 3] = [LayoutBaseSize::Full, LayoutBaseSize::Half, LayoutBaseSize::Quarter];
    pub fn label(self, pw: u32, ph: u32) -> String {
        match self {
            LayoutBaseSize::Full => format!("Full Size ({pw} x {ph})"),
            LayoutBaseSize::Half => format!("Half Size ({} x {})", (pw / 2).max(16), (ph / 2).max(16)),
            LayoutBaseSize::Quarter => format!("Quarter Size ({} x {})", (pw / 4).max(16), (ph / 4).max(16)),
        }
    }
    pub fn dims(self, pw: u32, ph: u32) -> (u32, u32) {
        match self {
            LayoutBaseSize::Full => (pw, ph),
            LayoutBaseSize::Half => ((pw / 2).max(16), (ph / 2).max(16)),
            LayoutBaseSize::Quarter => ((pw / 4).max(16), (ph / 4).max(16)),
        }
    }
}

#[derive(Clone, Debug)]
pub struct LayoutExportOpts {
    pub dest_dir: String,
    pub file_pattern: String,
    pub fmt: BitmapFormat,
    pub transparent_bg: bool,
    pub base_size: LayoutBaseSize,
    pub colour_space: ColourSpace,
    pub expand_render_area: bool,
    pub expand_pct: u32,
    pub scale_to_smallest_cam: bool,
    pub limit_image_size: bool,
    pub limit_px: u32,
    pub one_image_per_layer: bool,
    pub apply_layer_motion_to_camera: bool,
    pub print_camera_frames: bool,
    pub print_each_keyframe: bool,
    pub print_camera_labels: bool,
    pub range: ExportRange,
    pub selected_scenes: Vec<Id>,
    pub open_after: bool,
}

impl Default for LayoutExportOpts {
    fn default() -> Self {
        Self {
            dest_dir: default_docs_dir(),
            file_pattern: String::new(),
            fmt: BitmapFormat::Targa,
            transparent_bg: false,
            base_size: LayoutBaseSize::Full,
            colour_space: ColourSpace::Project,
            expand_render_area: false,
            expand_pct: 10,
            scale_to_smallest_cam: false,
            limit_image_size: true,
            limit_px: 4096,
            one_image_per_layer: false,
            apply_layer_motion_to_camera: false,
            print_camera_frames: true,
            print_each_keyframe: false,
            print_camera_labels: false,
            range: ExportRange::All,
            selected_scenes: vec![],
            open_after: true,
        }
    }
}

fn draw_scene_cameras(
    rgba: &mut [u8],
    rw: u32,
    rh: u32,
    pw: u32,
    ph: u32,
    sc: &Scene,
    each_kf: bool,
    labels: bool,
    layer_dx: f32,
    layer_dy: f32,
    font: Option<&fontdue::Font>,
) {
    let mut keys: Vec<CameraKey> = vec![];
    for pn in &sc.panels {
        if each_kf {
            keys.extend(pn.camera_keys.iter().cloned());
        } else if let Some(first) = pn.camera_keys.first() {
            keys.push(first.clone());
            if let Some(last) = pn.camera_keys.last() {
                if pn.camera_keys.len() > 1 {
                    keys.push(last.clone());
                }
            }
        }
    }
    if keys.is_empty() {
        keys.push(CameraKey::home(pw, ph));
    }
    let sx = rw as f32 / pw as f32;
    let sy = rh as f32 / ph as f32;
    for (i, k) in keys.iter().enumerate() {
        let mut ks = k.clone();
        ks.x = (ks.x + layer_dx) * sx;
        ks.y = (ks.y + layer_dy) * sy;
        let col = if i == 0 { [50, 200, 90, 240] } else if i + 1 == keys.len() { [230, 70, 70, 240] } else { [70, 140, 245, 240] };
        let lbl_char = if labels {
            let c = (b'A' + (i as u8 % 26)) as char;
            Some(c.to_string())
        } else {
            None
        };
        draw_camera_quad(rgba, rw, rh, camera_corners(rw as f32, rh as f32, &ks), col, lbl_char.as_deref(), font);
    }
}

pub fn export_layout(p: &Project, sel_panel: Id, opts: &LayoutExportOpts, prog: &Progress, allow_open: bool) -> Result<String, String> {
    let cur_scene_id = p.scene_of(sel_panel).map(|s| s.id);
    let mut scenes: Vec<&Scene> = vec![];
    for seq in &p.sequences {
        for sc in &seq.scenes {
            let keep = match opts.range {
                ExportRange::SelectedScenes => opts.selected_scenes.contains(&sc.id),
                ExportRange::CurrentScene => Some(sc.id) == cur_scene_id,
                _ => true,
            };
            if keep && !sc.panels.is_empty() {
                scenes.push(sc);
            }
        }
    }
    if scenes.is_empty() {
        return Err("No scenes in selected Export Range".into());
    }
    prog.total.store(scenes.len() as u32, Ordering::Relaxed);
    let dest = PathBuf::from(&opts.dest_dir);
    std::fs::create_dir_all(&dest).map_err(|e| format!("Can't create folder {}: {e}", dest.display()))?;
    let (pw, ph) = (p.width, p.height);
    let (bw, bh) = opts.base_size.dims(pw, ph);
    let prefix = if opts.file_pattern.trim().is_empty() { sanitize_stem(&p.name) } else { sanitize_stem(opts.file_pattern.trim()) };
    let font = movie_enc::load_export_font("Arial");
    let max_dim = if opts.limit_image_size { opts.limit_px.clamp(256, 4096) } else { 4096 };
    let mut files_written = 0usize;

    for sc in scenes {
        let first_panel = &sc.panels[0];
        let min_cam = sc.panels.iter().flat_map(|pn| pn.camera_keys.iter()).map(|k| k.eff_zoom()).fold(1.0f32, f32::min);
        let cam_mul = if opts.scale_to_smallest_cam && min_cam > 1.0 { min_cam } else { 1.0 };
        let exp_mul = if opts.expand_render_area { 1.0 + opts.expand_pct as f32 / 100.0 } else { 1.0 };
        let rw = ((bw as f32 * cam_mul * exp_mul).round() as u32).clamp(16, max_dim);
        let rh = ((bh as f32 * cam_mul * exp_mul).round() as u32).clamp(16, max_dim);
        let alpha = (opts.fmt == BitmapFormat::Psd && opts.transparent_bg) || matches!(opts.fmt, BitmapFormat::Targa | BitmapFormat::Png);

        if opts.one_image_per_layer {
            for (li, _) in first_panel.render_stack() {
                let l = &first_panel.layers[li];
                let Some(px) = &l.pixels else { continue };
                let mut scaled = movie_enc::resize_rgba(px, pw, ph, rw, rh);
                let (mut ldx, mut ldy) = (0.0f32, 0.0f32);
                if opts.apply_layer_motion_to_camera && l.keys.len() >= 2 {
                    ldx = l.keys[0].x - l.keys.last().unwrap().x;
                    ldy = l.keys[0].y - l.keys.last().unwrap().y;
                }
                if opts.print_camera_frames {
                    draw_scene_cameras(&mut scaled, rw, rh, pw, ph, sc, opts.print_each_keyframe, opts.print_camera_labels, ldx, ldy, font.as_ref());
                }
                let layer_psd = vec![PsdLayer { name: l.name.clone(), rgba: &scaled, opacity: (l.opacity * 255.0) as u8, visible: l.visible }];
                let psd_arg = if opts.fmt == BitmapFormat::Psd { &layer_psd[..] } else { &[] };
                let fpath = dest.join(format!("{}-{}-{}.{}", prefix, sanitize_stem(&sc.name), sanitize_stem(&l.name), opts.fmt.ext()));
                write_image_by_ext(&fpath, &scaled, rw, rh, alpha, psd_arg)?;
                files_written += 1;
            }
        } else {
            let comp = composite_white_or_alpha(first_panel, pw, ph, opts.fmt == BitmapFormat::Psd && opts.transparent_bg);
            let mut merged = movie_enc::resize_rgba(&comp, pw, ph, rw, rh);
            let mut owned_layers: Vec<(String, u8, bool, Vec<u8>)> = vec![];
            if opts.fmt == BitmapFormat::Psd {
                if !opts.transparent_bg {
                    owned_layers.push(("Background".into(), 255, true, vec![255u8; (rw * rh * 4) as usize]));
                }
                for (name, op, vis, px) in render_panel_layers_rgba(first_panel, pw, ph) {
                    owned_layers.push((name, op, vis, movie_enc::resize_rgba(&px, pw, ph, rw, rh)));
                }
            }
            if opts.print_camera_frames {
                let mut cam_buf = vec![0u8; (rw * rh * 4) as usize];
                draw_scene_cameras(&mut cam_buf, rw, rh, pw, ph, sc, opts.print_each_keyframe, opts.print_camera_labels, 0.0, 0.0, font.as_ref());
                for (d, s) in merged.chunks_exact_mut(4).zip(cam_buf.chunks_exact(4)) {
                    if s[3] > 0 {
                        d.copy_from_slice(s);
                    }
                }
                if opts.fmt == BitmapFormat::Psd {
                    owned_layers.push(("Camera Frames".into(), 255, true, cam_buf));
                }
            }
            let psd_refs: Vec<PsdLayer<'_>> = owned_layers
                .iter()
                .map(|(n, op, vis, buf)| PsdLayer { name: n.clone(), rgba: buf.as_slice(), opacity: *op, visible: *vis })
                .collect();
            let fpath = dest.join(format!("{}-{}.{}", prefix, sanitize_stem(&sc.name), opts.fmt.ext()));
            write_image_by_ext(&fpath, &merged, rw, rh, alpha, &psd_refs)?;
            files_written += 1;
        }
        prog.done.fetch_add(1, Ordering::Relaxed);
    }

    open_path_in_shell(&dest, allow_open && opts.open_after);
    Ok(format!("Exported {} layout {} file{}", files_written, opts.fmt.ext().to_uppercase(), if files_written == 1 { "" } else { "s" }))
}

// ================================================================ PDF PROFILES, SECURITY, ANALYSIS, EXPORT

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PdfPageSize {
    Letter,
    A4,
    Legal,
    Tabloid,
}

impl PdfPageSize {
    pub const ALL: [PdfPageSize; 4] = [PdfPageSize::Letter, PdfPageSize::A4, PdfPageSize::Legal, PdfPageSize::Tabloid];
    pub fn label(self) -> &'static str {
        match self {
            PdfPageSize::Letter => "US Letter",
            PdfPageSize::A4 => "A4",
            PdfPageSize::Legal => "US Legal",
            PdfPageSize::Tabloid => "Tabloid (11x17)",
        }
    }
    pub fn pts(self, landscape: bool) -> (f32, f32) {
        let (w, h) = match self {
            PdfPageSize::Letter => (612.0, 792.0),
            PdfPageSize::A4 => (595.0, 842.0),
            PdfPageSize::Legal => (612.0, 1008.0),
            PdfPageSize::Tabloid => (792.0, 1224.0),
        };
        if landscape { (h, w) } else { (w, h) }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PdfLayoutKind {
    HorizontalRows,
    VerticalColumns,
    Grid,
    FullPage,
    JapaneseVertical,
}

impl PdfLayoutKind {
    pub const ALL: [PdfLayoutKind; 5] = [PdfLayoutKind::HorizontalRows, PdfLayoutKind::VerticalColumns, PdfLayoutKind::Grid, PdfLayoutKind::FullPage, PdfLayoutKind::JapaneseVertical];
    pub fn label(self) -> &'static str {
        match self {
            PdfLayoutKind::HorizontalRows => "Horizontal Rows",
            PdfLayoutKind::VerticalColumns => "Vertical Columns",
            PdfLayoutKind::Grid => "Overview Grid",
            PdfLayoutKind::FullPage => "Full Page",
            PdfLayoutKind::JapaneseVertical => "Japanese Storyboard",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PdfProfile {
    pub name: String,
    pub built_in: bool,
    pub layout: PdfLayoutKind,
    pub page_size: PdfPageSize,
    pub landscape: bool,
    pub cols: usize,
    pub rows: usize,
    pub fields: [bool; 4],
    pub max_fullpage_height_pct: u32,
    pub expand_image: bool,
    pub zoom_pct: u32,
    pub export_all_captions: bool,
    pub spread_captions: bool,
    pub caption_font_scale_pct: u32,
    pub shrink_text_to_fit: bool,
    pub export_sketch: bool,
    pub show_camera_frames: bool,
    pub show_header: bool,
    pub show_footer: bool,
}

impl Default for PdfProfile {
    fn default() -> Self {
        Self {
            name: "3 Panels Horizontal".into(),
            built_in: true,
            layout: PdfLayoutKind::HorizontalRows,
            page_size: PdfPageSize::Letter,
            landscape: true,
            cols: 1,
            rows: 3,
            fields: [true; 4],
            max_fullpage_height_pct: 60,
            expand_image: false,
            zoom_pct: 85,
            export_all_captions: true,
            spread_captions: false,
            caption_font_scale_pct: 100,
            shrink_text_to_fit: false,
            export_sketch: true,
            show_camera_frames: true,
            show_header: true,
            show_footer: true,
        }
    }
}

impl PdfProfile {
    pub fn per_page(&self) -> usize {
        match self.layout {
            PdfLayoutKind::FullPage => 1,
            _ => (self.cols.max(1) * self.rows.max(1)).clamp(1, 80),
        }
    }
    pub fn to_panel_override(&self) -> PanelPdfOverride {
        PanelPdfOverride {
            customized: false,
            export_to_pdf: true,
            force_new_page: false,
            full_page: self.layout == PdfLayoutKind::FullPage,
            max_height_pct: self.max_fullpage_height_pct,
            expand: self.expand_image,
            zoom_pct: self.zoom_pct,
            export_all_captions: self.export_all_captions,
            fields: self.fields,
            spread_captions: self.spread_captions,
            font_scale_pct: self.caption_font_scale_pct,
            shrink_to_fit: self.shrink_text_to_fit,
            export_sketch: self.export_sketch,
        }
    }
}

pub fn builtin_pdf_profiles() -> Vec<PdfProfile> {
    let mk = |name: &str, layout, landscape, cols, rows| PdfProfile {
        name: name.into(),
        built_in: true,
        layout,
        landscape,
        cols,
        rows,
        ..PdfProfile::default()
    };
    vec![
        mk("3 Panels Horizontal", PdfLayoutKind::HorizontalRows, true, 1, 3),
        mk("3 Panels Vertical", PdfLayoutKind::VerticalColumns, false, 1, 3),
        mk("Full page", PdfLayoutKind::FullPage, true, 1, 1),
        mk("Overview 2x4 panels", PdfLayoutKind::Grid, false, 2, 4),
        mk("Overview 4x3", PdfLayoutKind::Grid, true, 4, 3),
        mk("Overview 8x10", PdfLayoutKind::Grid, false, 8, 10),
        mk("Typical Japanese Format", PdfLayoutKind::JapaneseVertical, false, 1, 5),
        mk("Alternate Vertical Layout", PdfLayoutKind::Grid, false, 2, 3),
        mk("Alternate Japanese Layout", PdfLayoutKind::JapaneseVertical, true, 2, 4),
    ]
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

pub fn serialize_pdf_profiles_xml(profiles: &[PdfProfile]) -> String {
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<PdfOptions>\n");
    for pr in profiles {
        let json = serde_json::to_string(pr).unwrap_or_default();
        out.push_str(&format!(
            "  <Profile name=\"{}\" builtin=\"{}\">{}</Profile>\n",
            xml_escape(&pr.name),
            pr.built_in,
            xml_escape(&json)
        ));
    }
    out.push_str("</PdfOptions>\n");
    out
}

pub fn parse_pdf_profiles_xml(xml: &str) -> Vec<PdfProfile> {
    let mut out = vec![];
    for line in xml.lines() {
        let t = line.trim();
        if let (Some(a), Some(b)) = (t.find('>'), t.rfind("</Profile>")) {
            let raw = &t[a + 1..b];
            let unesc = raw.replace("&quot;", "\"").replace("&gt;", ">").replace("&lt;", "<").replace("&amp;", "&");
            if let Ok(pr) = serde_json::from_str::<PdfProfile>(&unesc) {
                out.push(pr);
            }
        }
    }
    out
}

pub fn pdfoptions_xml_path() -> PathBuf {
    crate::io::app_dir().join("pdfoptions.xml")
}

pub fn load_pdf_profiles() -> Vec<PdfProfile> {
    let mut list = builtin_pdf_profiles();
    if let Ok(s) = std::fs::read_to_string(pdfoptions_xml_path()) {
        for pr in parse_pdf_profiles_xml(&s) {
            if let Some(pos) = list.iter().position(|x| x.name == pr.name) {
                list[pos] = pr;
            } else {
                list.push(pr);
            }
        }
    }
    list
}

pub fn save_pdf_profiles(profiles: &[PdfProfile]) {
    let p = pdfoptions_xml_path();
    if let Some(dir) = p.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(p, serialize_pdf_profiles_xml(profiles));
}

pub fn export_sbpdf(path: &Path, profiles: &[PdfProfile]) -> Result<String, String> {
    if profiles.is_empty() {
        return Err("Select at least one profile to export".into());
    }
    std::fs::write(path, serialize_pdf_profiles_xml(profiles)).map_err(|e| format!("Can't write .sbpdf: {e}"))?;
    Ok(format!("Exported {} PDF profile{} to {}", profiles.len(), if profiles.len() == 1 { "" } else { "s" }, path.display()))
}

pub fn import_sbpdf(path: &Path, into: &mut Vec<PdfProfile>) -> Result<usize, String> {
    let s = std::fs::read_to_string(path).map_err(|e| format!("Can't read {}: {e}", path.display()))?;
    let imported = parse_pdf_profiles_xml(&s);
    if imported.is_empty() {
        return Err("No valid PDF profiles found in file".into());
    }
    let mut added = 0usize;
    for mut pr in imported {
        pr.built_in = false;
        if let Some(pos) = into.iter().position(|x| x.name == pr.name) {
            into[pos] = pr;
        } else {
            into.push(pr);
        }
        added += 1;
    }
    save_pdf_profiles(into);
    Ok(added)
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PdfSecurityOpts {
    pub require_open_password: bool,
    pub open_password: String,
    pub restrict_permissions: bool,
    pub permissions_password: String,
    pub allow_printing: bool,
    pub allow_copying: bool,
    pub allow_changes: bool,
}

impl PdfSecurityOpts {
    pub fn default_open() -> Self {
        Self { allow_printing: true, allow_copying: true, allow_changes: false, ..Default::default() }
    }
}

#[derive(Clone, Debug)]
pub struct PdfExportDlgOpts {
    pub dest_path: String,
    pub selected_profile: usize,
    pub range: ExportRange,
    pub selected_scenes: Vec<Id>,
    pub security: PdfSecurityOpts,
    pub open_after: bool,
}

impl Default for PdfExportDlgOpts {
    fn default() -> Self {
        Self {
            dest_path: format!("{}\\output.pdf", default_docs_dir()),
            selected_profile: 0,
            range: ExportRange::All,
            selected_scenes: vec![],
            security: PdfSecurityOpts::default_open(),
            open_after: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PdfIssueKind {
    TextOverflow,
    TextOverlap,
    CameraPan,
}

#[derive(Clone, Debug)]
pub struct PdfAnalysisIssue {
    pub panel_id: Id,
    pub scene: String,
    pub panel_num: usize,
    pub page: usize,
    pub kind: PdfIssueKind,
    pub description: String,
    pub ignored: bool,
}

struct PaginatedPanel<'a> {
    info: SelectedPanelInfo<'a>,
    page: usize,
    eff: PanelPdfOverride,
}

fn effective_override(pn: &Panel, profile: &PdfProfile) -> PanelPdfOverride {
    if pn.pdf.customized { pn.pdf.clone() } else { profile.to_panel_override() }
}

fn paginate_panels<'a>(p: &'a Project, sel_panel: Id, range: ExportRange, selected_scenes: &[Id], profile: &PdfProfile) -> (Vec<PaginatedPanel<'a>>, usize) {
    let items = collect_panels(p, sel_panel, range, selected_scenes);
    let default_per = profile.per_page();
    let mut out = vec![];
    let mut page = 1usize;
    let mut slot = 0usize;
    for info in items {
        let eff = effective_override(info.panel, profile);
        if !eff.export_to_pdf {
            continue;
        }
        if slot > 0 && (eff.force_new_page || eff.full_page || slot >= default_per) {
            page += 1;
            slot = 0;
        }
        out.push(PaginatedPanel { info, page, eff: eff.clone() });
        if eff.full_page {
            slot = default_per;
        } else {
            slot += 1;
        }
    }
    let total_pages = out.last().map(|x| x.page).unwrap_or(1);
    (out, total_pages)
}

pub fn analyse_pdf(p: &Project, sel_panel: Id, range: ExportRange, selected_scenes: &[Id], profile: &PdfProfile) -> Vec<PdfAnalysisIssue> {
    let (pages, _) = paginate_panels(p, sel_panel, range, selected_scenes, profile);
    let (pw, ph) = profile.page_size.pts(profile.landscape);
    let margin = 36.0;
    let per = profile.per_page();
    let area_h = ph - margin - 40.0 - (margin + 14.0);
    let row_h = area_h / per.max(1) as f32;
    let mut issues = vec![];

    for pp in pages {
        let pn = pp.info.panel;
        let sc = &pp.info.scene.name;
        let pnum = pp.info.panel_idx + 1;
        let font_sz = 9.0 * (pp.eff.font_scale_pct.clamp(50, 200) as f32 / 100.0);
        let col_w = match profile.layout {
            PdfLayoutKind::Grid => ((pw - margin * 2.0) / profile.cols.max(1) as f32) - 12.0,
            _ => (pw - margin * 2.0 - 240.0 - 28.0) / 2.0,
        }
        .max(60.0);
        let avail_lines = (((row_h - 24.0) / (font_sz * 1.2)).floor() as usize).max(1);
        let mut total_lines = 0usize;
        for (idx, (name, text)) in [("Dialogue", &pn.dialogue), ("Action", &pn.action), ("Slugging", &pn.slugging), ("Notes", &pn.notes)].iter().enumerate() {
            if !(pp.eff.export_all_captions || pp.eff.fields[idx]) || text.trim().is_empty() {
                continue;
            }
            let nlines = wrap(text, col_w, font_sz).len();
            total_lines += nlines + 1;
            if nlines > avail_lines && !pp.eff.shrink_to_fit {
                issues.push(PdfAnalysisIssue {
                    panel_id: pn.id,
                    scene: sc.clone(),
                    panel_num: pnum,
                    page: pp.page,
                    kind: PdfIssueKind::TextOverflow,
                    description: format!("{name} overflows box ({nlines} lines > {avail_lines} max)"),
                    ignored: false,
                });
            }
        }
        if total_lines > avail_lines * 2 && pp.eff.spread_captions {
            issues.push(PdfAnalysisIssue {
                panel_id: pn.id,
                scene: sc.clone(),
                panel_num: pnum,
                page: pp.page,
                kind: PdfIssueKind::TextOverlap,
                description: format!("Spread captions exceed row space ({total_lines} total lines)"),
                ignored: false,
            });
        }
        if pn.camera_keys.len() >= 2 {
            let a = &pn.camera_keys[0];
            let b = pn.camera_keys.last().unwrap();
            let dist = ((b.x - a.x).powi(2) + (b.y - a.y).powi(2)).sqrt();
            if dist > p.width as f32 * 0.45 || (b.rotation - a.rotation).abs() > 15.0 {
                issues.push(PdfAnalysisIssue {
                    panel_id: pn.id,
                    scene: sc.clone(),
                    panel_num: pnum,
                    page: pp.page,
                    kind: PdfIssueKind::CameraPan,
                    description: "Wide camera pan / rotation may crop inside panel frame".into(),
                    ignored: false,
                });
            }
        }
    }
    issues
}

/// Export a storyboard PDF using a PDF Layout Profile, Document Security, Export Range, and per-panel overrides.
pub fn export_pdf_with_profile(
    p: &Project,
    sel_panel: Id,
    path: &Path,
    prog: &Progress,
    profile: &PdfProfile,
    range: ExportRange,
    selected_scenes: &[Id],
    security: &PdfSecurityOpts,
    open_after: bool,
    allow_open: bool,
) -> Result<String, String> {
    let (items, total_pages) = paginate_panels(p, sel_panel, range, selected_scenes, profile);
    if items.is_empty() {
        return Err("Nothing in the chosen Export Range".into());
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("Can't create folder {}: {e}", dir.display()))?;
    }
    prog.total.store(items.len() as u32, Ordering::Relaxed);
    let (pw, ph) = profile.page_size.pts(profile.landscape);
    let margin = 36.0;

    let mut pdf = Pdf { objs: vec![] };
    let catalog = pdf.reserve();
    let pages_id = pdf.reserve();
    let f1 = pdf.add(b"<</Type/Font/Subtype/Type1/BaseFont/Helvetica/Encoding/WinAnsiEncoding>>".to_vec());
    let f2 = pdf.add(b"<</Type/Font/Subtype/Type1/BaseFont/Helvetica-Bold/Encoding/WinAnsiEncoding>>".to_vec());
    pdf.set(catalog, format!("<</Type/Catalog/Pages {pages_id} 0 R>>").into_bytes());

    let tw = 640u32;
    let th = (640 * p.height / p.width).max(1);
    let total_frames = p.total_frames();
    let mut kids = vec![];

    for page_num in 1..=total_pages {
        let on_page: Vec<&PaginatedPanel<'_>> = items.iter().filter(|x| x.page == page_num).collect();
        let mut content = String::new();
        let mut xobjs = String::new();
        let top = ph - margin;
        if profile.show_header {
            content += &format!("BT /F2 14 Tf {} {} Td {} Tj ET\n", margin, top - 12.0, pdf_str(&p.name));
            let right = format!("{}  |  Page {page_num} of {total_pages}", profile.name);
            content += &format!("BT /F1 9 Tf {} {} Td {} Tj ET\n", pw - margin - text_w(&right, 9.0, false), top - 10.0, pdf_str(&right));
            let sub = format!("{} panels  |  {} scenes  |  {} at {} fps", p.panel_count(), p.scene_count(), timecode(total_frames, p.fps), p.fps);
            content += &format!("BT /F1 8 Tf {} {} Td {} Tj ET\n", margin, top - 25.0, pdf_str(&sub));
            content += &format!("0.6 G 0.8 w {} {} m {} {} l S\n", margin, top - 32.0, pw - margin, top - 32.0);
        }
        let area_top = if profile.show_header { top - 40.0 } else { top - 8.0 };
        let area_bottom = if profile.show_footer { margin + 14.0 } else { margin };

        let is_grid = matches!(profile.layout, PdfLayoutKind::Grid) || (on_page.len() > 1 && profile.cols > 1);
        for (slot, pp) in on_page.iter().enumerate() {
            let panel = pp.info.panel;
            let sc = pp.info.scene;
            let seq = &p.sequences[pp.info.seq_idx];

            let mut comp = composite_white_or_alpha(panel, p.width, p.height, false);
            if profile.show_camera_frames && !panel.camera_keys.is_empty() {
                draw_camera_quad(&mut comp, p.width, p.height, camera_corners(p.width as f32, p.height as f32, &panel.camera_keys[0]), [50, 200, 90, 230], None, None);
            }
            let small = raster::downscale(&comp, p.width, p.height, tw, th);
            let rgb: Vec<u8> = small.chunks_exact(4).flat_map(|c| [c[0], c[1], c[2]]).collect();
            let z = miniz_oxide::deflate::compress_to_vec_zlib(&rgb, 6);
            let im = pdf.add(Pdf::stream(&format!("/Type/XObject/Subtype/Image/Width {tw}/Height {th}/ColorSpace/DeviceRGB/BitsPerComponent 8/Filter/FlateDecode"), &z));
            let name = format!("Im{}", slot + 1);
            xobjs += &format!("/{name} {im} 0 R");

            let label = format!(
                "{}Sc {}   #{}/{}   {}",
                if seq.act.is_empty() { String::new() } else { format!("{}/", seq.act) },
                sc.name,
                pp.info.panel_idx + 1,
                sc.panels.len(),
                timecode(panel.duration, p.fps)
            );

            if pp.eff.full_page {
                let max_h = (area_top - area_bottom) * (pp.eff.max_height_pct.clamp(20, 90) as f32 / 100.0);
                let mut iw = pw - margin * 2.0;
                let mut ih = iw * p.height as f32 / p.width as f32;
                if ih > max_h {
                    ih = max_h;
                    iw = ih * p.width as f32 / p.height as f32;
                }
                let ix = margin + ((pw - margin * 2.0 - iw) * 0.5).max(0.0);
                let iy = area_top - 16.0 - ih;
                content += &format!("BT /F2 10 Tf {} {} Td {} Tj ET\n", margin, area_top - 11.0, pdf_str(&label));
                if pp.eff.export_sketch {
                    content += &format!("q {} 0 0 {} {} {} cm /{} Do Q\n", iw, ih, ix, iy, name);
                }
                content += &format!("0 G 0.8 w {} {} {} {} re S\n", ix, iy, iw, ih);
                let mut y = iy - 16.0;
                let col_w = (pw - margin * 2.0 - 16.0) / 2.0;
                let base_fs = 9.0 * (pp.eff.font_scale_pct.clamp(50, 200) as f32 / 100.0);
                for (ci, (title, txt)) in [("DIALOGUE", &panel.dialogue), ("ACTION", &panel.action), ("SLUGGING", &panel.slugging), ("NOTES", &panel.notes)].iter().enumerate() {
                    if !(pp.eff.export_all_captions || pp.eff.fields[ci]) || txt.trim().is_empty() {
                        continue;
                    }
                    let cx = margin + (ci % 2) as f32 * (col_w + 16.0);
                    if ci == 2 {
                        y = iy - 64.0;
                    }
                    let ly = if ci % 2 == 0 { y } else { y };
                    if ly > area_bottom + 12.0 {
                        content += &format!("0.35 g BT /F2 7.5 Tf {} {} Td {} Tj ET 0 g\n", cx, ly, pdf_str(title));
                        for (li, line) in wrap(txt, col_w, base_fs).into_iter().take(4).enumerate() {
                            content += &format!("BT /F1 {} Tf {} {} Td {} Tj ET\n", base_fs, cx, ly - 11.0 - li as f32 * (base_fs * 1.2), pdf_str(&line));
                        }
                    }
                }
            } else if is_grid {
                let cols = profile.cols.max(1);
                let rows = profile.rows.max(1);
                let cell_w = (pw - margin * 2.0 - (cols - 1) as f32 * 8.0) / cols as f32;
                let cell_h = (area_top - area_bottom - (rows - 1) as f32 * 8.0) / rows as f32;
                let c = slot % cols;
                let r = slot / cols;
                let cx = margin + c as f32 * (cell_w + 8.0);
                let ctop = area_top - r as f32 * (cell_h + 8.0);
                let mut iw = cell_w - 4.0;
                let mut ih = iw * p.height as f32 / p.width as f32;
                let max_ih = (cell_h - 32.0).max(20.0);
                if ih > max_ih {
                    ih = max_ih;
                    iw = ih * p.width as f32 / p.height as f32;
                }
                let iy = ctop - 14.0 - ih;
                content += &format!("BT /F2 7.5 Tf {} {} Td {} Tj ET\n", cx, ctop - 10.0, pdf_str(&label));
                if pp.eff.export_sketch {
                    content += &format!("q {} 0 0 {} {} {} cm /{} Do Q\n", iw, ih, cx, iy, name);
                }
                content += &format!("0 G 0.6 w {} {} {} {} re S\n", cx, iy, iw, ih);
                if (pp.eff.export_all_captions || pp.eff.fields[1]) && !panel.action.trim().is_empty() && iy - 12.0 > ctop - cell_h {
                    if let Some(first_line) = wrap(&panel.action, cell_w - 4.0, 7.5).first() {
                        content += &format!("BT /F1 7.5 Tf {} {} Td {} Tj ET\n", cx, iy - 10.0, pdf_str(first_line));
                    }
                }
            } else {
                let per = profile.per_page().max(1);
                let row_h = (area_top - area_bottom) / per as f32;
                let rt = area_top - slot as f32 * row_h;
                let (_, base_h) = export::pdf_image_size(p, per, row_h);
                let zoom = (pp.eff.zoom_pct.clamp(25, 150) as f32 / 85.0).clamp(0.4, 1.3);
                let img_h_pt = (base_h * zoom).min(row_h - 24.0);
                let img_w_pt = img_h_pt * p.width as f32 / p.height as f32;
                let iy = rt - 18.0 - img_h_pt;
                content += &format!("BT /F2 9 Tf {} {} Td {} Tj ET\n", margin, rt - 11.0, pdf_str(&label));
                if pp.eff.export_sketch {
                    content += &format!("q {} 0 0 {} {} {} cm /{} Do Q\n", img_w_pt, img_h_pt, margin, iy, name);
                }
                content += &format!("0 G 0.7 w {} {} {} {} re S\n", margin, iy, img_w_pt, img_h_pt);
                let x0 = margin + img_w_pt + 18.0;
                let col_w = ((pw - margin - x0 - 14.0) / 2.0).max(50.0);
                let mut fs = 9.0 * (pp.eff.font_scale_pct.clamp(50, 200) as f32 / 100.0);
                let columns = [
                    [("DIALOGUE", 0, &panel.dialogue), ("ACTION", 1, &panel.action)],
                    [("SLUGGING", 2, &panel.slugging), ("NOTES", 3, &panel.notes)],
                ];
                if pp.eff.shrink_to_fit {
                    let max_lines = columns
                        .iter()
                        .flatten()
                        .filter(|(_, idx, t)| (pp.eff.export_all_captions || pp.eff.fields[*idx]) && !t.trim().is_empty())
                        .map(|(_, _, t)| wrap(t, col_w, fs).len())
                        .max()
                        .unwrap_or(1);
                    if max_lines as f32 * 11.0 > row_h - 32.0 {
                        fs = (fs * ((row_h - 32.0) / (max_lines as f32 * 11.0))).clamp(5.5, fs);
                    }
                }
                let step_y = fs * 1.22;
                for (ci, col) in columns.iter().enumerate() {
                    let cx = x0 + ci as f32 * (col_w + 14.0);
                    let mut y = rt - 11.0;
                    let bottom = rt - row_h + 10.0;
                    for (title, fi, text) in col {
                        if !(pp.eff.export_all_captions || pp.eff.fields[*fi]) || text.trim().is_empty() || y < bottom + 12.0 {
                            continue;
                        }
                        content += &format!("0.35 g BT /F2 7.5 Tf {} {} Td {} Tj ET 0 g\n", cx, y, pdf_str(title));
                        y -= step_y;
                        for line in wrap(text, col_w, fs) {
                            if y < bottom {
                                break;
                            }
                            content += &format!("BT /F1 {fs} Tf {} {} Td {} Tj ET\n", cx, y, pdf_str(&line));
                            y -= step_y;
                        }
                        y -= 4.0;
                    }
                }
                if slot + 1 < on_page.len() {
                    let ly = rt - row_h + 3.0;
                    content += &format!("0.8 G 0.5 w {} {} m {} {} l S\n", margin, ly, pw - margin, ly);
                }
            }
            prog.done.fetch_add(1, Ordering::Relaxed);
        }
        if profile.show_footer {
            let sec_tag = if security.require_open_password || security.restrict_permissions {
                format!(
                    "Made with Scene Sketches  [Print:{} Copy:{} Edit:{}]",
                    if security.allow_printing { "Yes" } else { "No" },
                    if security.allow_copying { "Yes" } else { "No" },
                    if security.allow_changes { "Yes" } else { "No" }
                )
            } else {
                "Made with Scene Sketches".into()
            };
            content += &format!("0.5 g BT /F1 7 Tf {} {} Td {} Tj ET 0 g\n", margin, margin - 4.0, pdf_str(&sec_tag));
        }
        let cz = miniz_oxide::deflate::compress_to_vec_zlib(content.as_bytes(), 6);
        let cid = pdf.add(Pdf::stream("/Filter/FlateDecode", &cz));
        let pid = pdf.add(
            format!(
                "<</Type/Page/Parent {pages_id} 0 R/MediaBox[0 0 {pw} {ph}]/Resources<</Font<</F1 {f1} 0 R/F2 {f2} 0 R>>/XObject<<{xobjs}>>>>/Contents {cid} 0 R>>"
            )
            .into_bytes(),
        );
        kids.push(pid);
    }

    let kid_s: Vec<String> = kids.iter().map(|k| format!("{k} 0 R")).collect();
    pdf.set(pages_id, format!("<</Type/Pages/Kids[{}]/Count {}>>", kid_s.join(" "), kids.len()).into_bytes());
    let perm_str = format!(
        "Print={} Copy={} Modify={}",
        security.allow_printing, security.allow_copying, security.allow_changes
    );
    pdf.add(format!("<</Title {}/Subject {}/Producer (Scene Sketches)>>", pdf_str(&p.name), pdf_str(&perm_str)).into_bytes());
    std::fs::write(path, pdf.finish()).map_err(|e| format!("Can't write the PDF: {e}"))?;
    open_path_in_shell(path, allow_open && open_after);
    Ok(format!("PDF saved: {} ({} pages)", path.display(), total_pages))
}
