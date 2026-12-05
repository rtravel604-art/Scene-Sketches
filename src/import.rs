//! Image & Audio Import:
//! - File > Import > Images as Scenes... (one new scene per image at end of project)
//! - File > Import > Images as Layers... (alphanumeric order, stacked on top; PSD multi-layer prompt)
//! - Drag & drop images onto Stage / Camera / Layers (current panel) or Thumbnails / Timeline (target panel)
//! - File > Import > Sound Clip... / Timeline right-click > Import Sound Clips... (Import Sound Clips dialog:
//!   Source Sound Clips + Browse, Destination: New Audio Tracks / Current Audio Track,
//!   Position: First Frame / Current Frame, Import Rule: Overwrite Existing / Fill Next Available,
//!   "Set as default and don't show dialog again")
//! - Drag & drop audio files onto Timeline audio track at dropped time.

use crate::app::App;
use crate::audio;
use crate::model::*;
use crate::movie_enc::resize_rgba;
use crate::movieui::{framed_box, radio};
use crate::ui::*;
use macroquad::prelude::*;
use std::cmp::Ordering;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Clone, Debug, Default)]
pub struct ImportAudioDlg {
    pub path_text: String,
    pub paths: Vec<PathBuf>,
}

#[derive(Clone, Debug)]
pub struct AudioImportCfg {
    pub dest_new_track: bool,
    pub at_current_frame: bool,
    pub overwrite_existing: bool,
    pub dont_show_again: bool,
}

impl Default for AudioImportCfg {
    fn default() -> Self {
        Self {
            dest_new_track: false,
            at_current_frame: true,
            overwrite_existing: true,
            dont_show_again: false,
        }
    }
}

#[derive(Clone, Debug)]
pub struct PsdLayerData {
    pub name: String,
    pub opacity: u8,
    pub visible: bool,
    pub rgba: Vec<u8>,
    pub w: u32,
    pub h: u32,
}

#[derive(Clone, Debug)]
pub struct PsdLayerAsk {
    pub panel_id: Id,
    pub file_stem: String,
    pub layers: Vec<PsdLayerData>,
    pub merged: (Vec<u8>, u32, u32),
    pub remaining_paths: Vec<PathBuf>,
}

#[derive(Clone, Debug, Default)]
pub struct TlDropGeom {
    pub content: Rect,
    pub x0: f32,
    pub ty0: f32,
    pub tracks_h: f32,
    pub track_h: f32,
    pub tl_scroll: f32,
    pub tl_vscroll: f32,
    pub ppf: f32,
    pub panel_rects: Vec<(Id, Rect)>,
    pub vtrack_rect: Rect,
}

#[derive(Clone, Debug, Default)]
pub struct ImportState {
    pub audio_dlg: Option<ImportAudioDlg>,
    pub audio_cfg: AudioImportCfg,
    pub psd_ask: Option<PsdLayerAsk>,
    pub layers_rect: Rect,
    pub th_panel_rects: Vec<(Id, Rect)>,
    pub tl_geom: Option<TlDropGeom>,
}

impl ImportState {
    pub fn is_open(&self) -> bool {
        self.audio_dlg.is_some() || self.psd_ask.is_some()
    }
}

pub enum DecodedImage {
    Flat { w: u32, h: u32, rgba: Vec<u8> },
    Psd { layers: Vec<PsdLayerData>, merged: (Vec<u8>, u32, u32) },
}

pub fn is_image_ext(ext: &str) -> bool {
    matches!(ext, "png" | "jpg" | "jpeg" | "bmp" | "tga" | "gif" | "psd")
}

/// Natural / alphanumerical filename comparison (case-insensitive, numeric chunks compared by value).
pub fn alphanum_cmp(a: &str, b: &str) -> Ordering {
    let ab: Vec<u8> = a.to_ascii_lowercase().into_bytes();
    let bb: Vec<u8> = b.to_ascii_lowercase().into_bytes();
    let (mut i, mut j) = (0usize, 0usize);
    while i < ab.len() && j < bb.len() {
        if ab[i].is_ascii_digit() && bb[j].is_ascii_digit() {
            let (i0, j0) = (i, j);
            while i < ab.len() && ab[i].is_ascii_digit() {
                i += 1;
            }
            while j < bb.len() && bb[j].is_ascii_digit() {
                j += 1;
            }
            let sa = std::str::from_utf8(&ab[i0..i]).unwrap_or("").trim_start_matches('0');
            let sb = std::str::from_utf8(&bb[j0..j]).unwrap_or("").trim_start_matches('0');
            match sa.len().cmp(&sb.len()).then_with(|| sa.cmp(sb)) {
                Ordering::Equal => {}
                o => return o,
            }
        } else {
            match ab[i].cmp(&bb[j]) {
                Ordering::Equal => {
                    i += 1;
                    j += 1;
                }
                o => return o,
            }
        }
    }
    ab.len().cmp(&bb.len())
}

pub fn sort_paths_alphanum(paths: &mut [PathBuf]) {
    paths.sort_by(|a, b| {
        let na = a.file_name().map(|s| s.to_string_lossy()).unwrap_or_default();
        let nb = b.file_name().map(|s| s.to_string_lossy()).unwrap_or_default();
        alphanum_cmp(&na, &nb).then_with(|| a.cmp(b))
    });
}

