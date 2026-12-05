//! Onion Skin: neighbouring panels shown under the current one as references.
//! - up to three panels before and three after, each side set on its own (0-3, capped by
//!   Preferences > Camera > Maximum panels)
//! - previous panels in washed-out red, next in green (colours: Preferences > Colours);
//!   or actual colours, or outlines only (Preferences > Camera)
//! - Background layers (BG by default) are left out; "selected layers only" keeps just the
//!   layers named like the selected one
//! - the Onion Skin toolbar: toggle, Show Previous, Show Next, selected layers only,
//!   flip slider, Flip Forward, Expand Onion Skin (pick exactly which panels to include)

use crate::app::*;
use crate::commands::Cmd;
use crate::model::*;
use crate::prefs::{Pref, ONION_RGB};
use crate::raster;
use crate::ui::*;
use macroquad::prelude::*;

/// The Expand Onion Skin window: which panels before (1-3) and after (1-3) to include.
#[derive(Clone, Debug)]
pub struct Expand {
    pub prev: [bool; 3],
    pub next: [bool; 3],
    pub pos: Vec2,
    pub drag: Option<Vec2>,
}

pub const PREV_LABELS: [&str; 4] = ["No Previous Panels", "Previous Panel", "Previous Two Panels", "Previous Three Panels"];
pub const NEXT_LABELS: [&str; 4] = ["No Next Panels", "Next Panel", "Next Two Panels", "Next Three Panels"];

/// Opacity of the panel n steps away (the nearest is strongest).
pub fn strength(n: usize) -> f32 {
    match n {
        1 => 1.0,
        2 => 0.6,
        _ => 0.35,
    }
}

/// Only the outlines of a drawing, in one colour.
pub fn outline(src: &[u8], w: u32, h: u32, tint: [u8; 3], opacity: f32) -> Vec<u8> {
    let mut out = vec![0u8; src.len()];
    let a = |x: i32, y: i32| -> u8 {
        if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 {
            0
        } else {
            src[((y as u32 * w + x as u32) * 4 + 3) as usize]
        }
    };
    for y in 0..h as i32 {
        for x in 0..w as i32 {
            let c = a(x, y);
            if c < 40 {
                continue;
            }
            let edge = a(x - 1, y) < 40 || a(x + 1, y) < 40 || a(x, y - 1) < 40 || a(x, y + 1) < 40;
            if edge {
                let i = ((y as u32 * w + x as u32) * 4) as usize;
                out[i..i + 4].copy_from_slice(&[tint[0], tint[1], tint[2], (255.0 * opacity) as u8]);
            }
        }
    }
    out
}

impl App {
    /// Panels before and after included now (distances 1-3).
    pub fn onion_offsets(&self) -> (Vec<usize>, Vec<usize>) {
        if let Some(e) = &self.onion_expand {
            let pick = |v: &[bool; 3]| (0..3).filter(|i| v[*i]).map(|i| i + 1).collect::<Vec<_>>();
            return (pick(&e.prev), pick(&e.next));
        }
        let max = self.onion_max();
        ((1..=self.onion_prev.min(max) as usize).collect(), (1..=self.onion_next.min(max) as usize).collect())
    }

    pub fn onion_max(&self) -> u32 {
        (self.prefs.get(Pref::OnionMax) as u32).clamp(1, 3)
    }

    /// A neighbouring panel as the Onion Skin uses it: background layers hidden, and with
    /// "selected layers only" just the layers named like the selected one.
    pub fn onion_panel(&self, p: &Panel) -> Panel {
        let mut q = p.clone();
        let name = self.panel().layer(self.layer).map(|l| l.name.clone());
        for l in q.layers.iter_mut() {
            if l.kind == LayerKind::Group {
                continue;
            }
            if l.is_background() || (self.onion_selected_only && Some(&l.name) != name.as_ref()) {
                l.visible = false;
            }
        }
        q
    }

