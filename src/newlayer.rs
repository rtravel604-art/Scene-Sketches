//! New Layer window: a vector layer (points and curves, every stroke its own object) or a
//! bitmap layer (a grid of pixels, strokes merge into one canvas) with its pixel density.

use crate::app::*;
use crate::commands::Cmd;
use crate::hires::{size_at, DENSITIES};
use crate::model::*;
use crate::ui::*;
use macroquad::prelude::*;

pub const VECTOR_TEXT: &str = "Points and curves that outline shapes, with the colour they're filled with. Every stroke stays its own object: select it, move or transform it even under later strokes, and reshape its curve. Stays sharp when zoomed in or scaled up.";
pub const BITMAP_TEXT: &str = "A grid of pixels, each one solid colour. Every stroke merges into one flat canvas you paint or erase on, down to the pixel; single strokes can't be picked out later. Pencil lines need a vector layer.";

pub fn density_label(d: f32) -> String {
    format!("{:.0}%", d * 100.0)
}

impl App {
    /// Short description of the selected layer's type (Tool Properties, status).
    pub fn layer_kind_note(&self) -> Option<String> {
        let l = self.panel().layer(self.layer)?;
        Some(match l.kind {
            LayerKind::Vector => "Vector layer: each stroke stays its own line you can select, move, transform and reshape; stays sharp when zoomed.".to_string(),
            LayerKind::Bitmap => format!(
                "Bitmap layer ({} density): strokes merge into the pixels; paint or erase on them (Pencil, Contour Editor, Edit Gradient/Texture and Close Gap need a vector layer). Sharp up to {} zoom.",
                density_label(l.density),
                density_label(l.density)
            ),
            _ => return None,
        })
    }

    pub fn open_new_layer(&mut self, bitmap: bool) {
        self.new_layer_dlg = Some(bitmap);
    }

    pub fn new_layer_overlay(&mut self, ui: &mut Ui) {
        let Some(bitmap) = self.new_layer_dlg else { return };
        let (sw, sh) = (screen_width(), screen_height());
        ui.overlay.push(Rect::new(0.0, 0.0, sw, sh));
        ui.drawn.insert("new_layer_dialog");
        draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.0, 0.0, 0.0, 0.4));
        let win = Rect::new(((sw - 560.0) / 2.0).round(), ((sh - 390.0) / 2.0).round(), 560.0, 390.0);
        draw_rectangle(win.x, win.y, win.w, win.h, C_PANEL);
        draw_rectangle_lines(win.x, win.y, win.w, win.h, 1.0, C_BORDER);
        draw_rectangle(win.x, win.y, win.w, 26.0, C_HEADER);
        ui.text_bold("New Layer", win.x + 10.0, win.y + 18.0, 13.0, WHITE);
        ui.text("Layer type", win.x + 14.0, win.y + 50.0, 12.0, C_DIM);
        let mut pick = bitmap;
        let cw = (win.w - 40.0) / 2.0;
        for (i, (key, title, text)) in [("nl_vector", "Vector Layer", VECTOR_TEXT), ("nl_bitmap", "Bitmap Layer", BITMAP_TEXT)].iter().enumerate() {
            let on = (i == 1) == bitmap;
            let card = Rect::new(win.x + 14.0 + i as f32 * (cw + 12.0), win.y + 60.0, cw, 146.0);
            let hov = ui.hover(hid(key), card);
            draw_rectangle(card.x, card.y, card.w, card.h, if on { Color::new(0.2, 0.33, 0.38, 1.0) } else if hov { C_HOVER } else { Color::new(0.22, 0.22, 0.22, 1.0) });
            draw_rectangle_lines(card.x, card.y, card.w, card.h, if on { 2.0 } else { 1.0 }, if on { C_ACCENT } else { C_BORDER });
            draw_circle_lines(card.x + 16.0, card.y + 17.0, 7.0, 1.3, C_TEXT);
            if on {
                draw_circle(card.x + 16.0, card.y + 17.0, 4.0, WHITE);
            }
            ui.text_bold(title, card.x + 30.0, card.y + 22.0, 13.0, WHITE);
            let badge = if i == 0 { "V" } else { "B" };
            let bx = card.x + card.w - 22.0;
            draw_rectangle(bx, card.y + 9.0, 13.0, 12.0, if i == 0 { Color::new(0.25, 0.45, 0.75, 1.0) } else { Color::new(0.6, 0.4, 0.2, 1.0) });
            ui.text(badge, bx + 3.0, card.y + 19.0, 10.0, WHITE);
            let mut ty = card.y + 34.0;
            for (a, b) in ui.wrap_lines(text, card.w - 20.0, 12.0) {
                ui.text(&text[a..b], card.x + 10.0, ty + 12.0, 12.0, C_TEXT);
                ty += 15.0;
            }
            ui.rects.insert(key.to_string(), card);
            if ui.clicked(hid(key), card) {
                pick = i == 1;
            }
        }
        // pixel density (bitmap only)
        let mut y = win.y + 222.0;
        let dim = Color::new(0.45, 0.45, 0.45, 1.0);
        ui.text("Pixel Density", win.x + 14.0, y + 15.0, 12.0, if bitmap { C_TEXT } else { dim });
        let mut x = win.x + 110.0;
        for (i, d) in DENSITIES.iter().enumerate() {
            let label = density_label(*d);
            let r = Rect::new(x, y, 60.0, 22.0);
            let key = format!("nl_density_{i}");
            if bitmap {
                if ui.button(&key, r, &label, (self.new_density - d).abs() < 0.01) {
                    self.new_density = *d;
                }
            } else {
                draw_rectangle(r.x, r.y, r.w, r.h, Color::new(0.2, 0.2, 0.2, 1.0));
                draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.0, C_BORDER);
                let tw = ui.measure(&label, 12.0);
                ui.text(&label, r.x + (r.w - tw) / 2.0, r.y + 15.0, 12.0, dim);
            }
            x += 64.0;
        }
        y += 30.0;
        let (w, h) = (self.proj.width, self.proj.height);
        let note = if bitmap {
            let (hw, hh) = size_at(w, h, self.new_density);
            format!(
                "100% is just enough to show the drawing at its normal size. Zooming in or scaling up past the density makes new pixels and looks blurry or pixelated, so choose before you start drawing. This layer: {hw} x {hh} pixels."
            )
        } else {
            "Vector layers have no pixel density: lines are redrawn at whatever zoom you look at them.".to_string()
        };
        for (a, b) in ui.wrap_lines(&note, win.w - 28.0, 12.0) {
            ui.text(&note[a..b], win.x + 14.0, y + 12.0, 12.0, C_DIM);
            y += 16.0;
        }
        if pick != bitmap {
            self.new_layer_dlg = Some(pick);
        }
        let ok = ui.button("nl_ok", Rect::new(win.x + win.w - 196.0, win.y + win.h - 38.0, 88.0, 26.0), "OK", true) || ui.inp.key(KeyCode::Enter) || ui.inp.key(KeyCode::KpEnter);
        let cancel = ui.button("nl_cancel", Rect::new(win.x + win.w - 100.0, win.y + win.h - 38.0, 88.0, 26.0), "Cancel", false) || ui.inp.key(KeyCode::Escape);
        ui.inp.pressed[0] = false;
        if ok {
            self.new_layer_dlg = None;
            self.run(if pick { Cmd::NewBitmapLayer } else { Cmd::NewLayer });
            if pick {
                self.say(format!("Bitmap layer added at {} pixel density", density_label(self.new_density)));
            }
        } else if cancel {
            self.new_layer_dlg = None;
        }
    }
}
