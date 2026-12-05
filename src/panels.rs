//! Menus, toolbars, the tools column and the layer list.

use crate::app::*;
use crate::commands::Cmd;
use crate::model::*;
use crate::ui::*;
use macroquad::prelude::*;

pub const MENU_H: f32 = 24.0;
/// the old tool options bar is gone: tool options live in Tool Properties
pub const PROPS_H: f32 = 0.0;
pub const TOOLBAR_H: f32 = 36.0;
pub const LEFT_W: f32 = 40.0;
pub const LAYERS_W: f32 = 196.0;

pub fn sep(x: f32, y: f32, h: f32) {
    draw_line(x, y + 4.0, x, y + h - 4.0, 1.0, C_BORDER);
    draw_line(x + 1.0, y + 4.0, x + 1.0, y + h - 4.0, 1.0, Color::new(0.36, 0.36, 0.36, 1.0));
}

pub fn header(ui: &mut Ui, r: Rect, title: &str) {
    draw_rectangle(r.x, r.y, r.w, r.h, C_HEADER);
    draw_line(r.x, r.y + r.h, r.x + r.w, r.y + r.h, 1.0, C_BORDER);
    ui.text(title, r.x + 8.0, r.y + r.h / 2.0 + 4.5, 13.0, C_TEXT);
}

impl App {
    // ------------------------------------------------------------ menu bar
    pub fn menu_item_rects(&self, ui: &mut Ui) -> Vec<Rect> {
        let mut x = 6.0;
        let mut v = vec![];
        for (name, _) in self.menus() {
            let w = ui.measure(name, 13.0) + 16.0;
            v.push(Rect::new(x, 0.0, w, MENU_H));
            x += w;
        }
        v
    }

    pub fn menu_bar(&mut self, ui: &mut Ui) {
        ui.drawn.insert("menu");
        let sw = screen_width();
        draw_rectangle(0.0, 0.0, sw, MENU_H, C_BAR);
        let rects = self.menu_item_rects(ui);
        let menus = self.menus();
        for (i, (name, _)) in menus.iter().enumerate() {
            let r = rects[i];
            let key = format!("menu_{name}");
            let hov = ui.hover(hid(&key), r);
            if self.menu_open == Some(i) || hov {
                draw_rectangle(r.x, r.y + 2.0, r.w, r.h - 4.0, C_HOVER);
            }
            ui.text(name, r.x + 8.0, r.y + 16.5, 13.0, C_TEXT);
            ui.rects.insert(key.clone(), r);
            if ui.clicked(hid(&key), r) {
                self.menu_open = if self.menu_open == Some(i) { None } else { Some(i) };
            }
        }
        // Workspace toolbar on the right, the project name before it
        let left = self.workspace_toolbar(ui, sw);
        let menus_end = rects.last().map(|r| r.x + r.w).unwrap_or(0.0) + 16.0;
        let title = format!("{}{}  -  Scene Sketches", self.proj.name, if self.dirty { " *" } else { "" });
        let room = left - menus_end - 12.0;
        if room > 40.0 {
            let t = ui.fit(&title, 13.0, room);
            let tw = ui.measure(&t, 13.0);
            ui.text(&t, left - tw - 12.0, 16.5, 13.0, C_DIM);
        }
    }

