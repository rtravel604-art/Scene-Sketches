//! Drawing edits from the Edit, Tools and Layer menus:
//! - Tools > Transform (Rotate 90 CW / CCW, Rotate 180, Flip Horizontal Alt+H / Vertical Alt+V)
//! - Tools > Flatten (Alt+Shift+F): the selected lines, or the whole current layer with nothing selected
//! - Edit > Group Drawing Selection / Ungroup Drawings (vector layers)
//! - Convert > Pencil Lines to Brush Strokes / Brush Strokes to Pencil Lines
//! - Layer > Copy Layers and Layer > Paste Layer Special (Once, Once Hold, Loop, Ping-Pong)
//! - a Select tool change made with several panels selected applies to all of them

use crate::app::*;
use crate::model::*;
use crate::raster::{self, Affine};
use crate::ui::*;
use crate::vector;
use macroquad::prelude::*;
use std::sync::Arc;

/// Paste Layer Special settings.
#[derive(Clone, Debug, PartialEq)]
pub struct PasteSpecial {
    /// 0 Once, 1 Once Hold, 2 Loop, 3 Ping-Pong
    pub cycle: u8,
    pub overwrite: bool,
    pub bottom: bool,
}

pub const CYCLES: [&str; 4] = ["Once", "Once Hold", "Loop", "Ping-Pong"];

/// Which copied layer (index into the sources) goes on the destination panel at `i`.
pub fn cycle_source(cycle: u8, n: usize, i: usize) -> Option<usize> {
    if n == 0 {
        return None;
    }
    match cycle {
        0 => (i < n).then_some(i),
        1 => Some(i.min(n - 1)),
        2 => Some(i % n),
        _ => {
            if n == 1 {
                return Some(0);
            }
            let period = 2 * n - 2;
            let k = i % period;
            Some(if k < n { k } else { period - k })
        }
    }
}

impl App {
    /// "Scene - panel" name of a panel.
    pub fn panel_label(&self, id: Id) -> String {
        match self.proj.find(id) {
            Some(r) => format!("{} - {}", self.proj.sequences[r.seq].scenes[r.scene].name, r.panel + 1),
            None => "?".into(),
        }
    }

    /// Tools > Transform: 0 Rotate 90 CW, 1 Rotate 90 CCW, 2 Rotate 180, 3 Flip Horizontal, 4 Flip Vertical.
    pub fn transform_selection(&mut self, op: u8) {
        if self.floating.is_none() {
            self.say("Select some artwork first (Select tool)");
            return;
        }
        match op {
            0 => self.sel_rotate90(true),
            1 => self.sel_rotate90(false),
            2 => self.sel_rotate180(),
            3 => self.sel_flip(true),
            _ => self.sel_flip(false),
        }
    }

    /// Flatten: the selected lines; with nothing selected, the whole current layer.
    pub fn flatten_cmd(&mut self) {
        if !self.selected_ids().is_empty() {
            self.sel_flatten();
            return;
        }
        self.commit_pending();
        let (w, h) = (self.proj.width, self.proj.height);
        let (sel, layer) = (self.sel, self.layer);
        let Some(l) = self.proj.panel(sel).and_then(|p| p.layer(layer)) else { return };
        if l.kind != LayerKind::Vector {
            self.say("Bitmap layers are always flat");
            return;
        }
        if l.strokes.is_empty() {
            self.say("This layer is already flat");
            return;
        }
        let n = l.strokes.len();
        self.checkpoint();
        if let Some(l) = self.proj.panel_mut(sel).and_then(|p| p.layer_mut(layer)) {
            let flat = vector::render_pixels(l.base.as_ref(), &l.strokes, w, h);
            l.base = Some(Arc::new(flat));
            l.strokes = Arc::new(vec![]);
            l.stroke_groups.clear();
            vector::rerender(l, w, h);
            l.version = new_version();
        }
        self.kept_sel = None;
        self.touch();
        self.say(format!("Flattened the whole layer ({n} line{})", if n == 1 { "" } else { "s" }));
    }

    /// Lines grouped with any of these come along (Edit > Group Drawing Selection).
    pub fn expand_groups(&self, ids: Vec<Id>) -> Vec<Id> {
        let Some(l) = self.panel().layer(self.layer) else { return ids };
        let mut out = ids.clone();
        for g in &l.stroke_groups {
            if g.iter().any(|x| ids.contains(x)) {
                for x in g {
                    if !out.contains(x) {
                        out.push(*x);
                    }
                }
            }
        }
        out
    }