    /// The picture of a neighbouring panel for the Onion Skin (`flip` = its own colours, full strength).
    pub fn onion_texture(&mut self, id: Id, prev: bool, flip: bool) -> Option<Texture2D> {
        let p = self.proj.panel(id)?;
        let q = self.onion_panel(p);
        let style = if flip { 9 } else { self.prefs.get(Pref::OnionStyle) as u8 };
        let pick = |pr: Pref| ONION_RGB[(self.prefs.get(pr) as usize).min(4)];
        let tint = if prev { pick(Pref::OnionPrev) } else { pick(Pref::OnionNext) };
        let mut key = q.look_key();
        for l in &q.layers {
            key = key.wrapping_mul(31) ^ (l.visible as u64);
        }
        key = key.wrapping_mul(31) ^ ((tint[0] as u64) << 16 | (tint[1] as u64) << 8 | tint[2] as u64);
        let slot = (id, style * 2 + prev as u8);
        if let Some((k, t)) = self.onion_tex.get(&slot) {
            if *k == key {
                return Some(t.clone());
            }
        }
        let (w, h) = (self.proj.width, self.proj.height);
        let comp = raster::composite(&q, w, h, None);
        let px = match style {
            9 => comp,
            1 => {
                let mut c = comp;
                for p in c.chunks_exact_mut(4) {
                    p[3] = (p[3] as f32 * 0.45) as u8;
                }
                c
            }
            2 => outline(&comp, w, h, tint, 0.8),
            _ => raster::onion_tint(&comp, tint, 0.45),
        };
        let t = Texture2D::from_rgba8(w as u16, h as u16, &px);
        t.set_filter(FilterMode::Linear);
        self.onion_tex.insert(slot, (key, t.clone()));
        Some(t)
    }

    /// Draw the Onion Skin under the current panel. Returns true while flipping to a
    /// neighbouring panel (the current panel's own layers are hidden then).
    pub fn draw_onion(&mut self, cc: [Vec2; 4]) -> bool {
        if !self.onion || self.playing {
            return false;
        }
        let refs = self.proj.refs();
        let i = self.proj.flat_index(self.sel);
        let (prev, next) = self.onion_offsets();
        if self.onion_flip != 0 {
            let k = self.onion_flip;
            let j = i as i64 + k as i64;
            if j >= 0 && (j as usize) < refs.len() {
                if let Some(t) = self.onion_texture(refs[j as usize].id, k < 0, true) {
                    crate::stage::quad(Some(&t), cc, WHITE);
                }
            }
            return true;
        }
        // farthest first so the nearest panels sit on top
        for &k in prev.iter().rev() {
            if i >= k {
                if let Some(t) = self.onion_texture(refs[i - k].id, true, false) {
                    crate::stage::quad(Some(&t), cc, Color::new(1.0, 1.0, 1.0, strength(k)));
                }
            }
        }
        for &k in next.iter().rev() {
            if i + k < refs.len() {
                if let Some(t) = self.onion_texture(refs[i + k].id, false, false) {
                    crate::stage::quad(Some(&t), cc, Color::new(1.0, 1.0, 1.0, strength(k)));
                }
            }
        }
        false
    }

    pub fn set_onion_prev(&mut self, n: u32) {
        self.onion_prev = n.min(self.onion_max());
        self.onion = true;
        self.say(format!("Onion Skin: {}", PREV_LABELS[self.onion_prev as usize]));
    }

    pub fn set_onion_next(&mut self, n: u32) {
        self.onion_next = n.min(self.onion_max());
        self.onion = true;
        self.say(format!("Onion Skin: {}", NEXT_LABELS[self.onion_next as usize]));
    }

