//! Alignment guides: horizontal and vertical rulers that belong to a panel. Add them (they start
//! in the centre of the stage), move them with the Select or Layer Transform tool, lock, hide or
//! clear them, and let tools snap to them (Layer Transform, Select, Contour Editor, Brush,
//! Pencil, Stamp, Eraser, Rectangle, Ellipse, Line). Hidden guides don't snap.

use crate::app::*;
use crate::model::*;
use crate::raster::Affine;
use crate::ui::*;
use macroquad::prelude::*;

/// How close (screen px) a guide pulls a point or a selection's side. Estimated.
pub const GUIDE_SNAP_PX: f32 = 8.0;
/// How close (screen px) the pointer must be to grab a guide. Estimated.
pub const GUIDE_GRAB_PX: f32 = 4.0;
pub const GUIDE_COLOUR: Color = Color::new(0.15, 0.78, 0.95, 0.95);

impl App {
    /// The current panel's guides.
    pub fn guides(&self) -> Vec<Guide> {
        self.panel().guides.clone()
    }

    /// New Horizontal / Vertical Alignment Guide: in the centre of the stage; guides show.
    pub fn add_guide(&mut self, vertical: bool) {
        let (w, h) = (self.proj.width as f32, self.proj.height as f32);
        self.checkpoint();
        let pos = if vertical { w / 2.0 } else { h / 2.0 };
        self.panel_mut().guides.push(Guide { vertical, pos });
        self.guides_shown = true;
        self.touch();
        self.say(format!("New {} alignment guide", if vertical { "vertical" } else { "horizontal" }));
    }

    /// Clear Alignment Guides: every guide of the current panel (other panels keep theirs).
    pub fn clear_guides(&mut self) {
        if self.panel().guides.is_empty() {
            self.say("This panel has no alignment guides");
            return;
        }
        self.checkpoint();
        self.panel_mut().guides.clear();
        self.guide_drag = None;
        self.touch();
        self.say("Cleared the alignment guides of this panel");
    }

    /// Are guides there to snap to? (shown, with snapping to them on)
    pub fn guides_snap(&self) -> bool {
        self.guides_shown && self.snap_guides && !self.panel().guides.is_empty()
    }

    /// A drawing point pulled onto nearby guides (Brush, Pencil, Stamp, Eraser, shapes...).
    pub fn snap_point_to_guides(&self, p: Vec2) -> Vec2 {
        if !self.guides_snap() {
            return p;
        }
        let tol = GUIDE_SNAP_PX / self.view.zoom.max(0.05);
        let mut out = p;
        let (mut bx, mut by) = (tol, tol);
        for g in &self.panel().guides {
            if g.vertical {
                let d = (p.x - g.pos).abs();
                if d < bx {
                    bx = d;
                    out.x = g.pos;
                }
            } else {
                let d = (p.y - g.pos).abs();
                if d < by {
                    by = d;
                    out.y = g.pos;
                }
            }
        }
        out
    }

    /// A moving selection: its left, centre or right (top, middle or bottom) snaps to a guide.
    pub fn snap_box_to_guides(&self, m: Affine) -> Affine {
        let Some(f) = &self.floating else { return m };
        if !self.guides_snap() {
            return m;
        }
        let tol = GUIDE_SNAP_PX / self.view.zoom.max(0.05);
        let pts = [(0.0, 0.0), (f.w as f32, 0.0), (f.w as f32, f.h as f32), (0.0, f.h as f32)].map(|(x, y)| m.apply(x, y));
        let (x0, x1) = pts.iter().fold((f32::MAX, f32::MIN), |a, p| (a.0.min(p.0), a.1.max(p.0)));
        let (y0, y1) = pts.iter().fold((f32::MAX, f32::MIN), |a, p| (a.0.min(p.1), a.1.max(p.1)));
        let (mut dx, mut dy) = (0.0f32, 0.0f32);
        let (mut bx, mut by) = (tol, tol);
        for g in &self.panel().guides {
            let cands = if g.vertical { [x0, (x0 + x1) / 2.0, x1] } else { [y0, (y0 + y1) / 2.0, y1] };
            for c in cands {
                let d = g.pos - c;
                if g.vertical && d.abs() < bx {
                    bx = d.abs();
                    dx = d;
                } else if !g.vertical && d.abs() < by {
                    by = d.abs();
                    dy = d;
                }
            }
        }
        m.then(&Affine::translate(dx, dy))
    }

