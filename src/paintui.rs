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

fn paint_group(ui: &mut Ui, r: Rect, y0: f32, y1: f32, title: &str) {
    draw_rectangle_lines(r.x, y0 + 7.0, r.w, y1 - y0 - 7.0, 1.0, Color::new(0.38, 0.38, 0.38, 1.0));
    let tw = ui.measure(title, 12.0);
    draw_rectangle(r.x + 6.0, y0, tw + 8.0, 14.0, C_PANEL);
    ui.text(title, r.x + 10.0, y0 + 11.0, 12.0, C_DIM);
}

fn draw_paint_glyph(kind: &str, r: Rect, c: Color) {
    let ox = r.x + (r.w - 16.0) / 2.0;
    let oy = r.y + (r.h - 16.0) / 2.0;
    match kind {
        "lasso" => {
            draw_ellipse_lines(ox + 8.0, oy + 7.5, 6.0, 4.5, 0.0, 1.3, Color::new(0.95, 0.72, 0.3, 1.0));
            draw_circle(ox + 12.0, oy + 12.0, 1.8, c);
        }
        "marquee" => {
            for (a, b) in [((2.0, 3.0), (14.0, 3.0)), ((14.0, 3.0), (14.0, 13.0)), ((14.0, 13.0), (2.0, 13.0)), ((2.0, 13.0), (2.0, 3.0))] {
                draw_line(ox + a.0, oy + a.1, ox + b.0, oy + b.1, 1.2, c);
            }
        }
        "sample_all" => {
            for dy in [2.0, 6.0, 10.0] {
                draw_rectangle(ox + 2.0, oy + dy, 8.0, 2.5, c);
            }
            draw_line(ox + 12.5, oy + 3.0, ox + 12.5, oy + 13.0, 1.5, C_ACCENT_HI);
            draw_triangle(vec2(ox + 10.0, oy + 11.0), vec2(ox + 15.0, oy + 11.0), vec2(ox + 12.5, oy + 14.5), C_ACCENT_HI);
        }
        "close_gap" => {
            draw_circle_lines(ox + 8.0, oy + 8.0, 5.5, 1.3, c);
            draw_rectangle(ox + 6.0, oy + 1.0, 4.0, 3.0, C_PANEL);
        }
        "aa" => {
            for i in 0..4 {
                let s = 3.0;
                draw_rectangle(ox + 2.0 + i as f32 * s, oy + 11.0 - i as f32 * s, s + 0.5, s + 0.5, C_ACCENT_HI);
            }
            draw_rectangle(ox + 5.0, oy + 11.0, 9.0, 3.5, Color::new(0.25, 0.5, 0.85, 0.65));
        }
        _ => {}
    }
}