    /// The Show Previous / Show Next lists (only as many panels as the preference allows).
    pub fn onion_menu(&mut self, prev: bool, at: Vec2) {
        let max = self.onion_max() as usize;
        let labels = if prev { PREV_LABELS } else { NEXT_LABELS };
        let cur = if prev { self.onion_prev } else { self.onion_next } as usize;
        let items = (0..=max).map(|n| (format!("{}{}", if n == cur { "> " } else { "   " }, labels[n]), if prev { Cmd::OnionPrev(n as u32) } else { Cmd::OnionNext(n as u32) })).collect();
        self.ctx_menu = Some((at, items));
    }

    /// Background layer toggle in the layer list. Alt+click keeps only this layer in the
    /// Onion Skin (or, on the only layer left in it, puts every layer back).
    pub fn toggle_background(&mut self, id: Id, alt: bool) {
        self.checkpoint();
        let p = self.panel_mut();
        if alt {
            let only = p.layers.iter().filter(|l| l.kind != LayerKind::Group && !l.is_background()).map(|l| l.id).collect::<Vec<_>>();
            let restore = only == vec![id];
            for l in p.layers.iter_mut() {
                if l.kind != LayerKind::Group {
                    l.background = Some(if restore { false } else { l.id != id });
                }
            }
        } else if let Some(l) = p.layer_mut(id) {
            let v = !l.is_background();
            l.background = Some(v);
        }
        self.touch();
    }

    pub fn open_onion_expand(&mut self) {
        if self.onion_expand.is_some() {
            self.onion_expand = None;
            return;
        }
        let (p, n) = self.onion_offsets();
        let mut e = Expand { prev: [false; 3], next: [false; 3], pos: vec2(screen_width() - 420.0, 120.0), drag: None };
        for k in p {
            e.prev[k - 1] = true;
        }
        for k in n {
            e.next[k - 1] = true;
        }
        self.onion = true;
        self.onion_expand = Some(e);
    }