// ================================================================ Image & PSD Decoding

fn read_u16(b: &[u8], pos: &mut usize) -> Option<u16> {
    let s = b.get(*pos..*pos + 2)?;
    *pos += 2;
    Some(u16::from_be_bytes([s[0], s[1]]))
}
fn read_i16(b: &[u8], pos: &mut usize) -> Option<i16> {
    Some(read_u16(b, pos)? as i16)
}
fn read_u32(b: &[u8], pos: &mut usize) -> Option<u32> {
    let s = b.get(*pos..*pos + 4)?;
    *pos += 4;
    Some(u32::from_be_bytes([s[0], s[1], s[2], s[3]]))
}
fn read_i32(b: &[u8], pos: &mut usize) -> Option<i32> {
    Some(read_u32(b, pos)? as i32)
}

fn decode_packbits(src: &[u8], expected: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(expected);
    let mut i = 0usize;
    while i < src.len() && out.len() < expected {
        let n = src[i] as i8;
        i += 1;
        if n >= 0 {
            let count = (n as usize + 1).min(src.len().saturating_sub(i)).min(expected - out.len());
            out.extend_from_slice(&src[i..i + count]);
            i += n as usize + 1;
        } else if n != -128 {
            let count = ((-n as i32 + 1) as usize).min(expected - out.len());
            if i < src.len() {
                out.resize(out.len() + count, src[i]);
            }
            i += 1;
        }
    }
    out.resize(expected, 0);
    out
}

fn decode_psd_channel(b: &[u8], pos: &mut usize, w: usize, h: usize) -> Option<Vec<u8>> {
    let comp = read_u16(b, pos)?;
    let total = w * h;
    match comp {
        0 => {
            let slice = b.get(*pos..*pos + total)?;
            *pos += total;
            Some(slice.to_vec())
        }
        1 => {
            let mut row_lens = Vec::with_capacity(h);
            for _ in 0..h {
                row_lens.push(read_u16(b, pos)? as usize);
            }
            let mut plane = Vec::with_capacity(total);
            for rl in row_lens {
                let row = b.get(*pos..*pos + rl)?;
                *pos += rl;
                plane.extend_from_slice(&decode_packbits(row, w));
            }
            Some(plane)
        }
        _ => None,
    }
}

