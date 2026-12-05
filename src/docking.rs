//! Dockable views. Every view (Tools, Layers, Panel, Storyboard, Tool Properties, Colour,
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
    /// removed view; only read from older saved layouts and dropped on load
    Find,
    Timeline,
    Thumbnails,
    /// camera seen from above (3D View workspace)
    Top,
    /// PDF layout settings (PDF View workspace)
    PdfOptions,
    /// PDF Export analysis and profile picker view
    PdfExport,
    /// camera seen from the side (winviews.rs)
    Side,
    /// every message the app has shown, newest first
    MessageLog,
    /// the project's file, format and contents
    Project,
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
    pub const EXTRA: [View; 6] = [View::Top, View::PdfOptions, View::PdfExport, View::Side, View::MessageLog, View::Project];
    pub const ALL: [View; 8] = [View::Tools, View::Layers, View::Panel, View::Storyboard, View::ToolProps, View::Colour, View::Timeline, View::Thumbnails];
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
            View::PdfOptions => "Panel PDF Options",
            View::PdfExport => "PDF Export",
            View::Side => "Side",
            View::MessageLog => "Message Log",
            View::Project => "Project Management",
        }
    }
    pub fn home(&self) -> Zone {
        match self {
            View::Tools => Zone::Left,
            View::Layers => Zone::StageSide,
            View::Timeline | View::Thumbnails | View::MessageLog => Zone::Bottom,
            _ => Zone::Right,
        }
    }
    fn right_tab(&self) -> Option<RightTab> {
        Some(match self {
            View::Panel => RightTab::Panel,
            View::Storyboard => RightTab::Storyboard,
            View::ToolProps => RightTab::Tool,
            View::Colour => RightTab::Colour,
            _ => return None,
        })
    }
    fn from_right_tab(t: RightTab) -> View {
        match t {
            RightTab::Panel => View::Panel,
            RightTab::Storyboard => View::Storyboard,
            RightTab::Tool => View::ToolProps,
            RightTab::Colour => View::Colour,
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

/// The toolbars in the toolbar row under the menu. Each can be shown, hidden and moved.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Hash)]
pub enum Toolbar {
    File,
    Edit,
    Storyboard,
    Playback,
    Sound,
    Camera,
    OnionSkin,
    /// the Tools toolbar (its own view, not in the toolbar row)
    Tools,
    /// the Layer toolbar: under the Tools toolbar on the left, or in the toolbar row when the
    /// preference to show it horizontally is on (read at start)
    Layer,
    /// Alignment Guides: show, lock, clear, new horizontal, new vertical (hidden at first)
    Guides,
    /// the pointer's (or the selection's) X / Y on the drawing
    Coordinate,
    /// Keyframes and Control Points: add / delete a camera key, Function Editor
    Keyframes,
    /// Navigation: first / previous / next / last panel, reset view
    Navigation,
    /// Pen Settings: smaller / bigger tip, brush, pencil, eraser
    PenSettings,
    /// Scripting: search captions, keyboard shortcuts
    Scripting,
    /// Tool Presets: the first brush presets
    ToolPresets,
    /// View: zoom, fit, reset, rotate, light table, safe areas
    ViewBar,
    /// Workspace: switch between the built-in workspaces
    Workspace,
}

impl Toolbar {
    pub const ALL: [Toolbar; 18] = [
        Toolbar::File,
        Toolbar::Edit,
        Toolbar::Storyboard,
        Toolbar::Playback,
        Toolbar::Sound,
        Toolbar::Camera,
        Toolbar::OnionSkin,
        Toolbar::Tools,
        Toolbar::Layer,
        Toolbar::Guides,
        Toolbar::Coordinate,
        Toolbar::Keyframes,
        Toolbar::Navigation,
        Toolbar::PenSettings,
        Toolbar::Scripting,
        Toolbar::ToolPresets,
        Toolbar::ViewBar,
        Toolbar::Workspace,
    ];
    /// the toolbars right-click > toolbar list shows, in its (alphabetical) order
    pub const MENU: [Toolbar; 18] = [
        Toolbar::Guides,
        Toolbar::Camera,
        Toolbar::Sound,
        Toolbar::Coordinate,
        Toolbar::Edit,
        Toolbar::File,
        Toolbar::Keyframes,
        Toolbar::Layer,
        Toolbar::Navigation,
        Toolbar::OnionSkin,
        Toolbar::PenSettings,
        Toolbar::Playback,
        Toolbar::Scripting,
        Toolbar::Storyboard,
        Toolbar::ToolPresets,
        Toolbar::Tools,
        Toolbar::ViewBar,
        Toolbar::Workspace,
    ];
    /// toolbars that start hidden
    pub fn hidden_at_first(&self) -> bool {
        matches!(self, Toolbar::Guides | Toolbar::Coordinate | Toolbar::Keyframes | Toolbar::Navigation | Toolbar::PenSettings | Toolbar::Scripting | Toolbar::ToolPresets | Toolbar::ViewBar | Toolbar::Workspace)
    }
    /// the toolbars that sit in the toolbar row under the menu
    pub const ROW: [Toolbar; 16] = [
        Toolbar::File,
        Toolbar::Edit,
        Toolbar::Storyboard,
        Toolbar::Playback,
        Toolbar::Sound,
        Toolbar::Camera,
        Toolbar::OnionSkin,
        Toolbar::Guides,
        Toolbar::Coordinate,
        Toolbar::Keyframes,
        Toolbar::Navigation,
        Toolbar::PenSettings,
        Toolbar::Scripting,
        Toolbar::ToolPresets,
        Toolbar::ViewBar,
        Toolbar::Workspace,
    ];
    pub fn title(&self) -> &'static str {
        match self {
            Toolbar::File => "File",
            Toolbar::Edit => "Edit",
            Toolbar::Storyboard => "Storyboard",
            Toolbar::Playback => "Playback",
            Toolbar::Sound => "Clips and Tracks",
            Toolbar::Camera => "Camera",
            Toolbar::OnionSkin => "Onion Skin",
            Toolbar::Tools => "Tools",
            Toolbar::Layer => "Layer",
            Toolbar::Guides => "Alignment Guides",
            Toolbar::Coordinate => "Coordinate",
            Toolbar::Keyframes => "Keyframes and Control Points",
            Toolbar::Navigation => "Navigation",
            Toolbar::PenSettings => "Pen Settings",
            Toolbar::Scripting => "Scripting",
            Toolbar::ToolPresets => "Tool Presets",
            Toolbar::ViewBar => "View",
            Toolbar::Workspace => "Workspace",
        }
    }
}

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct ToolbarState {
    pub bar: Toolbar,
    pub shown: bool,
    /// the buttons, in order (None = the toolbar's default buttons; see toolbars.rs)
    #[serde(default)]
    pub items: Option<Vec<String>>,
}

pub fn default_toolbars() -> Vec<ToolbarState> {
    // the Layer toolbar goes after Edit, so it has room when it is shown in the toolbar row
    let mut order = vec![Toolbar::File, Toolbar::Edit, Toolbar::Layer, Toolbar::Storyboard, Toolbar::Playback, Toolbar::Sound, Toolbar::Camera, Toolbar::OnionSkin];
    for b in Toolbar::ROW {
        if !order.contains(&b) {
            order.push(b);
        }
    }
    order.push(Toolbar::Tools);
    // Alignment Guides, Coordinate, Navigation... start hidden (right-click a toolbar to show them)
    order.iter().map(|b| ToolbarState { bar: *b, shown: !b.hidden_at_first(), items: None }).collect()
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
    /// toolbars in the order they sit in the toolbar row, shown or hidden
    #[serde(default = "default_toolbars")]
    pub toolbars: Vec<ToolbarState>,
    /// tabs the person renamed (Add View menu > Rename Tab...)
    #[serde(default)]
    pub titles: Vec<(View, String)>,
    /// the Layers panel beside the stage folded away (its Show / Hide panel button)
    #[serde(default)]
    pub layers_folded: bool,
}

impl Default for Layout {
    fn default() -> Layout {
        let z = |zone: Zone, views: Vec<View>, active: usize, size: f32| ZoneState { zone, views, active, size };
        Layout {
            zones: vec![
                z(Zone::Top, vec![], 0, 34.0),
                z(Zone::Left, vec![View::Tools], 0, 40.0),
                z(Zone::StageSide, vec![View::Layers], 0, 196.0),
                z(Zone::Right, vec![View::Panel, View::Storyboard, View::ToolProps, View::Colour], 0, 400.0),
                z(Zone::Bottom, vec![View::Timeline, View::Thumbnails], 1, 232.0),
            ],
            floats: vec![],
            center: Center::Stage,
            chrome: true,
            camera_view: false,
            toolbars: default_toolbars(),
            titles: vec![],
            layers_folded: false,
        }
    }
}

impl Layout {
    /// The name on a view's tab (its own name unless renamed).
    pub fn tab_title(&self, v: View) -> String {
        self.titles.iter().find(|t| t.0 == v).map(|t| t.1.clone()).unwrap_or_else(|| v.title().to_string())
    }
    pub fn set_title(&mut self, v: View, name: &str) {
        self.titles.retain(|t| t.0 != v);
        if name != v.title() {
            self.titles.push((v, name.to_string()));
        }
    }
    /// Dock a view into a zone at a place among its tabs.
    pub fn dock_at(&mut self, v: View, z: Zone, at: usize) {
        self.dock(v, z);
        let s = self.zone_mut(z);
        if let Some(i) = s.views.iter().position(|x| *x == v) {
            let v = s.views.remove(i);
            let at = at.min(s.views.len());
            s.views.insert(at, v);
            s.active = at;
        }
    }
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
    pub fn repair(&mut self) {
        for z in Zone::ALL {
            if !self.zones.iter().any(|s| s.zone == z) {
                self.zones.push(ZoneState { zone: z, views: vec![], active: 0, size: z.default_size(false) });
            }
        }
        // the Find view was removed: listing it as seen drops it everywhere
        let mut seen = vec![View::Find];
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
        // every toolbar once
        let mut seen_tb = vec![];
        self.toolbars.retain(|t| {
            let ok = !seen_tb.contains(&t.bar);
            seen_tb.push(t.bar);
            ok
        });
        for b in Toolbar::ALL {
            if !self.toolbars.iter().any(|t| t.bar == b) {
                let st = ToolbarState { bar: b, shown: !b.hidden_at_first(), items: None };
                // a layout saved before the Layer toolbar existed: put it after Edit
                match self.toolbars.iter().position(|t| t.bar == Toolbar::Edit) {
                    Some(i) if b == Toolbar::Layer => self.toolbars.insert(i + 1, st),
                    _ => self.toolbars.push(st),
                }
            }
        }
    }
    pub fn toolbar_shown(&self, b: Toolbar) -> bool {
        self.toolbars.iter().find(|t| t.bar == b).map(|t| t.shown).unwrap_or(true)
    }
    pub fn set_toolbar(&mut self, b: Toolbar, shown: bool) {
        if let Some(t) = self.toolbars.iter_mut().find(|t| t.bar == b) {
            t.shown = shown;
        }
    }
    /// Move a toolbar so it sits before `before` (None = at the end).
    pub fn move_toolbar(&mut self, b: Toolbar, before: Option<Toolbar>) {
        let Some(i) = self.toolbars.iter().position(|t| t.bar == b) else { return };
        let t = self.toolbars.remove(i);
        let at = before.and_then(|x| self.toolbars.iter().position(|t| t.bar == x)).unwrap_or(self.toolbars.len());
        self.toolbars.insert(at, t);
    }
    /// Is the view on screen (docked or floating)?
    pub fn shows(&self, v: View) -> bool {
        self.zone_of(v).is_some() || self.floats.iter().any(|f| f.view == v)
    }
    /// Swap where two views are (tabs, zones or floating windows).
    pub fn swap(&mut self, a: View, b: View) {
        let pos = |l: &Layout, v: View| l.zones.iter().enumerate().find_map(|(zi, s)| s.views.iter().position(|x| *x == v).map(|vi| (zi, vi)));
        let fpos = |l: &Layout, v: View| l.floats.iter().position(|f| f.view == v);
        match (pos(self, a), pos(self, b), fpos(self, a), fpos(self, b)) {
            (Some((za, ia)), Some((zb, ib)), _, _) => {
                self.zones[za].views[ia] = b;
                self.zones[zb].views[ib] = a;
            }
            (Some((za, ia)), None, _, Some(fb)) => {
                self.zones[za].views[ia] = b;
                self.floats[fb].view = a;
            }
            (None, Some((zb, ib)), Some(fa), _) => {
                self.zones[zb].views[ib] = a;
                self.floats[fa].view = b;
            }
            (None, None, Some(fa), Some(fb)) => {
                self.floats[fa].view = b;
                self.floats[fb].view = a;
            }
            _ => {}
        }
    }
    pub fn close(&mut self, v: View) {
        self.remove(v);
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
    /// a toolbar being dragged by its grip (where the drag started)
    pub tb_drag: Option<(Toolbar, Vec2)>,
    /// where each shown toolbar sits in the row this frame (left, right)
    pub tb_spans: Vec<(Toolbar, f32, f32)>,
    /// the toolbar that was right-clicked (its Customize item)
    pub tb_menu_target: Option<Toolbar>,
}

impl Default for Docking {
    fn default() -> Docking {
        Docking { layout: Layout::default(), drag: None, resize: None, float_resize: None, rects: vec![], stage_rect: Rect::new(0.0, 0.0, 0.0, 0.0), last_right: None, last_dock: None, pending: None, tb_drag: None, tb_spans: vec![], tb_menu_target: None }
    }
}

impl Docking {
    pub fn focus_tab(&mut self, v: View) {
        for z in &mut self.layout.zones {
            if let Some(pos) = z.views.iter().position(|x| *x == v) {
                z.active = pos;
            }
        }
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
        let mut bottom_h = size(l, Zone::Bottom).min((sh - y0) * 0.65);
        // the Timeline needs room for its video, camera, storyboard, layer and sound tracks
        let bz = l.zone(Zone::Bottom);
        if bottom_h > 0.0 && bz.views.get(bz.active) == Some(&View::Timeline) {
            bottom_h = bottom_h.max(crate::timeline::MIN_HEIGHT.min((sh - y0) * 0.65));
        }
        let mut side_w = size(l, Zone::StageSide);
        // the Layers panel folded away (its Show / Hide panel button) leaves a narrow strip
        let side = l.zone(Zone::StageSide);
        if l.layers_folded && side_w > 0.0 && side.views.get(side.active) == Some(&View::Layers) {
            side_w = 30.0;
        }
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
            let t = format!("{} {}   Panel {}/{}   {}", self.term_scene(), sc.name, r.panel + 1, sc.panels.len(), timecode(self.panel().duration, self.proj.fps));
            let t = ui.fit(&t, 12.0, (stage_area.w - 110.0).max(0.0));
            ui.text(&t, stage_area.x + 10.0, stage_area.y + 15.5, 12.0, C_TEXT);
        }
        // the Alignment Guides toolbar, when shown but the toolbar row has no room for it,
        // sits in this strip beside the Stage View tab
        let guides_bar = self.docking.layout.toolbar_shown(Toolbar::Guides) && !self.docking.tb_spans.iter().any(|s| s.0 == Toolbar::Guides);
        if guides_bar {
            let cat = self.toolbar_catalog();
            let items = self.toolbar_items(Toolbar::Guides);
            let w: f32 = items.iter().map(|k| crate::toolbars::item_width(k)).sum();
            let mut x = tab.x - w - 8.0;
            if x > stage_area.x + 300.0 {
                let mut cmd = None;
                for k in items.iter() {
                    if let Some(it) = cat.iter().find(|i| i.key == k.as_str()) {
                        if let Some(c) = self.draw_toolbar_item(ui, it, x, stage_area.y - 4.0, 30.0) {
                            cmd = Some(c);
                        }
                        x += it.width();
                    }
                }
                if let Some(c) = cmd {
                    self.run(c);
                }
            }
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
            let mut menu_cmd = None;
            let titles: Vec<String> = s.views.iter().map(|v| self.docking.layout.tab_title(*v)).collect();
            // tabs sit at the right, just before the Add View (+) and Close (x) buttons
            let widths: Vec<f32> = s.views.iter().enumerate().map(|(i, _)| ui.measure(&titles[i], 12.0) + 18.0 + if i == s.active { 14.0 } else { 0.0 }).collect();
            let total: f32 = widths.iter().map(|w| w + 2.0).sum();
            let mut x = (r.x + r.w - 50.0 - total).max(r.x + 4.0);
            for (i, v) in s.views.iter().enumerate() {
                let on = i == s.active;
                // the active tab has a close button
                let w = widths[i];
                let tr = Rect::new(x, r.y + 3.0, w, HEADER_H - 3.0);
                draw_rectangle(tr.x, tr.y, tr.w, tr.h, if on { C_PANEL } else { Color::new(0.25, 0.25, 0.25, 1.0) });
                draw_rectangle_lines(tr.x, tr.y, tr.w, tr.h + 1.0, 1.0, C_BORDER);
                let label_r = if on { Rect::new(tr.x, tr.y, tr.w - 14.0, tr.h) } else { tr };
                ui.label_center(&titles[i], label_r, 12.0, if on { WHITE } else { C_DIM });
                if on {
                    let cr = Rect::new(tr.x + tr.w - 17.0, tr.y + 5.0, 13.0, 13.0);
                    let ckey = format!("tab_close_{}", v.title());
                    let cid = hid(&ckey);
                    let ch = ui.hover(cid, cr);
                    if ch {
                        draw_rectangle(cr.x, cr.y, cr.w, cr.h, C_HOVER);
                    }
                    let c = if ch { WHITE } else { C_DIM };
                    draw_line(cr.x + 3.0, cr.y + 3.0, cr.x + cr.w - 3.0, cr.y + cr.h - 3.0, 1.3, c);
                    draw_line(cr.x + cr.w - 3.0, cr.y + 3.0, cr.x + 3.0, cr.y + cr.h - 3.0, 1.3, c);
                    ui.rects.insert(ckey.clone(), cr);
                    ui.tip(cid, &format!("Close {} (Windows menu or the + button opens it again)", v.title()));
                    if ui.clicked(cid, cr) {
                        menu_cmd = Some(Cmd::CloseView(*v));
                    }
                }
                let key = format!("tab_{}", v.title());
                ui.rects.insert(key.clone(), tr);
                if matches!(v, View::Timeline | View::Thumbnails) {
                    ui.rects.insert(format!("dock_{}", v.title()), tr);
                }
                let id = hid(&key);
                ui.tip(id, "Drag the tab to dock this view somewhere else or float it. Right-click for more (window, swap, close)");
                if ui.over(tr) && ui.inp.pressed[1] {
                    ui.inp.pressed[1] = false;
                    self.menu_at = Some(ui.inp.mouse);
                    menu_cmd = Some(Cmd::ViewMenu(*v));
                }
                if menu_cmd.is_none() && ui.clicked(id, tr) {
                    self.show_view(*v);
                    self.docking.drag = Some(TabDrag { view: *v, start: ui.inp.mouse, moved: false, float_grab: None });
                }
                x += w + 2.0;
            }
            // top-right corner: Add View (+) and Close (x)
            let _ = x;
            let pr = Rect::new(r.x + r.w - 46.0, r.y + 4.0, 20.0, HEADER_H - 6.0);
            let pkey = format!("tab_add_{:?}", z);
            if ui.button(&pkey, pr, "+", false) {
                self.menu_at = Some(vec2(pr.x + pr.w - 200.0, pr.y + pr.h));
                menu_cmd = Some(Cmd::AddViewMenu(z));
            }
            ui.tip(hid(&pkey), "Add View: rename or close tabs, or add a view here as a new tab");
            let xr = Rect::new(r.x + r.w - 24.0, r.y + 4.0, 20.0, HEADER_H - 6.0);
            let xkey = format!("tab_closeall_{:?}", z);
            if ui.button(&xkey, xr, "x", false) {
                menu_cmd = Some(Cmd::CloseView(s.views[s.active.min(s.views.len() - 1)]));
            }
            ui.tip(hid(&xkey), "Close the view shown here");
            if let Some(c) = menu_cmd {
                self.run(c);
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
            View::Find => {}
            View::Timeline => {
                draw_rectangle(r.x, r.y, r.w, r.h, C_WINDOW);
                let bar = Rect::new(r.x, r.y, r.w, 26.0);
                draw_rectangle(bar.x, bar.y, bar.w, bar.h, C_HEADER);
                self.timeline_header(ui, bar);
                self.timeline(ui, Rect::new(r.x, r.y + 26.0, r.w, r.h - 26.0));
            }
            View::Top => self.top_view(ui, r),
            View::PdfOptions => self.pdf_options_view(ui, pad),
            View::PdfExport => self.pdf_export_view(ui, pad),
            View::Side => self.side_view(ui, r),
            View::MessageLog => self.message_log_view(ui, pad),
            View::Project => self.project_view(ui, pad),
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
        let blocked = self.menu_open.is_some() || self.modal.is_some() || self.ctx_menu.is_some() || self.picker.is_some() || self.prefs_open;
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
            let title = Rect::new(r.x, r.y, r.w, 24.0);
            draw_rectangle(title.x, title.y, title.w, title.h, C_HEADER);
            let tlabel = self.docking.layout.tab_title(f.view);
            let tw = (ui.measure(&tlabel, 12.0) + 20.0).min(r.w - 98.0).max(56.0);
            let tab_r = Rect::new(r.x + 6.0, r.y + 3.0, tw, 21.0);
            draw_rectangle(tab_r.x, tab_r.y, tab_r.w, tab_r.h, C_PANEL);
            draw_rectangle_lines(tab_r.x, tab_r.y, tab_r.w, tab_r.h + 1.0, 1.0, C_ACCENT_HI);
            ui.label_center(&tlabel, tab_r, 12.0, WHITE);
            let back = Rect::new(r.x + r.w - 84.0, r.y + 3.0, 58.0, 18.0);
            let key = format!("float_dock_{}", f.view.title());
            let dock_back = ui.button(&key, back, "Dock", false);
            let close_key = format!("float_close_{}", f.view.title());
            let close = ui.button(&close_key, Rect::new(r.x + r.w - 22.0, r.y + 3.0, 18.0, 18.0), "x", false);
            let drag_bar = Rect::new(title.x, title.y, title.w - 88.0, title.h);
            ui.rects.insert(format!("tab_{}", f.view.title()), tab_r);
            let tid = hid(&format!("float_title_{}", f.view.title()));
            if ui.over(drag_bar) && ui.inp.pressed[1] && !blocked && top == Some(i) {
                self.menu_at = Some(ui.inp.mouse);
                self.ctx_menu_pending = Some(Cmd::ViewMenu(f.view));
            }
            if ui.clicked(tid, drag_bar) {
                // bring to front and start moving
                self.show_view(f.view);
                self.docking.drag = Some(TabDrag { view: f.view, start: ui.inp.mouse, moved: false, float_grab: Some(ui.inp.mouse - vec2(r.x, r.y)) });
            }
            let body = Rect::new(r.x, r.y + 24.0, r.w, r.h - 24.0);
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
            if self.ctx_menu_pending.is_some() {
                ui.inp.pressed[1] = false;
            }
            if close && !blocked && top == Some(i) {
                self.docking.layout.close(f.view);
                self.save_layout();
                continue;
            }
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
        if let Some(c) = self.ctx_menu_pending.take() {
            self.run(c);
        }
    }

    /// Default size of a view opened as a window.
    fn float_size(v: View) -> (f32, f32) {
        match v {
            View::Tools => (190.0, 300.0),
            View::Layers => (240.0, 460.0),
            View::Timeline | View::Thumbnails => (720.0, 260.0),
            _ => (380.0, 460.0),
        }
    }

    /// Open a view as a floating window in the middle of the screen.
    pub fn float_view(&mut self, v: View) {
        let (w, h) = Self::float_size(v);
        let (sw, sh) = (screen_width(), screen_height());
        let n = self.docking.layout.floats.len() as f32;
        let r = Rect::new((sw - w) / 2.0 + n * 24.0, ((sh - h) / 2.0 + n * 24.0).max(MENU_H), w, h);
        self.docking.layout.float(v, r);
        self.show_view(v);
        self.save_layout();
        self.say(format!("{} opened as a window", v.title()));
    }

    pub fn close_view(&mut self, v: View) {
        if v == View::Tools && !self.docking.layout.shows(View::Tools) {
            return;
        }
        self.docking.layout.close(v);
        self.save_layout();
        self.say(format!("{} closed - Windows > Show {} or the + button on a tab bar opens it again", v.title(), v.title()));
    }

    pub fn dock_view(&mut self, v: View, z: Zone) {
        self.docking.layout.dock(v, z);
        self.show_view(v);
        self.save_layout();
    }

    pub fn swap_views(&mut self, a: View, b: View) {
        self.docking.layout.swap(a, b);
        self.save_layout();
        self.say(format!("{} and {} swapped places", a.title(), b.title()));
    }

    fn zone_name(z: Zone) -> &'static str {
        match z {
            Zone::Top => "the Top",
            Zone::Left => "the Left",
            Zone::StageSide => "Beside the Stage",
            Zone::Right => "the Right",
            Zone::Bottom => "the Bottom",
        }
    }

    /// Right-click on a view's tab or window title.
    pub fn view_menu(&mut self, v: View) {
        let l = &self.docking.layout;
        let mut items: Vec<(String, Cmd)> = vec![];
        if l.zone_of(v).is_some() {
            items.push((format!("Open {} as Window", v.title()), Cmd::FloatView(v)));
        }
        for z in Zone::ALL {
            if l.zone_of(v) != Some(z) {
                items.push((format!("Dock {} to {}", v.title(), Self::zone_name(z)), Cmd::DockView(v, z)));
            }
        }
        for o in View::ALL.iter().chain(View::EXTRA.iter()).copied() {
            if o != v && l.shows(o) {
                items.push((format!("Swap Places with {}", o.title()), Cmd::SwapViews(v, o)));
            }
        }
        items.push((format!("Close {}", v.title()), Cmd::CloseView(v)));
        let at = self.menu_at.take().unwrap_or_else(|| mouse_position().into());
        self.ctx_menu = Some((at, items));
    }

    /// The Add View (+) button at the top-right of a tab area: Rename Tab, Close, Close All,
    /// then every view (picking one adds it here as a new tab). "~" items aren't built yet.
    pub fn add_view_menu(&mut self, z: Zone) {
        let s = self.docking.layout.zone(z).clone();
        let active = s.views.get(s.active.min(s.views.len().saturating_sub(1))).copied();
        let mut items: Vec<(String, Cmd)> = vec![];
        if let Some(a) = active {
            items.push(("Rename Tab...".into(), Cmd::RenameTab(a)));
            items.push(("Close".into(), Cmd::CloseView(a)));
        }
        items.push(("Close All".into(), Cmd::CloseZone(z)));
        items.push(("-".into(), Cmd::Nothing));
        let here = |v: View| Cmd::DockView(v, z);
        let list: Vec<(&str, Cmd)> = vec![
            ("~3D Graph", Cmd::Nothing),
            ("~Audio Levels", Cmd::Nothing),
            ("Camera View", Cmd::CameraView),
            ("Colour", here(View::Colour)),
            ("~Effect Stack", Cmd::Nothing),
            ("Function Editor", Cmd::FunctionEditor),
            ("~Guides", Cmd::Nothing),
            ("Layers", here(View::Layers)),
            ("~Library", Cmd::Nothing),
            ("Message Log", here(View::MessageLog)),
            ("Panel", here(View::Panel)),
            ("Panel PDF Options", here(View::PdfOptions)),
            ("PDF Export", here(View::PdfExport)),
            ("Project Management", here(View::Project)),
            ("~Reference View", Cmd::Nothing),
            ("~Script Editor", Cmd::Nothing),
            ("Side View", here(View::Side)),
            ("Stage View", Cmd::StageView),
            ("Storyboard", here(View::Storyboard)),
            ("Thumbnails", here(View::Thumbnails)),
            ("Timeline", here(View::Timeline)),
            ("Tool Properties", here(View::ToolProps)),
            ("Top View", here(View::Top)),
        ];
        for (n, c) in list {
            items.push((n.to_string(), c));
        }
        let at = self.menu_at.take().unwrap_or_else(|| mouse_position().into());
        self.ctx_menu = Some((at, items));
    }

    /// The tab of a zone under the pointer (its place among the tabs, its rectangle).
    fn tab_under(&self, ui: &Ui, z: Zone, m: Vec2) -> Option<(usize, Rect)> {
        let s = self.docking.layout.zone(z);
        s.views.iter().enumerate().find_map(|(i, v)| {
            let r = ui.rects.get(&format!("tab_{}", v.title()))?;
            let hot = Rect::new(r.x, r.y - 2.0, r.w, r.h + 6.0);
            hot.contains(m).then_some((i, *r))
        })
    }

    /// Close every view in a tab area.
    pub fn close_zone(&mut self, z: Zone) {
        let views = self.docking.layout.zone(z).views.clone();
        for v in views {
            if v != View::Tools {
                self.docking.layout.close(v);
            }
        }
        self.save_layout();
        self.say("Closed the views in that area - Windows menu or + brings them back");
    }

    /// Windows menu: opens the chosen view as a floating dock window over the workspace (or focuses it if already floating).
    pub fn open_view_window(&mut self, v: View) {
        if v == View::Layers {
            self.docking.layout.layers_folded = false;
        }
        if self.docking.layout.floats.iter().any(|f| f.view == v) {
            self.show_view(v);
        } else {
            self.float_view(v);
        }
    }

    /// Where a dragged view would land.
    fn drop_target(&self, ui: &Ui, m: Vec2, from_float: bool) -> Option<Zone> {
        let (sw, sh) = (screen_width(), screen_height());
        let bar_top = MENU_H + PROPS_H + TOOLBAR_H;
        // over a tab: that set of tabs
        for (z, _) in self.docking.rects.iter() {
            if self.tab_under(ui, *z, m).is_some() {
                return Some(*z);
            }
        }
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
        if !self.docking.rects.iter().any(|(z, _)| *z == Zone::StageSide) {
            let sr = self.docking.stage_rect;
            if sr.w > 0.0 && m.y > bar_top + HEADER_H && m.y < sr.y + sr.h && m.x >= sr.x + sr.w - 28.0 && m.x <= sr.x + sr.w + 4.0 {
                return Some(Zone::StageSide);
            }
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
            let target = self.drop_target(ui, m, grab.is_some());
            // where it would land: a cyan rectangle (over a tab: joins that set of tabs there)
            let cyan = Color::new(0.0, 0.85, 0.95, 1.0);
            let hl = Color::new(0.0, 0.85, 0.95, 0.22);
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
                    draw_rectangle_lines(r.x, r.y, r.w, r.h, 3.0, cyan);
                    if let Some((_, tr)) = self.tab_under(ui, z, m) {
                        draw_rectangle(tr.x - 2.0, tr.y, 4.0, tr.h, cyan);
                        ui.text_bold(&format!("Add {} to these tabs", view.title()), r.x + 10.0, r.y + HEADER_H + 20.0, 13.0, WHITE);
                    } else {
                        ui.text_bold(&format!("Dock {} here", view.title()), r.x + 10.0, r.y + 20.0, 13.0, WHITE);
                    }
                }
                None if grab.is_none() => {
                    let r = Rect::new(m.x - 20.0, m.y - 10.0, 320.0, 240.0);
                    draw_rectangle(r.x, r.y, r.w, r.h, hl);
                    draw_rectangle_lines(r.x, r.y, r.w, r.h, 2.0, cyan);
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
        match self.drop_target(ui, m, grab.is_some()) {
            Some(z) => {
                // dropped over a tab: it joins that set of tabs at that place
                match self.tab_under(ui, z, m) {
                    Some((at, _)) => self.docking.layout.dock_at(view, z, at),
                    None => self.docking.layout.dock(view, z),
                }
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
