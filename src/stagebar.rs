//! The Stage view's bottom bar, as in the person's picture: Thumbnail mode, Grid, Action Safe
//! Area, Title Safe Area, 4:3 Safe Area, 4:3 Area, Camera Mask, Proportion Grid, Show Alignment
//! Guides, Show Overlays, Camera Label, Complete Camera Path, Reset View, Reset Rotation, Look at
//! Selected, Point of View Mode, zoom, current layer, selected tool and the colour picker -
//! and the guides they draw over the stage.

use crate::app::*;
use crate::raster::Affine;
use crate::ui::*;
use macroquad::prelude::*;

#[derive(Clone, Debug)]
pub struct StageOpts {
    pub grid: bool,
    pub title_safe: bool,
    pub safe43: bool,
    pub area43: bool,
    pub cam_mask: bool,
    pub prop_grid: bool,
    pub cam_label: bool,
    pub cam_path: bool,
}

impl Default for StageOpts {
    fn default() -> Self {
        StageOpts { grid: false, title_safe: true, safe43: false, area43: false, cam_mask: false, prop_grid: false, cam_label: false, cam_path: false }
    }
}

fn dashed(a: Vec2, b: Vec2, col: Color, th: f32) {
    let len = a.distance(b);
    let n = (len / 6.0).floor() as i32;
    for i in (0..n).step_by(2) {
        let t0 = i as f32 / n as f32;
        let t1 = ((i + 1) as f32 / n as f32).min(1.0);
        let p0 = a.lerp(b, t0);
        let p1 = a.lerp(b, t1);
        draw_line(p0.x, p0.y, p1.x, p1.y, th, col);
    }
}

impl App {
    /// A rectangle of the drawing (canvas units) as screen corners.
    fn canvas_rect(&self, x: f32, y: f32, w: f32, h: f32) -> [Vec2; 4] {
        self.corners_of(&Affine::translate(x, y), w, h)
    }

    /// Guides over the drawing (safe areas, 4:3, grids).
    pub fn stage_guides(&self) {
        let (w, h) = (self.proj.width as f32, self.proj.height as f32);
        let line = |a: Vec2, b: Vec2, col: Color| draw_line(a.x, a.y, b.x, b.y, 1.0, col);
        let rect_dashed = |c: [Vec2; 4], col: Color| {
            for i in 0..4 {
                dashed(c[i], c[(i + 1) % 4], col, 1.0);
            }
        };
        let o = &self.stage_opts;
        if o.grid {
            // a field grid: 12 fields across, square cells
            let step = w / 24.0;
            let col = Color::new(0.45, 0.6, 0.85, 0.35);
            let mut x = 0.0;
            while x <= w + 0.1 {
                line(self.view.to_screen(vec2(x, 0.0)), self.view.to_screen(vec2(x, h)), col);
                x += step;
            }
            let mut y = h / 2.0 % step;
            while y <= h + 0.1 {
                line(self.view.to_screen(vec2(0.0, y)), self.view.to_screen(vec2(w, y)), col);
                y += step;
            }
        }
        if o.prop_grid {
            // thirds
            let col = Color::new(0.85, 0.45, 0.2, 0.6);
            for k in 1..3 {
                let x = w * k as f32 / 3.0;
                let y = h * k as f32 / 3.0;
                line(self.view.to_screen(vec2(x, 0.0)), self.view.to_screen(vec2(x, h)), col);
                line(self.view.to_screen(vec2(0.0, y)), self.view.to_screen(vec2(w, y)), col);
            }
        }
        let grey = Color::new(0.35, 0.35, 0.35, 0.8);
        if self.safe_area {
            rect_dashed(self.canvas_rect(w * 0.05, h * 0.05, w * 0.9, h * 0.9), grey);
        }
        if o.title_safe {
            rect_dashed(self.canvas_rect(w * 0.1, h * 0.1, w * 0.8, h * 0.8), grey);
        }
        let w43 = (h * 4.0 / 3.0).min(w);
        let x43 = (w - w43) / 2.0;
        if o.area43 {
            let col = Color::new(0.2, 0.5, 0.2, 0.8);
            let c = self.canvas_rect(x43, 0.0, w43, h);
            for i in 0..4 {
                line(c[i], c[(i + 1) % 4], col);
            }
        }
        if o.safe43 {
            rect_dashed(self.canvas_rect(x43 + w43 * 0.05, h * 0.05, w43 * 0.9, h * 0.9), Color::new(0.2, 0.5, 0.2, 0.8));
        }
    }