/// Decode an 8-bit RGB/RGBA Adobe Photoshop (.psd) file (supports raw and PackBits RLE layers & merged composite).
pub fn decode_psd_bytes(b: &[u8]) -> Result<DecodedImage, String> {
    if b.len() < 26 || &b[0..4] != b"8BPS" {
        return Err("Not a valid PSD file".into());
    }
    let mut pos = 4usize;
    let ver = read_u16(b, &mut pos).ok_or("Truncated PSD")?;
    if ver != 1 {
        return Err("Only standard PSD v1 files are supported".into());
    }
    pos += 6; // reserved
    let hdr_chans = read_u16(b, &mut pos).ok_or("Truncated PSD")? as usize;
    let doc_h = read_u32(b, &mut pos).ok_or("Truncated PSD")?;
    let doc_w = read_u32(b, &mut pos).ok_or("Truncated PSD")?;
    let depth = read_u16(b, &mut pos).ok_or("Truncated PSD")?;
    let mode = read_u16(b, &mut pos).ok_or("Truncated PSD")?;
    if depth != 8 || mode != 3 {
        return Err("Only 8-bit RGB PSD files are supported".into());
    }
    let cm_len = read_u32(b, &mut pos).ok_or("Truncated PSD")? as usize;
    pos = pos.checked_add(cm_len).ok_or("Invalid PSD color mode section")?;
    let res_len = read_u32(b, &mut pos).ok_or("Truncated PSD")? as usize;
    pos = pos.checked_add(res_len).ok_or("Invalid PSD image resources")?;
    let lm_len = read_u32(b, &mut pos).ok_or("Truncated PSD")? as usize;
    let lm_end = pos.checked_add(lm_len).ok_or("Invalid PSD layer section")?;

    let mut layers: Vec<PsdLayerData> = vec![];
    if lm_len > 4 {
        let li_len = read_u32(b, &mut pos).unwrap_or(0) as usize;
        if li_len > 2 && pos + li_len <= lm_end {
            let count_raw = read_i16(b, &mut pos).unwrap_or(0);
            let n_layers = count_raw.unsigned_abs() as usize;
            struct Rec {
                top: i32,
                left: i32,
                bottom: i32,
                right: i32,
                chans: Vec<(i16, usize)>,
                opacity: u8,
                visible: bool,
                name: String,
            }
            let mut recs = Vec::with_capacity(n_layers);
            for i in 0..n_layers {
                let Some(top) = read_i32(b, &mut pos) else { break };
                let Some(left) = read_i32(b, &mut pos) else { break };
                let Some(bottom) = read_i32(b, &mut pos) else { break };
                let Some(right) = read_i32(b, &mut pos) else { break };
                let Some(nch) = read_u16(b, &mut pos) else { break };
                let mut chans = Vec::with_capacity(nch as usize);
                for _ in 0..nch {
                    let cid = read_i16(b, &mut pos).unwrap_or(0);
                    let clen = read_u32(b, &mut pos).unwrap_or(0) as usize;
                    chans.push((cid, clen));
                }
                if pos + 12 > b.len() {
                    break;
                }
                pos += 8; // 8BIM + blend
                let opacity = b[pos];
                let flags = b[pos + 2];
                let visible = (flags & 2) == 0;
                pos += 4;
                let extra_len = read_u32(b, &mut pos).unwrap_or(0) as usize;
                let extra_end = (pos + extra_len).min(lm_end);
                let mut name = format!("Layer {}", i + 1);
                if pos + 4 <= extra_end {
                    let mask_len = read_u32(b, &mut pos).unwrap_or(0) as usize;
                    pos = (pos + mask_len).min(extra_end);
                }
                if pos + 4 <= extra_end {
                    let ranges_len = read_u32(b, &mut pos).unwrap_or(0) as usize;
                    pos = (pos + ranges_len).min(extra_end);
                }
                if pos < extra_end {
                    let nlen = b[pos] as usize;
                    pos += 1;
                    if pos + nlen <= extra_end {
                        let s = String::from_utf8_lossy(&b[pos..pos + nlen]).trim().to_string();
                        if !s.is_empty() {
                            name = s;
                        }
                    }
                }
                pos = extra_end;
                recs.push(Rec { top, left, bottom, right, chans, opacity, visible, name });
            }
            for rec in recs {
                let lw = (rec.right - rec.left).max(0) as usize;
                let lh = (rec.bottom - rec.top).max(0) as usize;
                let mut plane_r = None;
                let mut plane_g = None;
                let mut plane_b = None;
                let mut plane_a = None;
                for (cid, clen) in rec.chans {
                    let next_pos = pos + clen;
                    if lw > 0 && lh > 0 && clen >= 2 && matches!(cid, -1 | 0 | 1 | 2) {
                        let mut cpos = pos;
                        if let Some(p) = decode_psd_channel(b, &mut cpos, lw, lh) {
                            match cid {
                                -1 => plane_a = Some(p),
                                0 => plane_r = Some(p),
                                1 => plane_g = Some(p),
                                2 => plane_b = Some(p),
                                _ => {}
                            }
                        }
                    }
                    pos = next_pos;
                }
                if lw > 0 && lh > 0 {
                    let mut canvas = vec![0u8; (doc_w as usize) * (doc_h as usize) * 4];
                    for ly in 0..lh {
                        let dy = rec.top + ly as i32;
                        if dy < 0 || dy >= doc_h as i32 {
                            continue;
                        }
                        for lx in 0..lw {
                            let dx = rec.left + lx as i32;
                            if dx < 0 || dx >= doc_w as i32 {
                                continue;
                            }
                            let si = ly * lw + lx;
                            let di = ((dy as usize) * (doc_w as usize) + (dx as usize)) * 4;
                            canvas[di] = plane_r.as_ref().and_then(|p| p.get(si).copied()).unwrap_or(0);
                            canvas[di + 1] = plane_g.as_ref().and_then(|p| p.get(si).copied()).unwrap_or(0);
                            canvas[di + 2] = plane_b.as_ref().and_then(|p| p.get(si).copied()).unwrap_or(0);
                            canvas[di + 3] = plane_a.as_ref().and_then(|p| p.get(si).copied()).unwrap_or(255);
                        }
                    }
                    layers.push(PsdLayerData {
                        name: rec.name,
                        opacity: rec.opacity,
                        visible: rec.visible,
                        rgba: canvas,
                        w: doc_w,
                        h: doc_h,
                    });
                }
            }
        }
    }
    pos = lm_end;

    // Merged composite image data
    let mut merged = vec![0u8; (doc_w as usize) * (doc_h as usize) * 4];
    if pos + 2 <= b.len() {
        let comp = read_u16(b, &mut pos).unwrap_or(0);
        let plane_len = (doc_w as usize) * (doc_h as usize);
        let nch = hdr_chans.min(4);
        let mut planes: Vec<Vec<u8>> = vec![];
        if comp == 0 {
            for _ in 0..nch {
                if let Some(sl) = b.get(pos..pos + plane_len) {
                    planes.push(sl.to_vec());
                    pos += plane_len;
                }
            }
        } else if comp == 1 {
            let mut all_lens = Vec::with_capacity(hdr_chans * doc_h as usize);
            for _ in 0..(hdr_chans * doc_h as usize) {
                all_lens.push(read_u16(b, &mut pos).unwrap_or(0) as usize);
            }
            for ch in 0..hdr_chans {
                let mut plane = Vec::with_capacity(plane_len);
                for row_i in 0..doc_h as usize {
                    let rl = all_lens[ch * doc_h as usize + row_i];
                    if let Some(row) = b.get(pos..pos + rl) {
                        plane.extend_from_slice(&decode_packbits(row, doc_w as usize));
                    }
                    pos += rl;
                }
                if ch < 4 {
                    planes.push(plane);
                }
            }
        }
        if planes.len() >= 3 {
            for i in 0..plane_len {
                let o = i * 4;
                merged[o] = planes[0].get(i).copied().unwrap_or(0);
                merged[o + 1] = planes[1].get(i).copied().unwrap_or(0);
                merged[o + 2] = planes[2].get(i).copied().unwrap_or(0);
                merged[o + 3] = planes.get(3).and_then(|p| p.get(i).copied()).unwrap_or(255);
            }
        }
    }
    if layers.len() == 1 && merged.iter().all(|&x| x == 0) {
        merged = layers[0].rgba.clone();
    }
    Ok(DecodedImage::Psd { layers, merged: (merged, doc_w, doc_h) })
}