    /// One control of the Onion Skin toolbar (any toolbar can hold them - see toolbars.rs).
    /// Returns a command to run, if the control was used.
    pub fn onion_item(&mut self, ui: &mut Ui, key: &str, x: f32, y: f32, h: f32) -> Option<Cmd> {
        let bw = 29.0;
        let r = Rect::new(x, y + 3.0, bw, h - 6.0);
        let (np, nn) = self.onion_offsets();
        match key {
            "tb_onion" => ui.icon_button("tb_onion", r, Icon::Onion, "Onion Skin (Alt+O)", self.onion).then_some(Cmd::ToggleOnion),
            "tb_onion_prev" | "tb_onion_next" => {
                let prev = key == "tb_onion_prev";
                let (icon, tip, n) = if prev { (Icon::OnionPrev, "Show Previous: how many panels before", np.len()) } else { (Icon::OnionNext, "Show Next: how many panels after", nn.len()) };
                let c = ui.icon_button(key, r, icon, tip, false).then_some(if prev { Cmd::OnionPrevMenu } else { Cmd::OnionNextMenu });
                ui.text(&format!("{n}"), r.x + r.w - 9.0, r.y + r.h - 3.0, 10.0, if prev { Color::new(1.0, 0.55, 0.55, 1.0) } else { Color::new(0.55, 0.95, 0.6, 1.0) });
                c
            }
            "tb_onion_sel" => ui
                .icon_button("tb_onion_sel", r, Icon::OnionLayer, "Selected Layers Only: the Onion Skin shows only layers named like the selected layer", self.onion_selected_only)
                .then_some(Cmd::ToggleOnionSelected),
            "tb_onion_flip" => {
                // flip slider: drag left to flip back through the previous panels, right for the next
                let sr = Rect::new(x + 3.0, y + 3.0, 56.0, h - 6.0);
                let (lo, hi) = (-(np.iter().max().copied().unwrap_or(0) as i32), nn.iter().max().copied().unwrap_or(0) as i32);
                let id = hid("tb_onion_flip");
                let hov = ui.hover(id, sr);
                let cy = sr.y + sr.h / 2.0;
                draw_rectangle(sr.x, cy - 2.0, sr.w, 4.0, C_FIELD);
                draw_line(sr.x + sr.w / 2.0, cy - 6.0, sr.x + sr.w / 2.0, cy + 6.0, 1.0, C_DIM);
                let span = (hi - lo).max(1) as f32;
                let to_x = |v: i32| if hi == lo { sr.x + sr.w / 2.0 } else { sr.x + (v - lo) as f32 / span * sr.w };
                let kx = to_x(self.onion_flip.clamp(lo, hi));
                draw_circle(kx, cy, 6.0, if hov || ui.active == id { WHITE } else { C_TEXT });
                ui.rects.insert("tb_onion_flip".into(), sr);
                ui.tip(id, "Flip: drag left to see the previous panels in the Onion Skin, right for the next");
                if ui.inp.pressed[0] && hov && ui.active == 0 {
                    ui.active = id;
                    self.onion = true;
                }
                if ui.active == id {
                    if ui.inp.down[0] {
                        let t = ((ui.inp.mouse.x - sr.x) / sr.w).clamp(0.0, 1.0);
                        self.onion_flip = if hi == lo { 0 } else { (lo as f32 + t * span).round() as i32 };
                    } else {
                        ui.active = 0;
                        self.onion_flip = 0;
                    }
                }
                None
            }
            "tb_onion_flipfwd" => {
                // Flip Forward: hold to flip through every panel in the Onion Skin at an even pace
                let fid = hid("tb_onion_flipfwd");
                let fhov = ui.hover(fid, r);
                if self.onion_flip_hold.is_some() {
                    draw_rectangle(r.x, r.y, r.w, r.h, C_ACCENT);
                } else if fhov {
                    draw_rectangle(r.x, r.y, r.w, r.h, C_HOVER);
                }
                draw_icon(Icon::FlipForward, r, C_TEXT);
                ui.rects.insert("tb_onion_flipfwd".into(), r);
                ui.tip(fid, "Flip Forward: hold to flip through the panels in the Onion Skin");
                if ui.inp.pressed[0] && fhov && ui.active == 0 {
                    ui.active = fid;
                    self.onion = true;
                    self.onion_flip_hold = Some(get_time());
                }
                if ui.active == fid {
                    if ui.inp.down[0] {
                        let mut seq: Vec<i32> = np.iter().rev().map(|k| -(*k as i32)).collect();
                        seq.push(0);
                        seq.extend(nn.iter().map(|k| *k as i32));
                        let t0 = self.onion_flip_hold.unwrap_or(get_time());
                        // eight drawings a second (the scripted test steps one per frame)
                        let step = if self.mode_is_test() { (self.tex.frame as usize) / 2 } else { ((get_time() - t0) * 8.0) as usize };
                        self.onion_flip = seq[step % seq.len()];
                    } else {
                        ui.active = 0;
                        self.onion_flip = 0;
                        self.onion_flip_hold = None;
                    }
                }
                None
            }
            "tb_onion_expand" => ui
                .icon_button("tb_onion_expand", r, Icon::OnionExpand, "Expand Onion Skin: pick exactly which panels to include", self.onion_expand.is_some())
                .then_some(Cmd::OnionExpand),
            _ => None,
        }
    }

