//! Toolbar contents and the Toolbar Manager.
//! Every toolbar holds a list of buttons (its default list until customized). Right-click any
//! toolbar button > Customize opens the Toolbar Manager: Available Tools on the left, the
//! toolbar's buttons on the right, arrows to add, remove and reorder, Default to reset.

use crate::app::*;
use crate::commands::Cmd;
use crate::docking::Toolbar;
use crate::ui::*;
use macroquad::prelude::*;
use std::collections::HashMap;

/// One button (or control) that can sit in a toolbar.
#[derive(Clone)]
pub struct TbItem {
    pub key: &'static str,
    pub icon: Icon,
    pub tip: &'static str,
    pub on: bool,
    /// None: an Onion Skin control drawn by onion.rs
    pub cmd: Option<Cmd>,
    pub blue: bool,
}

impl TbItem {
    /// Short name for the Toolbar Manager lists.
    pub fn name(&self) -> &'static str {
        let t = self.tip;
        let cut = [" (", ":", " -"].iter().filter_map(|p| t.find(p)).min().unwrap_or(t.len());
        &t[..cut]
    }
    pub fn width(&self) -> f32 {
        item_width(self.key)
    }
}

pub fn item_width(key: &str) -> f32 {
    match key {
        "tb_onion_flip" => 62.0,
        "tb_coord" => 150.0,
        _ => 30.0,
    }
}

/// The buttons each toolbar starts with (and goes back to with Default).
pub fn default_items(b: Toolbar) -> Vec<&'static str> {
    match b {
        Toolbar::File => vec!["tb_new", "tb_open", "tb_save", "tb_saveas"],
        Toolbar::Edit => vec!["tb_cut", "tb_copy", "tb_paste", "tb_delete", "tb_undo", "tb_redo"],
        Toolbar::Storyboard => vec!["tb_new_panel", "tb_dup_panel", "tb_del_panel", "tb_new_scene", "tb_split_scene", "tb_grid", "tb_light", "tb_safe", "tb_zoomin", "tb_zoomout", "tb_fit"],
        Toolbar::Playback => vec!["tb_first", "tb_prev", "tb_play", "tb_stop", "tb_next", "tb_last", "tb_loop", "tb_play_sound"],
        Toolbar::Sound => vec!["tb_sound"],
        Toolbar::Camera => vec!["tb_cam_begin", "tb_cam_current", "tb_cam_end", "tb_cam_copy", "tb_cam_paste"],
        Toolbar::OnionSkin => vec!["tb_onion", "tb_onion_prev", "tb_onion_next", "tb_onion_sel", "tb_onion_flip", "tb_onion_flipfwd", "tb_onion_expand"],
        // every tool, in the reference order (tools are keyed by their names)
        Toolbar::Tools => Tool::ALL.iter().map(|t| t.name()).collect(),
        // as in the reference: New Vector Layer, New Bitmap Layer, Delete Layers,
        // Lock/Unlock Layers, Auto Light Table, Spread Layer Motion
        Toolbar::Layer => LAYER_BAR.to_vec(),
        Toolbar::Guides => vec!["tb_guide_show", "tb_guide_lock", "tb_guide_clear", "tb_guide_h", "tb_guide_v"],
        Toolbar::Coordinate => vec!["tb_coord"],
        Toolbar::Keyframes => vec!["tb_kf_begin", "tb_kf_add", "tb_kf_end", "tb_kf_del", "tb_kf_fe"],
        Toolbar::Navigation => vec!["tb_nav_first", "tb_nav_prev", "tb_nav_next", "tb_nav_last", "tb_nav_reset"],
        Toolbar::PenSettings => vec!["tb_pen_smaller", "tb_pen_bigger", "tb_pen_brush", "tb_pen_pencil", "tb_pen_eraser"],
        Toolbar::Scripting => vec!["tb_script_find", "tb_script_keys"],
        Toolbar::ToolPresets => vec!["tb_preset_0", "tb_preset_1", "tb_preset_2", "tb_preset_3"],
        Toolbar::ViewBar => vec!["tb_view_zin", "tb_view_zout", "tb_view_fit", "tb_view_reset", "tb_view_rot", "tb_view_light", "tb_view_safe"],
        Toolbar::Workspace => vec!["tb_ws_drawing", "tb_ws_timeline", "tb_ws_overview", "tb_ws_horizontal", "tb_ws_vertical", "tb_ws_pitch"],
    }
}

