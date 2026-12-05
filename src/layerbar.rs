//! The Layer toolbar: New Vector Layer, New Bitmap Layer, Delete Layers, Lock/Unlock Layers,
//! Auto Light Table and Spread Layer Motion. It sits under the Tools toolbar on the left; the
//! Global UI preference "Display the Layer toolbar horizontally" moves it into the toolbar row
//! the next time the app starts. Windows > Toolbars > Layer shows or hides it.
//!
//! Spread Layer Motion: within the same scene (shot), the selected layer's motion and opacity
//! carry on across every panel after this one, or a given number of them. A panel that has no
//! layer with the same name gets a new one with a copy of the drawing.

use crate::animatic::layer_key_at;
use crate::app::*;
use crate::commands::Cmd;
use crate::docking::Toolbar;
use crate::model::*;
use crate::toolbars::TbItem;
use crate::ui::*;
use macroquad::prelude::*;

/// Panels the "this many panels" choice starts at.
pub const SPREAD_DEFAULT_COUNT: f32 = 1.0;
/// Most panels the count box accepts.
pub const SPREAD_MAX_COUNT: f32 = 999.0;

/// The layer's motion at a frame counted from the start of its own panel; after its last key it
/// keeps going at the speed between its last two keys (so the move carries on into later panels).
pub fn motion_at(l: &Layer, g: f32) -> LayerKey {
    let mut on = l.clone();
    on.animate = true;
    let k = &l.keys;
    let Some(last) = k.last().copied() else { return LayerKey { frame: g.max(0.0) as u32, x: 0.0, y: 0.0, scale: 1.0, rotation: 0.0, opacity: l.opacity, sy: None } };
    if g <= last.frame as f32 || k.len() < 2 {
        let mut r = layer_key_at(&on, g).unwrap_or(last);
        r.frame = g.max(0.0) as u32;
        return r;
    }
    let a = k[k.len() - 2];
    let d = (last.frame as f32 - a.frame as f32).max(1.0);
    let t = (g - last.frame as f32) / d;
    let m = |x: f32, y: f32| y + (y - x) * t;
    LayerKey {
        frame: g.max(0.0) as u32,
        x: m(a.x, last.x),
        y: m(a.y, last.y),
        scale: m(a.scale, last.scale).max(0.01),
        rotation: m(a.rotation, last.rotation),
        opacity: m(a.opacity, last.opacity).clamp(0.0, 1.0),
        sy: last.sy.map(|ly| m(a.sy.unwrap_or(a.scale), ly).max(0.01)),
    }
}

impl App {
    /// The Layer toolbar is drawn under the tools (shown, and not moved into the toolbar row).
    pub fn layer_bar_vertical(&self) -> bool {
        self.docking.layout.toolbar_shown(Toolbar::Layer) && !self.layer_bar_horizontal
    }

    /// The Layer toolbar's buttons now (its default list until customized).
    pub fn layer_bar_items(&self) -> Vec<TbItem> {
        let cat = self.toolbar_catalog();
        self.toolbar_items(Toolbar::Layer).iter().filter_map(|k| cat.iter().find(|i| i.key == k.as_str()).cloned()).collect()
    }

    /// Lock/Unlock Layers: locks the selected layer (and the layers in it, for a group), or
    /// unlocks them when it is already locked.
    pub fn toggle_lock_layers(&mut self) {
        self.commit_pending();
        let id = self.layer;
        let Some(l) = self.panel().layer(id) else { return };
        let lock = !l.locked;
        let name = l.name.clone();
        self.checkpoint();
        let p = self.panel_mut();
        let mut ids = vec![id];
        // a group's layers follow it (nested groups too)
        let mut i = 0;
        while i < ids.len() {
            let g = ids[i];
            for c in p.layers.iter().filter(|c| c.parent == Some(g)) {
                if !ids.contains(&c.id) {
                    ids.push(c.id);
                }
            }
            i += 1;
        }
        for l in p.layers.iter_mut().filter(|l| ids.contains(&l.id)) {
            l.locked = lock;
        }
        self.touch();
        self.say(format!("Layer {name} {}", if lock { "locked" } else { "unlocked" }));
    }

    /// The panels after the selected one in its scene.
    pub fn panels_after_in_scene(&self) -> Vec<Id> {
        let Some(r) = self.proj.find(self.sel) else { return vec![] };
        self.proj.sequences[r.seq].scenes[r.scene].panels.iter().skip(r.panel + 1).map(|p| p.id).collect()
    }

    pub fn open_spread_dialog(&mut self) {
        let Some(l) = self.panel().layer(self.layer) else { return };
        if !l.kind.drawable() {
            self.say("Spread Layer Motion works on a drawing layer: pick one in the Layers panel");
            return;
        }
        if self.panels_after_in_scene().is_empty() {
            self.say("This is the last panel of its scene: there is no panel after it to spread the motion to");
            return;
        }
        self.spread_dlg = Some((true, SPREAD_DEFAULT_COUNT));
    }

