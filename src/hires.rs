//! Resolution beyond the project size.
//! - Bitmap layers have a pixel density (100 % = project size). Above 100 % the layer keeps a
//!   full-density copy (`Layer::hires`): brush strokes are drawn into it at full density, and any
//!   other change to the project-size pixels (paint, move, merge...) is copied in, so the stage can
//!   show the drawing sharply when zoomed in.
//! - Vector layers are points and curves: the stage redraws them at the zoom it shows.

use crate::model::*;
use crate::vector;
use std::sync::Arc;

/// Densities offered for new bitmap layers.
pub const DENSITIES: [f32; 5] = [1.0, 1.5, 2.0, 3.0, 4.0];

pub fn size_at(w: u32, h: u32, d: f32) -> (u32, u32) {
    (((w as f32 * d).round() as u32).max(1), ((h as f32 * d).round() as u32).max(1))
}

/// Bilinear sample (premultiplied while mixing) of a w x h picture at (x, y) in its pixel units.
fn sample(px: &[u8], w: u32, h: u32, x: f32, y: f32) -> [u8; 4] {
    let x = x.clamp(0.0, (w - 1) as f32);
    let y = y.clamp(0.0, (h - 1) as f32);
    let (x0, y0) = (x.floor() as u32, y.floor() as u32);
    let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
    let (fx, fy) = (x - x0 as f32, y - y0 as f32);
    let mut acc = [0.0f32; 4];
    for (xx, yy, wt) in [(x0, y0, (1.0 - fx) * (1.0 - fy)), (x1, y0, fx * (1.0 - fy)), (x0, y1, (1.0 - fx) * fy), (x1, y1, fx * fy)] {
        if wt <= 0.0 {
            continue;
        }
        let i = ((yy * w + xx) * 4) as usize;
        let a = px[i + 3] as f32 / 255.0;
        acc[0] += px[i] as f32 * a * wt;
        acc[1] += px[i + 1] as f32 * a * wt;
        acc[2] += px[i + 2] as f32 * a * wt;
        acc[3] += a * wt;
    }
    if acc[3] <= 0.0 {
        return [0, 0, 0, 0];
    }
    [(acc[0] / acc[3]).round() as u8, (acc[1] / acc[3]).round() as u8, (acc[2] / acc[3]).round() as u8, (acc[3] * 255.0).round() as u8]
}

/// Scale a picture up (bilinear).
pub fn upscale(px: &[u8], w: u32, h: u32, tw: u32, th: u32) -> Vec<u8> {
    let mut out = vec![0u8; (tw * th * 4) as usize];
    let (sx, sy) = (w as f32 / tw as f32, h as f32 / th as f32);
    for y in 0..th {
        let fy = (y as f32 + 0.5) * sy - 0.5;
        for x in 0..tw {
            let c = sample(px, w, h, (x as f32 + 0.5) * sx - 0.5, fy);
            let i = ((y * tw + x) * 4) as usize;
            out[i..i + 4].copy_from_slice(&c);
        }
    }
    out
}

/// A line drawn s times bigger.
pub fn scale_stroke(s: &VStroke, k: f32) -> VStroke {
    let mut n = s.clone();
    n.size *= k;
    for p in n.points.iter_mut() {
        p.x = (p.x + 0.5) * k - 0.5;
        p.y = (p.y + 0.5) * k - 0.5;
        p.hin = (p.hin.0 * k, p.hin.1 * k);
        p.hout = (p.hout.0 * k, p.hout.1 * k);
    }
    if let Some(f) = n.fill.as_mut() {
        f.gap = (f.gap as f32 * k).round() as u32;
        if let Some(g) = f.grad.as_mut() {
            g.a = (g.a.0 * k, g.a.1 * k);
            g.b = (g.b.0 * k, g.b.1 * k);
        }
    }
    n
}

/// Is this bitmap layer kept above project size?
pub fn has_density(l: &Layer) -> bool {
    l.kind == LayerKind::Bitmap && l.density > 1.001
}