    /// The guide under a screen point (when guides show and aren't locked).
    pub fn guide_at(&self, s: Vec2) -> Option<usize> {
        if !self.guides_shown || self.guides_locked {
            return None;
        }
        let c = self.view.to_canvas(s);
        let tol = GUIDE_GRAB_PX / self.view.zoom.max(0.05);
        self.panel().guides.iter().position(|g| if g.vertical { (c.x - g.pos).abs() < tol } else { (c.y - g.pos).abs() < tol })
    }

    /// Select / Layer Transform: grab and drag a guide. Returns true while the press is the guide's.
    pub fn guide_input(&mut self, ui: &mut Ui, over: bool, cm: Vec2) -> bool {
        let id = hid("stage");
        let inp = ui.inp.clone();
        if let Some(i) = self.guide_drag {
            if inp.down[0] {
                if let Some(g) = self.panel_mut().guides.get_mut(i) {
                    g.pos = if g.vertical { cm.x } else { cm.y };
                }
                ui.want_cursor = miniquad::CursorIcon::Move;
            } else {
                self.guide_drag = None;
                self.touch();
            }
            return true;
        }
        // a selection's own box comes first
        let in_box = self.floating.as_ref().map(|f| {
            let c = self.corners_of(&f.m, f.w as f32, f.h as f32);
            crate::stage::poly_contains(inp.mouse, &c)
        });
        if !over || in_box == Some(true) {
            return false;
        }
        let Some(i) = self.guide_at(inp.mouse) else { return false };
        ui.want_cursor = miniquad::CursorIcon::Move;
        if inp.pressed[0] && ui.active == 0 {
            ui.active = id;
            self.checkpoint();
            self.guide_drag = Some(i);
            return true;
        }
        false
    }

    /// The guides across the stage (when shown).
    pub fn draw_guides(&self) {
        if !self.guides_shown {
            return;
        }
        let (w, h) = (self.proj.width as f32, self.proj.height as f32);
        let far = 20000.0;
        for (i, g) in self.panel().guides.iter().enumerate() {
            let (a, b) = if g.vertical { (vec2(g.pos, -far), vec2(g.pos, h + far)) } else { (vec2(-far, g.pos), vec2(w + far, g.pos)) };
            let (a, b) = (self.view.to_screen(a), self.view.to_screen(b));
            let col = if self.guide_drag == Some(i) { Color::new(1.0, 0.85, 0.2, 1.0) } else if self.guides_locked { Color::new(0.15, 0.6, 0.75, 0.8) } else { GUIDE_COLOUR };
            draw_line(a.x, a.y, b.x, b.y, 1.0, col);
        }
    }

    /// The panels picked together with the current one, in story order (current panel included).
    pub fn selected_panels(&self) -> Vec<Id> {
        let mut out = vec![];
        for seq in &self.proj.sequences {
            for sc in &seq.scenes {
                for p in &sc.panels {
                    if p.id == self.sel || self.panel_sel.contains(&p.id) {
                        out.push(p.id);
                    }
                }
            }
        }
        out
    }

    /// The other selected panels a Select tool change also applies to.
    pub fn multi_targets(&self) -> Vec<Id> {
        if !matches!(self.tool, Tool::Select | Tool::SelectColour) {
            return vec![];
        }
        self.panel_sel.iter().copied().filter(|p| *p != self.sel).collect()
    }

    /// Shift+click / Ctrl+Shift+click a panel: every panel from the first one picked to this one.
    pub fn select_panel_range(&mut self, id: Id) {
        let anchor = self.panel_anchor.unwrap_or(self.sel);
        let mut all = vec![];
        for seq in &self.proj.sequences {
            for sc in &seq.scenes {
                for p in &sc.panels {
                    all.push(p.id);
                }
            }
        }
        let (Some(a), Some(b)) = (all.iter().position(|x| *x == anchor), all.iter().position(|x| *x == id)) else { return };
        let (lo, hi) = (a.min(b), a.max(b));
        let range: Vec<Id> = all[lo..=hi].to_vec();
        self.select_panel(id);
        self.panel_sel = range;
        self.panel_anchor = Some(anchor);
        let n = self.panel_sel.len();
        let lname = self.panel().layer(self.layer).map(|l| l.name.clone()).unwrap_or_default();
        self.say(format!("{n} panels selected: Select tool changes to layer \"{lname}\" apply to all of them"));
    }
}