    /// Camera Mask (darkens what the camera doesn't see) and Complete Camera Path.
    pub fn stage_camera_extras(&mut self, area: Rect) {
        if self.stage_opts.cam_mask {
            let c = self.cam_corners(&self.current_camera());
            let a = [vec2(area.x, area.y), vec2(area.x + area.w, area.y), vec2(area.x + area.w, area.y + area.h), vec2(area.x, area.y + area.h)];
            let dark = Color::new(0.0, 0.0, 0.0, 0.55);
            for i in 0..4 {
                let j = (i + 1) % 4;
                draw_triangle(a[i], a[j], c[j], dark);
                draw_triangle(a[i], c[j], c[i], dark);
            }
        }
        if self.stage_opts.cam_path {
            let (w, h) = (self.proj.width, self.proj.height);
            let p = self.panel().clone();
            let pts: Vec<Vec2> = (0..p.duration.max(1)).map(|f| {
                let k = p.camera_at(f as f32, w, h);
                self.view.to_screen(vec2(k.x, k.y))
            }).collect();
            let col = Color::new(0.95, 0.75, 0.2, 0.9);
            for k in 1..pts.len() {
                draw_line(pts[k - 1].x, pts[k - 1].y, pts[k].x, pts[k].y, 1.5, col);
            }
            for k in &p.camera_keys {
                let s = self.view.to_screen(vec2(k.x, k.y));
                draw_circle(s.x, s.y, 4.0, col);
            }
            if let Some(f) = pts.first() {
                draw_circle_lines(f.x, f.y, 6.0, 1.5, col);
            }
        }
    }

    /// Look at Selected: centre the view on the selection (or on the layer's drawing).
    pub fn look_at_selected(&mut self) {
        let (w, h) = (self.proj.width, self.proj.height);
        let target = if let Some(f) = &self.floating {
            let (x, y) = f.m.apply(f.w as f32 / 2.0, f.h as f32 / 2.0);
            Some(vec2(x, y))
        } else {
            self.panel().layer(self.layer).and_then(|l| l.pixels.clone()).and_then(|px| {
                let b = crate::raster::content_bounds(&px, w, h);
                (!b.is_empty()).then(|| vec2((b.x0 + b.x1) as f32 / 2.0, (b.y0 + b.y1) as f32 / 2.0))
            })
        };
        match target {
            Some(t) => {
                self.view.pan = t;
                self.say("Looking at the selection");
            }
            None => self.say("Nothing selected or drawn on this layer to look at"),
        }
    }

