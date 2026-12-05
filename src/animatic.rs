//! The animatic: what each frame of the movie shows.
//! - layer animation: a layer with animation enabled moves, scales, turns and fades between its keys
//! - transitions into a panel: Dissolve, Wipe or Slide from the panel before
//! - the video track (V1): pictures shown full frame over the panels for their time
//! The Stage view plays these back, and both MP4 exports render every frame with `FrameRenderer`.

use crate::model::*;
use crate::raster::{self, Affine};
use std::collections::HashMap;
use std::sync::Arc;

pub const TRANSITIONS: [&str; 3] = ["Dissolve", "Wipe", "Slide"];

/// The layer's animation key at a frame of its panel (None: not animated).
pub fn layer_key_at(l: &Layer, f: f32) -> Option<LayerKey> {
    if !l.animate || l.keys.is_empty() {
        return None;
    }
    let k = &l.keys;
    if f <= k[0].frame as f32 {
        return Some(k[0]);
    }
    let last = k[k.len() - 1];
    if f >= last.frame as f32 {
        return Some(last);
    }
    // Ease In / Ease Out: the movement speeds up at its start and slows down at its end
    let f = ease_time(k[0].frame as f32, last.frame as f32, l.ease_in as f32, l.ease_out as f32, f);
    for i in 1..k.len() {
        let (a, b) = (k[i - 1], k[i]);
        if f <= b.frame as f32 {
            let t = (f - a.frame as f32) / (b.frame as f32 - a.frame as f32).max(1e-6);
            let m = |x: f32, y: f32| x + (y - x) * t;
            let sy = if a.sy.is_some() || b.sy.is_some() { Some(m(a.sy.unwrap_or(a.scale), b.sy.unwrap_or(b.scale))) } else { None };
            return Some(LayerKey { frame: f as u32, x: m(a.x, b.x), y: m(a.y, b.y), scale: m(a.scale, b.scale), rotation: m(a.rotation, b.rotation), opacity: m(a.opacity, b.opacity), sy });
        }
    }
    Some(last)
}

/// A key that leaves the layer where it is.
pub fn rest_key(frame: u32) -> LayerKey {
    LayerKey { frame, x: 0.0, y: 0.0, scale: 1.0, rotation: 0.0, opacity: 1.0, sy: None }
}

/// Eased time between the first and last key: speed ramps up over `a` frames, down over `b`.
pub fn ease_time(first: f32, last: f32, a: f32, b: f32, f: f32) -> f32 {
    if a <= 0.0 && b <= 0.0 {
        return f;
    }
    let total = (last - first).max(1.0);
    let (mut a, mut b) = (a, b);
    if a + b > total {
        let k = total / (a + b);
        a *= k;
        b *= k;
    }
    let t = f - first;
    let vmax = total / (total - a / 2.0 - b / 2.0).max(1e-3);
    let s = if a > 0.0 && t < a {
        vmax * t * t / (2.0 * a)
    } else if b > 0.0 && t > total - b {
        total - vmax * (total - t) * (total - t) / (2.0 * b)
    } else {
        vmax * (a / 2.0 + (t - a))
    };
    first + s.clamp(0.0, total)
}

/// Where an animated layer's picture goes: scaled and turned around the frame centre, then moved
/// (x right, y up, rotation counter-clockwise in degrees).
pub fn layer_affine(k: &LayerKey, w: u32, h: u32, pivot: Option<(f32, f32)>) -> Affine {
    let (cx, cy) = pivot.unwrap_or((w as f32 / 2.0, h as f32 / 2.0));
    let nz = |v: f32| if v.abs() < 0.01 { 0.01f32.copysign(v) } else { v };
    let (sx, sy) = (nz(k.scale), nz(k.sy.unwrap_or(k.scale)));
    Affine::translate(-cx, -cy).then(&Affine::scale(sx, sy)).then(&Affine::rotate(-k.rotation.to_radians())).then(&Affine::translate(cx + k.x, cy - k.y))
}

