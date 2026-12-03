//! Dockable views. Every view (Tools, Layers, Panel, Storyboard, Tool Properties, Colour, Find,
//! Timeline, Thumbnails) lives in a dock zone around the stage (top, left, beside the stage, right,
//! bottom) or in a floating window. Drag a tab to move a view, drag zone edges to resize them.
//! The layout is saved between sessions.

use crate::app::*;
use crate::commands::Cmd;
use crate::model::timecode;
use crate::panels::{MENU_H, PROPS_H, TOOLBAR_H};
use crate::ui::*;
use macroquad::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum View {
    Tools,
    Layers,
    Panel,
    Storyboard,
    ToolProps,
    Colour,
    Find,
    Timeline,
    Thumbnails,
    /// camera seen from above (3D View workspace)
    Top,
    /// PDF layout settings (PDF View workspace)
    PdfOptions,
}

/// What fills the middle of the window.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
pub enum Center {
    #[default]
    Stage,
    Overview,
    Horizontal,
    Vertical,
    Pitch,
    PdfPreview,
}

fn yes() -> bool {
    true
}

impl View {
    pub const EXTRA: [View; 2] = [View::Top, View::PdfOptions];
    pub const ALL: [View; 9] = [View::Tools, View::Layers, View::Panel, View::Storyboard, View::ToolProps, View::Colour, View::Find, View::Timeline, View::Thumbnails];
    pub fn title(&self) -> &'static str {
        match self {
            View::Tools => "Tools",
            View::Layers => "Layers",
            View::Panel => "Panel",
            View::Storyboard => "Storyboard",
            View::ToolProps => "Tool Properties",
            View::Colour => "Colour",
            View::Find => "Find",
            View::Timeline => "Timeline",
            View::Thumbnails => "Thumbnails",
            View::Top => "Top",
            View::PdfOptions => "PDF Settings",
        }
    }
    pub fn home(&self) -> Zone {
        match self {
            View::Tools => Zone::Left,
            View::Layers => Zone::StageSide,
            View::Timeline | View::Thumbnails => Zone::Bottom,
            _ => Zone::Right,
        }
    }
    fn right_tab(&self) -> Option<RightTab> {
        Some(match self {
            View::Panel => RightTab::Panel,
            View::Storyboard => RightTab::Storyboard,
            View::ToolProps => RightTab::Tool,
            View::Colour => RightTab::Colour,
            View::Find => RightTab::Find,
            _ => return None,
        })
    }
    fn from_right_tab(t: RightTab) -> View {
        match t {
            RightTab::Panel => View::Panel,
            RightTab::Storyboard => View::Storyboard,
            RightTab::Tool => View::ToolProps,
            RightTab::Colour => View::Colour,
            RightTab::Find => View::Find,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Zone {
    Top,
    Left,
    StageSide,
    Right,
    Bottom,
}

impl Zone {
    const ALL: [Zone; 5] = [Zone::Top, Zone::Left, Zone::StageSide, Zone::Right, Zone::Bottom];
    fn default_size(&self, only_tools: bool) -> f32 {
        match self {
            Zone::Top => 34.0,
            Zone::Left => {
                if only_tools {
                    40.0
                } else {
                    300.0
                }
            }
            Zone::StageSide => 196.0,
            Zone::Right => 400.0,
            Zone::Bottom => 232.0,
        }
    }
    fn limits(&self) -> (f32, f32) {
        match self {
            Zone::Top => (30.0, 240.0),
            Zone::Left => (40.0, 600.0),
            Zone::StageSide => (120.0, 600.0),
            Zone::Right => (200.0, 800.0),
            Zone::Bottom => (100.0, 700.0),
        }
    }
    fn horizontal(&self) -> bool {
        matches!(self, Zone::Top | Zone::Bottom)
    }
}

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct ZoneState {
    pub zone: Zone,
    pub views: Vec<View>,
    pub active: usize,
    pub size: f32,
}

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct FloatWin {
    pub view: View,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl FloatWin {
    pub fn rect(&self) -> Rect {
        Rect::new(self.x, self.y, self.w, self.h)
    }
}

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Layout {
    pub zones: Vec<ZoneState>,
    pub floats: Vec<FloatWin>,
    #[serde(default)]
    pub center: Center,
    /// menu bar and toolbars shown (off in Pitch Mode)
    #[serde(default = "yes")]
    pub chrome: bool,
    /// the stage always shows what the camera sees (3D View)
    #[serde(default)]
    pub camera_view: bool,
}

impl Default for Layout {
    fn default() -> Layout {
        let z = |zone: Zone, views: Vec<View>, active: usize, size: f32| ZoneState { zone, views, active, size };
        Layout {
            zones: vec![
                z(Zone::Top, vec![], 0, 34.0),
                z(Zone::Left, vec![View::Tools], 0, 40.0),
                z(Zone::StageSide, vec![View::Layers], 0, 196.0),
                z(Zone::Right, vec![View::Panel, View::Storyboard, View::ToolProps, View::Colour, View::Find], 0, 400.0),
                z(Zone::Bottom, vec![View::Timeline, View::Thumbnails], 1, 232.0),
            ],
            floats: vec![],
            center: Center::Stage,
            chrome: true,
            camera_view: false,
        }
    }
}

impl Layout {
    fn zone(&self, z: Zone) -> &ZoneState {
        self.zones.iter().find(|s| s.zone == z).unwrap()
    }
    fn zone_mut(&mut self, z: Zone) -> &mut ZoneState {
        self.zones.iter_mut().find(|s| s.zone == z).unwrap()
    }
    pub fn zone_of(&self, v: View) -> Option<Zone> {
        self.zones.iter().find(|s| s.views.contains(&v)).map(|s| s.zone)
    }
    /// Every view appears exactly once (repairs a damaged saved layout).
    fn repair(&mut self) {
        for z in Zone::ALL {
            if !self.zones.iter().any(|s| s.zone == z) {
                self.zones.push(ZoneState { zone: z, views: vec![], active: 0, size: z.default_size(false) });
            }
        }
        let mut seen = vec![];
        for s in self.zones.iter_mut() {
            s.views.retain(|v| {
                let ok = !seen.contains(v);
                seen.push(*v);
                ok
            });
        }
        self.floats.retain(|f| {
            let ok = !seen.contains(&f.view);
            seen.push(f.view);
            ok
        });
        for s in self.zones.iter_mut() {
            s.active = s.active.min(s.views.len().saturating_sub(1));
        }
    }
    fn remove(&mut self, v: View) {
        for s in self.zones.iter_mut() {
            if let Some(i) = s.views.iter().position(|x| *x == v) {
                s.views.remove(i);
                if s.active > i || s.active >= s.views.len() {
                    s.active = s.active.saturating_sub(1);
                }
            }
        }
        self.floats.retain(|f| f.view != v);
    }
    pub fn dock(&mut self, v: View, z: Zone) {
        self.remove(v);
        let s = self.zone_mut(z);
        let was_empty = s.views.is_empty();
        s.views.push(v);
        s.active = s.views.len() - 1;
        if was_empty {
            s.size = z.default_size(v == View::Tools);
        } else if z == Zone::Left && s.size < 90.0 && v != View::Tools {
            s.size = 300.0;
        }
    }
    pub fn float(&mut self, v: View, r: Rect) {
        self.remove(v);
        self.floats.push(FloatWin { view: v, x: r.x, y: r.y, w: r.w, h: r.h });
    }
}

pub struct TabDrag {
    pub view: View,
    pub start: Vec2,
    pub moved: bool,
    /// a floating window being moved: grab offset
    pub float_grab: Option<Vec2>,
}

pub struct Docking {
    pub layout: Layout,
    pub drag: Option<TabDrag>,
    pub resize: Option<(Zone, f32, f32)>,
    pub float_resize: Option<(View, Vec2, f32, f32)>,
    pub rects: Vec<(Zone, Rect)>,
    pub stage_rect: Rect,
    pub last_right: Option<RightTab>,
    pub last_dock: Option<DockTab>,
    /// a workspace to switch to at the start of the next frame
    pub pending: Option<String>,
}

impl Default for Docking {
    fn default() -> Docking {
        Docking { layout: Layout::default(), drag: None, resize: None, float_resize: None, rects: vec![], stage_rect: Rect::new(0.0, 0.0, 0.0, 0.0), last_right: None, last_dock: None, pending: None }
    }
}

fn layout_path() -> std::path::PathBuf {
    crate::io::app_dir().join("layout.json")
}

pub fn load_layout() -> Option<Layout> {
    let s = std::fs::read_to_string(layout_path()).ok()?;
    let mut l: Layout = serde_json::from_str(&s).ok()?;
    l.repair();
    Some(l)
}

const HEADER_H: f32 = 26.0;
const GRIP: f32 = 12.0;

impl App {
    pub fn save_layout(&self) {
        if self.mode == RunMode::Normal {
            if let Ok(s) = serde_json::to_string_pretty(&self.docking.layout) {
                let _ = std::fs::write(layout_path(), s);
            }
        }
    }

    /// Bring a view to the front wherever it is docked.
    pub fn show_view(&mut self, v: View) {
        let l = &mut self.docking.layout;
        if l.zone_of(v).is_none() && !l.floats.iter().any(|f| f.view == v) && l.chrome {
            // not on screen in this workspace: open it in its usual place
            l.dock(v, v.home());
        }
        if let Some(s) = l.zones.iter_mut().find(|s| s.views.contains(&v)) {
            s.active = s.views.iter().position(|x| *x == v).unwrap();
        } else if let Some(i) = l.floats.iter().position(|f| f.view == v) {
            let f = l.floats.remove(i);
            l.floats.push(f);
        }
        if let Some(t) = v.right_tab() {
            self.right_tab = t;
            self.docking.last_right = Some(t);
        }
        if v == View::Timeline || v == View::Thumbnails {
            self.dock_tab = if v == View::Timeline { DockTab::Timeline } else { DockTab::Thumbnails };
            self.docking.last_dock = Some(self.dock_tab);
        }
    }

    pub fn reset_layout(&mut self) {
        self.docking.layout = Layout::default();
        self.flat_tools = false;
        self.save_layout();
        self.say("Workspace layout reset");
    }

    pub fn toggle_flat_tools(&mut self) {
        let l = &mut self.docking.layout;
        if l.zone_of(View::Tools) == Some(Zone::Top) {
            l.dock(View::Tools, Zone::Left);
        } else {
            l.dock(View::Tools, Zone::Top);
        }
        self.save_layout();
    }

    /// Lay out the dock zones and the stage, and draw them (base pass).
    pub fn workspace(&mut self, ui: &mut Ui) {
        let (sw, sh) = (screen_width(), screen_height());
        if let Some(n) = self.docking.pending.take() {
            self.load_workspace(&n);
        }
        // commands elsewhere may ask for a tab (e.g. "Find", "Show Timeline")
        if self.docking.last_right != Some(self.right_tab) {
            let v = View::from_right_tab(self.right_tab);
            self.show_view(v);
        }
        if self.docking.last_dock != Some(self.dock_tab) {
            let v = if self.dock_tab == DockTab::Timeline { View::Timeline } else { View::Thumbnails };
            self.show_view(v);
        }
        self.flat_tools = self.docking.layout.zone_of(View::Tools) == Some(Zone::Top);

        let size = |l: &Layout, z: Zone| -> f32 {
            let s = l.zone(z);
            if s.views.is_empty() {
                0.0
            } else {
                let (a, b) = z.limits();
                s.size.clamp(a, b)
            }
        };
        let l = &self.docking.layout;
        let bar_top = if l.chrome { MENU_H + PROPS_H + TOOLBAR_H } else { 0.0 };
        let center = l.center;
        let top_h = size(l, Zone::Top);
        let y0 = bar_top + top_h;
        let mut left_w = size(l, Zone::Left).min(sw * 0.45);
        let mut right_w = size(l, Zone::Right).min(sw * 0.45);
        let bottom_h = size(l, Zone::Bottom).min((sh - y0) * 0.65);
        let mut side_w = size(l, Zone::StageSide);
        // keep at least some room for the stage
        let spare = sw - left_w - right_w - side_w - 260.0;
        if spare < 0.0 {
            let f = ((sw - 260.0) / (left_w + right_w + side_w).max(1.0)).clamp(0.2, 1.0);
            left_w *= f;
            right_w *= f;
            side_w *= f;
        }
        let bottom_y = sh - bottom_h;
        let mut rects = vec![];
        if top_h > 0.0 {
            rects.push((Zone::Top, Rect::new(0.0, bar_top, sw, top_h)));
        }
        if left_w > 0.0 {
            rects.push((Zone::Left, Rect::new(0.0, y0, left_w, sh - y0)));
        }
        if bottom_h > 0.0 {
            rects.push((Zone::Bottom, Rect::new(left_w, bottom_y, sw - left_w, bottom_h)));
        }
        if right_w > 0.0 {
            rects.push((Zone::Right, Rect::new(sw - right_w, y0, right_w, bottom_y - y0)));
        }
        let mid = Rect::new(left_w, y0, sw - left_w - right_w, bottom_y - y0);
        if side_w > 0.0 {
            rects.push((Zone::StageSide, Rect::new(mid.x + mid.w - side_w, mid.y, side_w, mid.h)));
        }
        let stage_area = Rect::new(mid.x, mid.y, mid.w - side_w, mid.h);
        self.docking.rects = rects.clone();
        self.docking.stage_rect = stage_area;

        // resize handles on the inner edge of each zone
        for (z, r) in rects.iter() {
            let edge = match z {
                Zone::Top => Rect::new(r.x, r.y + r.h - 3.0, r.w, 6.0),
                Zone::Left => Rect::new(r.x + r.w - 3.0, r.y, 6.0, r.h),
                Zone::StageSide | Zone::Right => Rect::new(r.x - 3.0, r.y, 6.0, r.h),
                Zone::Bottom => Rect::new(r.x, r.y - 3.0, r.w, 6.0),
            };
            let key = format!("div_{:?}", z);
            ui.rects.insert(key.clone(), edge);
            let id = hid(&key);
            let cursor = if z.horizontal() { miniquad::CursorIcon::NSResize } else { miniquad::CursorIcon::EWResize };
            if ui.hover(id, edge) {
                ui.want_cursor = cursor;
            }
            if ui.clicked(id, edge) {
                let cur = if z.horizontal() { r.h } else { r.w };
                let m = if z.horizontal() { ui.inp.mouse.y } else { ui.inp.mouse.x };
                self.docking.resize = Some((*z, cur, m));
            }
        }
        if let Some((z, s0, m0)) = self.docking.resize {
            if ui.inp.down[0] {
                let m = if z.horizontal() { ui.inp.mouse.y } else { ui.inp.mouse.x };
                let d = m - m0;
                let ns = match z {
                    Zone::Top | Zone::Left => s0 + d,
                    _ => s0 - d,
                };
                let (a, b) = z.limits();
                self.docking.layout.zone_mut(z).size = ns.clamp(a, b);
                ui.want_cursor = if z.horizontal() { miniquad::CursorIcon::NSResize } else { miniquad::CursorIcon::EWResize };
            } else {
                self.docking.resize = None;
                self.save_layout();
            }
        }

        if center != Center::Stage {
            self.draw_center(ui, center, stage_area);
            for (z, r) in rects.iter() {
                self.draw_zone(ui, *z, *r);
            }
            return;
        }
        // stage with its header strip
        draw_rectangle(stage_area.x, stage_area.y, stage_area.w, 22.0, C_HEADER);
        let tab = Rect::new(stage_area.x + stage_area.w - 92.0, stage_area.y + 2.0, 84.0, 20.0);
        draw_rectangle(tab.x, tab.y, tab.w, tab.h, C_STAGE);
        ui.label_center(if self.docking.layout.camera_view { "Camera View" } else { "Stage View" }, tab, 12.0, Color::new(0.2, 0.2, 0.2, 1.0));
        if let Some(r) = self.proj.find(self.sel) {
            let sc = &self.proj.sequences[r.seq].scenes[r.scene];
            let t = format!("Scene {}   Panel {}/{}   {}", sc.name, r.panel + 1, sc.panels.len(), timecode(self.panel().duration, self.proj.fps));
            let t = ui.fit(&t, 12.0, (stage_area.w - 110.0).max(0.0));
            ui.text(&t, stage_area.x + 10.0, stage_area.y + 15.5, 12.0, C_TEXT);
        }
        self.stage_ui(ui, Rect::new(stage_area.x, stage_area.y + 22.0, stage_area.w, stage_area.h - 22.0));

        for (z, r) in rects.iter() {
            self.draw_zone(ui, *z, *r);
        }
    }

    fn draw_zone(&mut self, ui: &mut Ui, z: Zone, r: Rect) {
        let s = self.docking.layout.zone(z).clone();
        if s.views.is_empty() {
            return;
        }
        draw_rectangle(r.x, r.y, r.w, r.h, C_PANEL);
        let compact_v = !z.horizontal() && r.w < 90.0; // narrow column: grip on top
        let compact_h = z == Zone::Top && r.h < 60.0; // short row: grip on the left
        let body;
        if compact_v || compact_h {
            let grip = if compact_v { Rect::new(r.x, r.y, r.w, GRIP) } else { Rect::new(r.x, r.y, GRIP, r.h) };
            draw_rectangle(grip.x, grip.y, grip.w, grip.h, C_HEADER);
            for k in 0..3 {
                let (gx, gy) = if compact_v { (grip.x + grip.w / 2.0 - 6.0 + k as f32 * 6.0, grip.y + 6.0) } else { (grip.x + 6.0, grip.y + grip.h / 2.0 - 6.0 + k as f32 * 6.0) };
                draw_circle(gx, gy, 1.5, C_DIM);
            }
            let v = s.views[s.active.min(s.views.len() - 1)];
            let key = format!("tab_{}", v.title());
            ui.rects.insert(key.clone(), grip);
            let id = hid(&key);
            if ui.hover(id, grip) {
                ui.want_cursor = miniquad::CursorIcon::Move;
            }
            ui.tip(id, &format!("{} - drag to move this view", v.title()));
            if ui.clicked(id, grip) {
                self.docking.drag = Some(TabDrag { view: v, start: ui.inp.mouse, moved: false, float_grab: None });
            }
            body = if compact_v { Rect::new(r.x, r.y + GRIP, r.w, r.h - GRIP) } else { Rect::new(r.x + GRIP, r.y, r.w - GRIP, r.h) };
        } else {
            draw_rectangle(r.x, r.y, r.w, HEADER_H, C_HEADER);
            let mut x = r.x + 4.0;
            for (i, v) in s.views.iter().enumerate() {
                let w = ui.measure(v.title(), 12.0) + 18.0;
                let tr = Rect::new(x, r.y + 3.0, w, HEADER_H - 3.0);
                let on = i == s.active;
                draw_rectangle(tr.x, tr.y, tr.w, tr.h, if on { C_PANEL } else { Color::new(0.25, 0.25, 0.25, 1.0) });
                draw_rectangle_lines(tr.x, tr.y, tr.w, tr.h + 1.0, 1.0, C_BORDER);
                ui.label_center(v.title(), tr, 12.0, if on { WHITE } else { C_DIM });
                let key = format!("tab_{}", v.title());
                ui.rects.insert(key.clone(), tr);
                if matches!(v, View::Timeline | View::Thumbnails) {
                    ui.rects.insert(format!("dock_{}", v.title()), tr);
                }
                let id = hid(&key);
                ui.tip(id, "Drag the tab to dock this view somewhere else or float it");
                if ui.clicked(id, tr) {
                    self.show_view(*v);
                    self.docking.drag = Some(TabDrag { view: *v, start: ui.inp.mouse, moved: false, float_grab: None });
                }
                x += w + 2.0;
            }
            body = Rect::new(r.x, r.y + HEADER_H, r.w, r.h - HEADER_H);
        }
        let v = s.views[s.active.min(s.views.len() - 1)];
        self.draw_view(ui, v, body);
        draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.0, C_BORDER);
    }

    /// Draw the contents of a view.
    pub fn draw_view(&mut self, ui: &mut Ui, v: View, r: Rect) {
        let pad = Rect::new(r.x + 8.0, r.y + 8.0, (r.w - 16.0).max(10.0), (r.h - 16.0).max(10.0));
        ui.clip(Some(r));
        match v {
            View::Tools => self.tools_column(ui, r),
            View::Layers => self.layers_panel(ui, r),
            View::Panel => self.panel_tab(ui, pad),
            View::Storyboard => self.storyboard_tab(ui, pad),
            View::ToolProps => self.tool_tab(ui, pad),
            View::Colour => self.colour_tab(ui, pad),
            View::Find => self.find_tab(ui, pad),
            View::Timeline => {
                draw_rectangle(r.x, r.y, r.w, r.h, C_WINDOW);
                let bar = Rect::new(r.x, r.y, r.w, 26.0);
                draw_rectangle(bar.x, bar.y, bar.w, bar.h, C_HEADER);
                self.timeline_header(ui, bar);
                self.timeline(ui, Rect::new(r.x, r.y + 26.0, r.w, r.h - 26.0));
            }
            View::Top => self.top_view(ui, r),
            View::PdfOptions => self.pdf_options_view(ui, pad),
            View::Thumbnails => {
                draw_rectangle(r.x, r.y, r.w, r.h, C_WINDOW);
                let info = format!("{} panels in {} scenes   {}", self.proj.panel_count(), self.proj.scene_count(), timecode(self.proj.total_frames(), self.proj.fps));
                ui.text(&info, r.x + 10.0, r.y + 15.0, 12.0, C_DIM);
                let grid = r.h > r.w * 0.9;
                self.thumbnails(ui, Rect::new(r.x, r.y + 20.0, r.w, r.h - 20.0), grid);
            }
        }
        ui.clip(None);
    }

    /// Floating windows and tab dragging (overlay pass).
    pub fn docking_overlay(&mut self, ui: &mut Ui) {
        let blocked = self.menu_open.is_some() || self.modal.is_some() || self.ctx_menu.is_some() || self.picker.is_some();
        let floats = self.docking.layout.floats.clone();
        // only the top-most window under the mouse gets the mouse
        let top = floats.iter().rposition(|f| f.rect().contains(ui.inp.mouse));
        for (i, f) in floats.iter().enumerate() {
            let r = f.rect();
            ui.overlay.push(r);
            let saved = ui.inp.clone();
            if blocked || top != Some(i) {
                ui.inp.pressed = [false; 3];
                ui.inp.released = [false; 3];
                ui.inp.wheel = Vec2::ZERO;
                ui.inp.double = false;
                if top != Some(i) && !blocked {
                    // keep drags inside other windows working
                }
            }
            draw_rectangle(r.x + 4.0, r.y + 4.0, r.w, r.h, Color::new(0.0, 0.0, 0.0, 0.3));
            draw_rectangle(r.x, r.y, r.w, r.h, C_PANEL);
            let title = Rect::new(r.x, r.y, r.w, 22.0);
            draw_rectangle(title.x, title.y, title.w, title.h, C_ACCENT);
            ui.text_bold(f.view.title(), r.x + 8.0, r.y + 15.5, 12.0, WHITE);
            let back = Rect::new(r.x + r.w - 62.0, r.y + 2.0, 58.0, 18.0);
            let key = format!("float_dock_{}", f.view.title());
            let dock_back = ui.button(&key, back, "Dock", false);
            ui.rects.insert(format!("tab_{}", f.view.title()), Rect::new(title.x, title.y, title.w - 66.0, title.h));
            let tid = hid(&format!("float_title_{}", f.view.title()));
            if ui.clicked(tid, Rect::new(title.x, title.y, title.w - 66.0, title.h)) {
                // bring to front and start moving
                self.show_view(f.view);
                self.docking.drag = Some(TabDrag { view: f.view, start: ui.inp.mouse, moved: false, float_grab: Some(ui.inp.mouse - vec2(r.x, r.y)) });
            }
            let body = Rect::new(r.x, r.y + 22.0, r.w, r.h - 22.0);
            self.draw_view(ui, f.view, body);
            draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.0, C_BORDER);
            // resize grip
            let g = Rect::new(r.x + r.w - 14.0, r.y + r.h - 14.0, 14.0, 14.0);
            for k in 0..3 {
                let o = 4.0 + k as f32 * 4.0;
                draw_line(g.x + o, g.y + 13.0, g.x + 13.0, g.y + o, 1.0, C_DIM);
            }
            let gid = hid(&format!("float_size_{}", f.view.title()));
            if ui.hover(gid, g) {
                ui.want_cursor = miniquad::CursorIcon::NWSEResize;
            }
            if ui.clicked(gid, g) {
                self.docking.float_resize = Some((f.view, ui.inp.mouse, r.w, r.h));
            }
            ui.inp = saved;
            if dock_back && !blocked && top == Some(i) {
                let home = f.view.home();
                self.docking.layout.dock(f.view, home);
                self.save_layout();
            }
        }
        if let Some((v, m0, w0, h0)) = self.docking.float_resize {
            if ui.inp.down[0] {
                let d = ui.inp.mouse - m0;
                if let Some(f) = self.docking.layout.floats.iter_mut().find(|f| f.view == v) {
                    f.w = (w0 + d.x).max(180.0);
                    f.h = (h0 + d.y).max(120.0);
                }
            } else {
                self.docking.float_resize = None;
                self.save_layout();
            }
        }
        self.drag_tabs(ui);
    }

    /// Where a dragged view would land.
    fn drop_target(&self, m: Vec2, from_float: bool) -> Option<Zone> {
        let (sw, sh) = (screen_width(), screen_height());
        let bar_top = MENU_H + PROPS_H + TOOLBAR_H;
        if m.y > bar_top && m.y < bar_top + 24.0 {
            return Some(Zone::Top);
        }
        if m.x < 28.0 && m.y > bar_top {
            return Some(Zone::Left);
        }
        if m.x > sw - 28.0 && m.y > bar_top {
            return Some(Zone::Right);
        }
        if m.y > sh - 28.0 {
            return Some(Zone::Bottom);
        }
        for (z, r) in self.docking.rects.iter() {
            let hot = if from_float { Rect::new(r.x, r.y, r.w, HEADER_H.min(r.h)) } else { *r };
            if hot.contains(m) {
                return Some(*z);
            }
        }
        None
    }

    fn drag_tabs(&mut self, ui: &mut Ui) {
        let Some(d) = &mut self.docking.drag else { return };
        let m = ui.inp.mouse;
        if !d.moved && d.start.distance(m) > 8.0 {
            d.moved = true;
        }
        let (view, moved, grab) = (d.view, d.moved, d.float_grab);
        if ui.inp.down[0] {
            if !moved {
                return;
            }
            ui.want_cursor = miniquad::CursorIcon::Move;
            if let Some(g) = grab {
                // move the floating window with the mouse
                if let Some(f) = self.docking.layout.floats.iter_mut().find(|f| f.view == view) {
                    f.x = m.x - g.x;
                    f.y = (m.y - g.y).max(MENU_H);
                }
            }
            let target = self.drop_target(m, grab.is_some());
            let hl = Color::new(0.3, 0.68, 0.76, 0.35);
            let (sw, sh) = (screen_width(), screen_height());
            let bar_top = MENU_H + PROPS_H + TOOLBAR_H;
            match target {
                Some(z) => {
                    let r = self.docking.rects.iter().find(|(zz, _)| *zz == z).map(|(_, r)| *r).unwrap_or_else(|| match z {
                        Zone::Top => Rect::new(0.0, bar_top, sw, 34.0),
                        Zone::Left => Rect::new(0.0, bar_top, 300.0, sh - bar_top),
                        Zone::Right => Rect::new(sw - 400.0, bar_top, 400.0, sh - bar_top),
                        Zone::Bottom => Rect::new(0.0, sh - 232.0, sw, 232.0),
                        Zone::StageSide => Rect::new(sw - 600.0, bar_top, 196.0, sh - bar_top - 232.0),
                    });
                    draw_rectangle(r.x, r.y, r.w, r.h, hl);
                    draw_rectangle_lines(r.x, r.y, r.w, r.h, 3.0, C_ACCENT_HI);
                    ui.text_bold(&format!("Dock {} here", view.title()), r.x + 10.0, r.y + 20.0, 13.0, WHITE);
                }
                None if grab.is_none() => {
                    let r = Rect::new(m.x - 20.0, m.y - 10.0, 320.0, 240.0);
                    draw_rectangle(r.x, r.y, r.w, r.h, hl);
                    draw_rectangle_lines(r.x, r.y, r.w, r.h, 2.0, C_ACCENT_HI);
                    ui.text_bold(&format!("Float {}", view.title()), r.x + 10.0, r.y + 20.0, 13.0, WHITE);
                }
                None => {}
            }
            return;
        }
        // released
        self.docking.drag = None;
        if !moved {
            return;
        }
        match self.drop_target(m, grab.is_some()) {
            Some(z) => {
                self.docking.layout.dock(view, z);
                self.show_view(view);
                self.say(format!("{} docked", view.title()));
            }
            None => {
                if grab.is_none() {
                    let (w, h) = match view {
                        View::Tools => (190.0, 300.0),
                        View::Timeline | View::Thumbnails => (720.0, 260.0),
                        _ => (380.0, 460.0),
                    };
                    let r = Rect::new((m.x - 20.0).min(screen_width() - w).max(0.0), (m.y - 10.0).min(screen_height() - h).max(MENU_H), w, h);
                    self.docking.layout.float(view, r);
                    self.say(format!("{} is now a floating window - drag its title bar onto a dock edge or press Dock to put it back", view.title()));
                }
            }
        }
        self.save_layout();
    }

    pub fn view_menu_items(&self) -> Vec<(String, &'static str, Cmd)> {
        let mut v = vec![];
        for view in View::ALL.iter().chain(View::EXTRA.iter()).copied() {
            let place = match self.docking.layout.zone_of(view) {
                Some(Zone::Top) => "top",
                Some(Zone::Left) => "left",
                Some(Zone::StageSide) => "beside the stage",
                Some(Zone::Right) => "right",
                Some(Zone::Bottom) => "bottom",
                None => "floating",
            };
            v.push((format!("Show {} ({place})", view.title()), "", Cmd::ShowView(view)));
        }
        v.push(("Reset Workspace Layout".into(), "", Cmd::ResetLayout));
        v
    }
}