    /// Spread the selected layer's motion over the next `count` panels of the scene (None = all).
    /// Returns how many panels were changed and how many layers were added.
    pub fn spread_layer_motion(&mut self, count: Option<u32>) {
        self.commit_pending();
        let src = match self.panel().layer(self.layer) {
            Some(l) if l.kind.drawable() => l.clone(),
            _ => {
                self.say("Spread Layer Motion works on a drawing layer");
                return;
            }
        };
        let src_dur = self.panel().duration;
        let src_idx = self.panel().layers.iter().position(|l| l.id == src.id).unwrap_or(0);
        let mut targets = self.panels_after_in_scene();
        if let Some(n) = count {
            targets.truncate(n as usize);
        }
        if targets.is_empty() {
            self.say("There is no panel after this one in the scene");
            return;
        }
        self.checkpoint();
        let animated = src.animate && !src.keys.is_empty();
        let mut offset = src_dur as f32;
        let mut added = 0;
        for pid in targets.iter() {
            let Some(p) = self.proj.panel_mut(*pid) else { continue };
            let dur = p.duration.max(1);
            let keys = if animated {
                let a = motion_at(&src, offset);
                let mut v = vec![LayerKey { frame: 0, ..a }];
                if dur > 1 {
                    let b = motion_at(&src, offset + (dur - 1) as f32);
                    v.push(LayerKey { frame: dur - 1, ..b });
                }
                v
            } else {
                vec![]
            };
            let have = p.layers.iter().position(|l| l.name == src.name && l.kind.drawable());
            let i = match have {
                Some(i) => i,
                None => {
                    // a new layer with a copy of the drawing, at the same place in the list
                    let mut nl = src.deep_clone_new_id();
                    nl.parent = None;
                    nl.locked = false;
                    let at = src_idx.min(p.layers.len());
                    p.layers.insert(at, nl);
                    added += 1;
                    at
                }
            };
            let l = &mut p.layers[i];
            l.animate = animated;
            l.keys = keys;
            l.opacity = src.opacity;
            l.visible = src.visible;
            l.version = l.version.wrapping_add(1);
            offset += dur as f32;
        }
        self.touch();
        let n = targets.len();
        self.say(format!(
            "Layer {}'s motion spread across {n} panel{}{}",
            src.name,
            if n == 1 { "" } else { "s" },
            if added > 0 { format!(" ({added} new layer{} with the drawing copied)", if added == 1 { "" } else { "s" }) } else { String::new() }
        ));
    }

    /// The Spread Layer Motion window.
    pub fn spread_overlay(&mut self, ui: &mut Ui) {
        let Some((mut all, mut count)) = self.spread_dlg else { return };
        let (sw, sh) = (screen_width(), screen_height());
        ui.overlay.push(Rect::new(0.0, 0.0, sw, sh));
        ui.drawn.insert("spread_dialog");
        draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.0, 0.0, 0.0, 0.4));
        let win = Rect::new(((sw - 440.0) / 2.0).round(), ((sh - 250.0) / 2.0).round(), 440.0, 250.0);
        draw_rectangle(win.x, win.y, win.w, win.h, C_PANEL);
        draw_rectangle_lines(win.x, win.y, win.w, win.h, 1.0, C_BORDER);
        draw_rectangle(win.x, win.y, win.w, 26.0, C_HEADER);
        ui.text_bold("Spread Layer Motion", win.x + 10.0, win.y + 18.0, 13.0, WHITE);
        let after = self.panels_after_in_scene().len();
        let name = self.panel().layer(self.layer).map(|l| l.name.clone()).unwrap_or_default();
        ui.text(&format!("Layer {name}: carry its motion and opacity on through this scene."), win.x + 14.0, win.y + 48.0, 12.0, C_TEXT);
        for (i, (key, label)) in [("sp_all", format!("All panels after this one ({after})")), ("sp_some", "This many panels after this one:".to_string())].iter().enumerate() {
            let rr = Rect::new(win.x + 14.0, win.y + 62.0 + i as f32 * 30.0, 260.0, 24.0);
            let on = all == (i == 0);
            if ui.hover(hid(key), rr) {
                draw_rectangle(rr.x, rr.y, rr.w, rr.h, C_HOVER);
            }
            draw_circle_lines(rr.x + 10.0, rr.y + 12.0, 6.5, 1.3, C_TEXT);
            if on {
                draw_circle(rr.x + 10.0, rr.y + 12.0, 3.5, WHITE);
            }
            ui.text(label, rr.x + 24.0, rr.y + 16.0, 12.0, C_TEXT);
            ui.rects.insert(key.to_string(), rr);
            if ui.clicked(hid(key), rr) {
                all = i == 0;
            }
        }
        let nr = Rect::new(win.x + 280.0, win.y + 94.0, 70.0, 20.0);
        if ui.number("sp_count", nr, &mut count, 1.0, SPREAD_MAX_COUNT, 1.0, 0) {
            all = false;
        }
        let mut y = win.y + 130.0;
        let note = "A panel without a layer of this name gets a new one with the drawing copied in. A moving layer keeps going at the speed of its last move.";
        for (a, b) in ui.wrap_lines(note, win.w - 28.0, 12.0) {
            ui.text(&note[a..b], win.x + 14.0, y + 12.0, 12.0, C_DIM);
            y += 16.0;
        }
        self.spread_dlg = Some((all, count));
        let ok = ui.button("sp_ok", Rect::new(win.x + win.w - 196.0, win.y + win.h - 38.0, 88.0, 26.0), "OK", true) || ui.inp.key(KeyCode::Enter) || ui.inp.key(KeyCode::KpEnter);
        let cancel = ui.button("sp_cancel", Rect::new(win.x + win.w - 100.0, win.y + win.h - 38.0, 88.0, 26.0), "Cancel", false) || ui.inp.key(KeyCode::Escape);
        ui.inp.pressed[0] = false;
        if ok {
            self.spread_dlg = None;
            self.run(Cmd::SpreadMotion(if all { None } else { Some(count.round().max(1.0) as u32) }));
        } else if cancel {
            self.spread_dlg = None;
        }
    }
}
