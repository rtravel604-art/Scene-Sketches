//! Menus, toolbars, the tools column and the layer list.

use crate::app::*;
use crate::commands::Cmd;
use crate::model::*;
use crate::raster::StampShape;
use crate::ui::*;
use macroquad::prelude::*;

pub const MENU_H: f32 = 24.0;
pub const PROPS_H: f32 = 28.0;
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

    pub fn menu_overlay(&mut self, ui: &mut Ui) {
        let Some(mi) = self.menu_open else { return };
        let (sw, sh) = (screen_width(), screen_height());
        ui.overlay.push(Rect::new(0.0, 0.0, sw, sh));
        let rects = self.menu_item_rects(ui);
        for (i, r) in rects.iter().enumerate() {
            if r.contains(ui.inp.mouse) && i != mi {
                self.menu_open = Some(i);
            }
        }
        let mi = self.menu_open.unwrap();
        let menus = self.menus();
        let (_, items) = &menus[mi];
        let r0 = rects[mi];
        draw_rectangle(r0.x, r0.y + 2.0, r0.w, r0.h - 4.0, C_HOVER);
        ui.text(menus[mi].0, r0.x + 8.0, r0.y + 16.5, 13.0, C_TEXT);
        let mut w: f32 = 200.0;
        for (label, sc, _) in items {
            w = w.max(ui.measure(label, 13.0) + ui.measure(sc, 12.0) + 60.0);
        }
        let ih = 24.0;
        let box_r = Rect::new(r0.x, MENU_H, w, items.len() as f32 * ih + 8.0);
        draw_rectangle(box_r.x + 3.0, box_r.y + 3.0, box_r.w, box_r.h, Color::new(0.0, 0.0, 0.0, 0.35));
        draw_rectangle(box_r.x, box_r.y, box_r.w, box_r.h, C_PANEL);
        draw_rectangle_lines(box_r.x, box_r.y, box_r.w, box_r.h, 1.0, C_BORDER);
        let mut chosen = None;
        for (i, (label, sc, cmd)) in items.iter().enumerate() {
            let r = Rect::new(box_r.x + 4.0, box_r.y + 4.0 + i as f32 * ih, box_r.w - 8.0, ih);
            let hov = r.contains(ui.inp.mouse);
            if hov {
                draw_rectangle(r.x, r.y, r.w, r.h, C_ACCENT);
            }
            ui.text(label, r.x + 10.0, r.y + 16.5, 13.0, C_TEXT);
            let sw2 = ui.measure(sc, 12.0);
            ui.text(sc, r.x + r.w - sw2 - 10.0, r.y + 16.5, 12.0, if hov { C_TEXT } else { C_DIM });
            if hov && ui.inp.pressed[0] {
                chosen = Some(cmd.clone());
            }
        }
        if let Some(c) = chosen {
            ui.inp.pressed[0] = false;
            self.menu_open = None;
            self.run(c);
        } else if ui.inp.pressed[0] {
            if !box_r.contains(ui.inp.mouse) {
                self.menu_open = None;
            }
            ui.inp.pressed[0] = false;
        }
        if ui.inp.key(KeyCode::Escape) {
            self.menu_open = None;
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
            let hov = r.contains(ui.inp.mouse);
            if hov {
                draw_rectangle(r.x, r.y, r.w, r.h, C_ACCENT);
            }
            ui.text(l, r.x + 10.0, r.y + 16.5, 13.0, C_TEXT);
            if hov && ui.inp.pressed[0] {
                chosen = Some(c.clone());
            }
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
            Tool::Brush | Tool::Pencil | Tool::Eraser | Tool::Stencil | Tool::Stamp | Tool::Line | Tool::Rect | Tool::Ellipse | Tool::Polyline => {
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
                if t.draws() && t != Tool::Stamp {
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
                if t == Tool::Stamp {
                    for s in StampShape::ALL {
                        let w = ui.measure(s.name(), 12.0) + 14.0;
                        if ui.button(&format!("pb_stamp_{}", s.name()), Rect::new(x, fy, w, fh), s.name(), self.props.stamp == s) {
                            self.props.stamp = s;
                        }
                        x += w + 2.0;
                    }
                    x += 6.0;
                    lab(ui, &mut x, "Spacing");
                    let mut s = self.props.stamp_spacing * 100.0;
                    if ui.number("pb_spacing", Rect::new(x, fy, 56.0, fh), &mut s, 20.0, 500.0, 10.0, 0) {
                        self.props.stamp_spacing = s / 100.0;
                    }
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
                    Tool::Cutter => "Draw a loop around part of the drawing to cut it out, then move or transform it.",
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
        let bw = 30.0;
        let mut cmd = None;
        let groups: Vec<Vec<(&str, Icon, &str, bool, Cmd, bool)>> = vec![
            vec![
                ("tb_new", Icon::New, "New project (Ctrl+N)", false, Cmd::New(self.proj.width, self.proj.height), false),
                ("tb_open", Icon::Open, "Open project (Ctrl+O)", false, Cmd::Open, false),
                ("tb_save", Icon::Save, "Save (Ctrl+S)", false, Cmd::Save, false),
                ("tb_saveas", Icon::SaveAs, "Save as", false, Cmd::SaveAs, false),
            ],
            vec![
                ("tb_cut", Icon::Cut, "Cut selection (Ctrl+X)", false, Cmd::Cut, false),
                ("tb_copy", Icon::Copy, "Copy selection (Ctrl+C)", false, Cmd::Copy, false),
                ("tb_paste", Icon::Paste, "Paste (Ctrl+V)", false, Cmd::Paste, false),
                ("tb_delete", Icon::Delete, "Delete selection (Del)", false, Cmd::Delete, false),
                ("tb_undo", Icon::Undo, "Undo (Ctrl+Z)", false, Cmd::Undo, false),
                ("tb_redo", Icon::Redo, "Redo (Ctrl+Y)", false, Cmd::Redo, false),
            ],
            vec![
                ("tb_new_panel", Icon::NewPanel, "New panel (Ctrl+P)", false, Cmd::NewPanel, false),
                ("tb_dup_panel", Icon::DupPanel, "Duplicate panel (Ctrl+D)", false, Cmd::DupPanel, false),
                ("tb_del_panel", Icon::DelPanel, "Delete panel (Ctrl+Del)", false, Cmd::DelPanel, false),
                ("tb_new_scene", Icon::NewScene, "New scene (Ctrl+Shift+P)", false, Cmd::NewScene, false),
                ("tb_split_scene", Icon::SplitScene, "Start a new scene at this panel", false, Cmd::SplitScene, false),
                ("tb_grid", Icon::Grid, "Thumbnail grid of all panels (F4)", self.grid_view, Cmd::ToggleGrid, false),
                ("tb_onion", Icon::Onion, "Onion skin (Alt+O)", self.onion, Cmd::ToggleOnion, false),
                ("tb_safe", Icon::Safe, "Safe areas", self.safe_area, Cmd::ToggleSafe, false),
                ("tb_zoomin", Icon::ZoomIn, "Zoom in (Ctrl+=)", false, Cmd::ZoomIn, false),
                ("tb_zoomout", Icon::ZoomOut, "Zoom out (Ctrl+-)", false, Cmd::ZoomOut, false),
                ("tb_fit", Icon::Fit, "Fit to window (Ctrl+0)", false, Cmd::Fit, false),
            ],
            vec![
                ("tb_first", Icon::First, "First panel (Home)", false, Cmd::FirstPanel, true),
                ("tb_prev", Icon::Prev, "Previous panel (Left)", false, Cmd::PrevPanel, true),
                ("tb_play", if self.playing { Icon::Pause } else { Icon::Play }, "Play / pause (Space)", self.playing, Cmd::Play, true),
                ("tb_stop", Icon::Stop, "Stop", false, Cmd::Stop, true),
                ("tb_next", Icon::Next, "Next panel (Right)", false, Cmd::NextPanel, true),
                ("tb_last", Icon::Last, "Last panel (End)", false, Cmd::LastPanel, true),
                ("tb_loop", Icon::Loop, "Loop playback", self.looping, Cmd::ToggleLoop, true),
            ],
            vec![("tb_sound", Icon::Sound, "Import sound (Ctrl+I) - or drop a sound file on the window", false, Cmd::ImportAudio, false)],
        ];
        let mut groups = groups;
        if self.camera_toolbar {
            // Camera toolbar (Windows > Toolbars > Camera)
            groups.push(vec![
                ("tb_cam_begin", Icon::CamBegin, "Add Keyframe at Beginning of Panel", false, Cmd::CamKeyBegin, false),
                ("tb_cam_current", Icon::CamCurrent, "Add Keyframe at Current Frame (red playhead)", false, Cmd::CamKeyCurrent, false),
                ("tb_cam_end", Icon::CamEnd, "Add Keyframe at End of Current Panel", false, Cmd::CamKeyEnd, false),
                ("tb_cam_copy", Icon::CamCopy, "Copy Camera from Selected Panel", false, Cmd::CamCopy, false),
                ("tb_cam_paste", Icon::CamPaste, "Paste and Fit on Selected Panel", false, Cmd::CamPaste, false),
            ]);
        }
        for (gi, g) in groups.iter().enumerate() {
            if gi >= 2 {
                draw_rectangle(x - 2.0, y + 2.0, g.len() as f32 * (bw + 1.0) + 4.0, TOOLBAR_H - 4.0, Color::new(0.2, 0.2, 0.2, 1.0));
            }
            for (key, icon, tip, on, c, blue) in g {
                let r = Rect::new(x, y + 3.0, bw, TOOLBAR_H - 6.0);
                if ui.icon_button_col(key, r, *icon, tip, *on, if *blue { C_BLUE } else { C_TEXT }) {
                    cmd = Some(c.clone());
                }
                x += bw + 1.0;
            }
            sep(x + 4.0, y, TOOLBAR_H);
            x += 11.0;
        }
        let ew = 100.0;
        let ex = sw - 2.0 * (ew + 6.0) - 4.0;
        // the time readout shows when there is room (it is also on the Panel tab and the timeline)
        if ex > x + 200.0 {
            let tc = format!("{}  /  {}", timecode(self.frame, self.proj.fps), timecode(self.proj.total_frames(), self.proj.fps));
            ui.text(&tc, x + 4.0, y + 23.0, 13.0, C_TEXT);
        }
        if ex > x + 6.0 {
            let r1 = Rect::new(ex, y + 5.0, ew, TOOLBAR_H - 10.0);
            let r2 = Rect::new(ex + ew + 6.0, y + 5.0, ew, TOOLBAR_H - 10.0);
            if ui.button("tb_pdf", r1, "", false) {
                cmd = Some(Cmd::ExportPdf);
            }
            draw_icon(Icon::Pdf, Rect::new(r1.x + 2.0, r1.y, 22.0, r1.h), C_TEXT);
            ui.text("Export PDF", r1.x + 26.0, r1.y + 17.5, 12.0, C_TEXT);
            if ui.button("tb_mp4", r2, "", false) {
                cmd = Some(Cmd::ExportMp4);
            }
            draw_icon(Icon::Movie, Rect::new(r2.x + 2.0, r2.y, 22.0, r2.h), C_TEXT);
            ui.text("Export MP4", r2.x + 26.0, r2.y + 17.5, 12.0, C_TEXT);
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
        let groups_end = [Tool::SelectColour, Tool::EditGradient, Tool::Eraser, Tool::CloseGap, Tool::Polyline, Tool::Dropper, Tool::RotateView];
        let mut cmd = None;
        let mut warn = None;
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
                return if rect.y + rect.h <= r.y + r.h - 2.0 { Some(rect) } else { None };
            }
            let rect = if row { Rect::new(*pos, r.y + 4.0, bw, bh) } else { Rect::new(r.x + 4.0, *pos, bw, bh - 1.0) };
            let limit = if row { r.x + r.w - 40.0 } else { r.y + r.h - 34.0 };
            *pos += step;
            if (if row { rect.x + rect.w } else { rect.y + rect.h }) > limit { None } else { Some(rect) }
        };
        for t in Tool::ALL {
            let Some(br) = next_slot(&mut pos, &mut cell) else { break };
            let ok = self.tool_available(t);
            let tip = if ok { format!("{} ({})", t.name(), t.key()) } else { format!("{} - not available on this layer type", t.name()) };
            let col = if ok { C_TEXT } else { Color::new(0.45, 0.45, 0.45, 1.0) };
            if (t.paints() || t == Tool::CloseGap) && ui.over(br) && ui.inp.pressed[1] {
                // the Paint tools' pop-up menu (with Close Gap)
                self.paint_popup(ui.inp.mouse);
            }
            if ui.icon_button_col(&format!("tool_{}", t.name()), br, t.icon(), &tip, self.tool == t, col) {
                if ok {
                    cmd = Some(Cmd::SetTool(t));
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
        for (key, icon, tip, c) in [
            ("lt_add", Icon::LayerAdd, "New vector layer (Ctrl+L)", Cmd::NewLayer),
            ("lt_group", Icon::GroupAdd, "New group", Cmd::NewGroup),
            ("lt_del", Icon::LayerDel, "Delete layer", Cmd::DelLayer),
        ] {
            let Some(br) = next_slot(&mut pos, &mut cell) else { break };
            if ui.icon_button(key, br, icon, tip, false) {
                cmd = Some(c);
            }
        }
        let bulb = if row {
            Rect::new(r.x + r.w - 34.0, r.y + 4.0, 30.0, bh)
        } else if grid {
            next_slot(&mut pos, &mut cell).unwrap_or(Rect::new(r.x + r.w - 34.0, r.y + r.h - 30.0, 30.0, bh))
        } else {
            Rect::new(r.x + 4.0, r.y + r.h - 32.0, r.w - 8.0, 26.0)
        };
        if ui.icon_button("lt_onion", bulb, Icon::Onion, "Onion skin (Alt+O)", self.onion) {
            cmd = Some(Cmd::ToggleOnion);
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
        draw_rectangle(r.x, r.y, r.w, r.h, C_PANEL);
        draw_line(r.x, r.y, r.x, r.y + r.h, 1.0, C_BORDER);
        let hr = Rect::new(r.x, r.y, r.w, 28.0);
        draw_rectangle(hr.x, hr.y, hr.w, hr.h, C_HEADER);
        ui.text("Opacity", r.x + 8.0, r.y + 18.0, 12.0, C_DIM);
        let layer = self.layer;
        let mut op = self.panel().layer(layer).map(|l| l.opacity * 100.0).unwrap_or(100.0);
        let before = op;
        if ui.number("ly_opacity", Rect::new(r.x + 60.0, r.y + 4.0, 60.0, 20.0), &mut op, 0.0, 100.0, 5.0, 0) && op != before {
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
            let eye = Rect::new(rr.x + 4.0 + indent, rr.y + 11.0, 20.0, 20.0);
            if ui.icon_button(&format!("ly_eye_{}", l.id), eye, if l.visible { Icon::Eye } else { Icon::EyeOff }, "Show / hide layer", false) {
                action = Some((l.id, "eye"));
            }
            let tx = rr.x + 28.0 + indent;
            if l.kind == LayerKind::Group {
                draw_icon(Icon::Folder, Rect::new(tx, rr.y + 8.0, 26.0, 26.0), C_YELLOW);
            } else {
                let th = Rect::new(tx, rr.y + 5.0, 56.0, 32.0);
                draw_rectangle(th.x, th.y, th.w, th.h, WHITE);
                if let Some(t) = self.tex.get(&l, w, h) {
                    draw_texture_ex(&t, th.x, th.y, WHITE, DrawTextureParams { dest_size: Some(vec2(th.w, th.h)), ..Default::default() });
                }
                draw_rectangle_lines(th.x, th.y, th.w, th.h, 1.0, C_BORDER);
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
            if l.opacity < 0.999 {
                ui.text(&format!("{:.0}%", l.opacity * 100.0), rr.x + rr.w - 34.0, rr.y + 36.0, 10.0, C_DIM);
            }
            let key = format!("ly_row_{}", l.id);
            ui.rects.insert(key.clone(), rr);
            if ui.clicked(hid(&key), rr) {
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
        let mut x = r.x + 4.0;
        for (key, icon, tip, c) in [
            ("ly_add", Icon::LayerAdd, "New layer", Cmd::NewLayer),
            ("ly_addgroup", Icon::GroupAdd, "New group", Cmd::NewGroup),
            ("ly_dup", Icon::DupPanel, "Duplicate layer", Cmd::DupLayer),
            ("ly_up", Icon::Up, "Move layer up", Cmd::LayerUp),
            ("ly_down", Icon::Down, "Move layer down", Cmd::LayerDown),
            ("ly_groupit", Icon::Folder, "Put layer in a group", Cmd::GroupLayer),
            ("ly_merge", Icon::Merge, "Merge down", Cmd::MergeDown),
            ("ly_del", Icon::LayerDel, "Delete layer", Cmd::DelLayer),
        ] {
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