    /// One column of a menu: rows of items, separators ("-"), greyed items ("~"), ticks
    /// ("[x] " / "[ ] ") and submenu rows. Returns the box and the command clicked.
    #[allow(clippy::too_many_arguments)]
    fn menu_column(&mut self, ui: &mut Ui, x: f32, y: f32, rows: &[MenuRow], items: &[(String, &'static str, Cmd)], strip: usize, key_prefix: &str) -> (Rect, Option<Cmd>, Option<(String, Rect)>) {
        let ih = 24.0;
        let sep_h = 9.0;
        let text_of = |i: usize| -> &str { &items[i].0[strip..] };
        let mut w: f32 = 200.0;
        for r in rows {
            match r {
                MenuRow::Item(i) => w = w.max(ui.measure(text_of(*i).trim_start_matches(['~']), 13.0) + ui.measure(items[*i].1, 12.0) + 70.0),
                MenuRow::Sub(n, _) => w = w.max(ui.measure(n, 13.0) + 70.0),
                MenuRow::Sep => {}
            }
        }
        let h: f32 = rows.iter().map(|r| if matches!(r, MenuRow::Sep) { sep_h } else { ih }).sum::<f32>() + 8.0;
        let sh = screen_height();
        let y = y.min(sh - h - 4.0).max(MENU_H);
        let box_r = Rect::new(x, y, w, h);
        draw_rectangle(box_r.x + 3.0, box_r.y + 3.0, box_r.w, box_r.h, Color::new(0.0, 0.0, 0.0, 0.35));
        draw_rectangle(box_r.x, box_r.y, box_r.w, box_r.h, C_PANEL);
        draw_rectangle_lines(box_r.x, box_r.y, box_r.w, box_r.h, 1.0, C_BORDER);
        let mut chosen = None;
        let mut hovered_sub = None;
        let mut ry = box_r.y + 4.0;
        for row in rows {
            match row {
                MenuRow::Sep => {
                    draw_line(box_r.x + 8.0, ry + sep_h / 2.0, box_r.x + box_r.w - 8.0, ry + sep_h / 2.0, 1.0, C_BORDER);
                    ry += sep_h;
                }
                MenuRow::Sub(name, _) => {
                    let r = Rect::new(box_r.x + 4.0, ry, box_r.w - 8.0, ih);
                    let open = self.menu_sub.as_deref() == Some(name.as_str());
                    if r.contains(ui.inp.mouse) || open {
                        draw_rectangle(r.x, r.y, r.w, r.h, C_ACCENT);
                    }
                    ui.text(name, r.x + 26.0, r.y + 16.5, 13.0, C_TEXT);
                    // arrow: this row opens a submenu
                    let ax = r.x + r.w - 12.0;
                    draw_triangle(vec2(ax, r.y + 8.0), vec2(ax, r.y + 16.0), vec2(ax + 5.0, r.y + 12.0), C_TEXT);
                    ui.rects.insert(format!("{key_prefix}{name}"), r);
                    if r.contains(ui.inp.mouse) {
                        hovered_sub = Some((name.clone(), r));
                    } else if open {
                        hovered_sub = hovered_sub.or(Some((name.clone(), r)));
                    }
                    ry += ih;
                }
                MenuRow::Item(i) => {
                    let (full, sc, cmd) = &items[*i];
                    let mut text = &full[strip..];
                    let disabled = text.starts_with('~');
                    text = text.trim_start_matches('~');
                    let tick = if let Some(t) = text.strip_prefix("[x] ") {
                        text = t;
                        Some(true)
                    } else if let Some(t) = text.strip_prefix("[ ] ") {
                        text = t;
                        Some(false)
                    } else {
                        None
                    };
                    let r = Rect::new(box_r.x + 4.0, ry, box_r.w - 8.0, ih);
                    let hov = r.contains(ui.inp.mouse);
                    if hov && !disabled {
                        draw_rectangle(r.x, r.y, r.w, r.h, C_ACCENT);
                    }
                    let col = if disabled { Color::new(0.45, 0.45, 0.45, 1.0) } else { C_TEXT };
                    if tick == Some(true) {
                        draw_line(r.x + 8.0, r.y + 12.0, r.x + 11.5, r.y + 16.0, 2.0, col);
                        draw_line(r.x + 11.5, r.y + 16.0, r.x + 18.0, r.y + 7.0, 2.0, col);
                    }
                    ui.text(text, r.x + 26.0, r.y + 16.5, 13.0, col);
                    let sw2 = ui.measure(sc, 12.0);
                    ui.text(sc, r.x + r.w - sw2 - 10.0, r.y + 16.5, 12.0, if hov && !disabled { C_TEXT } else { C_DIM });
                    ui.rects.insert(format!("{key_prefix}{text}"), r);
                    if hov && ui.inp.pressed[0] && !disabled {
                        chosen = Some(cmd.clone());
                    }
                    ry += ih;
                }
            }
        }
        (box_r, chosen, hovered_sub)
    }

    pub fn menu_overlay(&mut self, ui: &mut Ui) {
        let Some(mi) = self.menu_open else { return };
        let (sw, sh) = (screen_width(), screen_height());
        ui.overlay.push(Rect::new(0.0, 0.0, sw, sh));
        let rects = self.menu_item_rects(ui);
        for (i, r) in rects.iter().enumerate() {
            if r.contains(ui.inp.mouse) && i != mi {
                self.menu_open = Some(i);
                self.menu_sub = None;
            }
        }
        let mi = self.menu_open.unwrap();
        let menus = self.menus();
        let (_, items) = &menus[mi];
        let r0 = rects[mi];
        draw_rectangle(r0.x, r0.y + 2.0, r0.w, r0.h - 4.0, C_HOVER);
        ui.text(menus[mi].0, r0.x + 8.0, r0.y + 16.5, 13.0, C_TEXT);
        // rows: "Name > item" entries gather into a submenu where the first of them is
        let mut rows: Vec<MenuRow> = vec![];
        for (i, (label, _, _)) in items.iter().enumerate() {
            if label == "-" {
                rows.push(MenuRow::Sep);
            } else if let Some((head, _)) = label.split_once(" > ") {
                if let Some(MenuRow::Sub(_, v)) = rows.iter_mut().find(|r| matches!(r, MenuRow::Sub(h, _) if h == head)) {
                    v.push(i);
                } else {
                    rows.push(MenuRow::Sub(head.to_string(), vec![i]));
                }
            } else {
                rows.push(MenuRow::Item(i));
            }
        }
        let (box_r, mut chosen, hovered_sub) = self.menu_column(ui, r0.x, MENU_H, &rows, items, 0, "mi_");
        // the submenu of the row under the pointer stays open while the pointer is in it
        let mut sub_box = None;
        let sub_name = match &hovered_sub {
            Some((n, r)) if r.contains(ui.inp.mouse) => Some(n.clone()),
            _ => self.menu_sub.clone(),
        };
        if box_r.contains(ui.inp.mouse) && hovered_sub.as_ref().map(|(_, r)| !r.contains(ui.inp.mouse)).unwrap_or(true) {
            self.menu_sub = None;
        } else {
            self.menu_sub = sub_name;
        }
        if let Some(name) = self.menu_sub.clone() {
            if let Some(MenuRow::Sub(_, idx)) = rows.iter().find(|r| matches!(r, MenuRow::Sub(h, _) if *h == name)) {
                let strip = name.len() + 3;
                let sub_rows: Vec<MenuRow> = idx.iter().map(|i| if &items[*i].0[strip..] == "-" { MenuRow::Sep } else { MenuRow::Item(*i) }).collect();
                let row_r = ui.rects.get(&format!("mi_{name}")).copied().unwrap_or(box_r);
                let (sb, c, _) = self.menu_column(ui, box_r.x + box_r.w - 2.0, row_r.y - 4.0, &sub_rows, items, strip, &format!("mi_{name}_"));
                sub_box = Some(sb);
                if c.is_some() {
                    chosen = c;
                }
                if sb.contains(ui.inp.mouse) {
                    self.menu_sub = Some(name);
                }
            }
        }
        if let Some(c) = chosen {
            ui.inp.pressed[0] = false;
            self.menu_open = None;
            self.menu_sub = None;
            self.run(c);
        } else if ui.inp.pressed[0] {
            let inside = box_r.contains(ui.inp.mouse) || sub_box.map(|b| b.contains(ui.inp.mouse)).unwrap_or(false);
            if !inside {
                self.menu_open = None;
                self.menu_sub = None;
            }
            ui.inp.pressed[0] = false;
        }
        if ui.inp.key(KeyCode::Escape) {
            self.menu_open = None;
            self.menu_sub = None;
        }
    }

    pub fn context_overlay(&mut self, ui: &mut Ui) {
        let Some((pos, items)) = self.ctx_menu.clone() else { return };
        let (sw, sh) = (screen_width(), screen_height());
        ui.overlay.push(Rect::new(0.0, 0.0, sw, sh));
        let ih = 24.0;
        let mut w: f32 = 180.0;
        for (l, _) in &items {
            w = w.max(ui.measure(l, 13.0) + 30.0);
        }
        let h = items.len() as f32 * ih + 8.0;
        let x = pos.x.min(sw - w - 4.0);
        let y = pos.y.min(sh - h - 4.0);
        let box_r = Rect::new(x, y, w, h);
        draw_rectangle(x + 3.0, y + 3.0, w, h, Color::new(0.0, 0.0, 0.0, 0.35));
        draw_rectangle(x, y, w, h, C_PANEL);
        draw_rectangle_lines(x, y, w, h, 1.0, C_BORDER);
        let mut chosen = None;
        for (i, (l, c)) in items.iter().enumerate() {
            let r = Rect::new(x + 4.0, y + 4.0 + i as f32 * ih, w - 8.0, ih);
            ui.rects.insert(format!("ctx_{i}"), r);
            // "-" is a separator, "~" an item that isn't available yet
            if l == "-" {
                draw_line(r.x + 6.0, r.y + ih / 2.0, r.x + r.w - 6.0, r.y + ih / 2.0, 1.0, C_BORDER);
                continue;
            }
            let disabled = l.starts_with('~');
            let hov = r.contains(ui.inp.mouse);
            if hov && !disabled {
                draw_rectangle(r.x, r.y, r.w, r.h, C_ACCENT);
            }
            let text = l.trim_start_matches('~');
            // "[x] " / "[ ] ": a tick column on the left
            let (text, tick) = if let Some(t) = text.strip_prefix("[x] ") {
                (t, Some(true))
            } else if let Some(t) = text.strip_prefix("[ ] ") {
                (t, Some(false))
            } else {
                (text, None)
            };
            if tick == Some(true) {
                let (cx, cy) = (r.x + 11.0, r.y + 12.0);
                draw_line(cx - 4.0, cy, cx - 1.0, cy + 3.5, 1.6, C_TEXT);
                draw_line(cx - 1.0, cy + 3.5, cx + 5.0, cy - 4.0, 1.6, C_TEXT);
            }
            let tx = if tick.is_some() { r.x + 24.0 } else { r.x + 10.0 };
            ui.text(text, tx, r.y + 16.5, 13.0, if disabled { Color::new(0.45, 0.45, 0.45, 1.0) } else { C_TEXT });
            if hov && ui.inp.pressed[0] && !disabled {
                chosen = Some(c.clone());
            }
        }
        if box_r.contains(ui.inp.mouse) && ui.inp.pressed[0] && chosen.is_none() {
            // a click on a separator or a greyed item keeps the menu open
            ui.inp.pressed[0] = false;
        }
        if let Some(c) = chosen {
            ui.inp.pressed[0] = false;
            self.ctx_menu = None;
            self.run(c);
        } else if (ui.inp.pressed[0] || ui.inp.pressed[1]) && !box_r.contains(ui.inp.mouse) {
            self.ctx_menu = None;
            ui.inp.pressed[0] = false;
        }
        if ui.inp.key(KeyCode::Escape) {
            self.ctx_menu = None;
        }
    }

    // ------------------------------------------------------------ tool options bar
    pub fn props_bar(&mut self, ui: &mut Ui) {
        let sw = screen_width();
        let y = MENU_H;
        draw_rectangle(0.0, y, sw, PROPS_H, C_PANEL);
        draw_line(0.0, y + PROPS_H, sw, y + PROPS_H, 1.0, C_BORDER);
        let fy = y + 4.0;
        let fh = 20.0;
        let mut x = 8.0;
        let c = self.color;
        draw_rectangle(x, fy, 30.0, fh, Color::from_rgba(c[0], c[1], c[2], 255));
        draw_rectangle_lines(x, fy, 30.0, fh, 1.0, C_TEXT);
        ui.rects.insert("pb_colour".into(), Rect::new(x, fy, 30.0, fh));
        if ui.clicked(hid("pb_colour"), Rect::new(x, fy, 30.0, fh)) {
            self.right_tab = RightTab::Colour;
        }
        x += 40.0;
        ui.text_bold(self.tool.name(), x, fy + 14.5, 13.0, C_TEXT);
        x += 120.0;
        let lab = |ui: &mut Ui, x: &mut f32, s: &str| {
            ui.text(s, *x, fy + 14.5, 12.0, C_DIM);
            *x += ui.measure(s, 12.0) + 6.0;
        };
        let t = self.tool;
        match t {
            Tool::Brush | Tool::Pencil | Tool::Eraser | Tool::Stencil | Tool::Line | Tool::Rect | Tool::Ellipse | Tool::Polyline => {
                lab(ui, &mut x, if t.draws() { "Size" } else { "Line width" });
                let mut s = self.props.size_of(t);
                if ui.number("pb_size", Rect::new(x, fy, 62.0, fh), &mut s, 1.0, 300.0, 1.0, 0) {
                    self.props.size.insert(t, s);
                }
                x += 72.0;
                if t != Tool::Eraser {
                    lab(ui, &mut x, "Opacity");
                    let mut o = self.props.opacity * 100.0;
                    if ui.number("pb_opacity", Rect::new(x, fy, 62.0, fh), &mut o, 1.0, 100.0, 5.0, 0) {
                        self.props.opacity = o / 100.0;
                    }
                    x += 72.0;
                }
                if t.draws() {
                    lab(ui, &mut x, "Smoothing");
                    let mut s = self.props.smoothing * 100.0;
                    if ui.number("pb_smooth", Rect::new(x, fy, 56.0, fh), &mut s, 0.0, 100.0, 5.0, 0) {
                        self.props.smoothing = s / 100.0;
                    }
                    x += 66.0;
                }
                if matches!(t, Tool::Brush | Tool::Stencil) {
                    lab(ui, &mut x, "Hardness");
                    let mut s = self.props.hardness * 100.0;
                    if ui.number("pb_hard", Rect::new(x, fy, 56.0, fh), &mut s, 0.0, 100.0, 5.0, 0) {
                        self.props.hardness = s / 100.0;
                    }
                    x += 66.0;
                }
                if t.draws() {
                    lab(ui, &mut x, "Pressure:");
                    let mut v = self.props.pressure_size;
                    if ui.checkbox("pb_psize", Rect::new(x, fy, 52.0, fh), "size", &mut v) {
                        self.props.pressure_size = v;
                    }
                    x += 54.0;
                    let mut v = self.props.pressure_opacity;
                    if ui.checkbox("pb_pop", Rect::new(x, fy, 70.0, fh), "opacity", &mut v) {
                        self.props.pressure_opacity = v;
                    }
                    x += 78.0;
                }
                if matches!(t, Tool::Rect | Tool::Ellipse | Tool::Polyline) {
                    let mut v = self.props.shape_fill;
                    if ui.checkbox("pb_fill", Rect::new(x, fy, 110.0, fh), "Fill the shape", &mut v) {
                        self.props.shape_fill = v;
                    }
                    x += 116.0;
                }
                if t == Tool::Stencil {
                    ui.text("Paints only on top of existing artwork", x, fy + 14.5, 12.0, C_DIM);
                }
                if t == Tool::Polyline {
                    ui.text("Click points; double-click, Enter or click the first point to finish", x, fy + 14.5, 12.0, C_DIM);
                }
            }
            Tool::Paint | Tool::PaintUnpainted | Tool::Unpaint => {
                self.paint_options(ui, Rect::new(x, fy, sw - x - 8.0, fh), "pb", false);
            }
            Tool::Camera => {
                let x2 = x;
                let cam = self.current_camera();
                let info = format!(
                    "Drag inside the red frame to move the camera, a corner to zoom, the top dot to rotate (Shift snaps). Editing keys the playhead frame.   Zoom {:.0}%  Angle {:.0}°",
                    cam.zoom * 100.0,
                    cam.rotation.to_degrees()
                );
                ui.text(&info, x2, fy + 14.5, 12.0, C_DIM);
            }
            Tool::CloseGap => ui.text("Drag across a gap in a line: an invisible line closes the zone so Paint can fill it (vector layers).", x, fy + 14.5, 12.0, C_DIM),
            Tool::EditGradient => ui.text("Click an area painted with a gradient, then drag its round handles. Pick a gradient swatch in the Colour tab.", x, fy + 14.5, 12.0, C_DIM),
            Tool::Text => {
                lab(ui, &mut x, "Text size");
                let mut s = self.props.text_size;
                ui.number("pb_tsize", Rect::new(x, fy, 62.0, fh), &mut s, 8.0, 300.0, 2.0, 0);
                self.props.text_size = s;
                x += 72.0;
                ui.text("Click on the panel and type. Ctrl+Enter or click elsewhere to place it, Esc to cancel.", x, fy + 14.5, 12.0, C_DIM);
            }
            Tool::Contour => {
                let x2 = self.contour_options(ui, x, fy, "pb");
                ui.text("Click a line, drag points or handles, drag the line to bend it, double-click to add a point, Del removes points.", x2, fy + 14.5, 12.0, C_DIM);
            }
            Tool::Select | Tool::Cutter | Tool::SelectColour | Tool::LayerTransform => {
                if self.floating.is_some() {
                    if ui.button("pb_apply", Rect::new(x, fy, 60.0, fh), "Apply", false) {
                        self.commit_floating();
                    }
                    x += 64.0;
                    if ui.button("pb_cancel", Rect::new(x, fy, 60.0, fh), "Cancel", false) {
                        if let Some(f) = &mut self.floating {
                            f.m = f.orig_m;
                        }
                        self.commit_floating();
                    }
                    x += 64.0;
                    if ui.button("pb_flip", Rect::new(x, fy, 60.0, fh), "Flip", false) {
                        if let Some(f) = &mut self.floating {
                            let w = f.w as f32;
                            f.m = crate::raster::Affine::translate(-w, 0.0).then(&crate::raster::Affine::scale(-1.0, 1.0)).then(&f.m);
                        }
                    }
                    x += 64.0;
                    if ui.button("pb_delsel", Rect::new(x, fy, 60.0, fh), "Delete", false) {
                        self.run(Cmd::Delete);
                    }
                    x += 70.0;
                }
                if t == Tool::SelectColour {
                    lab(ui, &mut x, "Tolerance");
                    let mut v = self.props.tolerance;
                    if ui.number("pb_tol", Rect::new(x, fy, 56.0, fh), &mut v, 0.0, 255.0, 4.0, 0) {
                        self.props.tolerance = v;
                    }
                    x += 66.0;
                }
                let hint = match t {
                    Tool::Select => "Drag a box to select. Drag inside to move, corners to scale (Shift keeps shape), sides to stretch, Ctrl+side to skew, the top dot to rotate.",
                    Tool::Cutter => "Draw a loop around part of the drawing to cut it out, then move or transform it. Shift adds another part, Ctrl cuts all visible layers, Del deletes the cut.",
                    Tool::SelectColour => "Click a colour to select every area of that colour on this layer.",
                    _ => "Drag to move the whole layer; use the handles to scale, rotate or skew it.",
                };
                ui.text(hint, x, fy + 14.5, 12.0, C_DIM);
            }
            Tool::Dropper => ui.text("Click the drawing to pick its colour (Alt+click works in drawing tools too).", x, fy + 14.5, 12.0, C_DIM),
            Tool::Hand => ui.text("Drag to move around the panel. Space+drag and the middle mouse button also pan.", x, fy + 14.5, 12.0, C_DIM),
            Tool::Zoom => ui.text("Click to zoom in, Alt+click to zoom out, drag sideways for smooth zoom.", x, fy + 14.5, 12.0, C_DIM),
            Tool::RotateView => ui.text("Drag to rotate the view like a sheet of paper (Shift snaps). Double-click resets.", x, fy + 14.5, 12.0, C_DIM),
        }
    }

    // ------------------------------------------------------------ main toolbar
    pub fn main_toolbar(&mut self, ui: &mut Ui) {
        let sw = screen_width();
        let y = MENU_H + PROPS_H;
        draw_rectangle(0.0, y, sw, TOOLBAR_H, C_BAR);
        draw_line(0.0, y + TOOLBAR_H, sw, y + TOOLBAR_H, 1.0, C_BORDER);
        let mut x = 6.0;
        let mut cmd = None;
        use crate::docking::Toolbar;
        // toolbars in the order the person arranged them, each with its own buttons
        // (Windows > Toolbars shows / hides them; right-click > Customize edits them)
        let cat = self.toolbar_catalog();
        let order = self.docking.layout.toolbars.clone();
        let mut spans = vec![];
        let row = Rect::new(0.0, y, sw, TOOLBAR_H);
        // the Layer toolbar joins this row only when its preference says so (read at start)
        let lb_row = self.layer_bar_horizontal;
        for st in order.iter().filter(|t| t.shown && t.bar != Toolbar::Tools && (t.bar != Toolbar::Layer || lb_row)) {
            let items = self.toolbar_items(st.bar);
            let width = self.toolbar_width(st.bar);
            if x + 8.0 + width > sw - 4.0 {
                // no room left in the row
                continue;
            }
            let x0 = x;
            // grip: drag to move this toolbar along the row
            let grip = Rect::new(x, y + 4.0, 7.0, TOOLBAR_H - 8.0);
            let gkey = format!("tbgrip_{}", st.bar.title());
            let gid = hid(&gkey);
            let dragging = self.docking.tb_drag.map(|d| d.0 == st.bar).unwrap_or(false);
            for k in 0..4 {
                draw_circle(grip.x + 3.5, grip.y + 4.0 + k as f32 * 5.5, 1.2, if dragging { C_ACCENT_HI } else { C_DIM });
            }
            ui.rects.insert(gkey.clone(), grip);
            if ui.hover(gid, grip) {
                ui.want_cursor = miniquad::CursorIcon::Move;
            }
            ui.tip(gid, &format!("{} toolbar - drag to move it; right-click a button to customize or to show / hide toolbars", st.bar.title()));
            if ui.clicked(gid, grip) {
                self.docking.tb_drag = Some((st.bar, ui.inp.mouse));
            }
            x += 9.0;
            if !matches!(st.bar, Toolbar::File | Toolbar::Edit) && width > 0.0 {
                draw_rectangle(x - 2.0, y + 2.0, width + 3.0, TOOLBAR_H - 4.0, Color::new(0.2, 0.2, 0.2, 1.0));
            }
            for k in items.iter() {
                if let Some(it) = cat.iter().find(|i| i.key == k.as_str()) {
                    if let Some(c) = self.draw_toolbar_item(ui, it, x, y, TOOLBAR_H) {
                        cmd = Some(c);
                    }
                    x += it.width();
                }
            }
            spans.push((st.bar, x0, x));
            sep(x + 3.0, y, TOOLBAR_H);
            x += 7.0;
        }
        // moving a toolbar: a marker shows where it will go; let go to drop it there
        if let Some((bar, start)) = self.docking.tb_drag {
            let m = ui.inp.mouse;
            let before = spans.iter().filter(|s| s.0 != bar).find(|s| m.x < (s.1 + s.2) / 2.0).map(|s| s.0);
            if ui.inp.down[0] {
                if m.distance(start) > 6.0 {
                    let mx = before.and_then(|b| spans.iter().find(|s| s.0 == b)).map(|s| s.1 - 2.0).unwrap_or(x);
                    draw_rectangle(mx - 1.5, y + 2.0, 3.0, TOOLBAR_H - 4.0, C_ACCENT_HI);
                    ui.want_cursor = miniquad::CursorIcon::Move;
                }
            } else {
                self.docking.tb_drag = None;
                if m.distance(start) > 6.0 {
                    self.docking.layout.move_toolbar(bar, before);
                    self.save_layout();
                    self.say(format!("{} toolbar moved", bar.title()));
                }
            }
        }
        self.docking.tb_spans = spans;
        // right-click the toolbar row: show or hide toolbars
        if ui.over(row) && ui.inp.pressed[1] {
            ui.inp.pressed[1] = false;
            let mx = ui.inp.mouse.x;
            // the toolbar under the pointer; on empty space the nearest one to its left
            let spans = &self.docking.tb_spans;
            self.docking.tb_menu_target = spans.iter().find(|s| mx >= s.1 && mx <= s.2 + 7.0).or_else(|| spans.iter().rev().find(|s| s.1 <= mx)).or(spans.first()).map(|s| s.0);
            self.menu_at = Some(ui.inp.mouse);
            cmd = Some(Cmd::ToolbarMenu);
        }
        // Export PDF / Export MP4 live in the File menu (no buttons at the end of this toolbar)
        let ex = sw - 4.0;
        // the time readout shows when there is room (it is also on the Panel tab and the timeline)
        if ex > x + 200.0 {
            let tc = format!("{}  /  {}", timecode(self.frame, self.proj.fps), timecode(self.proj.total_frames(), self.proj.fps));
            ui.text(&tc, x + 4.0, y + 23.0, 13.0, C_TEXT);
        }
        if let Some(c) = cmd {
            self.run(c);
        }
    }

    // ------------------------------------------------------------ tools column
    /// The Tools toolbar. Laid out as a column (narrow area), a row (wide, short area)
    /// or a grid (wide and tall area). Tools that don't work on the current layer type are dimmed.
    pub fn tools_column(&mut self, ui: &mut Ui, r: Rect) {
        ui.drawn.insert("tools");
        draw_rectangle(r.x, r.y, r.w, r.h, C_BAR);
        let row = r.w > r.h;
        let grid = !row && r.w >= 90.0;
        let bh = 26.0;
        let bw = if row || grid { 30.0 } else { r.w - 8.0 };
        let cols = if grid { ((r.w - 8.0) / 34.0).floor().max(1.0) as usize } else { 1 };
        let groups_end = [Tool::Contour, Tool::EditGradient, Tool::Eraser, Tool::CloseGap, Tool::Polyline, Tool::Dropper, Tool::RotateView];
        let mut cmd = None;
        let mut warn = None;
        // the Layer toolbar under the tools (unless hidden or shown horizontally in the toolbar row)
        let layer_bar = if self.layer_bar_vertical() { self.layer_bar_items() } else { vec![] };
        let lb_count = if grid { layer_bar.len().div_ceil(cols) } else { layer_bar.len() };
        let lb_len = lb_count as f32 * if row { bw + 1.0 } else { bh } + if layer_bar.is_empty() { 0.0 } else { 18.0 };
        // positions: a running offset for row/column, a cell index for the grid
        let mut pos = if row { r.x + 4.0 } else { r.y + 4.0 };
        let mut cell = 0usize;
        let step = if row { bw + 1.0 } else { bh };
        let mut next_slot = |pos: &mut f32, cell: &mut usize| -> Option<Rect> {
            if grid {
                let c = *cell % cols;
                let rr = *cell / cols;
                *cell += 1;
                let rect = Rect::new(r.x + 4.0 + c as f32 * 34.0, r.y + 4.0 + rr as f32 * 30.0, bw, bh);
                return if rect.y + rect.h <= r.y + r.h - 2.0 - lb_len { Some(rect) } else { None };
            }
            let rect = if row { Rect::new(*pos, r.y + 4.0, bw, bh) } else { Rect::new(r.x + 4.0, *pos, bw, bh - 1.0) };
            let limit = if row { r.x + r.w - 6.0 - lb_len } else { r.y + r.h - 6.0 - lb_len.max(28.0) };
            *pos += step;
            if (if row { rect.x + rect.w } else { rect.y + rect.h }) > limit { None } else { Some(rect) }
        };
        // the tools in this toolbar (right-click its empty space > Customize to add or remove tools)
        let list = self.tools_list();
        let keys = self.toolbar_items(crate::docking::Toolbar::Tools);
        let mut done_groups: Vec<Tool> = vec![];
        let mut buttons: Vec<Rect> = vec![];
        for k in keys.iter() {
            // layer buttons can be added to this toolbar in the Toolbar Manager (not there by default)
            if let Some(it) = crate::toolbars::layer_items().into_iter().find(|i| i.key == k.as_str()) {
                let Some(br) = next_slot(&mut pos, &mut cell) else { break };
                buttons.push(br);
                if ui.icon_button(&format!("lt_{}", it.key), br, it.icon, it.tip, false) {
                    cmd = it.cmd.clone();
                }
                continue;
            }
            let Some(t) = Tool::ALL.iter().copied().find(|t| t.name() == k.as_str()) else { continue };
            // grouped tools share one button (where the group's first listed tool is); the others are in its pop-up
            if let Some(group) = tool_group(t) {
                if done_groups.contains(&group[0]) {
                    continue;
                }
                done_groups.push(group[0]);
                let members: Vec<Tool> = group.iter().copied().filter(|g| list.contains(g)).collect();
                let Some(br) = next_slot(&mut pos, &mut cell) else { break };
                buttons.push(br);
                // the button shows the tool of the group used last
                let remembered = match group[0] {
                    Tool::Select => self.select_group_tool,
                    Tool::Brush => self.brush_group_tool,
                    Tool::Rect => self.shape_group_tool,
                    Tool::Hand => self.nav_group_tool,
                    _ => self.paint_group_tool,
                };
                let shown = if members.contains(&self.tool) { self.tool } else if members.contains(&remembered) { remembered } else { members[0] };
                let ok = self.tool_available(shown);
                let col = if ok { C_TEXT } else { C_DISABLED };
                let names: Vec<&str> = members.iter().map(|g| g.name()).collect();
                let tip = format!("{} ({}) - click for {}", shown.name(), shown.key(), names.join(", "));
                let on = members.contains(&self.tool);
                let clicked = ui.icon_button_col(&format!("tool_{}", group[0].name()), br, shown.icon(), &tip, on, col);
                ui.rects.insert(format!("tool_group_{}", group[0].name()), br);
                // small corner mark: this button holds more tools
                if members.len() > 1 {
                    draw_triangle(vec2(br.x + br.w - 2.0, br.y + br.h - 8.0), vec2(br.x + br.w - 2.0, br.y + br.h - 2.0), vec2(br.x + br.w - 8.0, br.y + br.h - 2.0), if on { WHITE } else { C_DIM });
                }
                if clicked || (ui.over(br) && ui.inp.pressed[1]) {
                    if ok {
                        cmd = Some(Cmd::PickTool(shown));
                    } else {
                        warn = Some(self.unavailable_message(shown));
                    }
                    // the pop-up to switch between the tools of the group
                    let at = if row { vec2(br.x, br.y + br.h + 2.0) } else { vec2(br.x + br.w + 2.0, br.y) };
                    let mut items: Vec<(String, Cmd)> = members
                        .iter()
                        .map(|g| {
                            let note = if self.tool_available(*g) { String::new() } else { "  - vector layers only".to_string() };
                            (format!("{}   ({}){}", g.name(), g.key(), note), Cmd::PickTool(*g))
                        })
                        .collect();
                    if group[0] == Tool::Hand {
                        items.push(("~3D Navigation   (Phase 4)".into(), Cmd::Nothing));
                        items.push(("~3D Flying Navigation   (Phase 4)".into(), Cmd::Nothing));
                    }
                    self.ctx_menu = Some((at, items));
                    ui.inp.pressed[1] = false;
                }
                if group.iter().any(|g| groups_end.contains(g)) && !grid {
                    if row {
                        draw_line(pos + 2.0, r.y + 6.0, pos + 2.0, r.y + r.h - 6.0, 1.0, C_BORDER);
                    } else {
                        draw_line(r.x + 8.0, pos + 1.0, r.x + r.w - 8.0, pos + 1.0, 1.0, C_BORDER);
                    }
                    pos += 5.0;
                }
                continue;
            }
            let Some(br) = next_slot(&mut pos, &mut cell) else { break };
            buttons.push(br);
            let ok = self.tool_available(t);
            let tip = if ok { format!("{} ({})", t.name(), t.key()) } else { format!("{} - {}", t.name(), if self.active_kind() == LayerKind::Bitmap { "vector layers only" } else { "not available on this layer type" }) };
            let col = if ok { C_TEXT } else { C_DISABLED };
            if (t.paints() || t == Tool::CloseGap) && ui.over(br) && ui.inp.pressed[1] {
                // the Paint tools' pop-up menu (with Close Gap)
                self.paint_popup(ui.inp.mouse);
            }
            if ui.icon_button_col(&format!("tool_{}", t.name()), br, t.icon(), &tip, self.tool == t, col) {
                if ok {
                    cmd = Some(Cmd::PickTool(t));
                } else {
                    warn = Some(self.unavailable_message(t));
                }
            }
            if groups_end.contains(&t) && !grid {
                if row {
                    draw_line(pos + 2.0, r.y + 6.0, pos + 2.0, r.y + r.h - 6.0, 1.0, C_BORDER);
                } else {
                    draw_line(r.x + 8.0, pos + 1.0, r.x + r.w - 8.0, pos + 1.0, 1.0, C_BORDER);
                }
                pos += 5.0;
            }
        }
        if !grid {
            pos += 6.0;
        }
        // empty space between the tools and the Layer toolbar (right-click > Customize)
        let gap = if row { Rect::new(pos, r.y, (r.x + r.w - lb_len - pos).max(0.0), r.h) } else if grid { Rect::new(r.x, r.y + r.h - 12.0, r.w, 12.0) } else { Rect::new(r.x, pos, r.w, (r.y + r.h - lb_len - pos).max(0.0)) };
        ui.rects.insert("tools_gap".into(), gap);
        // Layer toolbar: New Vector Layer, New Bitmap Layer, Delete Layers, Lock/Unlock Layers,
        // Auto Light Table, Spread Layer Motion
        let mut lb_area = Rect::default();
        if !layer_bar.is_empty() {
            if row {
                let x0 = r.x + r.w - lb_len + 4.0;
                lb_area = Rect::new(x0 - 4.0, r.y, lb_len, r.h);
                draw_line(x0 - 3.0, r.y + 6.0, x0 - 3.0, r.y + r.h - 6.0, 1.0, C_BORDER);
                for (i, it) in layer_bar.iter().enumerate() {
                    let br = Rect::new(x0 + 2.0 + i as f32 * (bw + 1.0), r.y + 4.0, bw, bh);
                    buttons.push(br);
                    if ui.icon_button(it.key, br, it.icon, it.tip, it.on) {
                        cmd = it.cmd.clone();
                    }
                }
            } else {
                let y0 = r.y + r.h - lb_count as f32 * bh - 6.0;
                lb_area = Rect::new(r.x, y0 - 12.0, r.w, r.y + r.h - (y0 - 12.0));
                draw_rectangle(r.x + 2.0, y0 - 10.0, r.w - 4.0, r.y + r.h - (y0 - 10.0) - 2.0, Color::new(0.18, 0.18, 0.20, 1.0));
                draw_line(r.x + 2.0, y0 - 11.0, r.x + r.w - 2.0, y0 - 11.0, 1.0, C_BORDER);
                // Layer toolbar grip handle
                let lgrip = Rect::new(r.x + 4.0, y0 - 9.0, r.w - 8.0, 8.0);
                for k in 0..4 {
                    draw_circle(lgrip.x + (lgrip.w - 14.0) * 0.5 + k as f32 * 4.5, lgrip.y + 4.0, 1.0, C_DIM);
                }
                ui.rects.insert("tbgrip_Layer_vert".into(), lgrip);
                let ltid = hid("tbgrip_Layer_vert");
                let _ = ui.hover(ltid, lgrip);
                ui.tip(ltid, "Layer toolbar - right-click to hide or customize (Windows > Toolbars > Layer)");
                for (i, it) in layer_bar.iter().enumerate() {
                    let br = if grid {
                        Rect::new(r.x + 4.0 + (i % cols) as f32 * 34.0, y0 + (i / cols) as f32 * bh, bw, bh - 1.0)
                    } else {
                        Rect::new(r.x + 4.0, y0 + i as f32 * bh, bw, bh - 1.0)
                    };
                    buttons.push(br);
                    if ui.icon_button(it.key, br, it.icon, it.tip, it.on) {
                        cmd = it.cmd.clone();
                    }
                }
            }
            ui.drawn.insert("layer_toolbar");
        }
        // right-click Layer toolbar or empty space: Customize / Show-Hide
        if ui.over(r) && ui.inp.pressed[1] {
            if lb_area.w > 0.0 && lb_area.contains(ui.inp.mouse) {
                ui.inp.pressed[1] = false;
                self.docking.tb_menu_target = Some(crate::docking::Toolbar::Layer);
                self.menu_at = Some(ui.inp.mouse);
                cmd = Some(Cmd::ToolbarMenu);
            } else if !buttons.iter().any(|b| b.contains(ui.inp.mouse)) {
                ui.inp.pressed[1] = false;
                self.docking.tb_menu_target = Some(crate::docking::Toolbar::Tools);
                self.menu_at = Some(ui.inp.mouse);
                self.run(Cmd::ToolbarMenu);
            }
        }
        if let Some(m) = warn {
            self.say(m);
        }
        if let Some(c) = cmd {
            self.run(c);
        }
    }

    // ------------------------------------------------------------ layers
    pub fn layers_panel(&mut self, ui: &mut Ui, r: Rect) {
        ui.drawn.insert("layers");
        self.import_ui.layers_rect = r;
        draw_rectangle(r.x, r.y, r.w, r.h, C_PANEL);
        draw_line(r.x, r.y, r.x, r.y + r.h, 1.0, C_BORDER);
        let hr = Rect::new(r.x, r.y, r.w, 28.0);
        draw_rectangle(hr.x, hr.y, hr.w, hr.h, C_HEADER);
        // Show / Hide panel: fold the layer list away beside the stage
        let folded = self.docking.layout.layers_folded;
        if ui.icon_button("ly_fold", Rect::new(r.x + 3.0, r.y + 4.0, 22.0, 20.0), Icon::LayersFold, if folded { "Show the Layers panel" } else { "Hide the Layers panel" }, folded) {
            self.docking.layout.layers_folded = !folded;
            self.save_layout();
        }
        if folded || r.w < 120.0 {
            return;
        }
        // Opacity of the selected layer (top right)
        ui.text("Opacity", r.x + r.w - 118.0, r.y + 18.0, 12.0, C_DIM);
        let layer = self.layer;
        let mut op = self.panel().layer(layer).map(|l| l.opacity * 100.0).unwrap_or(100.0);
        let before = op;
        if ui.number("ly_opacity", Rect::new(r.x + r.w - 66.0, r.y + 4.0, 60.0, 20.0), &mut op, 0.0, 100.0, 5.0, 0) && op != before {
            if let Some(l) = self.panel_mut().layer_mut(layer) {
                l.opacity = op / 100.0;
            }
            self.touch();
        }
        let list = Rect::new(r.x, r.y + 28.0, r.w, r.h - 56.0);
        let order = self.panel().display_order();
        let row_h = 42.0;
        let sid = hid("ly_scroll");
        let content_h = order.len() as f32 * row_h;
        let mut scroll = *ui.scroll.get(&sid).unwrap_or(&0.0);
        if ui.over(list) && ui.inp.wheel.y != 0.0 {
            scroll -= ui.inp.wheel.y * 30.0;
        }
        scroll = scroll.clamp(0.0, (content_h - list.h).max(0.0));
        ui.scroll.insert(sid, scroll);
        ui.rects.retain(|k, _| !k.starts_with("sc_row_"));
        ui.clip(Some(list));
        let (w, h) = (self.proj.width, self.proj.height);
        let mut action: Option<(Id, &str)> = None;
        for (row, (li, depth)) in order.iter().enumerate() {
            let l = self.panel().layers[*li].clone();
            let y = list.y + row as f32 * row_h - scroll;
            if y + row_h < list.y || y > list.y + list.h {
                continue;
            }
            let rr = Rect::new(list.x, y, list.w, row_h);
            let selected = l.id == self.layer;
            draw_rectangle(rr.x, rr.y, rr.w, rr.h - 1.0, if selected { C_ACCENT } else { Color::new(0.24, 0.24, 0.24, 1.0) });
            let indent = *depth as f32 * 12.0;
            // Show / Hide layer, and under it Lock / Unlock layer
            let eye = Rect::new(rr.x + 4.0 + indent, rr.y + 2.0, 20.0, 18.0);
            if ui.icon_button(&format!("ly_eye_{}", l.id), eye, if l.visible { Icon::Eye } else { Icon::EyeOff }, "Show / hide layer", false) {
                action = Some((l.id, "eye"));
            }
            let lock = Rect::new(rr.x + 4.0 + indent, rr.y + 21.0, 20.0, 18.0);
            if ui.icon_button_col(&format!("ly_lock_{}", l.id), lock, if l.locked { Icon::Lock } else { Icon::Unlock }, if l.locked { "Unlock layer" } else { "Lock layer (no drawing or editing on it)" }, false, if l.locked { C_YELLOW } else { Color::new(0.5, 0.5, 0.5, 1.0) }) {
                action = Some((l.id, "lock"));
            }
            // Enable / Disable layer animation (right end of the row)
            if l.kind != LayerKind::Group {
                let ar = Rect::new(rr.x + rr.w - 24.0, rr.y + 11.0, 20.0, 20.0);
                if ui.icon_button_col(&format!("ly_anim_{}", l.id), ar, Icon::Animate, if l.animate { "Disable layer animation" } else { "Enable layer animation (moving the layer over the panel's time)" }, false, if l.animate { C_ACCENT_HI } else { Color::new(0.5, 0.5, 0.5, 1.0) }) {
                    action = Some((l.id, "anim"));
                }
            }
            let tx = rr.x + 28.0 + indent;
            if l.kind == LayerKind::Group {
                draw_icon(Icon::Folder, Rect::new(tx, rr.y + 8.0, 26.0, 26.0), C_YELLOW);
            } else {
                let th = Rect::new(tx, rr.y + 5.0, 56.0, 32.0);
                draw_rectangle(th.x, th.y, th.w, th.h, WHITE);
                if let Some(t) = self.tex.get(&l, w, h) {
                    let pm = self.tex.premultiply;
                    crate::stage::layer_material(pm);
                    draw_texture_ex(&t, th.x, th.y, WHITE, DrawTextureParams { dest_size: Some(vec2(th.w, th.h)), ..Default::default() });
                    if pm {
                        crate::stage::layer_material(false);
                    }
                }
                draw_rectangle_lines(th.x, th.y, th.w, th.h, 1.0, C_BORDER);
            }
            // with the Onion Skin on, each layer gets a Toggle Background Layer button (bottom left)
            let mut bg_hit = false;
            if self.onion && l.kind.drawable() {
                let br = Rect::new(tx, rr.y + 24.0, 16.0, 14.0);
                let bg = l.is_background();
                let bkey = format!("ly_bg_{}", l.id);
                draw_rectangle(br.x, br.y, br.w, br.h, if bg { Color::new(0.55, 0.42, 0.15, 1.0) } else { Color::new(0.25, 0.25, 0.25, 0.9) });
                draw_icon(Icon::BgLayer, br, if bg { C_YELLOW } else { Color::new(0.6, 0.6, 0.6, 1.0) });
                ui.rects.insert(bkey.clone(), br);
                ui.tip(hid(&bkey), if bg { "Background layer: left out of the Onion Skin (click to include; Alt+click: only this layer)" } else { "Toggle Background Layer: leave this layer out of the Onion Skin (Alt+click: only this layer)" });
                if ui.clicked(hid(&bkey), br) {
                    bg_hit = true;
                    action = Some((l.id, if ui.inp.alt { "bg_alt" } else { "bg" }));
                }
            }
            if l.kind.drawable() {
                // layer type badge: V vector, B bitmap
                let badge = if l.kind == LayerKind::Vector { "V" } else { "B" };
                let bx = tx + 44.0;
                draw_rectangle(bx, rr.y + 27.0, 12.0, 11.0, if l.kind == LayerKind::Vector { Color::new(0.25, 0.45, 0.75, 1.0) } else { Color::new(0.6, 0.4, 0.2, 1.0) });
                ui.text(badge, bx + 2.5, rr.y + 36.0, 10.0, WHITE);
            }
            let nx = tx + if l.kind == LayerKind::Group { 30.0 } else { 62.0 };
            let name_r = Rect::new(nx, rr.y + 10.0, rr.x + rr.w - nx - 6.0, 22.0);
            if let Some((rid, mut text)) = self.rename_layer.clone() {
                if rid == l.id {
                    if ui.focus != hid("ly_rename") {
                        ui.focus = hid("ly_rename");
                        ui.cursor = text.len();
                    }
                    let (_, done) = ui.text_line("ly_rename", name_r, &mut text);
                    if done {
                        self.rename_layer = None;
                        if !text.trim().is_empty() {
                            self.checkpoint();
                            if let Some(x) = self.panel_mut().layer_mut(l.id) {
                                x.name = text.trim().to_string();
                            }
                            self.touch();
                        }
                    } else {
                        self.rename_layer = Some((rid, text));
                    }
                    continue;
                }
            }
            ui.label(&l.name, name_r, 13.0, if selected { WHITE } else { C_TEXT });
            // layer type under the name
            let kind = match l.kind {
                LayerKind::Vector => Some("Vector".to_string()),
                LayerKind::Bitmap => Some(format!("Bitmap {}", crate::newlayer::density_label(l.density))),
                _ => None,
            };
            if let Some(k) = kind {
                ui.text(&k, nx, rr.y + 38.0, 10.0, if selected { Color::new(0.85, 0.92, 0.95, 1.0) } else { C_DIM });
            }
            if l.opacity < 0.999 {
                ui.text(&format!("{:.0}%", l.opacity * 100.0), rr.x + rr.w - 58.0, rr.y + 36.0, 10.0, C_DIM);
            }
            let key = format!("ly_row_{}", l.id);
            ui.rects.insert(key.clone(), rr);
            if !bg_hit && ui.clicked(hid(&key), rr) {
                action = Some((l.id, if ui.inp.double { "rename" } else { "select" }));
            }
        }
        ui.clip(None);
        if let Some((id, what)) = action {
            match what {
                "eye" => {
                    self.checkpoint();
                    if let Some(l) = self.panel_mut().layer_mut(id) {
                        l.visible = !l.visible;
                    }
                    self.touch();
                }
                "bg" | "bg_alt" => self.toggle_background(id, what == "bg_alt"),
                "lock" | "anim" => {
                    self.checkpoint();
                    let mut msg = String::new();
                    if let Some(l) = self.panel_mut().layer_mut(id) {
                        if what == "lock" {
                            l.locked = !l.locked;
                            msg = format!("Layer {} {}", l.name, if l.locked { "locked" } else { "unlocked" });
                        } else {
                            l.animate = !l.animate;
                            msg = format!("Animation {} for layer {}", if l.animate { "enabled" } else { "disabled" }, l.name);
                        }
                    }
                    self.say(msg);
                    self.touch();
                }
                "rename" => {
                    let name = self.panel().layer(id).map(|l| l.name.clone()).unwrap_or_default();
                    self.layer = id;
                    self.rename_layer = Some((id, name));
                }
                _ => {
                    if id != self.layer {
                        self.commit_pending();
                    }
                    self.layer = id;
                }
            }
        }
        let by = r.y + r.h - 28.0;
        draw_rectangle(r.x, by, r.w, 28.0, C_HEADER);
        let mut cmd = None;
        // as in the reference: Add Vector Layer, Add Bitmap Layer, Duplicate, Group, Delete (right-aligned);
        // moving, merging and new groups are in the Layer menu
        let buttons = [
            ("ly_add", Icon::LayerAdd, "Add Vector Layer (Ctrl+L)", Cmd::NewLayer),
            ("ly_add_bitmap", Icon::BitmapAdd, "Add Bitmap Layer: pick its pixel density", Cmd::NewLayerDialog(true)),
            ("ly_dup", Icon::DupPanel, "Duplicate Selected Layers", Cmd::DupLayer),
            ("ly_groupit", Icon::Folder, "Group Selected Layers", Cmd::GroupLayer),
            ("ly_del", Icon::LayerDel, "Delete Selected Layers", Cmd::DelLayer),
        ];
        let mut x = (r.x + r.w - buttons.len() as f32 * 23.5 - 4.0).max(r.x + 4.0);
        for (key, icon, tip, c) in buttons {
            if ui.icon_button(key, Rect::new(x, by + 3.0, 22.0, 22.0), icon, tip, false) {
                cmd = Some(c);
            }
            x += 23.5;
        }
        if let Some(c) = cmd {
            self.run(c);
        }
    }
}

/// A row of an open menu.
enum MenuRow {
    Item(usize),
    Sub(String, Vec<usize>),
    Sep,
}

impl App {
    /// Edit > Keyboard Shortcuts... (searchable and customizable).
    pub fn shortcuts_overlay(&mut self, ui: &mut Ui) {
        let Some((mut q, mut sel, mut listening)) = self.shortcuts_dlg.clone() else { return };
        let (sw, sh) = (screen_width(), screen_height());
        ui.overlay.push(Rect::new(0.0, 0.0, sw, sh));
        ui.drawn.insert("shortcuts_dlg");
        draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.0, 0.0, 0.0, 0.45));
        let win = Rect::new(((sw - 640.0) / 2.0).round(), ((sh - 520.0) / 2.0).round(), 640.0, 520.0);
        draw_rectangle(win.x, win.y, win.w, win.h, C_PANEL);
        draw_rectangle_lines(win.x, win.y, win.w, win.h, 1.0, C_BORDER);
        draw_rectangle(win.x, win.y, win.w, 26.0, C_HEADER);
        ui.text_bold("Keyboard Shortcuts", win.x + 10.0, win.y + 18.0, 13.0, WHITE);
        ui.text("Search:", win.x + 14.0, win.y + 50.0, 12.0, C_DIM);
        ui.text_line("sc_search", Rect::new(win.x + 68.0, win.y + 34.0, win.w - 84.0, 22.0), &mut q);
        let rows_all = crate::commands::shortcut_catalog();
        let ql = q.trim().to_lowercase();
        let filtered: Vec<(usize, &str, String)> = rows_all
            .iter()
            .enumerate()
            .filter_map(|(idx, (name, def))| {
                let cur = self.custom_keys.get(*name).cloned().unwrap_or_else(|| (*def).to_string());
                if ql.is_empty() || name.to_lowercase().contains(&ql) || cur.to_lowercase().contains(&ql) {
                    Some((idx, *name, cur))
                } else {
                    None
                }
            })
            .collect();
        let list = Rect::new(win.x + 14.0, win.y + 66.0, win.w - 28.0, win.h - 150.0);
        draw_rectangle(list.x, list.y, list.w, list.h, C_FIELD);
        draw_rectangle_lines(list.x, list.y, list.w, list.h, 1.0, C_BORDER);
        let sid = hid("sc_scroll");
        let rh = 24.0;
        let mut scroll = *ui.scroll.get(&sid).unwrap_or(&0.0);
        if ui.over(list) && ui.inp.wheel.y != 0.0 {
            scroll -= ui.inp.wheel.y * 36.0;
        }
        scroll = scroll.clamp(0.0, (filtered.len() as f32 * rh - list.h + 4.0).max(0.0));
        ui.scroll.insert(sid, scroll);
        ui.rects.retain(|k, _| !k.starts_with("sc_row_"));
        ui.clip(Some(list));
        for (i, (orig_idx, name, cur)) in filtered.iter().enumerate() {
            let rr = Rect::new(list.x + 2.0, list.y + 2.0 + i as f32 * rh - scroll, list.w - 4.0, rh);
            if rr.y + rr.h < list.y || rr.y > list.y + list.h {
                continue;
            }
            let is_sel = sel == Some(*orig_idx);
            let key = format!("sc_row_{orig_idx}");
            let hov = ui.hover(hid(&key), rr) && list.contains(ui.inp.mouse);
            if is_sel || hov {
                draw_rectangle(rr.x, rr.y, rr.w, rr.h, if is_sel { C_ACCENT } else { C_HOVER });
            }
            ui.text(name, rr.x + 8.0, rr.y + 16.0, 12.0, C_TEXT);
            let sc_txt = if is_sel && listening { "Press a key..." } else { cur.as_str() };
            ui.text(sc_txt, rr.x + rr.w - 170.0, rr.y + 16.0, 12.0, if is_sel && listening { C_YELLOW } else { C_DIM });
            ui.rects.insert(key.clone(), rr);
            if list.contains(ui.inp.mouse) && ui.clicked(hid(&key), rr) {
                sel = Some(*orig_idx);
                listening = true;
                ui.focus = 0;
            }
        }
        ui.clip(None);
        // capture a new key combo when listening
        if listening {
            if let Some(orig_idx) = sel {
                if let Some(combo) = crate::commands::capture_key_combo(&ui.inp) {
                    if combo == "Escape" {
                        listening = false;
                    } else {
                        let name = rows_all[orig_idx].0.to_string();
                        self.custom_keys.insert(name, combo);
                        listening = false;
                    }
                }
            }
        }
        ui.text("Click a command, then press a key combination to reassign it (Esc cancels listening).", win.x + 14.0, win.y + win.h - 62.0, 11.0, C_DIM);
        if ui.button("sc_reset", Rect::new(win.x + 14.0, win.y + win.h - 38.0, 120.0, 26.0), "Reset Defaults", false) {
            self.custom_keys.clear();
            listening = false;
        }
        let close = ui.button("sc_close", Rect::new(win.x + win.w - 98.0, win.y + win.h - 38.0, 84.0, 26.0), "Close", true);
        if close || (!listening && ui.inp.key(KeyCode::Escape)) {
            self.shortcuts_dlg = None;
        } else {
            self.shortcuts_dlg = Some((q, sel, listening));
        }
    }