    /// Edit > Group Drawing Selection: the selected lines select and move together from now on.
    pub fn group_drawing(&mut self) {
        let ids = self.selected_ids();
        if !self.active_is_vector() {
            self.say("Objects can only be grouped on a vector layer");
            return;
        }
        if ids.len() < 2 {
            self.say("Select two or more lines on this layer to group them");
            return;
        }
        self.checkpoint();
        let (sel, layer) = (self.sel, self.layer);
        if let Some(l) = self.proj.panel_mut(sel).and_then(|p| p.layer_mut(layer)) {
            // a line belongs to one group: groups that share lines are merged into the new one
            let mut merged = ids.clone();
            l.stroke_groups.retain(|g| {
                if g.iter().any(|x| ids.contains(x)) {
                    for x in g {
                        if !merged.contains(x) {
                            merged.push(*x);
                        }
                    }
                    false
                } else {
                    true
                }
            });
            l.stroke_groups.push(merged);
        }
        self.touch();
        self.say(format!("Grouped {} lines", ids.len()));
    }

    /// Edit > Ungroup Drawings: the groups of the selected lines come apart.
    pub fn ungroup_drawing(&mut self) {
        let ids = self.selected_ids();
        let (sel, layer) = (self.sel, self.layer);
        let had = self.panel().layer(layer).map(|l| l.stroke_groups.iter().filter(|g| g.iter().any(|x| ids.contains(x))).count()).unwrap_or(0);
        if had == 0 {
            self.say("The selection has no groups");
            return;
        }
        self.checkpoint();
        if let Some(l) = self.proj.panel_mut(sel).and_then(|p| p.layer_mut(layer)) {
            l.stroke_groups.retain(|g| !g.iter().any(|x| ids.contains(x)));
        }
        self.touch();
        self.say(format!("Ungrouped {had} group{}", if had == 1 { "" } else { "s" }));
    }

    /// Convert > Pencil Lines to Brush Strokes (`to_brush`) or Brush Strokes to Pencil Lines
    /// (the line's changes in thickness are lost: it keeps one even width).
    pub fn convert_strokes(&mut self, to_brush: bool) {
        let ids = self.selected_ids();
        if ids.is_empty() {
            self.say("Select lines on a vector layer to convert them");
            return;
        }
        let from = if to_brush { StrokeKind::Pencil } else { StrokeKind::Brush };
        let n = self.floating.as_ref().map(|f| f.strokes.iter().filter(|(_, s)| s.kind == from).count()).unwrap_or(0);
        if n == 0 {
            self.say(if to_brush { "No pencil lines in the selection" } else { "No brush strokes in the selection" });
            return;
        }
        self.checkpoint();
        self.sel_edit_lines(|s| {
            if s.kind == from {
                if to_brush {
                    s.kind = StrokeKind::Brush;
                } else {
                    s.kind = StrokeKind::Pencil;
                    for p in s.points.iter_mut() {
                        p.p = 1.0;
                    }
                }
            }
        });
        self.say(format!("Converted {n} {}", if to_brush { "pencil line(s) to brush strokes" } else { "brush stroke(s) to pencil lines" }));
    }

    /// Layer > Copy Layers: the current layer (by its name) from every selected panel.
    pub fn copy_layers(&mut self) {
        self.commit_pending();
        let Some(name) = self.panel().layer(self.layer).map(|l| l.name.clone()) else { return };
        let mut clip = vec![];
        for pid in self.selected_panels() {
            if let Some(l) = self.proj.panel(pid).and_then(|p| p.layers.iter().find(|l| l.name == name)) {
                clip.push((format!("{} - {}", self.panel_label(pid), name), l.clone()));
            }
        }
        let n = clip.len();
        self.layer_clip = clip;
        self.say(format!("Copied layer \"{name}\" from {n} panel{}", if n == 1 { "" } else { "s" }));
    }

    /// Layer > Paste Layer Special...: only with several panels selected and layers copied.
    pub fn open_paste_special(&mut self) {
        if self.selected_panels().len() < 2 {
            self.say("Paste Layer Special needs several panels selected (Shift+click the last one)");
            return;
        }
        if self.layer_clip.is_empty() {
            self.say("Copy layers first (Layer > Copy Layers)");
            return;
        }
        self.paste_special = Some(PasteSpecial { cycle: 1, overwrite: true, bottom: false });
    }

    /// Where each copied layer goes: (source index, destination panel).
    pub fn paste_special_plan(&self, ps: &PasteSpecial) -> Vec<(usize, Id)> {
        let dest = self.selected_panels();
        let n = self.layer_clip.len();
        dest.iter().enumerate().filter_map(|(i, d)| cycle_source(ps.cycle, n, i).map(|s| (s, *d))).collect()
    }