/// The Layer toolbar's buttons, in order.
pub const LAYER_BAR: [&str; 6] = ["tb_layer_vector", "tb_layer_bitmap", "tb_layer_delete", "tb_layer_lock", "tb_auto_light", "tb_spread_motion"];

/// The drawing tools the Tools toolbar can hold, then the layer buttons (not in it by default).
pub fn tool_items() -> Vec<TbItem> {
    let mut v: Vec<TbItem> = Tool::ALL.iter().map(|t| TbItem { key: t.name(), icon: t.icon(), tip: t.name(), on: false, cmd: Some(Cmd::PickTool(*t)), blue: false }).collect();
    v.extend(layer_items());
    v
}

/// Layer buttons the Tools toolbar can hold if the person adds them (they live in the Layers view).
pub fn layer_items() -> Vec<TbItem> {
    vec![
        TbItem { key: "New Layer", icon: Icon::LayerAdd, tip: "New Layer (Ctrl+Shift+L)", on: false, cmd: Some(Cmd::NewLayerDialog(false)), blue: false },
        TbItem { key: "New Group", icon: Icon::GroupAdd, tip: "New Group", on: false, cmd: Some(Cmd::NewGroup), blue: false },
        TbItem { key: "Delete Layer", icon: Icon::LayerDel, tip: "Delete Layer", on: false, cmd: Some(Cmd::DelLayer), blue: false },
    ]
}

/// The Toolbar Manager window's working copy.
#[derive(Clone)]
pub struct TbManager {
    pub bar: Toolbar,
    pub items: HashMap<Toolbar, Vec<String>>,
    pub sel_avail: Option<&'static str>,
    pub sel_bar: Option<usize>,
    pub scroll: f32,
    /// scroll of the toolbar's own list
    pub scroll_b: f32,
}