pub fn set_layer_key(l: &mut Layer, k: LayerKey) {
    l.keys.retain(|x| x.frame != k.frame);
    l.keys.push(k);
    l.keys.sort_by_key(|x| x.frame);
}

pub fn panel_animated(p: &Panel) -> bool {
    p.layers.iter().any(|l| l.animate && !l.keys.is_empty())
}

/// The panel's picture at one of its frames (animated layers placed for that frame).
pub fn composite_at(p: &Panel, w: u32, h: u32, f: u32, bg: Option<[u8; 3]>) -> Vec<u8> {
    if !panel_animated(p) {
        return raster::composite(p, w, h, bg);
    }
    let mut q = p.clone();
    for l in q.layers.iter_mut() {
        let Some(k) = layer_key_at(l, f as f32) else { continue };
        if let Some(px) = l.pixels.clone() {
            let mut out = vec![0u8; (w * h * 4) as usize];
            raster::draw_affine(&mut out, w, h, &px, w, h, &layer_affine(&k, w, h, l.pivot));
            l.pixels = Some(Arc::new(out));
        }
        l.opacity *= k.opacity.clamp(0.0, 1.0);
    }
    raster::composite(&q, w, h, bg)
}

/// Blend two frames for a transition at progress t (0 = all `from`, 1 = all `to`).
pub fn blend(kind: &str, from: &[u8], to: &[u8], w: u32, h: u32, t: f32) -> Vec<u8> {
    let t = t.clamp(0.0, 1.0);
    let mut out = to.to_vec();
    match kind {
        "Wipe" => {
            // the new panel comes in from the left
            let edge = (t * w as f32) as u32;
            for y in 0..h {
                for x in edge..w {
                    let i = ((y * w + x) * 4) as usize;
                    out[i..i + 4].copy_from_slice(&from[i..i + 4]);
                }
            }
        }
        "Slide" => {
            // the new panel slides in from the right, pushing the old one out
            let off = ((1.0 - t) * w as f32) as u32;
            for y in 0..h {
                for x in 0..w {
                    let i = ((y * w + x) * 4) as usize;
                    let px = if x >= off {
                        let sx = x - off;
                        &to[((y * w + sx) * 4) as usize..((y * w + sx) * 4 + 4) as usize]
                    } else {
                        let sx = x + (w - off);
                        if sx < w { &from[((y * w + sx) * 4) as usize..((y * w + sx) * 4 + 4) as usize] } else { &to[i..i + 4] }
                    };
                    out[i..i + 4].copy_from_slice(px);
                }
            }
        }
        _ => {
            for (o, (a, b)) in out.iter_mut().zip(from.iter().zip(to.iter())) {
                *o = (*a as f32 + (*b as f32 - *a as f32) * t).round() as u8;
            }
        }
    }
    out
}

/// A picture of the video track drawn over a frame (fitted, with black around it).
pub fn overlay_clip(frame: &mut [u8], w: u32, h: u32, c: &VideoClip) {
    let Some(px) = &c.px else { return };
    for p in frame.chunks_exact_mut(4) {
        p.copy_from_slice(&[0, 0, 0, 255]);
    }
    let s = (w as f32 / c.w.max(1) as f32).min(h as f32 / c.h.max(1) as f32);
    let ox = (w as f32 - c.w as f32 * s) / 2.0;
    let oy = (h as f32 - c.h as f32 * s) / 2.0;
    let m = Affine::scale(s, s).then(&Affine::translate(ox, oy));
    raster::draw_affine(frame, w, h, px, c.w, c.h, &m);
}

/// The video clip showing at a frame of the movie.
pub fn clip_at(p: &Project, gf: u32) -> Option<&VideoClip> {
    p.video_clips.iter().rev().find(|c| gf >= c.start && gf < c.start + c.len.max(1))
}

