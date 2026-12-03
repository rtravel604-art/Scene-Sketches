//! Paint tool properties (shared by the tool options bar and the Tool Properties view),
//! the Paint tool's pop-up menu and the Colour Picker window.

use crate::app::*;
use crate::commands::Cmd;
use crate::model::*;
use crate::ui::*;
use macroquad::prelude::*;

pub fn hsv_to_rgb(h: f32, s: f32, v: f32) -> [u8; 3] {
    let h = (h.rem_euclid(1.0)) * 6.0;
    let i = h.floor();
    let f = h - i;
    let (p, q, t) = (v * (1.0 - s), v * (1.0 - s * f), v * (1.0 - s * (1.0 - f)));
    let (r, g, b) = match i as i32 {
        0 => (v, t, p),
        1 => (q, v, p),
        2 => (p, v, t),
        3 => (p, q, v),
        4 => (t, p, v),
        _ => (v, p, q),
    };
    [(r * 255.0).round() as u8, (g * 255.0).round() as u8, (b * 255.0).round() as u8]
}

pub fn rgb_to_hsv(c: [u8; 3]) -> (f32, f32, f32) {
    let (r, g, b) = (c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let h = if d < 1e-6 {
        0.0
    } else if max == r {
        ((g - b) / d).rem_euclid(6.0) / 6.0
    } else if max == g {
        ((b - r) / d + 2.0) / 6.0
    } else {
        ((r - g) / d + 4.0) / 6.0
    };
    let s = if max <= 0.0 { 0.0 } else { d / max };
    (h, s, max)
}

impl App {
    /// Selection Mode, Paint Mode, Close Gap and Tolerance. Wraps into rows inside `r`. Returns the bottom y.
    pub fn paint_options(&mut self, ui: &mut Ui, r: Rect, key: &str, long: bool) -> f32 {
        let fh = 20.0;
        let row_h = 26.0;
        let mut x = r.x;
        let mut y = r.y;
        // place an item of width w, wrapping to the next row when needed
        let mut place = |w: f32, x: &mut f32, y: &mut f32| -> Rect {
            if *x + w > r.x + r.w && *x > r.x {
                *x = r.x;
                *y += row_h;
            }
            let rr = Rect::new(*x, *y, w, fh);
            *x += w + 3.0;
            rr
        };
        let label = |ui: &mut Ui, text: &str, rr: Rect| ui.text(text, rr.x, rr.y + 14.5, 12.0, C_DIM);

        // Selection Mode
        let w = ui.measure("Selection Mode", 12.0) + 4.0;
        let lr = place(w, &mut x, &mut y);
        label(ui, "Selection Mode", lr);
        let rr = place(52.0, &mut x, &mut y);
        if ui.button(&format!("{key}_paint_lasso"), rr, "Lasso", !self.props.paint_marquee) {
            self.props.paint_marquee = false;
        }
        let rr = place(62.0, &mut x, &mut y);
        if ui.button(&format!("{key}_paint_marquee"), rr, "Marquee", self.props.paint_marquee) {
            self.props.paint_marquee = true;
        }
        x += 8.0;
        // Paint Mode: the three tools
        let w = ui.measure("Paint Mode", 12.0) + 4.0;
        let lr = place(w, &mut x, &mut y);
        label(ui, "Paint Mode", lr);
        let mut set = None;
        for (t, n) in [(Tool::Paint, "Paint"), (Tool::PaintUnpainted, "Paint Unpainted"), (Tool::Unpaint, "Unpaint")] {
            let rr = place(ui.measure(n, 12.0) + 16.0, &mut x, &mut y);
            if ui.button(&format!("{key}_mode_{n}"), rr, n, self.tool == t) {
                set = Some(t);
            }
        }
        x += 8.0;
        // Close Gap: 0..10 px, with presets
        let w = ui.measure("Close Gap", 12.0) + 4.0;
        let lr = place(w, &mut x, &mut y);
        label(ui, "Close Gap", lr);
        let rr = place(48.0, &mut x, &mut y);
        let mut g = self.props.gap;
        if ui.number(&format!("{key}_gap_num"), rr, &mut g, 0.0, 10.0, 1.0, 0) {
            self.props.gap = g.round().clamp(0.0, 10.0);
        }
        let presets: [(f32, &str, &str); 4] = [(0.0, "None", "No Close Gap"), (2.0, "Small", "Close Small Gap"), (4.0, "Medium", "Close Medium Gap"), (8.0, "Large", "Close Large Gap")];
        for (v, short, full) in presets {
            let text = if long { full } else { short };
            let rr = place(ui.measure(text, 12.0) + 14.0, &mut x, &mut y);
            if ui.button(&format!("{key}_gap_{short}"), rr, text, self.props.gap == v) {
                self.props.gap = v;
            }
        }
        x += 8.0;
        let w = ui.measure("Tolerance", 12.0) + 4.0;
        let lr = place(w, &mut x, &mut y);
        label(ui, "Tolerance", lr);
        let rr = place(52.0, &mut x, &mut y);
        let mut v = self.props.tolerance;
        if ui.number(&format!("{key}_tol"), rr, &mut v, 0.0, 255.0, 4.0, 0) {
            self.props.tolerance = v;
        }
        if self.active_kind() == LayerKind::Bitmap {
            x += 8.0;
            let rr = place(150.0, &mut x, &mut y);
            let mut v = self.props.sample_all;
            if ui.checkbox(&format!("{key}_sample"), rr, "Use all layers' lines", &mut v) {
                self.props.sample_all = v;
            }
        }
        if let Some(t) = set {
            self.set_tool(t);
        }
        y + row_h
    }

    /// Right-click on a Paint-family button: the Paint tools and Close Gap.
    pub fn paint_popup(&mut self, pos: Vec2) {
        self.ctx_menu = Some((
            pos,
            vec![
                ("Paint   (Alt+I)".into(), Cmd::SetTool(Tool::Paint)),
                ("Paint Unpainted".into(), Cmd::SetTool(Tool::PaintUnpainted)),
                ("Unpaint".into(), Cmd::SetTool(Tool::Unpaint)),
                ("Close Gap".into(), Cmd::SetTool(Tool::CloseGap)),
            ],
        ));
    }

    pub fn open_picker(&mut self) {
        let c = if self.edit_c2 { self.color2 } else { self.color };
        let (h, s, v) = rgb_to_hsv(c);
        self.picker = Some((h, s, v, c));
    }

    /// Colour Picker window: saturation/value square, hue bar, old and new colour.
    pub fn picker_overlay(&mut self, ui: &mut Ui) {
        let Some((mut h, mut s, mut v, old)) = self.picker else { return };
        let (sw, sh) = (screen_width(), screen_height());
        ui.overlay.push(Rect::new(0.0, 0.0, sw, sh));
        draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.0, 0.0, 0.0, 0.35));
        let win = Rect::new((sw - 380.0) / 2.0, (sh - 330.0) / 2.0, 380.0, 330.0);
        draw_rectangle(win.x, win.y, win.w, win.h, C_PANEL);
        draw_rectangle_lines(win.x, win.y, win.w, win.h, 1.0, C_BORDER);
        ui.text_bold("Colour Picker", win.x + 14.0, win.y + 24.0, 14.0, WHITE);
        let sq = Rect::new(win.x + 14.0, win.y + 38.0, 220.0, 220.0);
        let hb = Rect::new(sq.x + sq.w + 12.0, sq.y, 22.0, sq.h);
        // saturation/value square as a texture, rebuilt when the hue changes
        let need = self.picker_tex.as_ref().map(|(ph, _)| (*ph - h).abs() > 1e-4).unwrap_or(true);
        if need {
            let n = 64usize;
            let mut px = vec![0u8; n * n * 4];
            for yy in 0..n {
                for xx in 0..n {
                    let c = hsv_to_rgb(h, xx as f32 / (n - 1) as f32, 1.0 - yy as f32 / (n - 1) as f32);
                    let i = (yy * n + xx) * 4;
                    px[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
                }
            }
            let t = Texture2D::from_rgba8(n as u16, n as u16, &px);
            t.set_filter(FilterMode::Linear);
            self.picker_tex = Some((h, t));
        }
        if let Some((_, t)) = &self.picker_tex {
            draw_texture_ex(t, sq.x, sq.y, WHITE, DrawTextureParams { dest_size: Some(vec2(sq.w, sq.h)), ..Default::default() });
        }
        draw_rectangle_lines(sq.x, sq.y, sq.w, sq.h, 1.0, C_BORDER);
        for i in 0..48 {
            let c = hsv_to_rgb(i as f32 / 47.0, 1.0, 1.0);
            draw_rectangle(hb.x, hb.y + hb.h * i as f32 / 48.0, hb.w, hb.h / 48.0 + 1.0, Color::from_rgba(c[0], c[1], c[2], 255));
        }
        draw_rectangle_lines(hb.x, hb.y, hb.w, hb.h, 1.0, C_BORDER);
        ui.rects.insert("picker_sv".into(), sq);
        ui.rects.insert("picker_hue".into(), hb);
        let m = ui.inp.mouse;
        let sid = hid("picker_sv");
        let hid_ = hid("picker_hue");
        if ui.clicked(sid, sq) {}
        if ui.clicked(hid_, hb) {}
        if ui.active == sid && (ui.inp.down[0] || ui.inp.released[0]) {
            s = ((m.x - sq.x) / sq.w).clamp(0.0, 1.0);
            v = 1.0 - ((m.y - sq.y) / sq.h).clamp(0.0, 1.0);
        }
        if ui.active == hid_ && (ui.inp.down[0] || ui.inp.released[0]) {
            h = ((m.y - hb.y) / hb.h).clamp(0.0, 0.999);
        }
        // markers
        draw_circle_lines(sq.x + s * sq.w, sq.y + (1.0 - v) * sq.h, 5.0, 1.5, if v > 0.5 { BLACK } else { WHITE });
        draw_rectangle_lines(hb.x - 2.0, hb.y + h * hb.h - 2.0, hb.w + 4.0, 4.0, 1.5, WHITE);
        let new = hsv_to_rgb(h, s, v);
        // old / new swatches
        let px = hb.x + hb.w + 12.0;
        ui.text("New", px, sq.y + 12.0, 11.0, C_DIM);
        draw_rectangle(px, sq.y + 16.0, 72.0, 40.0, Color::from_rgba(new[0], new[1], new[2], 255));
        ui.text("Old", px, sq.y + 72.0, 11.0, C_DIM);
        draw_rectangle(px, sq.y + 76.0, 72.0, 40.0, Color::from_rgba(old[0], old[1], old[2], 255));
        ui.text(&format!("#{:02X}{:02X}{:02X}", new[0], new[1], new[2]), px, sq.y + 136.0, 12.0, C_TEXT);
        ui.text(&format!("H {:.0}  S {:.0}  V {:.0}", h * 360.0, s * 100.0, v * 100.0), win.x + 14.0, win.y + win.h - 46.0, 12.0, C_DIM);
        let mut close = false;
        let mut apply = false;
        if ui.button("picker_ok", Rect::new(win.x + win.w - 184.0, win.y + win.h - 34.0, 80.0, 24.0), "OK", true) || ui.inp.key(KeyCode::Enter) {
            apply = true;
            close = true;
        }
        if ui.button("picker_cancel", Rect::new(win.x + win.w - 96.0, win.y + win.h - 34.0, 80.0, 24.0), "Cancel", false) || ui.inp.key(KeyCode::Escape) {
            close = true;
        }
        if apply {
            if self.edit_c2 {
                self.color2 = new;
            } else {
                self.color = new;
            }
        }
        self.picker = if close { None } else { Some((h, s, v, old)) };
        ui.inp.pressed[0] = false;
    }
}