pub fn decode_image_file(path: &Path) -> Result<DecodedImage, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("Couldn't read {}: {e}", path.display()))?;
    let ext = path.extension().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default();
    if ext == "psd" || bytes.starts_with(b"8BPS") {
        return decode_psd_bytes(&bytes);
    }
    let img = Image::from_file_with_format(&bytes, None)
        .map_err(|e| format!("Couldn't decode image {}: {e}", path.display()))?;
    Ok(DecodedImage::Flat { w: img.width as u32, h: img.height as u32, rgba: img.bytes })
}

/// Fit RGBA pixels into `(pw, ph)` transparent buffer preserving aspect ratio (no upscaling for small sprites; centered).
fn fit_to_panel(rgba: &[u8], sw: u32, sh: u32, pw: u32, ph: u32) -> Vec<u8> {
    if sw == pw && sh == ph {
        return rgba.to_vec();
    }
    let (dw, dh, src_buf) = if sw > pw || sh > ph {
        let s = (pw as f32 / sw.max(1) as f32).min(ph as f32 / sh.max(1) as f32);
        let dw = ((sw as f32 * s).round() as u32).clamp(1, pw);
        let dh = ((sh as f32 * s).round() as u32).clamp(1, ph);
        (dw, dh, resize_rgba(rgba, sw, sh, dw, dh))
    } else {
        (sw, sh, rgba.to_vec())
    };
    let ox = (pw.saturating_sub(dw)) / 2;
    let oy = (ph.saturating_sub(dh)) / 2;
    let mut out = vec![0u8; (pw * ph * 4) as usize];
    for y in 0..dh {
        let src_row = (y * dw * 4) as usize;
        let dst_row = (((oy + y) * pw + ox) * 4) as usize;
        let row_bytes = (dw * 4) as usize;
        out[dst_row..dst_row + row_bytes].copy_from_slice(&src_buf[src_row..src_row + row_bytes]);
    }
    out
}

fn make_image_layer(name: &str, rgba: &[u8], sw: u32, sh: u32, pw: u32, ph: u32, opacity: u8, visible: bool) -> Layer {
    let mut l = Layer::bitmap(name);
    l.opacity = (opacity as f32 / 255.0).clamp(0.0, 1.0);
    l.visible = visible;
    let buf = fit_to_panel(rgba, sw, sh, pw, ph);
    l.pixels = Some(Arc::new(buf));
    l.version = new_version();
    l
}

// ================================================================ Overwrite helper (shared with timeline.rs)

/// Trim, split, or remove clips on `clips` overlapping `[a, b)`, keeping `keep_id` if present.
/// Returns how many existing clips were affected.
pub fn overwrite_track_range(clips: &mut Vec<AudioClip>, keep_id: Option<Id>, a: f64, b: f64) -> usize {
    let mut changed = 0;
    let mut keep = vec![];
    for c in clips.drain(..) {
        if keep_id == Some(c.id) {
            keep.push(c);
            continue;
        }
        let (ca, cb) = (c.start, c.start + c.length());
        if cb <= a || ca >= b {
            keep.push(c);
            continue;
        }
        changed += 1;
        if ca < a {
            let mut l = c.clone();
            l.trim_out = l.trim_in + (a - ca);
            keep.push(l);
        }
        if cb > b {
            let mut rgt = c.clone();
            rgt.id = new_id();
            rgt.trim_in = c.trim_in + (b - ca);
            rgt.start = b;
            keep.push(rgt);
        }
    }
    *clips = keep;
    changed
}

// ================================================================ App methods

impl App {
    pub fn file_dialog_images(&self) -> rfd::FileDialog {
        self.file_dialog().add_filter("Images", &["png", "jpg", "jpeg", "bmp", "tga", "psd"])
    }

    pub fn file_dialog_audio(&self) -> rfd::FileDialog {
        self.file_dialog().add_filter("Sound", &["wav", "ogg", "flac", "mp3", "m4a", "aac", "aif", "aiff"])
    }