impl App {
    /// Paint Tool Options and Bitmap Options (attachments/picture-73..77). Returns the bottom y.
    pub fn paint_options(&mut self, ui: &mut Ui, r: Rect, key: &str, long: bool) -> f32 {
        if !long {
            // compact single-row strip fallback
            let fh = 20.0;
            let row_h = 26.0;
            let mut x = r.x;
            let mut y = r.y;
            let place = |w: f32, x: &mut f32, y: &mut f32| -> Rect {
                if *x + w > r.x + r.w && *x > r.x {
                    *x = r.x;
                    *y += row_h;
                }
                let rr = Rect::new(*x, *y, w, fh);
                *x += w + 3.0;
                rr
            };
            if ui.button(&format!("{key}_paint_lasso"), place(52.0, &mut x, &mut y), "Lasso", !self.props.paint_marquee) {
                self.props.paint_marquee = false;
            }
            if ui.button(&format!("{key}_paint_marquee"), place(62.0, &mut x, &mut y), "Marquee", self.props.paint_marquee) {
                self.props.paint_marquee = true;
            }
            let mut g = self.props.gap;
            if ui.number(&format!("{key}_gap_num"), place(48.0, &mut x, &mut y), &mut g, 0.0, 10.0, 1.0, 0) {
                self.props.gap = g.round().clamp(0.0, 10.0);
            }
            return y + row_h;
        }

        ui.drawn.insert("paint_props");
        let x0 = r.x + 10.0;
        let iw = (r.w - 20.0).max(160.0);
        let mut y = r.y;

        // ---------------- Paint Tool Options (picture-73, picture-74)
        let gy = y;
        y += 18.0;
        // Row 1: Selection Mode (Lasso / Marquee) | Paint Mode (Paint / Paint Unpainted / Unpaint)
        let mut x = x0;
        for (k, lbl, g, active) in [("paint_lasso", "Lasso", "lasso", !self.props.paint_marquee), ("paint_marquee", "Marquee", "marquee", self.props.paint_marquee)] {
            let bw = ui.measure(lbl, 11.0) + 28.0;
            let br = Rect::new(x, y, bw, 22.0);
            if ui.button(&format!("{key}_{k}"), br, "", active) {
                self.props.paint_marquee = k == "paint_marquee";
            }
            draw_paint_glyph(g, Rect::new(br.x + 3.0, br.y + 3.0, 16.0, 16.0), if active { WHITE } else { C_TEXT });
            ui.text(lbl, br.x + 22.0, br.y + 15.0, 11.0, if active { WHITE } else { C_TEXT });
            ui.tip(hid(&format!("{key}_{k}")), "Selection Mode: Lasso or Marquee (hold Alt for the other mode; Shift+Alt deselects)");
            x += bw + 3.0;
        }
        y += 26.0;
        let mut x = x0;
        let mut set = None;
        for (t, n) in [(Tool::Paint, "Paint"), (Tool::PaintUnpainted, "Paint Unpainted"), (Tool::Unpaint, "Unpaint")] {
            let bw = ui.measure(n, 12.0) + 14.0;
            if ui.button(&format!("{key}_mode_{n}"), Rect::new(x, y, bw, 22.0), n, self.tool == t) {
                set = Some(t);
            }
            x += bw + 3.0;
        }
        y += 26.0;
        // Row 2: Apply to All Visible Layers
        let sample_r = Rect::new(x0, y, iw.min(210.0), 22.0);
        let mut sa = self.props.sample_all;
        if ui.button(&format!("{key}_sample"), sample_r, "", sa) {
            sa = !sa;
            self.props.sample_all = sa;
        }
        draw_paint_glyph("sample_all", Rect::new(sample_r.x + 4.0, sample_r.y + 3.0, 16.0, 16.0), if sa { WHITE } else { C_TEXT });
        ui.text("Apply to All Visible Layers", sample_r.x + 24.0, sample_r.y + 15.0, 11.0, if sa { WHITE } else { C_TEXT });
        ui.tip(hid(&format!("{key}_sample")), "Use lines from all visible layers when filling on a bitmap layer");
        y += 28.0;
        draw_line(x0, y, r.x + r.w - 10.0, y, 1.0, C_BORDER);
        y += 8.0;
        // Row 3: Close Gap (0..10) + presets
        draw_paint_glyph("close_gap", Rect::new(x0, y + 2.0, 18.0, 18.0), C_TEXT);
        let mut g = self.props.gap;
        if ui.number(&format!("{key}_gap_num"), Rect::new(x0 + 22.0, y, 54.0, 20.0), &mut g, 0.0, 10.0, 1.0, 0) {
            self.props.gap = g.round().clamp(0.0, 10.0);
        }
        ui.tip(hid(&format!("{key}_gap_num")), "Close Gap (0-10 px): automatically closes small gaps in outlines");
        let mut px = x0 + 82.0;
        for (v, name, tip) in [
            (0.0f32, "None", "No Close Gap (0 px)"),
            (2.0, "Small", "Close Small Gap (2 px)"),
            (4.0, "Medium", "Close Medium Gap (4 px)"),
            (8.0, "Large", "Close Large Gap (8 px)"),
        ] {
            let bw = ui.measure(name, 11.0) + 12.0;
            if px + bw > r.x + r.w - 10.0 {
                px = x0;
                y += 24.0;
            }
            let id = format!("{key}_gap_{name}");
            if ui.button(&id, Rect::new(px, y, bw, 20.0), name, (self.props.gap - v).abs() < 0.1) {
                self.props.gap = v;
            }
            ui.tip(hid(&id), tip);
            px += bw + 3.0;
        }
        y += 28.0;
        paint_group(ui, r, gy, y, "Paint Tool Options");
        y += 8.0;

        // ---------------- Bitmap Options (picture-73, picture-75..77)
        let gy = y;
        y += 18.0;
        ui.text("Source", x0, y + 12.0, 12.0, C_DIM);
        y += 20.0;
        let lw = 112.0;
        let num_w = 54.0;
        let sl_w = (iw - lw - num_w - 6.0).max(50.0);
        let sx = x0 + lw;
        let nx = sx + sl_w + 6.0;

        // Alpha (0..255)
        ui.text("Alpha", x0, y + 14.0, 12.0, C_DIM);
        let mut av = self.props.paint_alpha as f32;
        if ui.slider(&format!("{key}_bm_alpha"), Rect::new(sx, y + 1.0, sl_w, 18.0), &mut av, 0.0, 255.0) {
            self.props.paint_alpha = av.round().clamp(0.0, 255.0) as u8;
        }
        if ui.number(&format!("{key}_bm_alpha_num"), Rect::new(nx, y, num_w, 20.0), &mut av, 0.0, 255.0, 1.0, 0) {
            self.props.paint_alpha = av.round().clamp(0.0, 255.0) as u8;
        }
        ui.tip(hid(&format!("{key}_bm_alpha")), "Alpha threshold separating transparent and opaque zones (0-255)");
        y += 25.0;

        // Colour Tolerance (0..255)
        ui.text("Colour Tolerance", x0, y + 14.0, 12.0, C_DIM);
        let mut tv = self.props.paint_tol as f32;
        if ui.slider(&format!("{key}_bm_tol"), Rect::new(sx, y + 1.0, sl_w, 18.0), &mut tv, 0.0, 255.0) {
            self.props.paint_tol = tv.round().clamp(0.0, 255.0) as u8;
        }
        if ui.number(&format!("{key}_bm_tol_num"), Rect::new(nx, y, num_w, 20.0), &mut tv, 0.0, 255.0, 1.0, 0) {
            self.props.paint_tol = tv.round().clamp(0.0, 255.0) as u8;
        }
        ui.tip(hid(&format!("{key}_bm_tol")), "Colour Tolerance: how much colour variation the Paint tool fills over (0-255)");
        y += 25.0;

        // Maximum Overlap (0..50 px)
        ui.text("Maximum Overlap", x0, y + 14.0, 12.0, C_DIM);
        let mut ov = self.props.paint_overlap as f32;
        if ui.slider(&format!("{key}_bm_overlap"), Rect::new(sx, y + 1.0, sl_w, 18.0), &mut ov, 0.0, 50.0) {
            self.props.paint_overlap = ov.round().clamp(0.0, 50.0) as u8;
        }
        if ui.number(&format!("{key}_bm_overlap_num"), Rect::new(nx, y, num_w, 20.0), &mut ov, 0.0, 50.0, 1.0, 0) {
            self.props.paint_overlap = ov.round().clamp(0.0, 50.0) as u8;
        }
        ui.tip(hid(&format!("{key}_bm_overlap")), "Maximum Overlap: pixels beyond the fillable zone to paint behind outlines");
        y += 27.0;

        // Antialiasing toggle button
        let aa = self.props.paint_aa;
        let aa_r = Rect::new(x0, y, 28.0, 24.0);
        if ui.button(&format!("{key}_bm_aa"), aa_r, "", aa) {
            self.props.paint_aa = !aa;
        }
        draw_paint_glyph("aa", Rect::new(aa_r.x + 6.0, aa_r.y + 4.0, 16.0, 16.0), if aa { WHITE } else { C_TEXT });
        ui.text("Antialiasing", aa_r.x + 34.0, aa_r.y + 16.0, 12.0, C_DIM);
        ui.tip(hid(&format!("{key}_bm_aa")), "Antialiasing: smooths fill edges when not filling up to existing antialiased outlines");
        y += 30.0;
        if self.active_kind() != LayerKind::Bitmap {
            ui.text("Applies when painting on a bitmap layer.", x0, y + 10.0, 11.0, C_DIM);
            y += 18.0;
        }
        paint_group(ui, r, gy, y, "Bitmap Options");
        y += 8.0;

        if let Some(t) = set {
            self.set_tool(t);
        }
        y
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