/// Bring the full-density copy up to date with the project-size pixels.
/// Untouched areas keep their full detail; changed pixels are copied in (smoothly enlarged).
pub fn sync(l: &mut Layer, w: u32, h: u32) {
    if !has_density(l) {
        if l.hires.is_some() {
            l.hires = None;
            l.hires_src = None;
        }
        return;
    }
    let (hw, hh) = size_at(w, h, l.density);
    let Some(px) = l.pixels.clone() else {
        if l.hires.is_some() {
            l.hires = None;
            l.hires_src = None;
            l.hires_gen = new_version();
        }
        return;
    };
    if let (Some(src), Some(hr)) = (&l.hires_src, &l.hires) {
        if Arc::ptr_eq(src, &px) && hr.len() == (hw * hh * 4) as usize {
            return;
        }
    }
    let usable = l.hires.as_ref().map(|hr| hr.len() == (hw * hh * 4) as usize).unwrap_or(false) && l.hires_src.as_ref().map(|s| s.len() == px.len()).unwrap_or(false);
    if !usable {
        l.hires = Some(Arc::new(upscale(&px, w, h, hw, hh)));
        l.hires_src = Some(px);
        l.hires_gen = new_version();
        return;
    }
    let src = l.hires_src.clone().unwrap();
    // which project-size pixels changed
    let n = (w * h) as usize;
    let mut changed = vec![false; n];
    let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0u32, 0u32);
    for i in 0..n {
        if px[i * 4..i * 4 + 4] != src[i * 4..i * 4 + 4] {
            changed[i] = true;
            let (x, y) = (i as u32 % w, i as u32 / w);
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x);
            y1 = y1.max(y);
        }
    }
    if x0 != u32::MAX {
        let d = l.density;
        let hr = Arc::make_mut(l.hires.as_mut().unwrap());
        let hx0 = ((x0 as f32 * d).floor() as u32).min(hw - 1);
        let hy0 = ((y0 as f32 * d).floor() as u32).min(hh - 1);
        let hx1 = (((x1 + 1) as f32 * d).ceil() as u32).min(hw);
        let hy1 = (((y1 + 1) as f32 * d).ceil() as u32).min(hh);
        for hy in hy0..hy1 {
            let ly = (((hy as f32 + 0.5) / d) as u32).min(h - 1);
            for hx in hx0..hx1 {
                let lx = (((hx as f32 + 0.5) / d) as u32).min(w - 1);
                if !changed[(ly * w + lx) as usize] {
                    continue;
                }
                let c = sample(&px, w, h, (hx as f32 + 0.5) / d - 0.5, (hy as f32 + 0.5) / d - 0.5);
                let i = ((hy * hw + hx) * 4) as usize;
                hr[i..i + 4].copy_from_slice(&c);
            }
        }
        l.hires_gen = new_version();
    }
    l.hires_src = Some(px);
}

/// A stroke was just added to the project-size pixels: draw it at full density too.
/// Call `sync` before the stroke starts so only the stroke itself is new.
pub fn add_stroke(l: &mut Layer, w: u32, h: u32, rec: &VStroke) {
    if !has_density(l) {
        return;
    }
    let (hw, hh) = size_at(w, h, l.density);
    let Some(px) = l.pixels.clone() else { return };
    if l.hires.as_ref().map(|hr| hr.len() != (hw * hh * 4) as usize).unwrap_or(true) {
        // first drawing on this layer: start from an empty full-density picture
        let blank_before = l.hires_src.is_none();
        if blank_before {
            l.hires = Some(Arc::new(vec![0u8; (hw * hh * 4) as usize]));
        } else {
            sync(l, w, h);
            return;
        }
    }
    let big = scale_stroke(rec, l.density);
    let hr = Arc::make_mut(l.hires.as_mut().unwrap());
    vector::draw_onto(hr, hw, hh, &big, &[]);
    l.hires_src = Some(px);
    l.hires_gen = new_version();
}

/// A vector layer drawn k times bigger (for a sharp stage when zoomed in).
pub fn render_vector(base: Option<&Arc<Vec<u8>>>, strokes: &[VStroke], w: u32, h: u32, k: f32) -> (Vec<u8>, u32, u32) {
    let (sw, sh) = size_at(w, h, k);
    let big_base = base.map(|b| Arc::new(upscale(b, w, h, sw, sh)));
    let big: Vec<VStroke> = strokes.iter().map(|s| scale_stroke(s, k)).collect();
    (vector::render_pixels(big_base.as_ref(), &big, sw, sh), sw, sh)
}