    /// File > Import > Images as Scenes: create a new scene at the end of the project for each selected image.
    pub fn import_images_as_scenes(&mut self, paths: &[PathBuf]) {
        if paths.is_empty() {
            return;
        }
        let mut sorted = paths.to_vec();
        sort_paths_alphanum(&mut sorted);
        let (pw, ph) = (self.proj.width, self.proj.height);
        let fps = self.proj.fps;
        let mut created = vec![];
        self.checkpoint();
        for path in &sorted {
            let dec = match decode_image_file(path) {
                Ok(d) => d,
                Err(e) => {
                    self.modal = Some(crate::app::Modal::Message { title: "Import Images as Scenes".into(), text: e });
                    continue;
                }
            };
            let stem = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "Image".into());
            let layer = match dec {
                DecodedImage::Flat { w, h, rgba } => make_image_layer(&stem, &rgba, w, h, pw, ph, 255, true),
                DecodedImage::Psd { merged: (rgba, w, h), .. } => make_image_layer(&stem, &rgba, w, h, pw, ph, 255, true),
            };
            let mut panel = Panel::new(new_panel_frames(fps));
            panel.layers = vec![layer];
            let pid = panel.id;
            let sc_name = self.proj.next_scene_name_pub();
            if let Some(seq) = self.proj.sequences.last_mut() {
                seq.scenes.push(Scene { id: new_id(), name: sc_name, panels: vec![panel] });
                created.push(pid);
            }
        }
        if created.is_empty() {
            self.undo.pop();
            return;
        }
        let first = created[0];
        self.select_panel(first);
        self.touch();
        let n = created.len();
        self.say(format!("Imported {n} image{} as new scene{}", if n == 1 { "" } else { "s" }, if n == 1 { "" } else { "s" }));
    }

    /// File > Import > Images as Layers (and drag & drop images): insert each image as a layer on top in alphanumerical order.
    pub fn import_images_as_layers(&mut self, panel_id: Id, paths: &[PathBuf]) {
        if paths.is_empty() {
            return;
        }
        let mut sorted = paths.to_vec();
        sort_paths_alphanum(&mut sorted);
        self.select_panel(panel_id);
        self.checkpoint();
        self.process_image_layer_queue(panel_id, sorted, 0);
    }

    fn process_image_layer_queue(&mut self, panel_id: Id, mut queue: Vec<PathBuf>, mut imported_layers: usize) {
        let (pw, ph) = (self.proj.width, self.proj.height);
        while !queue.is_empty() {
            let path = queue.remove(0);
            let dec = match decode_image_file(&path) {
                Ok(d) => d,
                Err(e) => {
                    self.modal = Some(crate::app::Modal::Message { title: "Import Images as Layers".into(), text: e });
                    continue;
                }
            };
            let stem = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "Layer".into());
            match dec {
                DecodedImage::Flat { w, h, rgba } => {
                    let nl = make_image_layer(&stem, &rgba, w, h, pw, ph, 255, true);
                    let nid = nl.id;
                    if let Some(p) = self.proj.panel_mut(panel_id) {
                        p.layers.insert(0, nl);
                    }
                    if panel_id == self.sel {
                        self.layer = nid;
                    }
                    imported_layers += 1;
                }
                DecodedImage::Psd { layers, merged } => {
                    if layers.len() > 1 {
                        self.import_ui.psd_ask = Some(PsdLayerAsk {
                            panel_id,
                            file_stem: stem,
                            layers,
                            merged,
                            remaining_paths: queue,
                        });
                        if imported_layers > 0 {
                            self.touch();
                        }
                        return;
                    }
                    let (rgba, w, h) = if layers.len() == 1 {
                        (layers[0].rgba.clone(), layers[0].w, layers[0].h)
                    } else {
                        merged
                    };
                    let nl = make_image_layer(&stem, &rgba, w, h, pw, ph, 255, true);
                    let nid = nl.id;
                    if let Some(p) = self.proj.panel_mut(panel_id) {
                        p.layers.insert(0, nl);
                    }
                    if panel_id == self.sel {
                        self.layer = nid;
                    }
                    imported_layers += 1;
                }
            }
        }
        if imported_layers > 0 {
            self.touch();
            self.say(format!("Imported {imported_layers} image layer{}", if imported_layers == 1 { "" } else { "s" }));
        } else {
            self.undo.pop();
        }
    }

    pub fn answer_psd_layer_ask(&mut self, separate: bool) {
        let Some(ask) = self.import_ui.psd_ask.take() else { return };
        let (pw, ph) = (self.proj.width, self.proj.height);
        let mut added = 0usize;
        if separate {
            for ld in &ask.layers {
                let nl = make_image_layer(&ld.name, &ld.rgba, ld.w, ld.h, pw, ph, ld.opacity, ld.visible);
                let nid = nl.id;
                if let Some(p) = self.proj.panel_mut(ask.panel_id) {
                    p.layers.insert(0, nl);
                }
                if ask.panel_id == self.sel {
                    self.layer = nid;
                }
                added += 1;
            }
        } else {
            let (rgba, w, h) = ask.merged;
            let nl = make_image_layer(&ask.file_stem, &rgba, w, h, pw, ph, 255, true);
            let nid = nl.id;
            if let Some(p) = self.proj.panel_mut(ask.panel_id) {
                p.layers.insert(0, nl);
            }
            if ask.panel_id == self.sel {
                self.layer = nid;
            }
            added += 1;
        }
        self.process_image_layer_queue(ask.panel_id, ask.remaining_paths, added);
    }

    /// Open Import Sound Clips dialog (or directly browse & apply defaults if `dont_show_again` is active).
    pub fn open_import_sound_dialog(&mut self, interactive: bool) {
        if self.import_ui.audio_cfg.dont_show_again {
            if !interactive {
                return;
            }
            if let Some(files) = self.file_dialog_audio().pick_files() {
                let cfg = self.import_ui.audio_cfg.clone();
                self.import_sound_files_with_cfg(&files, None, None, &cfg);
            }
            return;
        }
        self.import_ui.audio_dlg = Some(ImportAudioDlg::default());
    }

    /// Import one or more audio files using Import Sound Clips configuration (or explicit track/time for timeline drops).
    pub fn import_sound_files_with_cfg(&mut self, paths: &[PathBuf], track_override: Option<usize>, time_override: Option<f64>, cfg: &AudioImportCfg) {
        if paths.is_empty() {
            return;
        }
        let mut sorted = paths.to_vec();
        sort_paths_alphanum(&mut sorted);
        if self.proj.audio_tracks.is_empty() {
            self.proj.audio_tracks.push(AudioTrack { id: new_id(), name: "A1".into(), muted: false, solo: false, locked: false, clips: vec![] });
        }
        let target_ti = if let Some(ti) = track_override {
            ti.min(self.proj.audio_tracks.len() - 1)
        } else if cfg.dest_new_track {
            let n = self.proj.audio_tracks.len() + 1;
            self.proj.audio_tracks.push(AudioTrack { id: new_id(), name: format!("A{n}"), muted: false, solo: false, locked: false, clips: vec![] });
            n - 1
        } else {
            self.sel_track.min(self.proj.audio_tracks.len() - 1)
        };
        if self.proj.audio_tracks[target_ti].locked {
            self.say(format!("Audio track {} is locked", self.proj.audio_tracks[target_ti].name));
            return;
        }
        self.sel_track = target_ti;

        let fps = self.proj.fps as f64;
        let mut cursor_at = if let Some(t) = time_override {
            t.max(0.0)
        } else if cfg.at_current_frame {
            self.proj.seconds(self.frame)
        } else {
            0.0
        };

        self.checkpoint();
        let mut added = 0usize;
        let mut last_name = String::new();
        for path in &sorted {
            let samples = match audio::decode_file(path) {
                Ok(s) => s,
                Err(e) => {
                    self.modal = Some(crate::app::Modal::Message { title: "Couldn't import sound".into(), text: e });
                    continue;
                }
            };
            let name = path.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "sound".into());
            let secs = samples.len() as f64 / 2.0 / SAMPLE_RATE as f64;
            let mut start = cursor_at;
            let mut trim_out = secs;

            if track_override.is_some() || !cfg.dest_new_track {
                let track = &mut self.proj.audio_tracks[target_ti];
                if cfg.overwrite_existing || track_override.is_some() {
                    if cfg.overwrite_existing && track_override.is_none() {
                        overwrite_track_range(&mut track.clips, None, start, start + secs);
                    } else if track_override.is_some() && self.tl.overwrite {
                        overwrite_track_range(&mut track.clips, None, start, start + secs);
                    }
                } else {
                    // Fill Next Available Frames: advance past any clip covering `start`, then trim just before next clip.
                    let mut guard = 0usize;
                    while guard < 64 {
                        guard += 1;
                        if let Some(cov_end) = track.clips.iter().find(|c| c.start <= start + 1e-6 && c.end() > start + 1e-6).map(|c| c.end()) {
                            start = cov_end;
                        } else {
                            break;
                        }
                    }
                    if let Some(next_start) = track.clips.iter().filter(|c| c.start > start + 1e-6).map(|c| c.start).reduce(f64::min) {
                        trim_out = trim_out.min(next_start - start);
                    }
                    if trim_out < 1.0 / fps.max(1.0) {
                        continue;
                    }
                }
            }

            let sid = new_id();
            self.peaks.insert(sid, audio::peaks(&samples));
            self.proj.sources.push(AudioSource { id: sid, name: name.clone(), blob: None, samples: Arc::new(samples) });
            let cid = new_id();
            self.proj.audio_tracks[target_ti].clips.push(AudioClip {
                id: cid,
                source: sid,
                name: name.clone(),
                start,
                trim_in: 0.0,
                trim_out,
                volume: 1.0,
                linked_panel: None,
                link_offset: 0.0,
            });
            self.sel_clip = Some(cid);
            cursor_at = start + trim_out;
            last_name = name;
            added += 1;
        }

        if added == 0 {
            self.undo.pop();
            return;
        }
        self.dock_tab = crate::app::DockTab::Timeline;
        self.touch();
        let tname = self.proj.audio_tracks[target_ti].name.clone();
        if added == 1 {
            self.say(format!("Imported sound \"{last_name}\" to {tname}"));
        } else {
            self.say(format!("Imported {added} sound clips to {tname}"));
        }
    }

    /// Route external files dropped onto the application window.
    pub fn handle_dropped_files(&mut self, files: &[PathBuf], mouse: Vec2) {
        if files.is_empty() {
            return;
        }
        let mut projects = vec![];
        let mut images = vec![];
        let mut sounds = vec![];
        for f in files {
            let ext = f.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
            if ext == "scenesketch" || ext == "inkreel" {
                projects.push(f.clone());
            } else if is_image_ext(&ext) {
                images.push(f.clone());
            } else {
                sounds.push(f.clone());
            }
        }
        for p in projects {
            self.open_path(&p);
        }
        if !images.is_empty() {
            // 1. Check Thumbnails / Overview panel cards or Timeline panels
            let thumb_hit = self.import_ui.th_panel_rects.iter().find(|(_, r)| r.contains(mouse)).map(|(id, _)| *id);
            let tl_panel_hit = self.import_ui.tl_geom.as_ref().and_then(|g| g.panel_rects.iter().find(|(_, r)| r.contains(mouse)).map(|(id, _)| *id));
            let vtrack_hit = self.import_ui.tl_geom.as_ref().map(|g| g.vtrack_rect.contains(mouse)).unwrap_or(false);

            if let Some(pid) = thumb_hit.or(tl_panel_hit) {
                self.import_images_as_layers(pid, &images);
            } else if vtrack_hit {
                for img in &images {
                    self.import_image_file(img);
                }
            } else {
                // Stage View, Camera View, Layers view (or fallback onto current panel)
                self.import_images_as_layers(self.sel, &images);
            }
        }
        if !sounds.is_empty() {
            if let Some((ti, drop_t)) = self.timeline_audio_drop_target(mouse) {
                let mut cfg = self.import_ui.audio_cfg.clone();
                cfg.dest_new_track = false;
                self.import_sound_files_with_cfg(&sounds, Some(ti), Some(drop_t), &cfg);
            } else {
                sort_paths_alphanum(&mut sounds);
                for f in &sounds {
                    self.import_sound_file(f);
                }
            }
        }
    }

    fn timeline_audio_drop_target(&self, m: Vec2) -> Option<(usize, f64)> {
        let g = self.import_ui.tl_geom.as_ref()?;
        let tracks_area = Rect::new(g.x0, g.ty0, g.content.w, g.tracks_h);
        if !tracks_area.contains(m) || self.proj.audio_tracks.is_empty() {
            return None;
        }
        let ti = (((m.y - g.ty0 + g.tl_vscroll) / g.track_h).floor() as isize).clamp(0, self.proj.audio_tracks.len() as isize - 1) as usize;
        let frame_f = ((m.x - g.x0 + g.tl_scroll) / g.ppf.max(0.01)).max(0.0);
        let t_sec = frame_f as f64 / self.proj.fps.max(1) as f64;
        Some((ti, t_sec))
    }

    /// Draw Import Sound Clips dialog & PSD multi-layer prompt overlays.
    pub fn import_overlays(&mut self, ui: &mut Ui) {
        self.import_sound_overlay(ui);
        self.psd_ask_overlay(ui);
    }

    fn import_sound_overlay(&mut self, ui: &mut Ui) {
        let Some(mut dlg) = self.import_ui.audio_dlg.clone() else { return };
        let (sw, sh) = (screen_width(), screen_height());
        ui.overlay.push(Rect::new(0.0, 0.0, sw, sh));
        ui.drawn.insert("import_sound_dlg");
        draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.0, 0.0, 0.0, 0.45));

        let win = Rect::new(((sw - 420.0) / 2.0).round(), ((sh - 370.0) / 2.0).round(), 420.0, 370.0);
        draw_rectangle(win.x, win.y, win.w, win.h, C_PANEL);
        draw_rectangle_lines(win.x, win.y, win.w, win.h, 1.0, C_BORDER);
        draw_rectangle(win.x, win.y, win.w, 26.0, C_HEADER);
        ui.text_bold("Import Sound Clips", win.x + 10.0, win.y + 18.0, 13.0, WHITE);

        // Source Sound Clips
        let src_box = Rect::new(win.x + 12.0, win.y + 34.0, win.w - 24.0, 56.0);
        framed_box(ui, src_box, "Source Sound Clips");
        let path_r = Rect::new(src_box.x + 12.0, src_box.y + 22.0, src_box.w - 60.0, 22.0);
        ui.text_line("isc_path", path_r, &mut dlg.path_text);
        let browse_r = Rect::new(path_r.x + path_r.w + 8.0, path_r.y, 28.0, 22.0);
        if ui.icon_button("isc_browse", browse_r, Icon::Folder, "Browse sound files", false) {
            if let Some(files) = self.file_dialog_audio().pick_files() {
                dlg.path_text = if files.len() == 1 {
                    files[0].display().to_string()
                } else {
                    format!("{} files selected ({})", files.len(), files.first().and_then(|p| p.parent()).map(|p| p.display().to_string()).unwrap_or_default())
                };
                dlg.paths = files;
            }
        }

        // Target Audio Track (Destination) & Target Frame (Position)
        let mut cfg = self.import_ui.audio_cfg.clone();
        let half_w = (win.w - 34.0) * 0.5;
        let dest_box = Rect::new(win.x + 12.0, src_box.y + src_box.h + 10.0, half_w, 76.0);
        framed_box(ui, dest_box, "Target Audio Track");
        if radio(ui, "isc_dest_new", Rect::new(dest_box.x + 12.0, dest_box.y + 20.0, dest_box.w - 20.0, 22.0), "New Audio Track", cfg.dest_new_track, true) {
            cfg.dest_new_track = true;
        }
        if radio(ui, "isc_dest_cur", Rect::new(dest_box.x + 12.0, dest_box.y + 44.0, dest_box.w - 20.0, 22.0), "Current Audio Track", !cfg.dest_new_track, true) {
            cfg.dest_new_track = false;
        }

        let pos_box = Rect::new(dest_box.x + half_w + 10.0, dest_box.y, half_w, 76.0);
        framed_box(ui, pos_box, "Target Frame");
        if radio(ui, "isc_pos_first", Rect::new(pos_box.x + 12.0, pos_box.y + 20.0, pos_box.w - 20.0, 22.0), "First Frame", !cfg.at_current_frame, true) {
            cfg.at_current_frame = false;
        }
        if radio(ui, "isc_pos_cur", Rect::new(pos_box.x + 12.0, pos_box.y + 44.0, pos_box.w - 20.0, 22.0), "Current Frame", cfg.at_current_frame, true) {
            cfg.at_current_frame = true;
        }

        // Import Rule (active only when Current Audio Track is chosen)
        let rule_enabled = !cfg.dest_new_track;
        let rule_box = Rect::new(win.x + 12.0, dest_box.y + dest_box.h + 10.0, win.w - 24.0, 76.0);
        framed_box(ui, rule_box, "Import Rule");
        if radio(ui, "isc_rule_over", Rect::new(rule_box.x + 12.0, rule_box.y + 20.0, rule_box.w - 24.0, 22.0), "Overwrite Existing Sound Clips", cfg.overwrite_existing, rule_enabled) {
            cfg.overwrite_existing = true;
        }
        if radio(ui, "isc_rule_fill", Rect::new(rule_box.x + 12.0, rule_box.y + 44.0, rule_box.w - 24.0, 22.0), "Fill Next Available Frames", !cfg.overwrite_existing, rule_enabled) {
            cfg.overwrite_existing = false;
        }

        // Set as default and don't show dialog again
        ui.checkbox("isc_dont_show", Rect::new(win.x + 14.0, rule_box.y + rule_box.h + 12.0, win.w - 28.0, 22.0), "Set as default and don't show dialog again", &mut cfg.dont_show_again);
        self.import_ui.audio_cfg = cfg.clone();

        let ok = ui.button("isc_ok", Rect::new(win.x + win.w - 196.0, win.y + win.h - 38.0, 88.0, 26.0), "OK", true) || ui.inp.key(KeyCode::Enter) || ui.inp.key(KeyCode::KpEnter);
        let cancel = ui.button("isc_cancel", Rect::new(win.x + win.w - 100.0, win.y + win.h - 38.0, 88.0, 26.0), "Cancel", false) || ui.inp.key(KeyCode::Escape);
        ui.inp.pressed[0] = false;

        if ok {
            let paths = if !dlg.paths.is_empty() {
                dlg.paths.clone()
            } else if !dlg.path_text.trim().is_empty() {
                vec![PathBuf::from(dlg.path_text.trim())]
            } else {
                vec![]
            };
            if paths.is_empty() {
                self.say("Pick a sound file using Browse first");
                self.import_ui.audio_dlg = Some(dlg);
            } else {
                self.import_ui.audio_dlg = None;
                self.import_sound_files_with_cfg(&paths, None, None, &cfg);
            }
        } else if cancel {
            self.import_ui.audio_dlg = None;
        } else {
            self.import_ui.audio_dlg = Some(dlg);
        }
    }

    fn psd_ask_overlay(&mut self, ui: &mut Ui) {
        let Some(ask) = self.import_ui.psd_ask.clone() else { return };
        let (sw, sh) = (screen_width(), screen_height());
        ui.overlay.push(Rect::new(0.0, 0.0, sw, sh));
        ui.drawn.insert("psd_layer_ask_dlg");
        draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.0, 0.0, 0.0, 0.45));

        let win = Rect::new(((sw - 440.0) / 2.0).round(), ((sh - 170.0) / 2.0).round(), 440.0, 170.0);
        draw_rectangle(win.x, win.y, win.w, win.h, C_PANEL);
        draw_rectangle_lines(win.x, win.y, win.w, win.h, 1.0, C_BORDER);
        draw_rectangle(win.x, win.y, win.w, 26.0, C_HEADER);
        ui.text_bold("Import Photoshop Document (.psd)", win.x + 10.0, win.y + 18.0, 13.0, WHITE);

        let msg = format!(
            "\"{}\".psd has {} layers. Would you like to import each layer separately as its own layer in the panel?\n\nYes: import each layer separately.\nNo: import as a single flattened layer.",
            ask.file_stem,
            ask.layers.len()
        );
        let mut y = win.y + 40.0;
        for para in msg.split('\n') {
            if para.is_empty() {
                y += 8.0;
                continue;
            }
            for (a, b) in ui.wrap_lines(para, win.w - 28.0, 12.0) {
                ui.text(&para[a..b], win.x + 14.0, y + 12.0, 12.0, C_TEXT);
                y += 16.0;
            }
        }

        let yes = ui.button("psd_yes", Rect::new(win.x + win.w - 196.0, win.y + win.h - 36.0, 88.0, 24.0), "Yes", true) || ui.inp.key(KeyCode::Enter);
        let no = ui.button("psd_no", Rect::new(win.x + win.w - 100.0, win.y + win.h - 36.0, 88.0, 24.0), "No", false) || ui.inp.key(KeyCode::Escape);
        ui.inp.pressed[0] = false;

        if yes {
            self.answer_psd_layer_ask(true);
        } else if no {
            self.answer_psd_layer_ask(false);
        }
    }
}