    /// Storyboard > Project Properties...
    pub fn project_props_overlay(&mut self, ui: &mut Ui) {
        let Some((mut name, mut ws, mut hs, mut fps)) = self.proj_dlg.clone() else { return };
        let (sw, sh) = (screen_width(), screen_height());
        ui.overlay.push(Rect::new(0.0, 0.0, sw, sh));
        ui.drawn.insert("proj_props_dlg");
        draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.0, 0.0, 0.0, 0.45));
        let win = Rect::new(((sw - 420.0) / 2.0).round(), ((sh - 270.0) / 2.0).round(), 420.0, 270.0);
        draw_rectangle(win.x, win.y, win.w, win.h, C_PANEL);
        draw_rectangle_lines(win.x, win.y, win.w, win.h, 1.0, C_BORDER);
        draw_rectangle(win.x, win.y, win.w, 26.0, C_HEADER);
        ui.text_bold("Project Properties", win.x + 10.0, win.y + 18.0, 13.0, WHITE);
        let mut y = win.y + 44.0;
        ui.text("Name:", win.x + 16.0, y + 15.0, 12.0, C_DIM);
        ui.text_line("pp_dlg_name", Rect::new(win.x + 110.0, y, win.w - 128.0, 22.0), &mut name);
        y += 34.0;
        ui.text("Frame Width:", win.x + 16.0, y + 15.0, 12.0, C_DIM);
        ui.text_line("pp_dlg_w", Rect::new(win.x + 110.0, y, 80.0, 22.0), &mut ws);
        ui.text("Height:", win.x + 206.0, y + 15.0, 12.0, C_DIM);
        ui.text_line("pp_dlg_h", Rect::new(win.x + 258.0, y, 80.0, 22.0), &mut hs);
        y += 32.0;
        for (lbl, pw, ph) in [("HD 720p", "1280", "720"), ("Full HD 1080p", "1920", "1080")] {
            let bw = ui.measure(lbl, 11.0) + 16.0;
            let x = if pw == "1280" { win.x + 110.0 } else { win.x + 190.0 };
            if ui.button(&format!("pp_dlg_pre_{pw}"), Rect::new(x, y, bw, 20.0), lbl, ws == pw && hs == ph) {
                ws = pw.into();
                hs = ph.into();
            }
        }
        y += 34.0;
        ui.text("Frame Rate:", win.x + 16.0, y + 15.0, 12.0, C_DIM);
        let mut fx = win.x + 110.0;
        for f in [12u32, 24, 25, 30] {
            if ui.button(&format!("pp_dlg_fps_{f}"), Rect::new(fx, y, 42.0, 22.0), &f.to_string(), fps == f) {
                fps = f;
            }
            fx += 48.0;
        }
        y += 36.0;
        ui.text(&format!("Sequences: {}   Scenes: {}   Panels: {}", self.proj.sequences.len(), self.proj.scene_count(), self.proj.panel_count()), win.x + 16.0, y + 12.0, 12.0, C_DIM);
        let ok = ui.button("pp_dlg_ok", Rect::new(win.x + win.w - 186.0, win.y + win.h - 38.0, 80.0, 26.0), "OK", true);
        let cancel = ui.button("pp_dlg_cancel", Rect::new(win.x + win.w - 96.0, win.y + win.h - 38.0, 80.0, 26.0), "Cancel", false);
        if ok || ui.inp.key(KeyCode::Enter) {
            self.checkpoint();
            if !name.trim().is_empty() {
                self.proj.name = name.trim().to_string();
            }
            if let (Ok(nw), Ok(nh)) = (ws.trim().parse::<u32>(), hs.trim().parse::<u32>()) {
                self.proj.width = nw.clamp(160, 4096);
                self.proj.height = nh.clamp(120, 4096);
            }
            if fps != self.proj.fps {
                self.change_fps(fps);
            }
            self.touch();
            self.fit_pending = true;
            self.proj_dlg = None;
        } else if cancel || ui.inp.key(KeyCode::Escape) {
            self.proj_dlg = None;
        } else {
            self.proj_dlg = Some((name, ws, hs, fps));
        }
    }

    /// Caption > Find in Captions... (Ctrl+F).
    pub fn find_captions_overlay(&mut self, ui: &mut Ui) {
        if !self.find_dlg {
            return;
        }
        let (sw, sh) = (screen_width(), screen_height());
        ui.overlay.push(Rect::new(0.0, 0.0, sw, sh));
        ui.drawn.insert("find_captions_dlg");
        draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.0, 0.0, 0.0, 0.4));
        let win = Rect::new(((sw - 480.0) / 2.0).round(), ((sh - 360.0) / 2.0).round(), 480.0, 360.0);
        draw_rectangle(win.x, win.y, win.w, win.h, C_PANEL);
        draw_rectangle_lines(win.x, win.y, win.w, win.h, 1.0, C_BORDER);
        draw_rectangle(win.x, win.y, win.w, 26.0, C_HEADER);
        ui.text_bold("Search Captions", win.x + 10.0, win.y + 18.0, 13.0, WHITE);
        ui.text("Search:", win.x + 14.0, win.y + 50.0, 12.0, C_DIM);
        let mut q = self.search.clone();
        ui.text_line("fc_query", Rect::new(win.x + 56.0, win.y + 34.0, win.w - 72.0, 22.0), &mut q);
        self.search = q;
        let mut fx = win.x + 14.0;
        for (i, label) in ["Dialogue", "Action", "Slugging", "Notes"].iter().enumerate() {
            ui.checkbox(&format!("fc_f_{i}"), Rect::new(fx, win.y + 62.0, 95.0, 20.0), label, &mut self.search_fields[i]);
            fx += 102.0;
        }
        let list = Rect::new(win.x + 14.0, win.y + 90.0, win.w - 28.0, win.h - 140.0);
        draw_rectangle(list.x, list.y, list.w, list.h, C_FIELD);
        draw_rectangle_lines(list.x, list.y, list.w, list.h, 1.0, C_BORDER);
        let matches: Vec<(Id, String)> = self
            .proj
            .refs()
            .into_iter()
            .filter(|r| self.panel_matches(r.id))
            .map(|r| {
                let sc = &self.proj.sequences[r.seq].scenes[r.scene];
                let p = self.proj.panel(r.id).unwrap();
                let snippet = [&p.dialogue, &p.action, &p.slugging, &p.notes].iter().find(|s| !s.trim().is_empty()).map(|s| s.replace('\n', " ")).unwrap_or_default();
                (r.id, format!("Scene {} ({}/{}) - {}", sc.name, r.panel + 1, sc.panels.len(), snippet))
            })
            .collect();
        let mut pick = None;
        ui.clip(Some(list));
        for (i, (pid, label)) in matches.iter().enumerate() {
            let rr = Rect::new(list.x + 2.0, list.y + 2.0 + i as f32 * 24.0, list.w - 4.0, 24.0);
            if rr.y + rr.h > list.y + list.h {
                break;
            }
            let key = format!("fc_hit_{i}");
            let hov = ui.hover(hid(&key), rr);
            if *pid == self.sel || hov {
                draw_rectangle(rr.x, rr.y, rr.w, rr.h, if *pid == self.sel { C_ACCENT } else { C_HOVER });
            }
            let t = ui.fit(label, 12.0, rr.w - 12.0);
            ui.text(&t, rr.x + 6.0, rr.y + 16.0, 12.0, C_TEXT);
            if ui.clicked(hid(&key), rr) {
                pick = Some(*pid);
            }
        }
        if matches.is_empty() {
            ui.text(if self.search.trim().is_empty() { "Type text above to search panel dialogue, action, slugging and notes." } else { "No matching panels." }, list.x + 8.0, list.y + 18.0, 12.0, C_DIM);
        }
        ui.clip(None);
        if let Some(pid) = pick {
            self.select_panel(pid);
        }
        if ui.button("fc_close", Rect::new(win.x + win.w - 96.0, win.y + win.h - 38.0, 82.0, 26.0), "Close", true) || ui.inp.key(KeyCode::Escape) {
            self.find_dlg = false;
        }
    }

    /// Brush Properties / Pencil Properties dialog opened from the arrow button in Tool Properties.
    pub fn brush_props_overlay(&mut self, ui: &mut Ui) {
        if !self.brush_props_open {
            return;
        }
        if self.tool == Tool::Pencil {
            self.pencil_dialog(ui);
            return;
        }
        if self.tool == Tool::Brush {
            self.brush_dialog(ui);
            return;
        }
        let is_pencil = self.tool == Tool::Pencil;
        let tool = if is_pencil { Tool::Pencil } else { Tool::Brush };
        let (sw, sh) = (screen_width(), screen_height());
        ui.overlay.push(Rect::new(0.0, 0.0, sw, sh));
        ui.drawn.insert("brush_props_dlg");
        draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.0, 0.0, 0.0, 0.35));
        let win = Rect::new(((sw - 430.0) / 2.0).round(), ((sh - 470.0) / 2.0).round(), 430.0, 470.0);
        draw_rectangle(win.x, win.y, win.w, win.h, C_PANEL);
        draw_rectangle_lines(win.x, win.y, win.w, win.h, 1.0, C_BORDER);
        draw_rectangle(win.x, win.y, win.w, 26.0, C_HEADER);
        ui.text_bold(if is_pencil { "Pencil Properties" } else { "Brush Properties" }, win.x + 10.0, win.y + 18.0, 13.0, WHITE);

        // Live stroke preview
        let pv = Rect::new(win.x + 14.0, win.y + 34.0, win.w - 28.0, 72.0);
        draw_rectangle(pv.x, pv.y, pv.w, pv.h, Color::new(0.95, 0.95, 0.95, 1.0));
        draw_rectangle_lines(pv.x, pv.y, pv.w, pv.h, 1.0, C_BORDER);
        let max_r = (self.props.size_of(tool) / 2.0).clamp(1.0, 26.0);
        let mn = if self.props.pressure_size { self.props.min_size.clamp(0.05, 1.0) } else { 1.0 };
        let c = self.color;
        let n = 72usize;
        let mut arc = 0.0f32;
        let mut prev_pt: Option<Vec2> = None;
        for i in 0..=n {
            let t = i as f32 / n as f32;
            let px = pv.x + 28.0 + t * (pv.w - 56.0);
            let py = pv.y + pv.h * 0.5 - (t * std::f32::consts::TAU).sin() * 18.0;
            let cur_pt = vec2(px, py);
            if let Some(pp) = prev_pt {
                arc += cur_pt.distance(pp);
            }
            prev_pt = Some(cur_pt);
            let pr = (t * std::f32::consts::PI).sin().max(0.0);
            let r = (max_r * (mn + (1.0 - mn) * pr)).max(1.0);
            let op_f = if self.props.pressure_opacity || is_pencil { 0.3 + 0.7 * pr } else { 1.0 };
            let tex_f = if self.props.texture > 0 {
                let (tx, ty) = if is_pencil { (arc, 0.0) } else { (px - pv.x, py - pv.y) };
                crate::raster::tex_sample(self.props.texture, tx, ty, self.props.texture_scale, self.props.texture_strength)
            } else {
                1.0
            };
            let a = (self.props.opacity * op_f * tex_f).clamp(0.05, 1.0);
            draw_circle(px, py, r, Color::from_rgba(c[0], c[1], c[2], (a * 255.0) as u8));
        }

        let mut y = pv.y + pv.h + 12.0;
        let lw = 115.0;
        let cx = win.x + 14.0 + lw;
        let cw = win.w - 28.0 - lw;

        ui.text_bold("Tip & Size", win.x + 14.0, y + 12.0, 12.0, C_ACCENT_HI);
        y += 20.0;

        ui.text("Maximum Size", win.x + 14.0, y + 14.0, 12.0, C_DIM);
        let mut sz = self.props.size_of(tool);
        if ui.number("bp_size_num", Rect::new(cx, y, 64.0, 20.0), &mut sz, 1.0, 300.0, 1.0, 0) {
            self.props.size.insert(tool, sz);
        }
        let mut sz2 = self.props.size_of(tool);
        if ui.slider("bp_size", Rect::new(cx + 72.0, y, cw - 72.0, 20.0), &mut sz2, 1.0, 120.0) {
            self.props.size.insert(tool, sz2.round());
        }
        y += 26.0;

        ui.text("Minimum Size %", win.x + 14.0, y + 14.0, 12.0, C_DIM);
        let mut mn_pct = (self.props.min_size * 100.0).round();
        if ui.slider("bp_min_size", Rect::new(cx, y, cw - 54.0, 20.0), &mut mn_pct, 5.0, 100.0) {
            self.props.min_size = (mn_pct / 100.0).clamp(0.05, 1.0);
        }
        ui.text(&format!("{:.0}%", self.props.min_size * 100.0), win.x + win.w - 60.0, y + 14.0, 12.0, C_TEXT);
        y += 26.0;

        if !is_pencil {
            ui.text("Hardness %", win.x + 14.0, y + 14.0, 12.0, C_DIM);
            let mut h = (self.props.hardness * 100.0).round();
            if ui.slider("bp_hard", Rect::new(cx, y, cw - 54.0, 20.0), &mut h, 0.0, 100.0) {
                self.props.hardness = (h / 100.0).clamp(0.0, 1.0);
            }
            ui.text(&format!("{:.0}%", self.props.hardness * 100.0), win.x + win.w - 60.0, y + 14.0, 12.0, C_TEXT);
            y += 26.0;
        }

        ui.text("Opacity %", win.x + 14.0, y + 14.0, 12.0, C_DIM);
        let mut op = (self.props.opacity * 100.0).round();
        if ui.slider("bp_op", Rect::new(cx, y, cw - 54.0, 20.0), &mut op, 1.0, 100.0) {
            self.props.opacity = (op / 100.0).clamp(0.01, 1.0);
        }
        ui.text(&format!("{:.0}%", self.props.opacity * 100.0), win.x + win.w - 60.0, y + 14.0, 12.0, C_TEXT);
        y += 30.0;

        // Texture section
        draw_line(win.x + 14.0, y, win.x + win.w - 14.0, y, 1.0, C_BORDER);
        y += 8.0;
        ui.text_bold("Texture", win.x + 14.0, y + 12.0, 12.0, C_ACCENT_HI);
        y += 20.0;

        let mut tx = win.x + 14.0;
        for (ti, tname) in crate::raster::TEXTURE_NAMES.iter().enumerate() {
            let tw = ui.measure(tname, 11.0) + 14.0;
            if ui.button(&format!("bp_tex_{ti}"), Rect::new(tx, y, tw, 20.0), tname, self.props.texture == ti as u8) {
                self.props.texture = ti as u8;
            }
            tx += tw + 4.0;
        }
        y += 26.0;

        ui.text("Texture Scale", win.x + 14.0, y + 14.0, 12.0, C_DIM);
        let mut ts = (self.props.texture_scale * 100.0).round();
        if ui.slider("bp_tscale", Rect::new(cx, y, cw - 54.0, 20.0), &mut ts, 25.0, 400.0) {
            self.props.texture_scale = (ts / 100.0).clamp(0.25, 4.0);
        }
        ui.text(&format!("{:.0}%", self.props.texture_scale * 100.0), win.x + win.w - 60.0, y + 14.0, 12.0, C_TEXT);
        y += 26.0;

        ui.text("Texture Strength", win.x + 14.0, y + 14.0, 12.0, C_DIM);
        let mut tst = (self.props.texture_strength * 100.0).round();
        if ui.slider("bp_tstrength", Rect::new(cx, y, cw - 54.0, 20.0), &mut tst, 0.0, 100.0) {
            self.props.texture_strength = (tst / 100.0).clamp(0.0, 1.0);
        }
        ui.text(&format!("{:.0}%", self.props.texture_strength * 100.0), win.x + win.w - 60.0, y + 14.0, 12.0, C_TEXT);
        y += 30.0;

        // Behaviour section
        draw_line(win.x + 14.0, y, win.x + win.w - 14.0, y, 1.0, C_BORDER);
        y += 8.0;
        ui.text_bold("Behaviour", win.x + 14.0, y + 12.0, 12.0, C_ACCENT_HI);
        y += 20.0;

        ui.text("Smoothing", win.x + 14.0, y + 14.0, 12.0, C_DIM);
        let mut sm = (self.props.smoothing * 100.0).round();
        if ui.slider("bp_smooth", Rect::new(cx, y, cw - 54.0, 20.0), &mut sm, 0.0, 100.0) {
            self.props.smoothing = (sm / 100.0).clamp(0.0, 1.0);
        }
        ui.text(&format!("{:.0}%", self.props.smoothing * 100.0), win.x + win.w - 60.0, y + 14.0, 12.0, C_TEXT);
        y += 26.0;

        ui.checkbox("bp_psize", Rect::new(win.x + 14.0, y, 190.0, 20.0), "Pressure affects Size", &mut self.props.pressure_size);
        ui.checkbox("bp_pop", Rect::new(win.x + 216.0, y, 200.0, 20.0), "Pressure affects Opacity", &mut self.props.pressure_opacity);

        // Footer buttons
        if ui.button("bp_reset", Rect::new(win.x + 14.0, win.y + win.h - 36.0, 88.0, 24.0), "Reset", false) {
            if is_pencil {
                self.props.apply_pencil_preset(0);
            } else {
                self.props.apply_brush_preset(0);
            }
            self.props.opacity = 1.0;
        }
        let close = ui.button("bp_close", Rect::new(win.x + win.w - 96.0, win.y + win.h - 36.0, 82.0, 24.0), "Close", true);
        if close || ui.inp.key(KeyCode::Escape) || (ui.inp.pressed[0] && !win.contains(ui.inp.mouse)) {
            self.brush_props_open = false;
        }
    }
}