impl App {
    /// Every button a toolbar can hold.
    pub fn toolbar_catalog(&self) -> Vec<TbItem> {
        let b = |key, icon, tip, on, cmd: Cmd, blue| TbItem { key, icon, tip, on, cmd: Some(cmd), blue };
        let o = |key, icon, tip, on| TbItem { key, icon, tip, on, cmd: None, blue: false };
        vec![
            b("tb_new", Icon::New, "New project (Ctrl+N)", false, Cmd::New(self.proj.width, self.proj.height), false),
            b("tb_open", Icon::Open, "Open project (Ctrl+O)", false, Cmd::Open, false),
            b("tb_save", Icon::Save, "Save (Ctrl+S)", false, Cmd::Save, false),
            b("tb_saveas", Icon::SaveAs, "Save as", false, Cmd::SaveAs, false),
            b("tb_cut", Icon::Cut, "Cut selection (Ctrl+X)", false, Cmd::Cut, false),
            b("tb_copy", Icon::Copy, "Copy selection (Ctrl+C)", false, Cmd::Copy, false),
            b("tb_paste", Icon::Paste, "Paste (Ctrl+V)", false, Cmd::Paste, false),
            b("tb_delete", Icon::Delete, "Delete selection (Del)", false, Cmd::Delete, false),
            b("tb_undo", Icon::Undo, "Undo (Ctrl+Z)", false, Cmd::Undo, false),
            b("tb_redo", Icon::Redo, "Redo (Ctrl+Y)", false, Cmd::Redo, false),
            b("tb_new_panel", Icon::NewPanel, "New panel (Ctrl+P)", false, Cmd::NewPanel, false),
            b("tb_dup_panel", Icon::DupPanel, "Duplicate panel (Ctrl+D)", false, Cmd::DupPanel, false),
            b("tb_del_panel", Icon::DelPanel, "Delete panel (Ctrl+Del)", false, Cmd::DelPanel, false),
            b("tb_new_scene", Icon::NewScene, "New scene (Ctrl+Shift+P)", false, Cmd::NewScene, false),
            b("tb_split_scene", Icon::SplitScene, "Start a new scene at this panel", false, Cmd::SplitScene, false),
            b("tb_grid", Icon::Grid, "Thumbnail grid of all panels (F4)", self.grid_view, Cmd::ToggleGrid, false),
            b("tb_light", Icon::LightTable, "Light Table: other layers washed out (Shift+L)", self.light_table, Cmd::ToggleLightTable, false),
            b("tb_safe", Icon::Safe, "Safe areas", self.safe_area, Cmd::ToggleSafe, false),
            b("tb_zoomin", Icon::ZoomIn, "Zoom in (Ctrl+=)", false, Cmd::ZoomIn, false),
            b("tb_zoomout", Icon::ZoomOut, "Zoom out (Ctrl+-)", false, Cmd::ZoomOut, false),
            b("tb_fit", Icon::Fit, "Fit to window (Ctrl+0)", false, Cmd::Fit, false),
            b("tb_first", Icon::First, "First panel (Home)", false, Cmd::FirstPanel, true),
            b("tb_prev", Icon::Prev, "Previous panel (Left)", false, Cmd::PrevPanel, true),
            b("tb_play", if self.playing { Icon::Pause } else { Icon::Play }, "Play / pause (Space)", self.playing, Cmd::Play, true),
            b("tb_stop", Icon::Stop, "Stop", false, Cmd::Stop, true),
            b("tb_next", Icon::Next, "Next panel (Right)", false, Cmd::NextPanel, true),
            b("tb_last", Icon::Last, "Last panel (End)", false, Cmd::LastPanel, true),
            b("tb_loop", Icon::Loop, "Loop playback", self.looping, Cmd::ToggleLoop, true),
            b("tb_sound", Icon::Sound, "Import sound (Ctrl+I) - or drop a sound file on the window", false, Cmd::ImportAudio, false),
            b("tb_cam_begin", Icon::CamBegin, "Add Keyframe at Beginning of Panel", false, Cmd::CamKeyBegin, false),
            b("tb_cam_current", Icon::CamCurrent, "Add Keyframe at Current Frame (red playhead)", false, Cmd::CamKeyCurrent, false),
            b("tb_cam_end", Icon::CamEnd, "Add Keyframe at End of Current Panel", false, Cmd::CamKeyEnd, false),
            b("tb_cam_copy", Icon::CamCopy, "Copy Camera from Selected Panel", false, Cmd::CamCopy, false),
            b("tb_cam_paste", Icon::CamPaste, "Paste and Fit on Selected Panel", false, Cmd::CamPaste, false),
            o("tb_onion", Icon::Onion, "Onion Skin (Alt+O)", self.onion),
            o("tb_onion_prev", Icon::OnionPrev, "Show Previous Panels", false),
            o("tb_onion_next", Icon::OnionNext, "Show Next Panels", false),
            o("tb_onion_sel", Icon::OnionLayer, "Selected Layers Only", self.onion_selected_only),
            o("tb_onion_flip", Icon::Prev, "Flip Slider", false),
            o("tb_onion_flipfwd", Icon::FlipForward, "Flip Forward", false),
            o("tb_onion_expand", Icon::OnionExpand, "Expand Onion Skin", self.onion_expand.is_some()),
            // extra buttons (available in Toolbar Manager, matching Storyboard / Playback toolbars)
            b("tb_new_seq", Icon::NewSeq, "Start New Sequence Here", false, Cmd::SplitSequence, false),
            b("tb_smart_panel", Icon::SmartAdd, "Smart Add Panel (keep background layers)", false, Cmd::SmartAddPanel, false),
            b("tb_new_trans", Icon::NewTrans, "New Transition (Dissolve)", false, Cmd::NewTransition, false),
            b("tb_guide_show", Icon::GuideShow, "Show Alignment Guides", self.guides_shown, Cmd::GuideShow, false),
            b("tb_guide_lock", Icon::GuideLock, "Lock Alignment Guides", self.guides_locked, Cmd::GuideLock, false),
            b("tb_guide_clear", Icon::GuideClear, "Clear Alignment Guides (this panel)", false, Cmd::GuideClear, false),
            b("tb_guide_h", Icon::GuideNewH, "New Horizontal Alignment Guide", false, Cmd::GuideNew(false), false),
            b("tb_guide_v", Icon::GuideNewV, "New Vertical Alignment Guide", false, Cmd::GuideNew(true), false),
            o("tb_coord", Icon::Search, "Coordinate: X / Y of the pointer on the drawing", false),
            b("tb_kf_begin", Icon::CamBegin, "Add Keyframe at Beginning of Panel", false, Cmd::CamKeyBegin, false),
            b("tb_kf_add", Icon::CamCurrent, "Add Keyframe at Current Frame", false, Cmd::CamKeyCurrent, false),
            b("tb_kf_end", Icon::CamEnd, "Add Keyframe at End of Panel", false, Cmd::CamKeyEnd, false),
            b("tb_kf_del", Icon::Trash, "Delete Keyframe at Playhead", false, Cmd::CamDeleteKey, false),
            b("tb_kf_fe", Icon::Gradient, "Function Editor (control points)", false, Cmd::FunctionEditor, false),
            b("tb_nav_first", Icon::First, "First Panel (Home)", false, Cmd::FirstPanel, false),
            b("tb_nav_prev", Icon::Prev, "Previous Panel (Left)", false, Cmd::PrevPanel, false),
            b("tb_nav_next", Icon::Next, "Next Panel (Right)", false, Cmd::NextPanel, false),
            b("tb_nav_last", Icon::Last, "Last Panel (End)", false, Cmd::LastPanel, false),
            b("tb_nav_reset", Icon::ResetView, "Reset View (Shift+M)", false, Cmd::ResetView, false),
            b("tb_pen_smaller", Icon::Minus, "Smaller Tip ([)", false, Cmd::BumpSize(false), false),
            b("tb_pen_bigger", Icon::Plus, "Bigger Tip (])", false, Cmd::BumpSize(true), false),
            b("tb_pen_brush", Icon::Brush, "Brush (B)", self.tool == Tool::Brush, Cmd::PickTool(Tool::Brush), false),
            b("tb_pen_pencil", Icon::Pencil, "Pencil (P)", self.tool == Tool::Pencil, Cmd::PickTool(Tool::Pencil), false),
            b("tb_pen_eraser", Icon::Eraser, "Eraser (E)", self.tool == Tool::Eraser, Cmd::PickTool(Tool::Eraser), false),
            b("tb_script_find", Icon::Search, "Search Captions (Ctrl+F)", false, Cmd::FindCaptions, false),
            b("tb_script_keys", Icon::Text, "Keyboard Shortcuts (F1)", false, Cmd::Shortcuts, false),
            b("tb_preset_0", Icon::Brush, "Brush Preset 1", false, Cmd::BrushPreset(0), false),
            b("tb_preset_1", Icon::Brush, "Brush Preset 2", false, Cmd::BrushPreset(1), false),
            b("tb_preset_2", Icon::Brush, "Brush Preset 3", false, Cmd::BrushPreset(2), false),
            b("tb_preset_3", Icon::Brush, "Brush Preset 4", false, Cmd::BrushPreset(3), false),
            b("tb_view_zin", Icon::ZoomIn, "Zoom In (2)", false, Cmd::ZoomIn, false),
            b("tb_view_zout", Icon::ZoomOut, "Zoom Out (1)", false, Cmd::ZoomOut, false),
            b("tb_view_fit", Icon::Fit, "Fit to Window (Ctrl+0)", false, Cmd::Fit, false),
            b("tb_view_reset", Icon::ResetView, "Reset View (Shift+M)", false, Cmd::ResetView, false),
            b("tb_view_rot", Icon::RotateView, "Rotate View CW (Alt+Shift+V)", false, Cmd::RotateCW, false),
            b("tb_view_light", Icon::LightTable, "Light Table (Shift+L)", self.light_table, Cmd::ToggleLightTable, false),
            b("tb_view_safe", Icon::Safe, "Safe Areas", self.safe_area, Cmd::ToggleSafe, false),
            b("tb_ws_drawing", Icon::Brush, "Drawing workspace", self.workspace_name == "Drawing", Cmd::LoadWorkspace("Drawing".into()), false),
            b("tb_ws_timeline", Icon::WsTimeline, "Timeline workspace", self.workspace_name == "Timeline", Cmd::LoadWorkspace("Timeline".into()), false),
            b("tb_ws_overview", Icon::Grid, "Overview workspace", self.workspace_name == "Overview", Cmd::LoadWorkspace("Overview".into()), false),
            b("tb_ws_horizontal", Icon::WsHorizontal, "Horizontal workspace", self.workspace_name == "Horizontal", Cmd::LoadWorkspace("Horizontal".into()), false),
            b("tb_ws_vertical", Icon::WsVertical, "Vertical workspace", self.workspace_name == "Vertical", Cmd::LoadWorkspace("Vertical".into()), false),
            b("tb_ws_pitch", Icon::WsPitch, "Pitch Mode workspace", self.workspace_name == "Pitch Mode", Cmd::LoadWorkspace("Pitch Mode".into()), false),
            b("tb_del_trans", Icon::DelTrans, "Delete Transition", false, Cmd::DelTransition, false),
            b("tb_sel_first", Icon::SelFirst, "Go to First Frame of Selection", false, Cmd::FirstFrameSel, true),
            b("tb_play_sel", Icon::PlaySel, "Play Selection", false, Cmd::PlaySelection, true),
            b("tb_play_sound", Icon::Sound, "Sound / Audio Playback", self.prefs.on(crate::prefs::Pref::PlaySound), Cmd::TogglePlaySound, true),
            b("tb_new_track", Icon::Sound, "New Audio Track", false, Cmd::AddTrack, false),
            b("tb_cam_view", Icon::Camera, "Camera View", self.docking.layout.camera_view, Cmd::ToggleCameraView, true),
            b("tb_export_pdf", Icon::Pdf, "Export PDF Storyboard", false, Cmd::ExportPdf, false),
            b("tb_export_mp4", Icon::Movie, "Export MP4 Animatic", false, Cmd::ExportMp4, false),
            b("tb_new_layer", Icon::LayerAdd, "New Layer (Ctrl+Shift+L)", false, Cmd::NewLayerDialog(false), false),
            b("tb_prefs", Icon::Grid, "Preferences (Ctrl+U)", false, Cmd::Preferences, false),
            // the Layer toolbar
            b("tb_layer_vector", Icon::VectorLayerAdd, "New Vector Layer: adds a vector layer to the Layers list (Ctrl+L)", false, Cmd::NewLayer, false),
            b("tb_layer_bitmap", Icon::BitmapAdd, "New Bitmap Layer: adds a bitmap layer to the Layers list", false, Cmd::NewBitmapLayer, false),
            b("tb_layer_delete", Icon::Trash, "Delete Layers: deletes the selected layers", false, Cmd::DelLayer, false),
            b("tb_layer_lock", Icon::LayerLock(self.active_locked()), "Lock/Unlock Layers: locks or unlocks the selected layers", self.active_locked(), Cmd::ToggleLockLayers, false),
            b("tb_auto_light", Icon::LightTable, "Auto Light Table: turns on the light table (Shift+L)", self.light_table, Cmd::ToggleLightTable, false),
            b("tb_spread_motion", Icon::SpreadMotion, "Spread Layer Motion: carry this layer's motion across the panels of the scene", false, Cmd::SpreadMotionDialog, false),
        ]
    }