    pub fn paste_layer_special(&mut self, ps: &PasteSpecial) {
        let plan = self.paste_special_plan(ps);
        if plan.is_empty() {
            return;
        }
        self.checkpoint();
        let (w, h) = (self.proj.width, self.proj.height);
        let mut count = 0;
        for (si, pid) in plan {
            let src = self.layer_clip[si].1.clone();
            let Some(p) = self.proj.panel_mut(pid) else { continue };
            let mut l = src.clone();
            l.id = new_id();
            l.parent = None;
            l.version = new_version();
            if l.kind == LayerKind::Vector {
                vector::rerender(&mut l, w, h);
            }
            match p.layers.iter().position(|x| x.name == src.name && x.kind != LayerKind::Group) {
                Some(k) if ps.overwrite => {
                    // the layer keeps its place (and id) and takes the copied drawing
                    l.id = p.layers[k].id;
                    l.parent = p.layers[k].parent;
                    p.layers[k] = l;
                }
                _ => {
                    if ps.bottom {
                        p.layers.push(l);
                    } else {
                        p.layers.insert(0, l);
                    }
                }
            }
            count += 1;
        }
        self.touch();
        self.say(format!("Pasted layers into {count} panel{}", if count == 1 { "" } else { "s" }));
    }

    /// The Paste Layer Special dialog.
    pub fn paste_special_overlay(&mut self, ui: &mut Ui) {
        let Some(mut ps) = self.paste_special.clone() else { return };
        let (sw, sh) = (screen_width(), screen_height());
        ui.overlay.push(Rect::new(0.0, 0.0, sw, sh));
        ui.drawn.insert("paste_special_dlg");
        draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.0, 0.0, 0.0, 0.4));
        let win = Rect::new(((sw - 520.0) / 2.0).round(), ((sh - 300.0) / 2.0).round(), 520.0, 300.0);
        draw_rectangle(win.x, win.y, win.w, win.h, C_PANEL);
        draw_rectangle_lines(win.x, win.y, win.w, win.h, 1.0, C_BORDER);
        draw_rectangle(win.x, win.y, win.w, 26.0, C_HEADER);
        ui.text_bold("Paste Layer Special", win.x + 10.0, win.y + 18.0, 13.0, WHITE);
        // Layer Sources -> Panel Destination
        let tbl = Rect::new(win.x + 12.0, win.y + 38.0, 270.0, win.h - 88.0);
        draw_rectangle(tbl.x, tbl.y, tbl.w, tbl.h, Color::new(0.12, 0.12, 0.12, 1.0));
        draw_rectangle_lines(tbl.x, tbl.y, tbl.w, tbl.h, 1.0, C_BORDER);
        draw_rectangle(tbl.x, tbl.y, tbl.w, 20.0, Color::new(0.26, 0.26, 0.28, 1.0));
        ui.text("Layer Sources", tbl.x + 6.0, tbl.y + 14.0, 12.0, C_TEXT);
        ui.text("Panel Destination", tbl.x + 150.0, tbl.y + 14.0, 12.0, C_TEXT);
        draw_line(tbl.x + 144.0, tbl.y, tbl.x + 144.0, tbl.y + tbl.h, 1.0, C_BORDER);
        let plan = self.paste_special_plan(&ps);
        let mut y = tbl.y + 22.0;
        ui.clip(Some(tbl));
        for (si, pid) in &plan {
            let src = ui.fit(&self.layer_clip[*si].0, 12.0, 136.0);
            ui.text(&src, tbl.x + 6.0, y + 14.0, 12.0, C_YELLOW);
            ui.text(&self.panel_label(*pid), tbl.x + 150.0, y + 14.0, 12.0, C_TEXT);
            draw_line(tbl.x, y + 20.0, tbl.x + tbl.w, y + 20.0, 1.0, Color::new(0.2, 0.2, 0.2, 1.0));
            y += 21.0;
        }
        ui.clip(None);
        ui.rects.insert("ps_table".into(), tbl);
        // Cycle
        let cx = win.x + 296.0;
        ui.text("Cycle", cx, win.y + 48.0, 12.0, C_DIM);
        for (i, name) in CYCLES.iter().enumerate() {
            let key = format!("ps_cycle_{i}");
            let rr = Rect::new(cx, win.y + 56.0 + i as f32 * 26.0, 200.0, 22.0);
            if ui.hover(hid(&key), rr) {
                draw_rectangle(rr.x, rr.y, rr.w, rr.h, C_HOVER);
            }
            draw_circle_lines(rr.x + 9.0, rr.y + 11.0, 6.0, 1.3, C_TEXT);
            if ps.cycle == i as u8 {
                draw_circle(rr.x + 9.0, rr.y + 11.0, 3.2, WHITE);
            }
            ui.text(name, rr.x + 22.0, rr.y + 15.0, 12.0, C_TEXT);
            ui.rects.insert(key.clone(), rr);
            if ui.clicked(hid(&key), rr) {
                ps.cycle = i as u8;
            }
        }
        let mut v = ps.overwrite;
        if ui.checkbox("ps_overwrite", Rect::new(cx, win.y + 174.0, 220.0, 20.0), "Overwrite existing layers with same name", &mut v) {
            ps.overwrite = v;
        }
        let mut v = ps.bottom;
        if ui.checkbox("ps_bottom", Rect::new(cx, win.y + 198.0, 220.0, 20.0), "Place layers at bottom", &mut v) {
            ps.bottom = v;
        }
        self.paste_special = Some(ps.clone());
        let ok = ui.button("ps_ok", Rect::new(win.x + win.w - 196.0, win.y + win.h - 38.0, 88.0, 26.0), "OK", true) || ui.inp.key(KeyCode::Enter) || ui.inp.key(KeyCode::KpEnter);
        let cancel = ui.button("ps_cancel", Rect::new(win.x + win.w - 100.0, win.y + win.h - 38.0, 88.0, 26.0), "Cancel", false) || ui.inp.key(KeyCode::Escape);
        ui.inp.pressed[0] = false;
        if ok {
            self.paste_special = None;
            self.paste_layer_special(&ps);
        } else if cancel {
            self.paste_special = None;
        }
    }

    /// A Select tool change with several panels selected: the artwork in the selection's starting
    /// box on the same-named layer of the other panels moves the same way (or is deleted).
    pub fn apply_multi(&mut self, f: &Floating, delete: bool) {
        if f.multi.is_empty() {
            return;
        }
        let (w, h) = (self.proj.width, self.proj.height);
        let t = f.orig_m.inverse().map(|i| i.then(&f.m)).unwrap_or(Affine::IDENTITY);
        if !delete && t == Affine::IDENTITY {
            return;
        }
        let pts = [(0.0, 0.0), (f.w as f32, 0.0), (f.w as f32, f.h as f32), (0.0, f.h as f32)].map(|(x, y)| f.orig_m.apply(x, y));
        let (x0, x1) = pts.iter().fold((f32::MAX, f32::MIN), |a, p| (a.0.min(p.0), a.1.max(p.0)));
        let (y0, y1) = pts.iter().fold((f32::MAX, f32::MIN), |a, p| (a.0.min(p.1), a.1.max(p.1)));
        let pad = 2.0;
        let inside = |x: f32, y: f32| x >= x0 - pad && x <= x1 + pad && y >= y0 - pad && y <= y1 + pad;
        let (ix0, iy0) = ((x0 - pad).floor().max(0.0) as u32, (y0 - pad).floor().max(0.0) as u32);
        let (ix1, iy1) = (((x1 + pad).ceil() as u32).min(w), ((y1 + pad).ceil() as u32).min(h));
        let move_region = |src: &Arc<Vec<u8>>| -> Arc<Vec<u8>> {
            let mut rest = (**src).clone();
            let mut part = vec![0u8; (w * h * 4) as usize];
            for y in iy0..iy1 {
                for x in ix0..ix1 {
                    let i = ((y * w + x) * 4) as usize;
                    part[i..i + 4].copy_from_slice(&rest[i..i + 4]);
                    rest[i..i + 4].copy_from_slice(&[0, 0, 0, 0]);
                }
            }
            if !delete {
                raster::draw_affine(&mut rest, w, h, &part, w, h, &t);
            }
            Arc::new(rest)
        };
        let Some(name) = self.proj.panel(f.panel).and_then(|p| p.layer(f.layer)).map(|l| l.name.clone()) else { return };
        let scale_pencil = self.props.scale_pencil;
        let mut count = 0;
        for pid in f.multi.clone() {
            if pid == f.panel {
                continue;
            }
            let Some(p) = self.proj.panel_mut(pid) else { continue };
            for l in p.layers.iter_mut().filter(|l| l.name == name && l.kind.drawable() && !l.locked) {
                if l.kind == LayerKind::Vector {
                    let v: Vec<VStroke> = l
                        .strokes
                        .iter()
                        .filter_map(|s| {
                            let fl = vector::flatten(s);
                            if !fl.is_empty() && fl.iter().all(|q| inside(q.0, q.1)) {
                                if delete {
                                    return None;
                                }
                                let mut s = s.clone();
                                crate::selecttool::transform_stroke(&mut s, &t, scale_pencil);
                                Some(s)
                            } else {
                                Some(s.clone())
                            }
                        })
                        .collect();
                    l.strokes = Arc::new(v);
                    l.base = l.base.as_ref().map(move_region);
                    vector::rerender(l, w, h);
                } else if let Some(px) = l.pixels.clone() {
                    l.pixels = Some(move_region(&px));
                }
                l.version = new_version();
                count += 1;
            }
        }
        if count > 0 {
            self.say(format!("{} on {count} other selected panel{}", if delete { "Deleted" } else { "Applied" }, if count == 1 { "" } else { "s" }));
        }
    }
}