/// Renders the frames of the movie, reusing work between frames that look the same.
pub struct FrameRenderer<'a> {
    p: &'a Project,
    panels: Vec<&'a Panel>,
    starts: Vec<u32>,
    comps: HashMap<Id, Arc<Vec<u8>>>,
    bg: Option<[u8; 3]>,
}

impl<'a> FrameRenderer<'a> {
    pub fn new(p: &'a Project) -> FrameRenderer<'a> {
        Self::new_with_bg(p, Some([255, 255, 255]))
    }
    pub fn new_with_bg(p: &'a Project, bg: Option<[u8; 3]>) -> FrameRenderer<'a> {
        let panels = p.panels();
        let mut starts = vec![];
        let mut f = 0;
        for pn in &panels {
            starts.push(f);
            f += pn.duration;
        }
        FrameRenderer { p, panels, starts, comps: HashMap::new(), bg }
    }

    fn panel_index(&self, gf: u32) -> usize {
        match self.starts.binary_search(&gf) {
            Ok(i) => i,
            Err(i) => i.saturating_sub(1),
        }
        .min(self.panels.len().saturating_sub(1))
    }

    /// What frame `gf` looks like, as a key: frames with the same key are the same picture.
    pub fn key(&self, gf: u32) -> u64 {
        let i = self.panel_index(gf);
        let pn = self.panels[i];
        let local = gf - self.starts[i];
        let (w, h) = (self.p.width, self.p.height);
        let mut k: u64 = 1469598103934665603;
        let mut mix = |v: u64| k = (k ^ v).wrapping_mul(1099511628211);
        if let Some(c) = clip_at(self.p, gf) {
            mix(c.id);
            return k;
        }
        mix(pn.id);
        let cam = pn.camera_at(local as f32, w, h);
        for v in [cam.x, cam.y, cam.zoom, cam.rotation, cam.focal] {
            mix((v * 64.0).round() as i64 as u64);
        }
        if panel_animated(pn) {
            mix(local as u64 + 1_000_000);
        }
        if let Some(tr) = &pn.transition {
            if i > 0 && local < tr.frames {
                mix(local as u64 + 2_000_000);
            }
        }
        k
    }

    fn picture(&mut self, i: usize, local: u32) -> Vec<u8> {
        let (w, h) = (self.p.width, self.p.height);
        let pn = self.panels[i];
        let comp: Arc<Vec<u8>> = if panel_animated(pn) {
            Arc::new(composite_at(pn, w, h, local, self.bg))
        } else {
            self.comps.entry(pn.id).or_insert_with(|| Arc::new(raster::composite(pn, w, h, self.bg))).clone()
        };
        let cam = pn.camera_at(local as f32, w, h);
        if cam.is_home(w, h) {
            (*comp).clone()
        } else if self.bg.is_none() {
            let mut out = vec![0u8; comp.len()];
            raster::draw_affine(&mut out, w, h, &comp, w, h, &cam.to_output(w, h));
            out
        } else {
            crate::export::camera_frame(&comp, w, h, &cam)
        }
    }

    /// The picture of frame `gf` (RGBA, project size).
    pub fn frame(&mut self, gf: u32) -> Vec<u8> {
        let (w, h) = (self.p.width, self.p.height);
        if let Some(c) = clip_at(self.p, gf) {
            let mut out = vec![0u8; (w * h * 4) as usize];
            overlay_clip(&mut out, w, h, c);
            return out;
        }
        let i = self.panel_index(gf);
        let local = gf - self.starts[i];
        let img = self.picture(i, local);
        let pn = self.panels[i];
        if let Some(tr) = pn.transition.clone() {
            if i > 0 && local < tr.frames {
                let prev = self.panels[i - 1].duration.max(1) - 1;
                let from = self.picture(i - 1, prev);
                let t = (local as f32 + 1.0) / (tr.frames as f32 + 1.0);
                return blend(&tr.kind, &from, &img, w, h, t);
            }
        }
        img
    }
}