    /// The tools shown in the Tools toolbar, in order.
    pub fn tools_list(&self) -> Vec<Tool> {
        self.toolbar_items(Toolbar::Tools).iter().filter_map(|k| Tool::ALL.iter().find(|t| t.name() == k.as_str()).copied()).collect()
    }

    /// The buttons in a toolbar now (its default list until customized).
    pub fn toolbar_items(&self, b: Toolbar) -> Vec<String> {
        self.docking.layout.toolbars.iter().find(|t| t.bar == b).and_then(|t| t.items.clone()).unwrap_or_else(|| default_items(b).iter().map(|s| s.to_string()).collect())
    }

    /// Width of a toolbar's buttons.
    pub fn toolbar_width(&self, b: Toolbar) -> f32 {
        self.toolbar_items(b).iter().map(|k| item_width(k)).sum()
    }

    /// Draw one toolbar button; returns its command when clicked.
    pub fn draw_toolbar_item(&mut self, ui: &mut Ui, it: &TbItem, x: f32, y: f32, h: f32) -> Option<Cmd> {
        match &it.cmd {
            None if it.key == "tb_coord" => {
                // Coordinate: where the pointer is on the drawing (or the selection's centre)
                let c = if self.stage.contains(ui.inp.mouse) {
                    Some(self.view.to_canvas(ui.inp.mouse))
                } else {
                    self.floating.as_ref().map(|f| {
                        let p = f.m.apply(f.w as f32 / 2.0, f.h as f32 / 2.0);
                        vec2(p.0, p.1)
                    })
                };
                let r = Rect::new(x, y + 5.0, 146.0, h - 10.0);
                draw_rectangle(r.x, r.y, r.w, r.h, C_FIELD);
                draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.0, C_BORDER);
                let t = match c {
                    Some(p) => format!("X {:.0}   Y {:.0}", p.x, p.y),
                    None => "X -   Y -".to_string(),
                };
                ui.text(&t, r.x + 8.0, r.y + r.h / 2.0 + 4.5, 12.0, C_TEXT);
                ui.rects.insert(it.key.to_string(), r);
                ui.tip(hid(it.key), it.tip);
                None
            }
            None => self.onion_item(ui, it.key, x, y, h),
            Some(c) => {
                let r = Rect::new(x, y + 3.0, 29.0, h - 6.0);
                ui.icon_button_col(it.key, r, it.icon, it.tip, it.on, if it.blue { C_BLUE } else { C_TEXT }).then(|| c.clone())
            }
        }
    }

    pub fn open_toolbar_manager(&mut self, bar: Toolbar) {
        let mut items = HashMap::new();
        for b in Toolbar::ALL {
            items.insert(b, self.toolbar_items(b));
        }
        self.tb_manager = Some(TbManager { bar, items, sel_avail: None, sel_bar: None, scroll: 0.0, scroll_b: 0.0 });
    }

    /// The Toolbar Manager window.
    pub fn toolbar_manager_overlay(&mut self, ui: &mut Ui) {
        let Some(mut m) = self.tb_manager.clone() else { return };
        let (sw, sh) = (screen_width(), screen_height());
        ui.overlay.push(Rect::new(0.0, 0.0, sw, sh));
        ui.drawn.insert("toolbar_manager");
        draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.0, 0.0, 0.0, 0.4));
        let win = Rect::new(((sw - 620.0) / 2.0).round(), ((sh - 500.0) / 2.0).round(), 620.0, 500.0);
        draw_rectangle(win.x, win.y, win.w, win.h, C_PANEL);
        draw_rectangle_lines(win.x, win.y, win.w, win.h, 1.0, C_BORDER);
        draw_rectangle(win.x, win.y, win.w, 26.0, C_HEADER);
        ui.text_bold("Toolbar Manager", win.x + 10.0, win.y + 18.0, 13.0, WHITE);
        // which toolbar to customize
        ui.text("Toolbar:", win.x + 14.0, win.y + 50.0, 12.0, C_DIM);
        // < Toolbar name > (every toolbar, in the toolbar list's order)
        let list = Toolbar::MENU;
        let at = list.iter().position(|b| *b == m.bar).unwrap_or(0);
        let mut pick = None;
        if ui.button("tm_bar_prev", Rect::new(win.x + 70.0, win.y + 36.0, 26.0, 22.0), "<", false) {
            pick = Some(list[(at + list.len() - 1) % list.len()]);
        }
        let nr = Rect::new(win.x + 100.0, win.y + 36.0, 230.0, 22.0);
        draw_rectangle(nr.x, nr.y, nr.w, nr.h, C_FIELD);
        draw_rectangle_lines(nr.x, nr.y, nr.w, nr.h, 1.0, C_BORDER);
        ui.label_center(m.bar.title(), nr, 12.0, C_TEXT);
        ui.rects.insert("tm_bar_name".into(), nr);
        if ui.button("tm_bar_next", Rect::new(win.x + 334.0, win.y + 36.0, 26.0, 22.0), ">", false) {
            pick = Some(list[(at + 1) % list.len()]);
        }
        ui.text(&format!("{} of {}", at + 1, list.len()), win.x + 370.0, win.y + 51.0, 12.0, C_DIM);
        if let Some(b) = pick {
            m.bar = b;
            m.sel_bar = None;
            m.sel_avail = None;
        }
        // the Tools toolbar holds tools; the others hold toolbar buttons
        let cat = if m.bar == Toolbar::Tools { tool_items() } else { self.toolbar_catalog() };
        let cur = m.items.get(&m.bar).cloned().unwrap_or_default();
        let find = |k: &str| cat.iter().find(|i| i.key == k).cloned();
        let avail: Vec<TbItem> = cat.iter().filter(|i| !cur.iter().any(|c| c == i.key)).cloned().collect();
        let list_h = 340.0;
        let la = Rect::new(win.x + 14.0, win.y + 92.0, 240.0, list_h);
        let lb = Rect::new(win.x + win.w - 254.0, win.y + 92.0, 240.0, list_h);
        ui.text_bold("Available Tools", la.x, la.y - 8.0, 12.0, C_TEXT);
        ui.text_bold(&format!("{} Toolbar", m.bar.title()), lb.x, lb.y - 8.0, 12.0, C_TEXT);
        let mut add: Option<&'static str> = None;
        let mut remove: Option<usize> = None;
        // Available Tools (scrolls)
        draw_rectangle(la.x, la.y, la.w, la.h, C_FIELD);
        draw_rectangle_lines(la.x, la.y, la.w, la.h, 1.0, C_BORDER);
        let rh = 24.0;
        if ui.over(la) && ui.inp.wheel.y != 0.0 {
            m.scroll -= ui.inp.wheel.y * 40.0;
        }
        m.scroll = m.scroll.clamp(0.0, (avail.len() as f32 * rh - la.h + 4.0).max(0.0));
        ui.clip(Some(la));
        for (i, it) in avail.iter().enumerate() {
            let rr = Rect::new(la.x + 2.0, la.y + 2.0 + i as f32 * rh - m.scroll, la.w - 4.0, rh);
            if rr.y + rr.h < la.y || rr.y > la.y + la.h {
                continue;
            }
            let on = m.sel_avail == Some(it.key);
            let key = format!("tm_av_{}", it.key);
            let hov = ui.hover(hid(&key), rr) && la.contains(ui.inp.mouse);
            if on || hov {
                draw_rectangle(rr.x, rr.y, rr.w, rr.h, if on { C_ACCENT } else { C_HOVER });
            }
            draw_icon(it.icon, Rect::new(rr.x + 2.0, rr.y, 22.0, rr.h), C_TEXT);
            ui.text(it.name(), rr.x + 30.0, rr.y + 16.0, 12.0, C_TEXT);
            ui.rects.insert(key.clone(), rr);
            if la.contains(ui.inp.mouse) && ui.clicked(hid(&key), rr) {
                m.sel_avail = Some(it.key);
                if ui.inp.double {
                    add = Some(it.key);
                }
            }
        }
        if avail.is_empty() {
            ui.text("(everything is already in this toolbar)", la.x + 10.0, la.y + 20.0, 12.0, C_DIM);
        }
        ui.clip(None);
        // the toolbar's buttons, in order
        draw_rectangle(lb.x, lb.y, lb.w, lb.h, C_FIELD);
        draw_rectangle_lines(lb.x, lb.y, lb.w, lb.h, 1.0, C_BORDER);
        if ui.over(lb) && ui.inp.wheel.y != 0.0 {
            m.scroll_b -= ui.inp.wheel.y * 40.0;
        }
        // keep the selected button in sight
        if let Some(i) = m.sel_bar {
            let top = i as f32 * rh;
            if top < m.scroll_b {
                m.scroll_b = top;
            } else if top + rh + 4.0 > m.scroll_b + lb.h {
                m.scroll_b = top + rh + 4.0 - lb.h;
            }
        }
        m.scroll_b = m.scroll_b.clamp(0.0, (cur.len() as f32 * rh - lb.h + 4.0).max(0.0));
        ui.clip(Some(lb));
        for (i, k) in cur.iter().enumerate() {
            let rr = Rect::new(lb.x + 2.0, lb.y + 2.0 + i as f32 * rh - m.scroll_b, lb.w - 4.0, rh);
            if rr.y + rr.h < lb.y || rr.y > lb.y + lb.h {
                continue;
            }
            let on = m.sel_bar == Some(i);
            let key = format!("tm_tb_{i}");
            let hov = ui.hover(hid(&key), rr) && lb.contains(ui.inp.mouse);
            if on || hov {
                draw_rectangle(rr.x, rr.y, rr.w, rr.h, if on { C_ACCENT } else { C_HOVER });
            }
            if let Some(it) = find(k) {
                draw_icon(it.icon, Rect::new(rr.x + 2.0, rr.y, 22.0, rr.h), C_TEXT);
                ui.text(it.name(), rr.x + 30.0, rr.y + 16.0, 12.0, C_TEXT);
            }
            ui.rects.insert(key.clone(), rr);
            if lb.contains(ui.inp.mouse) && ui.clicked(hid(&key), rr) {
                m.sel_bar = Some(i);
                if ui.inp.double {
                    remove = Some(i);
                }
            }
        }
        if cur.is_empty() {
            ui.text("(empty)", lb.x + 10.0, lb.y + 20.0, 12.0, C_DIM);
        }
        ui.clip(None);
        // arrows: add, remove, up, down
        let bx = la.x + la.w + 14.0;
        let bw = lb.x - 14.0 - bx;
        let mut by = win.y + 150.0;
        for (key, label, tip) in [
            ("tm_add", ">", "Add the selected tool to the toolbar"),
            ("tm_remove", "<", "Remove the selected button from the toolbar"),
            ("tm_up", "Up", "Move the selected button up (left in the toolbar)"),
            ("tm_down", "Down", "Move the selected button down (right in the toolbar)"),
        ] {
            let r = Rect::new(bx, by, bw, 28.0);
            if ui.button(key, r, label, false) {
                match key {
                    "tm_add" => add = m.sel_avail,
                    "tm_remove" => remove = m.sel_bar,
                    "tm_up" | "tm_down" => {
                        if let Some(i) = m.sel_bar {
                            let list = m.items.entry(m.bar).or_default();
                            let j = if key == "tm_up" { i.checked_sub(1) } else { Some(i + 1).filter(|j| *j < list.len()) };
                            if let Some(j) = j {
                                list.swap(i, j);
                                m.sel_bar = Some(j);
                            }
                        }
                    }
                    _ => {}
                }
            }
            ui.tip(hid(key), tip);
            by += 36.0;
        }
        if let Some(k) = add {
            let list = m.items.entry(m.bar).or_default();
            if !list.iter().any(|x| x == k) {
                // goes after the selected button, or at the end
                let at = m.sel_bar.map(|i| i + 1).unwrap_or(list.len()).min(list.len());
                list.insert(at, k.to_string());
                m.sel_bar = Some(at);
                m.sel_avail = None;
            }
        }
        if let Some(i) = remove {
            let list = m.items.entry(m.bar).or_default();
            if i < list.len() {
                list.remove(i);
                m.sel_bar = if list.is_empty() { None } else { Some(i.min(list.len() - 1)) };
            }
        }
        let fy = win.y + win.h - 40.0;
        if ui.button("tm_default", Rect::new(win.x + 14.0, fy, 90.0, 26.0), "Default", false) {
            m.items.insert(m.bar, default_items(m.bar).iter().map(|s| s.to_string()).collect());
            m.sel_bar = None;
        }
        ui.tip(hid("tm_default"), "Put back this toolbar's default buttons");
        let ok = ui.button("tm_ok", Rect::new(win.x + win.w - 200.0, fy, 88.0, 26.0), "OK", true) || ui.inp.key(KeyCode::Enter);
        let cancel = ui.button("tm_cancel", Rect::new(win.x + win.w - 102.0, fy, 88.0, 26.0), "Cancel", false) || ui.inp.key(KeyCode::Escape);
        ui.inp.pressed[0] = false;
        if ok {
            for (b, list) in m.items.iter() {
                let default: Vec<String> = default_items(*b).iter().map(|s| s.to_string()).collect();
                if let Some(t) = self.docking.layout.toolbars.iter_mut().find(|t| t.bar == *b) {
                    t.items = if *list == default { None } else { Some(list.clone()) };
                }
            }
            self.tb_manager = None;
            self.save_layout();
            self.say("Toolbars updated");
        } else if cancel {
            self.tb_manager = None;
        } else {
            self.tb_manager = Some(m);
        }
    }
}