// ---------------------------------------------------------------- the stage when zoomed in

use crate::app::App;
use macroquad::prelude::*;
use std::sync::mpsc;

/// Sharper pictures of the selected panel's layers, for zoom above 100 %.
#[derive(Default)]
pub struct Detail {
    pub tex: std::collections::HashMap<Id, (u64, Texture2D)>,
    pub jobs: Vec<(Id, u64, mpsc::Receiver<(Vec<u8>, u32, u32)>)>,
}

/// How much sharper than the project size a vector layer is drawn at this zoom.
pub fn vector_scale(zoom: f32, w: u32, h: u32) -> f32 {
    let k = zoom.ceil().clamp(1.0, 3.0);
    k.min(4096.0 / w.max(h) as f32).floor().max(1.0)
}

impl App {
    /// The sharp picture of a layer to show instead of the project-size one, if there is one.
    pub fn detail_texture(&mut self, l: &Layer) -> Option<Texture2D> {
        if self.view.zoom <= 1.05 || self.stroke.as_ref().map(|s| s.layer == l.id).unwrap_or(false) || self.layer_pending(l.id) {
            return None;
        }
        let (w, h) = (self.proj.width, self.proj.height);
        match l.kind {
            LayerKind::Bitmap if has_density(l) => {
                let key = l.hires_gen;
                if let Some((k, t)) = self.detail.tex.get(&l.id) {
                    if *k == key {
                        return Some(t.clone());
                    }
                }
                let hr = l.hires.as_ref()?;
                let (hw, hh) = size_at(w, h, l.density);
                if hw > 8192 || hh > 8192 || hr.len() != (hw * hh * 4) as usize {
                    return None;
                }
                let t = Texture2D::from_rgba8(hw as u16, hh as u16, &self.tex.upload_bytes(hr));
                t.set_filter(FilterMode::Linear);
                self.detail.tex.insert(l.id, (key, t.clone()));
                Some(t)
            }
            LayerKind::Vector if !l.strokes.is_empty() => {
                let k = vector_scale(self.view.zoom, w, h);
                if k <= 1.0 {
                    return None;
                }
                let key = l.version.wrapping_mul(31).wrapping_add(k as u64);
                if let Some((kk, t)) = self.detail.tex.get(&l.id) {
                    if *kk == key {
                        return Some(t.clone());
                    }
                }
                if !self.detail.jobs.iter().any(|j| j.0 == l.id && j.1 == key) {
                    self.detail.jobs.retain(|j| j.0 != l.id);
                    let (base, strokes) = (l.base.clone(), l.strokes.clone());
                    let (tx, rx) = mpsc::channel();
                    std::thread::spawn(move || {
                        let _ = tx.send(render_vector(base.as_ref(), &strokes, w, h, k));
                    });
                    self.detail.jobs.push((l.id, key, rx));
                }
                None
            }
            _ => None,
        }
    }

    /// Finished sharp pictures go to the graphics card; layers no longer shown are let go.
    pub fn poll_detail(&mut self) {
        let mut i = 0;
        while i < self.detail.jobs.len() {
            match self.detail.jobs[i].2.try_recv() {
                Ok((px, sw, sh)) => {
                    let (id, key, _) = self.detail.jobs.remove(i);
                    let t = Texture2D::from_rgba8(sw as u16, sh as u16, &self.tex.upload_bytes(&px));
                    t.set_filter(FilterMode::Linear);
                    self.detail.tex.insert(id, (key, t));
                }
                Err(mpsc::TryRecvError::Empty) => i += 1,
                Err(_) => {
                    self.detail.jobs.remove(i);
                }
            }
        }
        let ids: Vec<Id> = self.panel().layers.iter().map(|l| l.id).collect();
        self.detail.tex.retain(|id, _| ids.contains(id));
        self.detail.jobs.retain(|j| ids.contains(&j.0));
    }
}