    /// The Expand Onion Skin window: stays open (and movable) while you draw.
    pub fn onion_expand_overlay(&mut self, ui: &mut Ui) {
        let Some(mut e) = self.onion_expand.clone() else { return };
        let (ww, wh) = (300.0, 132.0);
        e.pos.x = e.pos.x.clamp(0.0, screen_width() - ww);
        e.pos.y = e.pos.y.clamp(0.0, screen_height() - wh);
        let win = Rect::new(e.pos.x, e.pos.y, ww, wh);
        ui.overlay.push(win);
        ui.drawn.insert("onion_expand");
        draw_rectangle(win.x + 3.0, win.y + 3.0, win.w, win.h, Color::new(0.0, 0.0, 0.0, 0.35));
        draw_rectangle(win.x, win.y, win.w, win.h, C_PANEL);
        draw_rectangle_lines(win.x, win.y, win.w, win.h, 1.0, C_BORDER);
        let title = Rect::new(win.x, win.y, win.w, 24.0);
        draw_rectangle(title.x, title.y, title.w, title.h, C_HEADER);
        ui.text_bold("Expand Onion Skin", win.x + 8.0, win.y + 17.0, 13.0, WHITE);
        // drag the title bar to move it out of the way
        let tid = hid("oe_title");
        if ui.inp.pressed[0] && title.contains(ui.inp.mouse) && ui.active == 0 {
            ui.active = tid;
            e.drag = Some(ui.inp.mouse - e.pos);
        }
        if ui.active == tid {
            if ui.inp.down[0] {
                if let Some(d) = e.drag {
                    e.pos = ui.inp.mouse - d;
                }
            } else {
                ui.active = 0;
                e.drag = None;
            }
        }
        let prev_c = ONION_RGB[(self.prefs.get(Pref::OnionPrev) as usize).min(4)];
        let next_c = ONION_RGB[(self.prefs.get(Pref::OnionNext) as usize).min(4)];
        ui.text("Previous", win.x + 12.0, win.y + 44.0, 12.0, C_DIM);
        ui.text("Next", win.x + 166.0, win.y + 44.0, 12.0, C_DIM);
        // previous panels read 3 2 1 towards the current panel, next 1 2 3 away from it
        for (side, col) in [(0usize, prev_c), (1usize, next_c)] {
            for j in 0..3 {
                let n = if side == 0 { 3 - j } else { j + 1 };
                let bx = win.x + 12.0 + side as f32 * 154.0 + j as f32 * 42.0;
                let br = Rect::new(bx, win.y + 52.0, 38.0, 30.0);
                let on = if side == 0 { e.prev[n - 1] } else { e.next[n - 1] };
                let key = format!("oe_{}_{n}", if side == 0 { "prev" } else { "next" });
                if on {
                    draw_rectangle(br.x, br.y, br.w, br.h, Color::from_rgba(col[0], col[1], col[2], 200));
                }
                if ui.button(&key, br, &format!("{n}"), false) {
                    if side == 0 {
                        e.prev[n - 1] = !e.prev[n - 1];
                    } else {
                        e.next[n - 1] = !e.next[n - 1];
                    }
                }
                if on {
                    // picked: filled in the onion colour
                    draw_rectangle(br.x, br.y, br.w, br.h, Color::from_rgba(col[0], col[1], col[2], 230));
                    draw_rectangle_lines(br.x, br.y, br.w, br.h, 2.0, Color::from_rgba(col[0], col[1], col[2], 255));
                    let label = format!("{n}");
                    let tw = ui.measure(&label, 13.0);
                    ui.text(&label, br.x + (br.w - tw) / 2.0, br.y + 20.0, 13.0, WHITE);
                }
            }
        }
        // the current panel sits between the two sides
        draw_rectangle(win.x + 140.0, win.y + 56.0, 14.0, 22.0, WHITE);
        let close = ui.button("oe_close", Rect::new(win.x + win.w - 84.0, win.y + wh - 34.0, 74.0, 24.0), "Close", false);
        ui.text("Only the picked panels show.", win.x + 12.0, win.y + wh - 17.0, 11.0, C_DIM);
        if win.contains(ui.inp.mouse) {
            ui.inp.pressed[0] = false;
        }
        if close {
            // the Onion Skin goes back to its normal settings
            self.onion_expand = None;
        } else {
            self.onion_expand = Some(e);
        }
    }

    fn mode_is_test(&self) -> bool {
        self.mode == RunMode::SelfTest
    }
}