    /// The Stage view's bottom bar.
    pub fn stage_bar(&mut self, ui: &mut Ui, r: Rect) {
        draw_rectangle(r.x, r.y, r.w, r.h, C_BAR);
        draw_line(r.x, r.y, r.x + r.w, r.y, 1.0, C_BORDER);
        let mut x = r.x + 4.0;
        let b = |x: f32| Rect::new(x, r.y + 1.0, 20.0, 20.0);
        let mut cmd: Option<crate::commands::Cmd> = None;
        macro_rules! toggle {
            ($key:expr, $icon:expr, $tip:expr, $field:expr) => {{
                if ui.icon_button($key, b(x), $icon, $tip, $field) {
                    $field = !$field;
                }
                x += 21.0;
            }};
        }
        if ui.icon_button("st_thumb", b(x), Icon::ThumbMode, "Thumbnail mode: all panels as thumbnails (F4)", self.grid_view) {
            cmd = Some(crate::commands::Cmd::ToggleGrid);
        }
        x += 21.0;
        toggle!("st_grid", Icon::FieldGrid, "Grid", self.stage_opts.grid);
        toggle!("st_safe", Icon::ActionSafe, "Action Safe Area (90%)", self.safe_area);
        toggle!("st_title", Icon::TitleSafe, "Title Safe Area (80%)", self.stage_opts.title_safe);
        toggle!("st_safe43", Icon::Safe43, "4:3 Safe Area", self.stage_opts.safe43);
        toggle!("st_area43", Icon::Area43, "4:3 Area", self.stage_opts.area43);
        toggle!("st_mask", Icon::CamMask, "Camera Mask: darken what the camera doesn't see", self.stage_opts.cam_mask);
        toggle!("st_prop", Icon::PropGrid, "Proportion Grid (thirds)", self.stage_opts.prop_grid);
        for (key, icon, tip) in [("st_guides", Icon::Guides, "Show Alignment Guides - not available yet"), ("st_overlays", Icon::Overlays, "Show Overlays - not available yet")] {
            ui.icon_button_col(key, b(x), icon, tip, false, C_DISABLED);
            x += 21.0;
        }
        toggle!("st_camlabel", Icon::CamLabel, "Camera Label: name and frame on the camera frame", self.stage_opts.cam_label);
        toggle!("st_campath", Icon::CamPath, "Complete Camera Path of this panel", self.stage_opts.cam_path);
        if ui.icon_button("st_resetview", b(x), Icon::ResetView, "Reset View: fit the panel, no rotation", false) {
            self.view.rot = 0.0;
            self.fit_pending = true;
        }
        x += 21.0;
        if ui.icon_button("st_resetrot", b(x), Icon::ResetRot, "Reset Rotation", false) {
            self.view.rot = 0.0;
        }
        x += 21.0;
        if ui.icon_button("st_look", b(x), Icon::LookAt, "Look at Selected", false) {
            self.look_at_selected();
        }
        x += 21.0;
        ui.icon_button_col("st_pov", b(x), Icon::Pov, "Point of View Mode (3D) - not available yet", false, C_DISABLED);
        x += 25.0;
        if ui.icon_button("st_light", b(x), Icon::LightTable, "Light Table: show the other layers washed out (Shift+L)", self.light_table) {
            cmd = Some(crate::commands::Cmd::ToggleLightTable);
        }
        x += 21.0;
        if ui.icon_button("st_onion", b(x), Icon::Onion, "Onion skin: see the panels before (red) and after (green)", self.onion) {
            cmd = Some(crate::commands::Cmd::ToggleOnion);
        }
        x += 25.0;
        // Zoom Factor Selector
        let mut z = self.view.zoom * 100.0;
        if ui.number("st_zoom", Rect::new(x, r.y + 2.0, 54.0, 18.0), &mut z, 5.0, 1600.0, 5.0, 0) {
            let c = self.view.center;
            let f = (z / 100.0) / self.view.zoom;
            self.zoom_by(f, c);
        }
        ui.text("%", x + 56.0, r.y + 15.0, 12.0, C_DIM);
        x += 68.0;
        if self.prefs.on(crate::prefs::Pref::ZoomSlider) {
            let mut lz = self.view.zoom.ln();
            if ui.slider("st_zoom_slider", Rect::new(x, r.y + 2.0, 100.0, 18.0), &mut lz, (0.05f32).ln(), (16.0f32).ln()) {
                let c = self.view.center;
                let f = lz.exp() / self.view.zoom;
                self.zoom_by(f, c);
            }
            x += 108.0;
        }
        // current layer, selected tool, messages, colour picker
        let sw_r = Rect::new(r.x + r.w - 26.0, r.y + 3.0, 22.0, 16.0);
        let lname = self.panel().layer(self.layer).map(|l| l.name.clone()).unwrap_or_default();
        let mid = format!("{}   {}", lname, self.tool.name());
        let mid = ui.fit(&mid, 12.0, (sw_r.x - x - 20.0).max(20.0));
        ui.text(&mid, x + 10.0, r.y + 15.0, 12.0, C_TEXT);
        let mid_end = x + 10.0 + ui.measure(&mid, 12.0);
        let mut right = String::new();
        if ui.inp.pen {
            right = format!("Pen pressure {:.0}%", ui.inp.pressure * 100.0);
        }
        if get_time() - self.status.1 < 4.0 && !self.status.0.is_empty() {
            right = self.status.0.clone();
        }
        if !right.is_empty() {
            let max_w = (sw_r.x - mid_end - 16.0).max(40.0);
            let t = ui.fit(&right, 12.0, max_w);
            let tw = ui.measure(&t, 12.0);
            ui.text(&t, sw_r.x - tw - 8.0, r.y + 15.0, 12.0, C_YELLOW);
        }
        let c = self.color;
        draw_rectangle(sw_r.x, sw_r.y, sw_r.w, sw_r.h, Color::from_rgba(c[0], c[1], c[2], 255));
        draw_rectangle_lines(sw_r.x, sw_r.y, sw_r.w, sw_r.h, 1.0, C_TEXT);
        ui.rects.insert("st_colour".into(), sw_r);
        ui.tip(hid("st_colour"), "Colour picker: the current colour (click for the Colour view)");
        if ui.clicked(hid("st_colour"), sw_r) {
            cmd = Some(crate::commands::Cmd::ShowView(crate::docking::View::Colour));
        }
        if let Some(c) = cmd {
            self.run(c);
        }
    }
}
