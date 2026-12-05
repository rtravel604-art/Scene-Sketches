//! Tool Properties view: the options of the tool picked in the Tools toolbar
//! (these used to sit in a bar under the menu), then pen status.

use crate::app::*;
use crate::ui::*;
use macroquad::prelude::*;

const LABEL_W: f32 = 110.0;
const ROW: f32 = 28.0;

impl App {
    fn tp_hint(&self, ui: &mut Ui, text: &str, x: f32, w: f32, y: &mut f32) {
        for (a, b) in ui.wrap_lines(text, w, 12.0) {
            ui.text(&text[a..b], x, *y + 12.0, 12.0, C_DIM);
            *y += 16.0;
        }
        *y += 4.0;
    }

    fn tp_label(&self, ui: &mut Ui, text: &str, x: f32, y: f32) {
        ui.text(text, x, y + 15.0, 12.0, C_DIM);
    }

    /// The selected tool's options, laid out as rows. Returns where the next section starts.
    pub fn tool_options(&mut self, ui: &mut Ui, r: Rect, y0: f32) -> f32 {
        let mut y = y0;
        let t = self.tool;
        let cx = r.x + LABEL_W;
        let cw = r.w - LABEL_W;
        // header: current colour + tool name
        let c = self.color;
        let sw = Rect::new(r.x, y, 30.0, 22.0);
        draw_rectangle(sw.x, sw.y, sw.w, sw.h, Color::from_rgba(c[0], c[1], c[2], 255));
        draw_rectangle_lines(sw.x, sw.y, sw.w, sw.h, 1.0, C_TEXT);
        ui.rects.insert("pb_colour".into(), sw);
        ui.tip(hid("pb_colour"), "Current colour - click to open the Colour tab");
        if ui.clicked(hid("pb_colour"), sw) {
            self.right_tab = RightTab::Colour;
        }
        draw_icon(t.icon(), Rect::new(r.x + 38.0, y, 22.0, 22.0), C_TEXT);
        ui.text_bold(t.name(), r.x + 64.0, y + 16.0, 14.0, WHITE);
        let key = t.key();
        if !key.is_empty() {
            let kw = ui.measure(key, 11.0);
            ui.text(key, r.x + r.w - kw - 4.0, y + 16.0, 11.0, C_DIM);
        }
        y += 32.0;
        // what drawing does on this kind of layer
        if t.draws() || matches!(t, Tool::Line | Tool::Rect | Tool::Ellipse | Tool::Polyline | Tool::Select | Tool::Cutter | Tool::Contour | Tool::Paint) {
            if let Some(note) = self.layer_kind_note() {
                self.tp_hint(ui, &note, r.x, r.w, &mut y);
                y += 2.0;
            }
        }
        if t == Tool::Brush {
            // the Brush's own layout (picture-35): preview, size (flow, opacity), presets, options
            return self.brush_options(ui, r, y) + 4.0;
        }
        if t == Tool::Pencil {
            // the Pencil's own layout (picture-23): preview, size, smoothing, shape, presets, options
            return self.pencil_options(ui, r, y) + 4.0;
        }
        if t == Tool::LayerTransform {
            return self.lt_options(ui, r, y) + 4.0;
        }
        match t {
            Tool::Brush | Tool::Pencil | Tool::Eraser | Tool::Stencil | Tool::Line | Tool::Rect | Tool::Ellipse | Tool::Polyline => {
                if matches!(t, Tool::Brush | Tool::Pencil) {
                    self.tp_label(ui, "Presets", r.x, y);
                    let names: Vec<&str> = if t == Tool::Brush {
                        BRUSH_PRESETS.iter().map(|p| p.0).collect()
                    } else {
                        PENCIL_PRESETS.iter().map(|p| p.0).collect()
                    };
                    let cur = if t == Tool::Brush { self.props.brush_preset } else { self.props.pencil_preset };
                    let mut px = cx;
                    for (i, pname) in names.iter().enumerate() {
                        let pw = ui.measure(pname, 11.0) + 12.0;
                        if px + pw > r.x + r.w {
                            px = cx;
                            y += 22.0;
                        }
                        if ui.button(&format!("pb_preset_{i}"), Rect::new(px, y + 2.0, pw, 19.0), pname, cur == i) {
                            if t == Tool::Brush {
                                self.props.apply_brush_preset(i);
                            } else {
                                self.props.apply_pencil_preset(i);
                            }
                        }
                        px += pw + 3.0;
                    }
                    y += ROW;
                }
                let size_lbl = if matches!(t, Tool::Brush | Tool::Pencil) {
                    "Maximum Size"
                } else if t.draws() {
                    "Size"
                } else {
                    "Line width"
                };
                self.tp_label(ui, size_lbl, r.x, y);
                let mut s = self.props.size_of(t);
                if ui.number("pb_size", Rect::new(cx, y + 2.0, 80.0, 20.0), &mut s, 1.0, 300.0, 1.0, 0) {
                    self.props.size.insert(t, s);
                }
                let has_arrow = matches!(t, Tool::Brush | Tool::Pencil);
                let sl_w = cw - 96.0 - if has_arrow { 28.0 } else { 0.0 };
                let mut s2 = self.props.size_of(t);
                if ui.slider("pb_size_slider", Rect::new(cx + 90.0, y + 2.0, sl_w, 20.0), &mut s2, 1.0, 120.0) {
                    self.props.size.insert(t, s2.round());
                }
                if has_arrow {
                    let ar = Rect::new(cx + 90.0 + sl_w + 4.0, y + 2.0, 22.0, 20.0);
                    if ui.button("pb_props_btn", ar, ">", self.brush_props_open) {
                        self.brush_props_open = !self.brush_props_open;
                    }
                    ui.tip(hid("pb_props_btn"), if t == Tool::Brush { "Open Brush Properties dialog" } else { "Open Pencil Properties dialog" });
                }
                y += ROW;
                if t != Tool::Eraser {
                    self.tp_label(ui, "Opacity (%)", r.x, y);
                    let mut o = self.props.opacity * 100.0;
                    if ui.number("pb_opacity", Rect::new(cx, y + 2.0, 80.0, 20.0), &mut o, 1.0, 100.0, 5.0, 0) {
                        self.props.opacity = o / 100.0;
                    }
                    y += ROW;
                }
                if t.draws() {
                    self.tp_label(ui, "Smoothing (%)", r.x, y);
                    let mut s = self.props.smoothing * 100.0;
                    if ui.number("pb_smooth", Rect::new(cx, y + 2.0, 80.0, 20.0), &mut s, 0.0, 100.0, 5.0, 0) {
                        self.props.smoothing = s / 100.0;
                    }
                    y += ROW;
                }
                if matches!(t, Tool::Brush | Tool::Stencil) {
                    self.tp_label(ui, "Hardness (%)", r.x, y);
                    let mut s = self.props.hardness * 100.0;
                    if ui.number("pb_hard", Rect::new(cx, y + 2.0, 80.0, 20.0), &mut s, 0.0, 100.0, 5.0, 0) {
                        self.props.hardness = s / 100.0;
                    }
                    y += ROW;
                }
                if t.draws() {
                    self.tp_label(ui, "Pen pressure", r.x, y);
                    let mut v = self.props.pressure_size;
                    if ui.checkbox("pb_psize", Rect::new(cx, y + 3.0, 70.0, 20.0), "size", &mut v) {
                        self.props.pressure_size = v;
                    }
                    let mut v = self.props.pressure_opacity;
                    if ui.checkbox("pb_pop", Rect::new(cx + 80.0, y + 3.0, 90.0, 20.0), "opacity", &mut v) {
                        self.props.pressure_opacity = v;
                    }
                    y += ROW;
                }
                if matches!(t, Tool::Rect | Tool::Ellipse | Tool::Polyline) {
                    let mut v = self.props.shape_fill;
                    if ui.checkbox("pb_fill", Rect::new(cx, y + 3.0, cw, 20.0), "Fill the shape", &mut v) {
                        self.props.shape_fill = v;
                    }
                    y += ROW;
                }
                let hint = match t {
                    Tool::Stencil => "Paints only on top of existing artwork.",
                    Tool::Polyline => "Click points; double-click, Enter or click the first point to finish. Shift keeps angles straight.",
                    Tool::Line | Tool::Rect | Tool::Ellipse => "Drag to draw. Shift keeps lines straight and shapes square or round.",
                    Tool::Eraser => "Pressure changes the eraser's size.",
                    _ => "[ and ] change the size. Alt+click picks a colour from the drawing.",
                };
                self.tp_hint(ui, hint, r.x, r.w, &mut y);
            }
            Tool::Paint | Tool::PaintUnpainted | Tool::Unpaint => {
                y = self.paint_options(ui, Rect::new(r.x, y, r.w, 20.0), "pb", true);
                let tip = "Click a closed zone to paint it, or drag a lasso or marquee to paint every zone inside it (hold Alt for the other mode). Close Gap (0-10 px) lets the paint close small gaps; for big gaps use the Close Gap tool (right-click the Paint button).";
                self.tp_hint(ui, tip, r.x, r.w, &mut y);
            }
            Tool::Contour => {
                self.tp_label(ui, "Select with", r.x, y);
                if ui.button("pb_lasso", Rect::new(cx, y + 2.0, 64.0, 20.0), "Lasso", !self.contour.marquee) {
                    self.contour.marquee = false;
                }
                if ui.button("pb_marquee", Rect::new(cx + 68.0, y + 2.0, 74.0, 20.0), "Marquee", self.contour.marquee) {
                    self.contour.marquee = true;
                }
                y += ROW;
                // Snapping: on/off for all kinds, and which kinds are on
                let mut on = self.contour.snap;
                if ui.checkbox("ce_snap", Rect::new(r.x, y + 2.0, r.w, 20.0), "Snapping", &mut on) {
                    self.contour.snap = on;
                }
                y += 24.0;
                let grey = Color::new(0.42, 0.42, 0.42, 1.0);
                for (k, name, which) in [("ce_snap_contour", "Snap to Contour", 0), ("ce_snap_align", "Snap and Align", 1), ("ce_snap_grid", "Snap to Grid (shows the grid)", 2), ("ce_snap_guides", "Snap to Alignment Guides (all tools)", 3)] {
                    let br = Rect::new(r.x + 18.0, y + 2.0, r.w - 18.0, 20.0);
                    let mut v = match which {
                        0 => self.contour.snap_contour,
                        1 => self.contour.snap_align,
                        2 => self.contour.snap_grid,
                        _ => self.snap_guides,
                    };
                    if self.contour.snap {
                        if ui.checkbox(k, br, name, &mut v) {
                            match which {
                                0 => self.contour.snap_contour = v,
                                1 => self.contour.snap_align = v,
                                2 => self.contour.snap_grid = v,
                                _ => self.snap_guides = v,
                            }
                        }
                    } else {
                        let b = Rect::new(br.x, br.y + 3.5, 13.0, 13.0);
                        draw_rectangle_lines(b.x, b.y, b.w, b.h, 1.0, C_BORDER);
                        ui.text(name, br.x + 18.0, br.y + 15.0, 13.0, grey);
                        ui.rects.insert(k.into(), br);
                    }
                    y += 22.0;
                }
                y += 6.0;
                self.tp_label(ui, "Tip Style", r.x, y);
                if ui.button("pb_tip_round", Rect::new(cx, y + 2.0, 64.0, 20.0), "Round", !self.contour.tip_flat) {
                    self.contour.tip_flat = false;
                }
                if ui.button("pb_tip_flat", Rect::new(cx + 68.0, y + 2.0, 74.0, 20.0), "Flat", self.contour.tip_flat) {
                    self.contour.tip_flat = true;
                }
                y += ROW;
                if ui.button("pb_smooth_sel", Rect::new(cx, y + 2.0, 142.0, 22.0), "Smooth Selection", false) {
                    self.contour_smooth();
                }
                y += ROW;
                if ui.button("pb_delpts", Rect::new(cx, y + 2.0, 142.0, 22.0), "Delete Points", false) {
                    self.contour_delete();
                }
                y += ROW + 4.0;
                self.tp_hint(ui, "Click a line or point; drag points to move them, drag a handle to turn it or make it longer or shorter, drag the line between points to bend it. Double-click (or Ctrl+click) the line to add a point, Del removes points. Draw a freehand lasso (or box) in empty space to pick points: Alt uses the other mode, Shift adds, Shift+Alt takes out. With Snapping, a dragged point snaps to other points and lines, lines up with points, or snaps to the grid.", r.x, r.w, &mut y);
            }
            Tool::Text => {
                self.tp_label(ui, "Text size", r.x, y);
                let mut s = self.props.text_size;
                if ui.number("pb_tsize", Rect::new(cx, y + 2.0, 80.0, 20.0), &mut s, 8.0, 300.0, 2.0, 0) {
                    self.props.text_size = s;
                }
                y += ROW;
                self.tp_label(ui, "Opacity (%)", r.x, y);
                let mut o = self.props.opacity * 100.0;
                if ui.number("pb_opacity", Rect::new(cx, y + 2.0, 80.0, 20.0), &mut o, 1.0, 100.0, 5.0, 0) {
                    self.props.opacity = o / 100.0;
                }
                y += ROW;
                self.tp_hint(ui, "Click on the panel and type. Ctrl+Enter or click elsewhere to place it, Esc to cancel.", r.x, r.w, &mut y);
            }
            Tool::Select | Tool::SelectColour => {
                y = self.select_options(ui, r, y);
                let hint = "Click a line to select it, draw a lasso (or box) around lines, Ctrl+click to add, Shift+Alt to take out, Ctrl+A for all; Alt switches Lasso / Marquee. Drag the selection to move it, corners to scale (Shift keeps the shape), sides to stretch, Ctrl+side to skew, the top dot to rotate. Enter applies.";
                self.tp_hint(ui, hint, r.x, r.w, &mut y);
            }
            Tool::Cutter => {
                y = self.cutter_options(ui, r, y);
                let hint = "Draw a freehand lasso (or a box) around part of the drawing to cut it out; your outline stays around the cut. Drag to move, use the box handles to scale, drag just outside a corner to rotate. Alt uses the other selection mode, Shift adds another part, Shift+Alt takes an area out, Ctrl cuts all visible layers, Del deletes the cut. With Use Mouse Gesture, a quick straight stroke across lines on a vector layer deletes the segments it crosses.";
                self.tp_hint(ui, hint, r.x, r.w, &mut y);
            }
            Tool::LayerTransform => {}
            Tool::Camera => {
                y = self.camera_options(ui, r, y);
                self.tp_hint(ui, "Drag inside the red frame to move the camera, a corner to zoom, the top dot to rotate (Shift snaps). Editing keys the playhead frame.", r.x, r.w, &mut y);
            }
            Tool::CloseGap => self.tp_hint(ui, "Drag across a gap in a line: an invisible line closes the zone so Paint can fill it (vector layers).", r.x, r.w, &mut y),
            Tool::EditGradient => self.tp_hint(ui, "Click an area painted with a gradient, then drag its round handles. Pick a gradient swatch in the Colour tab.", r.x, r.w, &mut y),
            Tool::Dropper => self.tp_hint(ui, "Click the drawing to pick its colour (Alt+click works in drawing tools too).", r.x, r.w, &mut y),
            Tool::Hand => self.tp_hint(ui, "Drag to move around the panel. Space+drag and the middle mouse button also pan.", r.x, r.w, &mut y),
            Tool::Zoom => self.tp_hint(ui, "Click to zoom in, Alt+click to zoom out, drag sideways for smooth zoom.", r.x, r.w, &mut y),
            Tool::RotateView => self.tp_hint(ui, "Drag to rotate the view like a sheet of paper (Shift snaps). Double-click resets.", r.x, r.w, &mut y),
        }
        y + 4.0
    }

    pub fn tool_tab(&mut self, ui: &mut Ui, r: Rect) {
        ui.drawn.insert("tool_props");
        let sid = hid("tool_tab_scroll");
        let mut scroll = *ui.scroll.get(&sid).unwrap_or(&0.0);
        if ui.over(r) && ui.inp.wheel.y != 0.0 && ui.focus == 0 {
            scroll -= ui.inp.wheel.y * 40.0;
        }
        ui.clip(Some(Rect::new(r.x - 4.0, r.y - 4.0, r.w + 8.0, r.h + 8.0)));
        let mut y = self.tool_options(ui, r, r.y - scroll);
        // lists inside the tool options clip themselves; clip to this view again
        ui.clip(Some(Rect::new(r.x - 4.0, r.y - 4.0, r.w + 8.0, r.h + 8.0)));
        y += 8.0;
        ui.clip(None);
        let content = y + scroll - r.y;
        scroll = scroll.clamp(0.0, (content - r.h).max(0.0));
        ui.scroll.insert(sid, scroll);
    }
}
