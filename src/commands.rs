//! Menu and keyboard commands.

use crate::app::*;
use crate::audio;
use crate::export;
use crate::io;
use crate::model::*;
use crate::ui::*;
use macroquad::prelude::*;
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    New(u32, u32),
    Open,
    Save,
    SaveAs,
    Backup,
    ImportAudio,
    /// File > Import > Images as Scenes...
    ImportImagesAsScenes,
    /// File > Import > Images as Layers...
    ImportImagesAsLayers,
    /// a PNG picture onto the video track
    ImportImage,
    /// add / change ("Dissolve", "Wipe", "Slide") or remove ("") the transition into the selected panel
    SetTransition(String),
    LayerKeyAdd,
    TimelineFit,
    ExportPdf,
    ExportPdfDialog,
    ExportBitmap,
    ExportAudio,
    ExportLayout,
    ExportCurrentImage,
    ExportMp4,
    ExportMovie,
    ToggleRevised,
    Quit,
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    Delete,
    SelectAll,
    Deselect,
    ZoomIn,
    ZoomOut,
    Fit,
    ResetPan,
    ResetView,
    ResetRotation,
    ResetZoom,
    RotateCW,
    RotateCCW,
    ToggleFullscreen,
    ToggleOnion,
    ToggleLightTable,
    /// Pencil settings menus (shape, presets, textures)
    Pencil(crate::pencil::PencilAct),
    /// Brush settings menus (presets, tips, stencil mode...)
    Brush(crate::brushui::BrushAct),
    /// Layer Transform snapping menu actions
    Lt(crate::ltui::LtAct),
    PivotReset,
    PivotCenter,
    /// Layer toolbar: lock or unlock the selected layers
    ToggleLockLayers,
    /// Layer toolbar: open the Spread Layer Motion window
    SpreadMotionDialog,
    /// alignment guides: new (vertical?), show, lock, clear, snap to them
    GuideNew(bool),
    GuideShow,
    GuideLock,
    GuideClear,
    GuideSnap,
    /// Tools > Transform: 0 Rotate 90 CW, 1 Rotate 90 CCW, 2 Rotate 180, 3 Flip H, 4 Flip V
    TransformSel(u8),
    Flatten,
    GroupDrawing,
    UngroupDrawing,
    /// Convert: true = Pencil Lines to Brush Strokes, false = Brush Strokes to Pencil Lines
    ConvertStrokes(bool),
    CopyLayers,
    PasteLayerSpecial,
    /// Pen Settings toolbar: bigger (true) / smaller tip
    BumpSize(bool),
    /// Tool Presets toolbar: the Brush with one of its presets
    BrushPreset(usize),
    /// spread the selected layer's motion over the next panels of the scene (None = all of them)
    SpreadMotion(Option<u32>),
    OnionPrev(u32),
    OnionNext(u32),
    OnionPrevMenu,
    OnionNextMenu,
    ToggleOnionSelected,
    OnionExpand,
    ToggleOnionToolbar,
    ToggleBackgroundLayer,
    ToggleToolbar(crate::docking::Toolbar),
    ToolbarMenu,
    /// a menu row that does nothing (separators, views not available yet)
    Nothing,
    /// Windows > Camera View / Stage View
    CameraView,
    StageView,
    ToggleToolsView,
    CustomizeToolbar(crate::docking::Toolbar),
    CloseView(crate::docking::View),
    FloatView(crate::docking::View),
    DockView(crate::docking::View, crate::docking::Zone),
    SwapViews(crate::docking::View, crate::docking::View),
    ViewMenu(crate::docking::View),
    AddViewMenu(crate::docking::Zone),
    RenameTab(crate::docking::View),
    CloseZone(crate::docking::Zone),
    OpenViewWindow(crate::docking::View),
    ToggleSafe,
    ShowTimeline,
    ShowThumbnails,
    ToggleGrid,
    Play,
    PlaySelection,
    FirstFrameSel,
    Stop,
    FirstPanel,
    PrevPanel,
    NextPanel,
    LastPanel,
    ToggleLoop,
    TogglePlaySound,
    ToggleCameraView,
    NewPanel,
    SmartAddPanel,
    DupPanel,
    DelPanel,
    NewTransition,
    DelTransition,
    WelcomeScreen,
    ProjectProperties,
    FindCaptions,
    NewScene,
    SplitScene,
    JoinScene,
    DupScene,
    DelScene,
    SceneEarlier,
    SceneLater,
    SplitSequence,
    JoinSequence,
    Renumber,
    NewLayer,
    Preferences,
    LoadWorkspace(String),
    SaveWorkspace,
    DeleteWorkspace,
    ShowView(crate::docking::View),
    ResetLayout,
    CamKeyBegin,
    CamKeyCurrent,
    CamKeyEnd,
    CamCopy,
    CamPaste,
    CamDeleteKey,
    CamReset,
    CamAlign,
    FunctionEditor,
    ToggleCameraToolbar,
    NewBitmapLayer,
    /// the New Layer window (true = bitmap picked)
    NewLayerDialog(bool),
    ToggleFlatTools,
    NewGroup,
    DelLayer,
    DupLayer,
    LayerUp,
    LayerDown,
    GroupLayer,
    Ungroup,
    MergeDown,
    ClearLayer,
    AddTrack,
    DelClip,
    LinkClip,
    SetTool(Tool),
    /// pick a tool from the toolbar: also shows its options in Tool Properties
    PickTool(Tool),
    Shortcuts,
    About,
}

pub const SHORTCUTS: &str = "Tools: V Select, A Contour Editor, C or Alt+T Cutter, W Select by Colour, G Edit Gradient/Texture, B Brush, J Stencil Brush, P Pencil, T Text, E Eraser, F or Alt+I Paint, N Paint Unpainted, U Unpaint, Q Close Gap, L Line, R Rectangle, O Ellipse, Y Polyline, I Dropper, H Hand, Z Zoom, M Layer Transform, Ctrl+Alt+R Rotate View.\n\
[ and ] change the brush size. Alt+click picks a colour while drawing. Paint tools: click a zone, or drag a lasso/marquee to paint every zone inside it (hold Alt for the other mode). Shift keeps shapes square and lines straight.\n\
Space: play/pause (hold it and drag on the canvas to pan). Mouse wheel zooms the canvas; middle mouse pans.\n\
Left/Right: previous/next panel. Comma/Period: step one frame. Home/End: first/last panel.\n\
Ctrl+P new panel, Ctrl+D duplicate panel, Ctrl+Del delete panel, Ctrl+Shift+P new scene.\n\
Ctrl+Z undo, Ctrl+Y redo, Ctrl+S save, Ctrl+O open, Ctrl+I import sound, Ctrl+F find in captions.\n\
Ctrl+A selects the whole layer, Enter applies a selection, Esc cancels, Del deletes a selection or sound clip.\n\
Alt+O onion skin. F2 timeline, F3 thumbnails, F4 thumbnail grid.\n\
Timeline: drag a panel's right edge to retime it, drag panels to reorder them, drag sound clips to move them, their ends to trim and the yellow line to set the volume. Ctrl+wheel zooms the timeline.";

impl App {
    pub(crate) fn file_dialog(&self) -> rfd::FileDialog {
        let mut d = rfd::FileDialog::new();
        if let Some(p) = &self.path {
            if let Some(dir) = p.parent() {
                d = d.set_directory(dir);
            }
        }
        d
    }

    pub(crate) fn start_job(&mut self, label: &str, prog: Arc<export::Progress>) {
        self.modal = Some(Modal::Job { label: label.into(), prog });
    }

    pub fn run(&mut self, cmd: Cmd) {
        let interactive = self.mode == RunMode::Normal;
        match cmd {
            Cmd::New(w, h) => {
                if self.dirty && self.path.is_some() && interactive && w < 100000 {
                    self.modal = Some(Modal::Confirm { text: "Start a new project? Unsaved changes to this one will be lost.".into(), then: Cmd::New(w + 100000, h) });
                    return;
                }
                let w = if w >= 100000 { w - 100000 } else { w };
                let fps = self.prefs.fps();
                self.load(Project::new("Untitled storyboard", w, h, fps), None);
                if interactive {
                    io::remember_last_file(None);
                }
                self.say(format!("New project ({w} x {h})"));
            }
            Cmd::Open => {
                if !interactive {
                    return;
                }
                if let Some(f) = self.file_dialog().add_filter("Scene Sketches project", &["scenesketch", "inkreel"]).pick_file() {
                    self.open_path(&f);
                }
            }
            Cmd::Save => {
                if let Some(p) = self.path.clone() {
                    match self.save_to(&p) {
                        Ok(_) => self.say(format!("Saved {}", p.display())),
                        Err(e) => self.modal = Some(Modal::Message { title: "Couldn't save".into(), text: e }),
                    }
                } else {
                    self.run(Cmd::SaveAs);
                }
            }
            Cmd::SaveAs | Cmd::Backup => {
                if !interactive {
                    return;
                }
                let backup = cmd == Cmd::Backup;
                let name = if backup { format!("{} backup.scenesketch", self.proj.name) } else { format!("{}.scenesketch", self.proj.name) };
                if let Some(mut f) = self.file_dialog().add_filter("Scene Sketches project", &["scenesketch"]).set_file_name(&name).save_file() {
                    if f.extension().is_none() {
                        f.set_extension("scenesketch");
                    }
                    if backup {
                        self.commit_pending();
                        match io::save_project(&self.proj, &f, &self.blobs) {
                            Ok(_) => self.say(format!("Backup written to {}", f.display())),
                            Err(e) => self.modal = Some(Modal::Message { title: "Couldn't write backup".into(), text: e }),
                        }
                    } else {
                        match self.save_to(&f) {
                            Ok(_) => self.say(format!("Saved {}", f.display())),
                            Err(e) => self.modal = Some(Modal::Message { title: "Couldn't save".into(), text: e }),
                        }
                    }
                }
            }
            Cmd::ImportImage => {
                if !interactive {
                    return;
                }
                if let Some(f) = self.file_dialog().add_filter("PNG picture", &["png"]).pick_file() {
                    self.import_image_file(&f);
                }
            }
            Cmd::ImportImagesAsScenes => {
                if !interactive {
                    return;
                }
                if let Some(files) = self.file_dialog_images().pick_files() {
                    self.import_images_as_scenes(&files);
                }
            }
            Cmd::ImportImagesAsLayers => {
                if !interactive {
                    return;
                }
                if let Some(files) = self.file_dialog_images().pick_files() {
                    self.import_images_as_layers(self.sel, &files);
                }
            }
            Cmd::SetTransition(k) => self.set_transition(if k.is_empty() { None } else { Some(k.as_str()) }),
            Cmd::LayerKeyAdd => self.layer_key_add(),
            Cmd::TimelineFit => {
                let w = self.docking.rects.iter().find(|r| r.0 == crate::docking::Zone::Bottom).map(|r| r.1.w).unwrap_or(screen_width());
                self.timeline_fit(w);
            }
            Cmd::ImportAudio => self.open_import_sound_dialog(interactive),
            Cmd::ExportPdf => {
                if !interactive {
                    return;
                }
                self.commit_pending();
                if let Some(mut f) = self.file_dialog().add_filter("PDF", &["pdf"]).set_file_name(format!("{}.pdf", self.proj.name)).save_file() {
                    if f.extension().is_none() {
                        f.set_extension("pdf");
                    }
                    let p = self.proj.clone();
                    let opts = self.pdf_opts;
                    let prog = export::spawn(move |pr| export::export_pdf_with(&p, &f, pr, &opts));
                    self.start_job("Exporting PDF storyboard", prog);
                }
            }
            Cmd::ExportMp4 => {
                if !interactive {
                    return;
                }
                self.commit_pending();
                if let Some(mut f) = self.file_dialog().add_filter("MP4 video", &["mp4"]).set_file_name(format!("{}.mp4", self.proj.name)).save_file() {
                    if f.extension().is_none() {
                        f.set_extension("mp4");
                    }
                    let use_ffmpeg = self.prefs.on(crate::prefs::Pref::UseFfmpeg);
                    let p = self.proj.clone();
                    let prog = export::spawn(move |pr| export::export_mp4(&p, &f, pr, use_ffmpeg));
                    self.start_job("Exporting MP4 animatic", prog);
                }
            }
            Cmd::ExportMovie => self.open_movie_dialog(),
            Cmd::ExportPdfDialog => self.open_pdf_export_dialog(),
            Cmd::ExportBitmap => self.open_bitmap_export_dialog(),
            Cmd::ExportAudio => self.open_audio_export_dialog(),
            Cmd::ExportLayout => self.open_layout_export_dialog(),
            Cmd::ExportCurrentImage => {
                if interactive {
                    self.run_current_image_export();
                }
            }
            Cmd::ToggleRevised => {
                self.checkpoint();
                let cur = self.panel().revised;
                self.panel_mut().revised = !cur;
                self.touch();
                self.say(if !cur { "Panel marked as revised (Track Changes)" } else { "Panel unmarked from Track Changes" });
            }
            Cmd::Quit => self.quit = true,
            Cmd::Undo => self.do_undo(),
            Cmd::Redo => self.do_redo(),
            Cmd::Copy | Cmd::Cut => {
                if let Some(f) = &self.floating {
                    self.clipboard = Some((f.px.clone(), f.w, f.h, f.m));
                    if cmd == Cmd::Cut {
                        self.floating = None;
                        self.touch();
                    }
                    self.say(if cmd == Cmd::Cut { "Cut selection" } else { "Copied selection" });
                }
            }
            Cmd::Paste => {
                if let Some((px, w, h, m)) = self.clipboard.clone() {
                    if !self.active_is_bitmap() {
                        return;
                    }
                    self.commit_pending();
                    self.checkpoint();
                    let tex = Texture2D::from_rgba8(w as u16, h as u16, &px);
                    self.floating = Some(Floating { px, w, h, m, orig_m: m, tex, panel: self.sel, layer: self.layer, strokes: vec![], scene_wide: false, others: vec![], pivot: None, multi: self.multi_targets() });
                    if !self.tool.selects() {
                        self.tool = Tool::Select;
                    }
                    self.touch();
                }
            }
            Cmd::Delete => {
                if self.tool == Tool::Contour && self.contour.has_selection() {
                    self.contour_delete();
                } else if let Some(f) = self.floating.take() {
                    // several panels selected: the artwork in the same box goes there too
                    if !f.multi.is_empty() {
                        self.apply_multi(&f, true);
                    }
                    self.touch();
                    self.say("Deleted selection");
                }
            }
            Cmd::SelectAll => self.select_all(false),
            Cmd::Deselect => self.commit_pending(),
            Cmd::ZoomIn => {
                if self.fe_open {
                    self.fe_zoom = (self.fe_zoom * 1.2).clamp(0.5, 4.0);
                } else {
                    let c = self.view.center;
                    self.zoom_by(1.25, c);
                }
            }
            Cmd::ZoomOut => {
                if self.fe_open {
                    self.fe_zoom = (self.fe_zoom / 1.2).clamp(0.5, 4.0);
                } else {
                    let c = self.view.center;
                    self.zoom_by(0.8, c);
                }
            }
            Cmd::Fit => self.fit_pending = true,
            Cmd::ResetPan => {
                if self.fe_open {
                    self.fe_pan = Vec2::ZERO;
                } else {
                    self.view.pan = vec2(self.proj.width as f32 / 2.0, self.proj.height as f32 / 2.0);
                    self.say("Pan reset");
                }
            }
            Cmd::ResetView => {
                if self.fe_open {
                    self.fe_pan = Vec2::ZERO;
                    self.fe_zoom = 1.0;
                } else {
                    self.view.rot = 0.0;
                    self.fit_pending = true;
                    self.say("View reset");
                }
            }
            Cmd::ResetRotation => self.view.rot = 0.0,
            Cmd::ResetZoom => {
                if self.fe_open {
                    self.fe_zoom = 1.0;
                } else {
                    let area = self.stage;
                    let (w, h) = (self.proj.width as f32, self.proj.height as f32);
                    let fit = ((area.w - 60.0) / w).min((area.h - 60.0) / h).max(0.05);
                    self.view.zoom = fit;
                    self.fit_pending = false;
                    self.say("Zoom reset");
                }
            }
            Cmd::RotateCW => {
                self.view.rot += std::f32::consts::PI / 6.0;
                self.say("Rotated view 30° clockwise");
            }
            Cmd::RotateCCW => {
                self.view.rot -= std::f32::consts::PI / 6.0;
                self.say("Rotated view 30° counter-clockwise");
            }
            Cmd::ToggleFullscreen => {
                self.fullscreen = !self.fullscreen;
                if self.mode == RunMode::Normal {
                    macroquad::miniquad::window::set_fullscreen(self.fullscreen);
                }
                self.fit_pending = true;
                self.say(if self.fullscreen { "Full screen on" } else { "Full screen off" });
            }
            Cmd::ToggleOnion => {
                self.onion = !self.onion;
                self.say(if self.onion { "Onion skin on" } else { "Onion skin off" });
            }
            Cmd::OnionPrev(n) => self.set_onion_prev(n),
            Cmd::OnionNext(n) => self.set_onion_next(n),
            Cmd::OnionPrevMenu | Cmd::OnionNextMenu => {
                let (mx, my) = mouse_position();
                let at = vec2(mx - 10.0, (my + 14.0).max(crate::panels::MENU_H + crate::panels::TOOLBAR_H));
                self.onion_menu(matches!(cmd, Cmd::OnionPrevMenu), at);
            }
            Cmd::ToggleOnionSelected => {
                self.onion_selected_only = !self.onion_selected_only;
                self.onion = true;
                self.say(if self.onion_selected_only { "Onion Skin shows only layers named like the selected layer" } else { "Onion Skin shows every layer except background layers" });
            }
            Cmd::OnionExpand => self.open_onion_expand(),
            Cmd::ToggleOnionToolbar => self.run(Cmd::ToggleToolbar(crate::docking::Toolbar::OnionSkin)),
            Cmd::ToggleToolbar(b) => {
                let on = !self.docking.layout.toolbar_shown(b);
                self.docking.layout.set_toolbar(b, on);
                self.save_layout();
                self.say(format!("{} toolbar {}", b.title(), if on { "shown" } else { "hidden" }));
            }
            Cmd::ToolbarMenu => {
                let at = self.menu_at.take().unwrap_or_else(|| mouse_position().into());
                // Customize opens the Toolbar Manager on the toolbar that was right-clicked
                let target = self.docking.tb_menu_target.take().unwrap_or(crate::docking::Toolbar::File);
                // every toolbar, ticked when it shows; a click shows or hides it; Customize... last
                use crate::docking::{Toolbar, View};
                let mut items: Vec<(String, Cmd)> = Toolbar::MENU
                    .iter()
                    .map(|b| {
                        let (on, cmd) = if *b == Toolbar::Tools { (self.docking.layout.shows(View::Tools), Cmd::ToggleToolsView) } else { (self.docking.layout.toolbar_shown(*b), Cmd::ToggleToolbar(*b)) };
                        (format!("{}{}", if on { "[x] " } else { "[ ] " }, b.title()), cmd)
                    })
                    .collect();
                items.push(("-".to_string(), Cmd::Nothing));
                items.push(("Customize...".to_string(), Cmd::CustomizeToolbar(target)));
                self.ctx_menu = Some((at, items));
            }
            Cmd::CustomizeToolbar(b) => self.open_toolbar_manager(b),
            Cmd::Nothing => {}
            Cmd::CameraView | Cmd::StageView => {
                let cam = matches!(cmd, Cmd::CameraView);
                self.docking.layout.center = crate::docking::Center::Stage;
                self.docking.layout.camera_view = cam;
                self.save_layout();
                self.say(if cam { "Camera View: the stage shows what the camera sees" } else { "Stage View" });
            }
            Cmd::ToggleToolsView => {
                if self.docking.layout.shows(crate::docking::View::Tools) {
                    self.close_view(crate::docking::View::Tools);
                } else {
                    self.show_view(crate::docking::View::Tools);
                }
            }
            Cmd::CloseView(v) => self.close_view(v),
            Cmd::FloatView(v) => self.float_view(v),
            Cmd::DockView(v, z) => self.dock_view(v, z),
            Cmd::SwapViews(a, b) => self.swap_views(a, b),
            Cmd::ViewMenu(v) => self.view_menu(v),
            Cmd::AddViewMenu(z) => self.add_view_menu(z),
            Cmd::RenameTab(v) => {
                self.rename_view = Some(v);
                let cur = self.docking.layout.tab_title(v);
                self.modal = Some(Modal::Prompt { title: "Rename Tab".into(), value: cur });
            }
            Cmd::CloseZone(z) => self.close_zone(z),
            Cmd::OpenViewWindow(v) => self.open_view_window(v),
            Cmd::ToggleBackgroundLayer => {
                let id = self.layer;
                self.toggle_background(id, false);
                let bg = self.panel().layer(id).map(|l| l.is_background()).unwrap_or(false);
                self.say(if bg { "Background layer: left out of the Onion Skin" } else { "Not a background layer: shown in the Onion Skin" });
            }
            Cmd::ToggleLockLayers => self.toggle_lock_layers(),
            Cmd::Pencil(a) => self.pencil_act(a),
            Cmd::Brush(a) => self.brush_act(a),
            Cmd::Lt(a) => self.lt_act(a),
            Cmd::PivotReset => self.lt_pivot(false),
            Cmd::PivotCenter => self.lt_pivot(true),
            Cmd::SpreadMotionDialog => self.open_spread_dialog(),
            Cmd::GuideNew(v) => self.add_guide(v),
            Cmd::GuideShow => {
                self.guides_shown = !self.guides_shown;
                self.guide_drag = None;
                self.say(if self.guides_shown { "Alignment guides shown" } else { "Alignment guides hidden (tools don't snap to them)" });
            }
            Cmd::GuideLock => {
                self.guides_locked = !self.guides_locked;
                self.guide_drag = None;
                self.say(if self.guides_locked { "Alignment guides locked" } else { "Alignment guides unlocked" });
            }
            Cmd::GuideClear => self.clear_guides(),
            Cmd::GuideSnap => {
                self.snap_guides = !self.snap_guides;
                self.say(if self.snap_guides { "Snap to Alignment Guides: on for every tool" } else { "Snap to Alignment Guides: off" });
            }
            Cmd::TransformSel(op) => self.transform_selection(op),
            Cmd::Flatten => self.flatten_cmd(),
            Cmd::GroupDrawing => self.group_drawing(),
            Cmd::UngroupDrawing => self.ungroup_drawing(),
            Cmd::ConvertStrokes(b) => self.convert_strokes(b),
            Cmd::CopyLayers => self.copy_layers(),
            Cmd::PasteLayerSpecial => self.open_paste_special(),
            Cmd::BumpSize(up) => self.bump_size(if up { 1.0 } else { -1.0 }),
            Cmd::BrushPreset(i) => {
                self.run(Cmd::PickTool(Tool::Brush));
                self.apply_brush_preset_new(i);
            }
            Cmd::SpreadMotion(n) => self.spread_layer_motion(n),
            Cmd::ToggleLightTable => {
                self.light_table = !self.light_table;
                self.say(if self.light_table { "Light Table on: other layers are washed out" } else { "Light Table off" });
            }
            Cmd::ToggleSafe => self.safe_area = !self.safe_area,
            Cmd::ShowTimeline => self.dock_tab = DockTab::Timeline,
            Cmd::ShowThumbnails => self.dock_tab = DockTab::Thumbnails,
            Cmd::ToggleGrid => self.grid_view = !self.grid_view,
            Cmd::CamKeyBegin => self.cam_add_key(0, "at the beginning of the panel"),
            Cmd::CamKeyCurrent => {
                let lf = self.cam_local_frame();
                self.cam_add_key(lf, "at the playhead")
            }
            Cmd::CamKeyEnd => {
                let end = self.panel().duration.saturating_sub(1);
                self.cam_add_key(end, "at the end of the panel")
            }
            Cmd::CamCopy => self.cam_copy(),
            Cmd::CamPaste => self.cam_paste_fit(),
            Cmd::CamDeleteKey => self.cam_delete_key(),
            Cmd::CamReset => self.cam_reset_scene(),
            Cmd::CamAlign => self.cam_align_with_stage(),
            Cmd::FunctionEditor => self.fe_open = true,
            Cmd::ToggleCameraToolbar => self.run(Cmd::ToggleToolbar(crate::docking::Toolbar::Camera)),
            Cmd::ToggleFlatTools => self.toggle_flat_tools(),
            Cmd::ShowView(v) => self.show_view(v),
            Cmd::ResetLayout => self.reset_layout(),
            Cmd::Preferences => self.open_prefs(),
            Cmd::LoadWorkspace(n) => self.load_workspace(&n),
            Cmd::SaveWorkspace => {
                let v = if crate::workspaces::BUILTIN.contains(&self.workspace_name.as_str()) { format!("My {}", self.workspace_name) } else { self.workspace_name.clone() };
                self.modal = Some(Modal::Prompt { title: "Save Workspace As".into(), value: v });
            }
            Cmd::DeleteWorkspace => self.delete_workspace(),
            Cmd::Play => self.play(),
            Cmd::PlaySelection => self.play_selection(),
            Cmd::FirstFrameSel => {
                let f = self.proj.panel_start(self.sel);
                self.scrub_to(f);
            }
            Cmd::Stop => self.stop(),
            Cmd::FirstPanel | Cmd::PrevPanel | Cmd::NextPanel | Cmd::LastPanel => {
                let refs = self.proj.refs();
                let i = self.proj.flat_index(self.sel);
                let j = match cmd {
                    Cmd::FirstPanel => 0,
                    Cmd::PrevPanel => i.saturating_sub(1),
                    Cmd::NextPanel => (i + 1).min(refs.len() - 1),
                    _ => refs.len() - 1,
                };
                if self.playing {
                    self.pause();
                }
                self.select_panel(refs[j].id);
            }
            Cmd::ToggleLoop => self.looping = !self.looping,
            Cmd::TogglePlaySound => {
                let on = !self.prefs.on(crate::prefs::Pref::PlaySound);
                self.prefs.set_value(crate::prefs::Pref::PlaySound, if on { 1.0 } else { 0.0 });
                self.say(if on { "Playback sound on" } else { "Playback sound muted" });
            }
            Cmd::ToggleCameraView => {
                let cam = !self.docking.layout.camera_view;
                self.run(if cam { Cmd::CameraView } else { Cmd::StageView });
            }
            Cmd::NewPanel => {
                self.commit_pending();
                self.checkpoint();
                let id = self.proj.add_panel_after(self.sel);
                self.select_panel(id);
                self.touch();
                self.say("New panel");
            }
            Cmd::SmartAddPanel => {
                self.commit_pending();
                self.checkpoint();
                let cur = self.panel().clone();
                let id = self.proj.add_panel_after(self.sel);
                // keep the background layers' artwork from the current panel
                let bgs: Vec<Layer> = cur.layers.iter().filter(|l| l.is_background() && l.kind.drawable()).map(|l| {
                    let mut nl = l.clone();
                    nl.id = new_id();
                    nl.parent = None;
                    nl.strokes = Arc::new(l.strokes.iter().map(|s| {
                        let mut ns = s.clone();
                        ns.id = new_id();
                        ns
                    }).collect());
                    nl
                }).collect();
                if !bgs.is_empty() {
                    if let Some(np) = self.proj.panel_mut(id) {
                        np.layers.retain(|l| l.name != "BG");
                        np.layers.extend(bgs);
                    }
                }
                self.select_panel(id);
                self.touch();
                self.say("Smart Add Panel: new panel keeping background layers");
            }
            Cmd::NewTransition => self.set_transition(Some("Dissolve")),
            Cmd::DelTransition => self.set_transition(None),
            Cmd::WelcomeScreen => self.open_welcome_screen(),
            Cmd::ProjectProperties => {
                self.proj_dlg = Some((self.proj.name.clone(), self.proj.width.to_string(), self.proj.height.to_string(), self.proj.fps));
            }
            Cmd::FindCaptions => {
                self.find_dlg = true;
            }
            Cmd::DupPanel => {
                self.commit_pending();
                self.checkpoint();
                let id = self.proj.duplicate_panel(self.sel);
                self.select_panel(id);
                self.touch();
                self.say("Duplicated panel");
            }
            Cmd::DelPanel => {
                self.commit_pending();
                if self.proj.panel_count() <= 1 {
                    self.say("A storyboard needs at least one panel");
                    return;
                }
                self.checkpoint();
                if let Some(next) = self.proj.delete_panel(self.sel) {
                    self.sel = next;
                    self.fix_selection();
                    self.frame = self.proj.panel_start(next);
                }
                self.touch();
                self.say("Deleted panel");
            }
            Cmd::NewScene => {
                self.commit_pending();
                self.checkpoint();
                let id = self.proj.new_scene_after(self.sel);
                self.select_panel(id);
                self.touch();
                self.say("New scene");
            }
            Cmd::SplitScene => {
                self.checkpoint();
                if self.proj.split_scene_at(self.sel) {
                    self.touch();
                    self.say("A new scene starts at this panel");
                } else {
                    self.undo.pop();
                    self.say("This panel already starts a scene");
                }
            }
            Cmd::JoinScene => {
                self.checkpoint();
                if self.proj.join_scene_with_previous(self.sel) {
                    self.touch();
                    self.say("Joined with the previous scene");
                } else {
                    self.undo.pop();
                }
            }
            Cmd::DupScene => {
                self.commit_pending();
                self.checkpoint();
                let id = self.proj.duplicate_scene(self.sel);
                self.select_panel(id);
                self.touch();
            }
            Cmd::DelScene => {
                self.commit_pending();
                self.checkpoint();
                match self.proj.delete_scene(self.sel) {
                    Some(n) => {
                        self.sel = n;
                        self.fix_selection();
                        self.frame = self.proj.panel_start(n);
                        self.touch();
                    }
                    None => {
                        self.undo.pop();
                        self.say("A storyboard needs at least one scene");
                    }
                }
            }
            Cmd::SceneEarlier | Cmd::SceneLater => {
                self.checkpoint();
                if self.proj.move_scene(self.sel, if cmd == Cmd::SceneEarlier { -1 } else { 1 }) {
                    self.frame = self.proj.panel_start(self.sel);
                    self.touch();
                } else {
                    self.undo.pop();
                }
            }
            Cmd::SplitSequence => {
                self.checkpoint();
                if self.proj.split_sequence_at(self.sel) {
                    self.touch();
                    self.say("A new sequence starts at this scene");
                } else {
                    self.undo.pop();
                    self.say("This scene already starts a sequence");
                }
            }
            Cmd::JoinSequence => {
                self.checkpoint();
                if self.proj.join_sequence_with_previous(self.sel) {
                    self.touch();
                } else {
                    self.undo.pop();
                }
            }
            Cmd::Renumber => {
                self.checkpoint();
                self.proj.renumber_scenes();
                self.touch();
            }
            Cmd::NewLayerDialog(b) => self.open_new_layer(b),
            Cmd::NewLayer | Cmd::NewBitmapLayer | Cmd::NewGroup => {
                self.commit_pending();
                self.checkpoint();
                let layer = self.layer;
                let density = self.new_density.clamp(1.0, 4.0);
                let p = self.panel_mut();
                let idx = p.layers.iter().position(|l| l.id == layer).unwrap_or(0);
                let parent = p.layers.get(idx).and_then(|l| if l.kind == LayerKind::Group { Some(l.id) } else { l.parent });
                let n = p.layers.len() + 1;
                let mut nl = match cmd {
                    Cmd::NewGroup => Layer::group(&format!("Group {n}")),
                    Cmd::NewBitmapLayer => {
                        let mut b = Layer::bitmap(&format!("Bitmap {n}"));
                        b.density = density;
                        b
                    }
                    _ => Layer::vector(&format!("Layer {n}")),
                };
                nl.parent = parent;
                let nid = nl.id;
                p.layers.insert(idx, nl);
                self.layer = nid;
                self.touch();
            }
            Cmd::DelLayer => {
                self.commit_pending();
                let layer = self.layer;
                if self.panel().layers.len() <= 1 {
                    self.say("A panel needs at least one layer");
                    return;
                }
                self.checkpoint();
                let p = self.panel_mut();
                let idx = p.layers.iter().position(|l| l.id == layer).unwrap_or(0);
                // children of a deleted group move up a level
                let par = p.layers[idx].parent;
                for l in p.layers.iter_mut() {
                    if l.parent == Some(layer) {
                        l.parent = par;
                    }
                }
                p.layers.remove(idx);
                let next = p.layers.get(idx.min(p.layers.len() - 1)).map(|l| l.id).unwrap_or(0);
                self.layer = next;
                self.touch();
            }
            Cmd::DupLayer => {
                self.commit_pending();
                let layer = self.layer;
                self.checkpoint();
                let p = self.panel_mut();
                if let Some(idx) = p.layers.iter().position(|l| l.id == layer) {
                    let mut l = p.layers[idx].deep_clone_new_id();
                    l.name = format!("{} copy", l.name);
                    let nid = l.id;
                    p.layers.insert(idx, l);
                    self.layer = nid;
                }
                self.touch();
            }
            Cmd::LayerUp | Cmd::LayerDown => {
                self.commit_pending();
                let layer = self.layer;
                self.checkpoint();
                let up = cmd == Cmd::LayerUp;
                let p = self.panel_mut();
                if let Some(idx) = p.layers.iter().position(|l| l.id == layer) {
                    let par = p.layers[idx].parent;
                    let sib: Vec<usize> = p.layers.iter().enumerate().filter(|(_, l)| l.parent == par).map(|(i, _)| i).collect();
                    let k = sib.iter().position(|&i| i == idx).unwrap();
                    if up && k > 0 {
                        p.layers.swap(idx, sib[k - 1]);
                    } else if !up && k + 1 < sib.len() {
                        p.layers.swap(idx, sib[k + 1]);
                    } else if let Some(pid) = par {
                        // step out of the group
                        let gp = p.layer(pid).and_then(|g| g.parent);
                        p.layers[idx].parent = gp;
                    }
                }
                self.touch();
            }
            Cmd::GroupLayer => {
                self.commit_pending();
                let layer = self.layer;
                self.checkpoint();
                let p = self.panel_mut();
                if let Some(idx) = p.layers.iter().position(|l| l.id == layer) {
                    let mut g = Layer::group(&format!("Group {}", p.layers.len() + 1));
                    g.parent = p.layers[idx].parent;
                    p.layers[idx].parent = Some(g.id);
                    p.layers.insert(idx, g);
                }
                self.touch();
            }
            Cmd::Ungroup => {
                let layer = self.layer;
                let p = self.panel();
                let gid = match p.layer(layer) {
                    Some(l) if l.kind == LayerKind::Group => Some(l.id),
                    Some(l) => l.parent,
                    None => None,
                };
                if let Some(gid) = gid {
                    self.checkpoint();
                    let p = self.panel_mut();
                    let gpar = p.layer(gid).and_then(|g| g.parent);
                    for l in p.layers.iter_mut() {
                        if l.parent == Some(gid) {
                            l.parent = gpar;
                        }
                    }
                    p.layers.retain(|l| l.id != gid);
                    self.fix_selection();
                    self.touch();
                }
            }
            Cmd::MergeDown => {
                self.commit_pending();
                let layer = self.layer;
                let (w, h) = (self.proj.width, self.proj.height);
                let p = self.panel();
                let Some(idx) = p.layers.iter().position(|l| l.id == layer) else { return };
                if !p.layers[idx].kind.drawable() {
                    return;
                }
                let par = p.layers[idx].parent;
                let below = p.layers.iter().enumerate().skip(idx + 1).find(|(_, l)| l.parent == par && l.kind.drawable()).map(|(i, _)| i);
                if let Some(bi) = below {
                    self.checkpoint();
                    let p = self.panel_mut();
                    let top = p.layers[idx].clone();
                    let bl = &mut p.layers[bi];
                    bl.bake();
                    if let Some(tp) = &top.pixels {
                        let dst = Arc::make_mut(bl.pixels.get_or_insert_with(|| Arc::new(vec![0; (w * h * 4) as usize])));
                        for (d, s) in dst.chunks_exact_mut(4).zip(tp.chunks_exact(4)) {
                            if s[3] == 0 {
                                continue;
                            }
                            let sa = s[3] as f32 / 255.0 * top.opacity;
                            let da = d[3] as f32 / 255.0;
                            let oa = sa + da * (1.0 - sa);
                            for k in 0..3 {
                                d[k] = ((s[k] as f32 * sa + d[k] as f32 * da * (1.0 - sa)) / oa) as u8;
                            }
                            d[3] = (oa * 255.0) as u8;
                        }
                        bl.version = new_version();
                    }
                    let bid = bl.id;
                    p.layers.remove(idx);
                    self.layer = bid;
                    self.touch();
                }
            }
            Cmd::ClearLayer => {
                self.commit_pending();
                let (sel, layer) = (self.sel, self.layer);
                self.checkpoint();
                if let Some(l) = self.proj.panel_mut(sel).and_then(|p| p.layer_mut(layer)) {
                    l.pixels = None;
                    l.base = None;
                    l.strokes = Arc::new(vec![]);
                    l.version = new_version();
                }
                self.touch();
            }
            Cmd::AddTrack => {
                self.checkpoint();
                let n = self.proj.audio_tracks.len() + 1;
                self.proj.audio_tracks.push(AudioTrack { id: new_id(), name: format!("A{n}"), muted: false, solo: false, locked: false, clips: vec![] });
                self.sel_track = n - 1;
                self.dock_tab = DockTab::Timeline;
                self.show_view(crate::docking::View::Timeline);
                self.touch();
                self.say(format!("Added audio track A{n}"));
            }
            Cmd::DelClip => {
                if let Some(c) = self.sel_clip {
                    self.checkpoint();
                    for t in self.proj.audio_tracks.iter_mut() {
                        t.clips.retain(|x| x.id != c);
                    }
                    self.sel_clip = None;
                    self.touch();
                } else if self.sel_vclip.is_some() {
                    self.delete_vclip();
                }
            }
            Cmd::LinkClip => {
                if let Some(cid) = self.sel_clip {
                    self.checkpoint();
                    let fps = self.proj.fps as f64;
                    let start = self.proj.clip(cid).map(|c| c.start).unwrap_or(0.0);
                    let linked = self.proj.clip(cid).map(|c| c.linked_panel.is_some()).unwrap_or(false);
                    let (pid, pstart) = self.proj.panel_at_frame((start * fps).floor() as u32);
                    if let Some(c) = self.proj.clip_mut(cid) {
                        if linked {
                            c.linked_panel = None;
                        } else {
                            c.linked_panel = Some(pid);
                            c.link_offset = start - pstart as f64 / fps;
                        }
                    }
                    self.touch();
                    self.say(if linked { "Sound clip unlinked: it stays at its time" } else { "Sound clip linked: it now follows its panel" });
                }
            }
            Cmd::SetTool(t) => self.set_tool(t),
            Cmd::PickTool(t) => {
                self.set_tool(t);
                if self.tool == t {
                    self.show_view(crate::docking::View::ToolProps);
                }
            }
            Cmd::Shortcuts => self.shortcuts_dlg = Some((String::new(), None, false)),
            Cmd::About => {
                self.modal = Some(Modal::Message {
                    title: "About Scene Sketches".into(),
                    text: format!(
                        "Scene Sketches 0.1 - storyboards and animatics.\n\nDraw panels, organise them into scenes and sequences, time them against sound and export a PDF and an MP4 for review.\n\nVideo export: {}.",
                        if audio::ffmpeg_available() { "FFmpeg found (H.264 video + AAC sound)" } else { "built-in H.264 writer (install FFmpeg to get sound inside the MP4)" }
                    ),
                })
            }
        }
    }

    pub fn menus(&self) -> Vec<(&'static str, Vec<(String, &'static str, Cmd)>)> {
        let t = |s: &str| s.to_string();
        vec![
            (
                "File",
                vec![
                    (t("New Project (1280 x 720)"), "Ctrl+N", Cmd::New(1280, 720)),
                    (t("New Project (1920 x 1080)"), "", Cmd::New(1920, 1080)),
                    (t("Open..."), "Ctrl+O", Cmd::Open),
                    (t("Save"), "Ctrl+S", Cmd::Save),
                    (t("Save As..."), "Ctrl+Shift+S", Cmd::SaveAs),
                    (t("Back Up to File..."), "", Cmd::Backup),
                    (t("Import > Images as Scenes..."), "", Cmd::ImportImagesAsScenes),
                    (t("Import > Images as Layers..."), "", Cmd::ImportImagesAsLayers),
                    (t("Import > Sound Clip..."), "Ctrl+I", Cmd::ImportAudio),
                    (t("Export > PDF..."), "", Cmd::ExportPdfDialog),
                    (t("Export > Movie..."), "", Cmd::ExportMovie),
                    (t("Export > Bitmap..."), "", Cmd::ExportBitmap),
                    (t("Export > Audio..."), "", Cmd::ExportAudio),
                    (t("Export > Layout..."), "", Cmd::ExportLayout),
                    (t("Export > Export Current Image..."), "", Cmd::ExportCurrentImage),
                    (t("Export > Quick PDF..."), "", Cmd::ExportPdf),
                    (t("Quit"), "", Cmd::Quit),
                ],
            ),
            (
                "Edit",
                vec![
                    (t("Undo"), "Ctrl+Z", Cmd::Undo),
                    (t("Redo"), "Ctrl+Y", Cmd::Redo),
                    (t("Cut"), "Ctrl+X", Cmd::Cut),
                    (t("Copy"), "Ctrl+C", Cmd::Copy),
                    (t("Paste"), "Ctrl+V", Cmd::Paste),
                    (t("Delete Selection"), "Del", Cmd::Delete),
                    (t("Select All"), "Ctrl+A", Cmd::SelectAll),
                    (t("Deselect"), "Esc", Cmd::Deselect),
                    (t("-"), "", Cmd::Nothing),
                    (t("Group Drawing Selection"), "", Cmd::GroupDrawing),
                    (t("Ungroup Drawings"), "", Cmd::UngroupDrawing),
                    (t("-"), "", Cmd::Nothing),
                    (t("Keyboard Shortcuts..."), "F1", Cmd::Shortcuts),
                    (t("Preferences..."), "Ctrl+U", Cmd::Preferences),
                ],
            ),
            (
                "View",
                vec![
                    (t("Zoom In"), "2", Cmd::ZoomIn),
                    (t("Zoom Out"), "1", Cmd::ZoomOut),
                    (t("Fit to Window"), "Ctrl+0", Cmd::Fit),
                    (t("Reset Pan"), "Shift+N", Cmd::ResetPan),
                    (t("Reset View"), "Shift+M", Cmd::ResetView),
                    (t("Reset Rotation"), "Shift+X", Cmd::ResetRotation),
                    (t("Reset Zoom"), "Shift+Z", Cmd::ResetZoom),
                    (t("Rotate View CW (30°)"), "Alt+Shift+V", Cmd::RotateCW),
                    (t("Rotate View CCW (30°)"), "Alt+Shift+C", Cmd::RotateCCW),
                    (t("Toggle Full Screen"), "Ctrl+Alt+Shift+F", Cmd::ToggleFullscreen),
                    (t("-"), "", Cmd::Nothing),
                    (format!("Light Table: {}", if self.light_table { "On" } else { "Off" }), "Shift+L", Cmd::ToggleLightTable),
                    (format!("Onion Skin > {} Onion Skin", if self.onion { "Hide" } else { "Show" }), "Alt+O", Cmd::ToggleOnion),
                    (t("Onion Skin > No Previous Panels"), "", Cmd::OnionPrev(0)),
                    (t("Onion Skin > Previous Panel"), "", Cmd::OnionPrev(1)),
                    (t("Onion Skin > Previous Two Panels"), "", Cmd::OnionPrev(2)),
                    (t("Onion Skin > Previous Three Panels"), "", Cmd::OnionPrev(3)),
                    (t("Onion Skin > No Next Panels"), "", Cmd::OnionNext(0)),
                    (t("Onion Skin > Next Panel"), "", Cmd::OnionNext(1)),
                    (t("Onion Skin > Next Two Panels"), "", Cmd::OnionNext(2)),
                    (t("Onion Skin > Next Three Panels"), "", Cmd::OnionNext(3)),
                    (format!("Onion Skin > Show Only the Selected Layers: {}", if self.onion_selected_only { "On" } else { "Off" }), "", Cmd::ToggleOnionSelected),
                    (t("Onion Skin > Expand Onion Skin..."), "", Cmd::OnionExpand),
                    (format!("{} Safe Areas", if self.safe_area { "Hide" } else { "Show" }), "", Cmd::ToggleSafe),
                    (t("Alignment Guides > New Horizontal Alignment Guide"), "", Cmd::GuideNew(false)),
                    (t("Alignment Guides > New Vertical Alignment Guide"), "", Cmd::GuideNew(true)),
                    (format!("Alignment Guides > {}Show Alignment Guides", if self.guides_shown { "[x] " } else { "[ ] " }), "", Cmd::GuideShow),
                    (format!("Alignment Guides > {}Lock Alignment Guides", if self.guides_locked { "[x] " } else { "[ ] " }), "", Cmd::GuideLock),
                    (format!("Alignment Guides > {}Snap to Alignment Guides", if self.snap_guides { "[x] " } else { "[ ] " }), "", Cmd::GuideSnap),
                    (t("Alignment Guides > Clear Alignment Guides"), "", Cmd::GuideClear),
                    (t("Timeline"), "F2", Cmd::ShowTimeline),
                    (t("Thumbnails Strip"), "F3", Cmd::ShowThumbnails),
                    (t("Thumbnail Grid (all panels)"), "F4", Cmd::ToggleGrid),
                    (format!("Flat Tools Toolbar: {}", if self.flat_tools { "On" } else { "Off" }), "", Cmd::ToggleFlatTools),
                ],
            ),
            (
                "Play",
                vec![
                    (t("Play / Pause"), "Space", Cmd::Play),
                    (t("Play Selection"), "", Cmd::PlaySelection),
                    (t("Go to First Frame of Selection"), "", Cmd::FirstFrameSel),
                    (t("Stop"), "", Cmd::Stop),
                    (t("First Panel"), "Home", Cmd::FirstPanel),
                    (t("Previous Panel"), "Left", Cmd::PrevPanel),
                    (t("Next Panel"), "Right", Cmd::NextPanel),
                    (t("Last Panel"), "End", Cmd::LastPanel),
                    (format!("Loop: {}", if self.looping { "On" } else { "Off" }), "", Cmd::ToggleLoop),
                    (format!("{}Audio Playback", if self.prefs.on(crate::prefs::Pref::PlaySound) { "[x] " } else { "[ ] " }), "", Cmd::TogglePlaySound),
                ],
            ),
            (
                "Storyboard",
                vec![
                    (t("New > New Panel"), "Ctrl+P", Cmd::NewPanel),
                    (t("New > Smart Add Panel"), "", Cmd::SmartAddPanel),
                    (t("New > New Scene"), "Ctrl+Shift+P", Cmd::NewScene),
                    (t("New > New Audio Track"), "", Cmd::AddTrack),
                    (t("Duplicate Panel"), "Ctrl+D", Cmd::DupPanel),
                    (t("Delete Panel"), "Ctrl+Del", Cmd::DelPanel),
                    (t("Start New Scene Here"), "", Cmd::SplitScene),
                    (t("Join Scene with Previous"), "", Cmd::JoinScene),
                    (t("Duplicate Scene"), "", Cmd::DupScene),
                    (t("Delete Scene"), "", Cmd::DelScene),
                    (t("Move Scene Earlier"), "", Cmd::SceneEarlier),
                    (t("Move Scene Later"), "", Cmd::SceneLater),
                    (t("Start New Sequence Here"), "", Cmd::SplitSequence),
                    (t("Join Sequence with Previous"), "", Cmd::JoinSequence),
                    (t("New Transition"), "", Cmd::NewTransition),
                    (t("Delete Transition"), "", Cmd::DelTransition),
                    (t("Renumber Scenes"), "", Cmd::Renumber),
                    (format!("Track Changes: {}", if self.panel().revised { "Revised" } else { "Off" }), "", Cmd::ToggleRevised),
                    (t("-"), "", Cmd::Nothing),
                    (t("Project Properties..."), "", Cmd::ProjectProperties),
                ],
            ),
            (
                "Layer",
                vec![
                    (t("New Layer..."), "Ctrl+Shift+L", Cmd::NewLayerDialog(false)),
                    (t("New Vector Layer"), "Ctrl+L", Cmd::NewLayer),
                    (t("New Bitmap Layer..."), "", Cmd::NewLayerDialog(true)),
                    (t("New Group"), "", Cmd::NewGroup),
                    (t("Toggle Background Layers"), "", Cmd::ToggleBackgroundLayer),
                    (t("Duplicate Layer"), "", Cmd::DupLayer),
                    (t("Delete Layer"), "", Cmd::DelLayer),
                    (t("Lock/Unlock Layers"), "", Cmd::ToggleLockLayers),
                    (t("Spread Layer Motion..."), "", Cmd::SpreadMotionDialog),
                    (t("Move Layer Up"), "Ctrl+]", Cmd::LayerUp),
                    (t("Move Layer Down"), "Ctrl+[", Cmd::LayerDown),
                    (t("Put Layer in a Group"), "Ctrl+G", Cmd::GroupLayer),
                    (t("Ungroup"), "", Cmd::Ungroup),
                    (t("Merge Down"), "", Cmd::MergeDown),
                    (t("Clear Layer"), "", Cmd::ClearLayer),
                    (t("Copy Layers"), "", Cmd::CopyLayers),
                    (format!("{}Paste Layer Special...", if self.selected_panels().len() > 1 { "" } else { "~" }), "", Cmd::PasteLayerSpecial),
                    (t("Pivot > Reset Pivot"), "", Cmd::PivotReset),
                    (t("Pivot > Center Pivot on Selection"), "", Cmd::PivotCenter),
                ],
            ),
            (
                "Camera",
                vec![
                    (t("Camera Tool"), "Alt+4", Cmd::SetTool(Tool::Camera)),
                    (t("Add Keyframe at Beginning of Current Panel"), "", Cmd::CamKeyBegin),
                    (t("Add Keyframe at Current Frame"), "", Cmd::CamKeyCurrent),
                    (t("Add Keyframe at End of Current Panel"), "", Cmd::CamKeyEnd),
                    (t("Align Camera Key with Stage View Position"), "", Cmd::CamAlign),
                    (t("Copy Camera from Selected Panel"), "", Cmd::CamCopy),
                    (t("Paste and Fit on Selected Panel"), "", Cmd::CamPaste),
                    (t("Delete Keyframe at Playhead"), "", Cmd::CamDeleteKey),
                    (t("Reset Camera"), "", Cmd::CamReset),
                    (t("Function Editor..."), "", Cmd::FunctionEditor),
                ],
            ),
            (
                "Clips",
                vec![
                    (t("Import Sound Clips..."), "Ctrl+I", Cmd::ImportAudio),
                    (t("Import Image..."), "", Cmd::ImportImage),
                    (t("New Audio Track"), "", Cmd::AddTrack),
                    (t("Link/Unlink Clip to Panel"), "", Cmd::LinkClip),
                    (t("Delete Clip"), "Del", Cmd::DelClip),
                ],
            ),
            (
                "Caption",
                vec![
                    (t("Search Captions..."), "Ctrl+F", Cmd::FindCaptions),
                    (t("Show Captions"), "", Cmd::ShowView(crate::docking::View::Panel)),
                ],
            ),
            ("Tools", {
                let mut v: Vec<(String, &'static str, Cmd)> = vec![
                    (t("Transform > Rotate 90 CW"), "", Cmd::TransformSel(0)),
                    (t("Transform > Rotate 90 CCW"), "", Cmd::TransformSel(1)),
                    (t("Transform > Rotate 180"), "", Cmd::TransformSel(2)),
                    (t("Transform > Flip Horizontal"), "Alt+H", Cmd::TransformSel(3)),
                    (t("Transform > Flip Vertical"), "Alt+V", Cmd::TransformSel(4)),
                    (t("Flatten"), "Alt+Shift+F", Cmd::Flatten),
                    (t("Convert > Pencil Lines to Brush Strokes"), "", Cmd::ConvertStrokes(true)),
                    (t("Convert > Brush Strokes to Pencil Lines"), "", Cmd::ConvertStrokes(false)),
                    (t("-"), "", Cmd::Nothing),
                ];
                v.extend(Tool::ALL.iter().map(|t| (t.name().to_string(), t.key(), Cmd::SetTool(*t))));
                v
            }),
            ("Windows", self.windows_menu()),
            ("Help", vec![(t("Show Welcome Screen"), "", Cmd::WelcomeScreen), (t("Keyboard Shortcuts"), "F1", Cmd::Shortcuts), (t("About Scene Sketches"), "", Cmd::About)]),
        ]
    }

    /// Windows menu: Workspace and Toolbars submenus, the views A-Z, Restore Default Workspace.
    /// ("Name > item" entries form a submenu, "-" is a separator, "~" greys an item out,
    /// "[x] " / "[ ] " show a tick.)
    pub fn windows_menu(&self) -> Vec<(String, &'static str, Cmd)> {
        use crate::docking::{Toolbar, View};
        let tick = |on: bool| if on { "[x] " } else { "[ ] " };
        let mut v: Vec<(String, &'static str, Cmd)> = vec![];
        for n in self.workspace_names() {
            let current = n == self.workspace_name;
            v.push((format!("Workspace > {}{}", tick(current), n), "", Cmd::LoadWorkspace(n)));
        }
        v.push(("Workspace > -".into(), "", Cmd::Nothing));
        v.push(("Workspace > Save Workspace As...".into(), "", Cmd::SaveWorkspace));
        v.push(("Workspace > Delete Current Workspace".into(), "", Cmd::DeleteWorkspace));
        for b in Toolbar::ROW {
            v.push((format!("Toolbars > {}{}", tick(self.docking.layout.toolbar_shown(b)), b.title()), "", Cmd::ToggleToolbar(b)));
        }
        v.push((format!("Toolbars > {}Tools", tick(self.docking.layout.shows(View::Tools))), "", Cmd::ToggleToolsView));
        v.push((format!("Toolbars > {}Layer", tick(self.docking.layout.toolbar_shown(Toolbar::Layer))), "", Cmd::ToggleToolbar(Toolbar::Layer)));
        v.push((format!("Toolbars > {}Flat Tools", tick(self.flat_tools)), "", Cmd::ToggleFlatTools));
        v.push(("Toolbars > -".into(), "", Cmd::Nothing));
        v.push(("Toolbars > Toolbar Manager...".into(), "", Cmd::CustomizeToolbar(Toolbar::Storyboard)));
        v.push(("-".into(), "", Cmd::Nothing));
        let later = "not available yet";
        let views: Vec<(&str, &'static str, Cmd)> = vec![
            ("~3D Graph", later, Cmd::Nothing),
            ("Camera View", "", Cmd::CameraView),
            ("Colour", "", Cmd::OpenViewWindow(View::Colour)),
            ("~Effect Stack", later, Cmd::Nothing),
            ("Function Editor", "", Cmd::FunctionEditor),
            ("~Guides", later, Cmd::Nothing),
            ("Layers", "", Cmd::OpenViewWindow(View::Layers)),
            ("~Library", later, Cmd::Nothing),
            ("Message Log", "", Cmd::OpenViewWindow(View::MessageLog)),
            ("~Model", later, Cmd::Nothing),
            ("Panel", "", Cmd::OpenViewWindow(View::Panel)),
            ("Panel PDF Options", "", Cmd::OpenViewWindow(View::PdfOptions)),
            ("PDF Export", "", Cmd::OpenViewWindow(View::PdfExport)),
            ("Pitch Mode View", "", Cmd::LoadWorkspace("Pitch Mode".into())),
            ("Project Management", "", Cmd::OpenViewWindow(View::Project)),
            ("~Script Editor", later, Cmd::Nothing),
            ("Side View", "", Cmd::OpenViewWindow(View::Side)),
            ("Stage View", "", Cmd::StageView),
            ("Storyboard", "", Cmd::OpenViewWindow(View::Storyboard)),
            ("Thumbnails", "", Cmd::OpenViewWindow(View::Thumbnails)),
            ("Timeline", "", Cmd::OpenViewWindow(View::Timeline)),
            ("Tool Properties", "", Cmd::OpenViewWindow(View::ToolProps)),
            ("Top View", "", Cmd::OpenViewWindow(View::Top)),
        ];
        for (l, sc, c) in views {
            v.push((l.to_string(), sc, c));
        }
        v.push(("-".into(), "", Cmd::Nothing));
        v.push(("Restore Default Workspace".into(), "", Cmd::ResetLayout));
        v
    }

    pub fn shortcuts(&mut self, ui: &mut Ui) {
        if ui.focus != 0 || self.text_edit.is_some() || self.modal.is_some() || self.rename_layer.is_some() || self.prefs_open {
            return;
        }
        let i = ui.inp.clone();
        let k = |c: KeyCode| i.key(c);
        let mut cmd: Option<Cmd> = None;
        if let Some(combo) = capture_key_combo(&i) {
            if let Some((name, _)) = self.custom_keys.iter().find(|(_, v)| v.as_str() == combo.as_str()) {
                if let Some(c) = command_for_shortcut_name(name) {
                    self.run(c);
                    return;
                }
            }
        }
        if i.ctrl {
            if i.alt && i.shift && k(KeyCode::F) {
                cmd = Some(Cmd::ToggleFullscreen);
            } else if k(KeyCode::Z) {
                cmd = Some(if i.shift { Cmd::Redo } else { Cmd::Undo });
            } else if k(KeyCode::Y) {
                cmd = Some(Cmd::Redo);
            } else if k(KeyCode::U) {
                cmd = Some(Cmd::Preferences);
            } else if k(KeyCode::F) {
                cmd = Some(Cmd::FindCaptions);
            } else if k(KeyCode::S) {
                cmd = Some(if i.shift { Cmd::SaveAs } else { Cmd::Save });
            } else if k(KeyCode::O) {
                cmd = Some(Cmd::Open);
            } else if k(KeyCode::N) {
                cmd = Some(Cmd::New(1280, 720));
            } else if k(KeyCode::C) {
                cmd = Some(Cmd::Copy);
            } else if k(KeyCode::X) {
                cmd = Some(Cmd::Cut);
            } else if k(KeyCode::V) {
                cmd = Some(Cmd::Paste);
            } else if k(KeyCode::A) {
                cmd = Some(Cmd::SelectAll);
            } else if k(KeyCode::P) {
                cmd = Some(if i.shift { Cmd::NewScene } else { Cmd::NewPanel });
            } else if k(KeyCode::D) {
                cmd = Some(Cmd::DupPanel);
            } else if k(KeyCode::Delete) || k(KeyCode::Backspace) {
                cmd = Some(Cmd::DelPanel);
            } else if k(KeyCode::I) {
                cmd = Some(Cmd::ImportAudio);
            } else if k(KeyCode::L) {
                cmd = Some(if i.shift { Cmd::NewLayerDialog(false) } else { Cmd::NewLayer });
            } else if k(KeyCode::G) {
                cmd = Some(Cmd::GroupLayer);
            } else if k(KeyCode::RightBracket) {
                cmd = Some(Cmd::LayerUp);
            } else if k(KeyCode::LeftBracket) {
                cmd = Some(Cmd::LayerDown);
            } else if k(KeyCode::Equal) || k(KeyCode::KpAdd) {
                cmd = Some(Cmd::ZoomIn);
            } else if k(KeyCode::Minus) || k(KeyCode::KpSubtract) {
                cmd = Some(Cmd::ZoomOut);
            } else if k(KeyCode::Key0) || k(KeyCode::Kp0) {
                cmd = Some(Cmd::Fit);
            } else if k(KeyCode::R) && i.alt {
                cmd = Some(Cmd::SetTool(Tool::RotateView));
            }
        } else if i.alt && i.shift {
            if k(KeyCode::V) {
                cmd = Some(Cmd::RotateCW);
            } else if k(KeyCode::C) {
                cmd = Some(Cmd::RotateCCW);
            } else if k(KeyCode::F) {
                cmd = Some(Cmd::Flatten);
            }
        } else if i.alt {
            if k(KeyCode::O) {
                cmd = Some(Cmd::ToggleOnion);
            } else if k(KeyCode::B) {
                cmd = Some(Cmd::SetTool(Tool::Brush));
            } else if k(KeyCode::Key9) {
                cmd = Some(Cmd::SetTool(Tool::Pencil));
            } else if k(KeyCode::I) {
                cmd = Some(Cmd::SetTool(Tool::Paint));
            } else if k(KeyCode::Key4) {
                cmd = Some(Cmd::SetTool(Tool::Camera));
            } else if k(KeyCode::T) {
                cmd = Some(Cmd::SetTool(Tool::Cutter));
            } else if k(KeyCode::H) {
                cmd = Some(Cmd::TransformSel(3));
            } else if k(KeyCode::V) {
                cmd = Some(Cmd::TransformSel(4));
            } else if k(KeyCode::S) {
                cmd = Some(Cmd::SetTool(Tool::Select));
            }
        } else if i.shift && self.floating.is_some() && [KeyCode::Left, KeyCode::Right, KeyCode::Up, KeyCode::Down].iter().any(|kc| k(*kc)) {
            // Shift+arrows: nudge the selection 10 px
            let d = if k(KeyCode::Left) { vec2(-10.0, 0.0) } else if k(KeyCode::Right) { vec2(10.0, 0.0) } else if k(KeyCode::Up) { vec2(0.0, -10.0) } else { vec2(0.0, 10.0) };
            self.sel_nudge(d.x, d.y);
        } else if i.shift {
            if k(KeyCode::L) {
                cmd = Some(Cmd::ToggleLightTable);
            } else if k(KeyCode::N) {
                cmd = Some(Cmd::ResetPan);
            } else if k(KeyCode::M) {
                cmd = Some(Cmd::ResetView);
            } else if k(KeyCode::X) {
                cmd = Some(Cmd::ResetRotation);
            } else if k(KeyCode::Z) {
                cmd = Some(Cmd::ResetZoom);
            }
        } else {
            for t in Tool::ALL {
                if let Some(kc) = t.keycode() {
                    // O is handled on release so holding O + drag adjusts drawing tool size
                    if kc != KeyCode::O && k(kc) {
                        cmd = Some(Cmd::SetTool(t));
                    }
                }
            }
            if k(KeyCode::Key2) || k(KeyCode::Key1) {
                let zoom_in = k(KeyCode::Key2);
                let over_tl = self.docking.rects.iter().any(|(z, r)| {
                    r.contains(ui.inp.mouse) && self.docking.layout.zones.iter().find(|zs| zs.zone == *z).and_then(|zs| zs.views.get(zs.active)) == Some(&crate::docking::View::Timeline)
                });
                if over_tl {
                    let f = self.frame as f32;
                    let px = f * self.ppf - self.tl_scroll;
                    self.ppf = (self.ppf * if zoom_in { 1.25 } else { 0.8 }).clamp(0.3, 40.0);
                    self.tl_scroll = (f * self.ppf - px).max(0.0);
                } else {
                    cmd = Some(if zoom_in { Cmd::ZoomIn } else { Cmd::ZoomOut });
                }
            } else if self.floating.is_some() && [KeyCode::Left, KeyCode::Right, KeyCode::Up, KeyCode::Down].iter().any(|kc| k(*kc)) {
                // arrows nudge a selection by 1 px (otherwise they change panel)
                let d = if k(KeyCode::Left) { vec2(-1.0, 0.0) } else if k(KeyCode::Right) { vec2(1.0, 0.0) } else if k(KeyCode::Up) { vec2(0.0, -1.0) } else { vec2(0.0, 1.0) };
                self.sel_nudge(d.x, d.y);
            } else if k(KeyCode::Left) {
                cmd = Some(Cmd::PrevPanel);
            } else if k(KeyCode::Right) {
                cmd = Some(Cmd::NextPanel);
            } else if k(KeyCode::Home) {
                cmd = Some(Cmd::FirstPanel);
            } else if k(KeyCode::End) {
                cmd = Some(Cmd::LastPanel);
            } else if k(KeyCode::Comma) {
                let f = self.frame.saturating_sub(1);
                self.scrub_to(f);
            } else if k(KeyCode::Period) {
                let f = self.frame + 1;
                self.scrub_to(f);
            } else if k(KeyCode::Delete) || k(KeyCode::Backspace) {
                let plain = self.floating.is_none() && !(self.tool == Tool::Contour && self.contour.has_selection()) && self.dock_tab == DockTab::Timeline;
                if plain && self.sel_vclip.is_some() {
                    self.delete_vclip();
                } else if plain && self.sel_trans.is_some() {
                    if let Some(pid) = self.sel_trans {
                        self.select_panel(pid);
                    }
                    self.set_transition(None);
                } else {
                    cmd = Some(if plain && self.sel_clip.is_some() { Cmd::DelClip } else { Cmd::Delete });
                }
            } else if k(KeyCode::F1) {
                cmd = Some(Cmd::Shortcuts);
            } else if k(KeyCode::F2) {
                cmd = Some(Cmd::ShowTimeline);
            } else if k(KeyCode::F3) {
                cmd = Some(Cmd::ShowThumbnails);
            } else if k(KeyCode::F4) {
                cmd = Some(Cmd::ToggleGrid);
            } else if k(KeyCode::LeftBracket) {
                self.bump_size(-1.0);
            } else if k(KeyCode::RightBracket) {
                self.bump_size(1.0);
            } else if k(KeyCode::Escape) {
                self.contour.clear();
                self.poly.clear();
                if let Some(f) = &mut self.floating {
                    f.m = f.orig_m;
                }
                self.commit_floating();
                self.grid_view = false;
            } else if k(KeyCode::Enter) || k(KeyCode::KpEnter) {
                if self.poly.len() >= 2 {
                    self.finish_polyline(false);
                    self.poly.clear();
                }
                self.commit_floating();
            }
        }
        // Space: tap to play/pause, hold it and drag to pan the canvas
        if i.key(KeyCode::Space) && !i.ctrl {
            self.space_down = true;
            self.space_used = false;
        }
        if self.space_down && !i.holding(KeyCode::Space) {
            self.space_down = false;
            if !self.space_used {
                cmd = Some(Cmd::Play);
            }
        }
        // O: tap for Ellipse tool, or hold O + click & drag in stage to resize the selected drawing tool
        if i.key(KeyCode::O) && !i.ctrl && !i.alt && !i.shift {
            self.o_down = true;
            self.o_used = false;
        }
        if self.o_down && !i.holding(KeyCode::O) {
            self.o_down = false;
            if !self.o_used && self.o_drag.is_none() {
                cmd = Some(Cmd::SetTool(Tool::Ellipse));
            }
        }
        if let Some(c) = cmd {
            self.run(c);
        }
    }
}

pub fn shortcut_catalog() -> Vec<(&'static str, &'static str)> {
    vec![
        ("Zoom In", "2"),
        ("Zoom Out", "1"),
        ("Fit to Window", "Ctrl+0"),
        ("Reset Pan", "Shift+N"),
        ("Reset View", "Shift+M"),
        ("Reset Rotation", "Shift+X"),
        ("Reset Zoom", "Shift+Z"),
        ("Rotate View CW (30°)", "Alt+Shift+V"),
        ("Rotate View CCW (30°)", "Alt+Shift+C"),
        ("Toggle Full Screen", "Ctrl+Alt+Shift+F"),
        ("Play / Pause", "Space"),
        ("Play Selection", ""),
        ("Go to First Frame of Selection", ""),
        ("First Panel", "Home"),
        ("Previous Panel", "Left"),
        ("Next Panel", "Right"),
        ("Last Panel", "End"),
        ("New Panel", "Ctrl+P"),
        ("Duplicate Panel", "Ctrl+D"),
        ("Delete Panel", "Ctrl+Del"),
        ("New Scene", "Ctrl+Shift+P"),
        ("New Project", "Ctrl+N"),
        ("Open...", "Ctrl+O"),
        ("Save", "Ctrl+S"),
        ("Save As...", "Ctrl+Shift+S"),
        ("Undo", "Ctrl+Z"),
        ("Redo", "Ctrl+Y"),
        ("Cut", "Ctrl+X"),
        ("Copy", "Ctrl+C"),
        ("Paste", "Ctrl+V"),
        ("Select All", "Ctrl+A"),
        ("Search Captions...", "Ctrl+F"),
        ("Import Images as Scenes...", ""),
        ("Import Images as Layers...", ""),
        ("Import Sound...", "Ctrl+I"),
        ("New Audio Track", ""),
        ("Audio Playback", ""),
        ("Preferences...", "Ctrl+U"),
        ("Onion Skin", "Alt+O"),
        ("Light Table", "Shift+L"),
        ("Timeline", "F2"),
        ("Thumbnails Strip", "F3"),
        ("Thumbnail Grid", "F4"),
        ("Brush Tool", "B"),
        ("Pencil Tool", "P"),
        ("Eraser Tool", "E"),
        ("Paint Tool", "Alt+I"),
        ("Select Tool", "V"),
        ("Contour Editor", "A"),
        ("Cutter Tool", "C or Alt+T"),
        ("Camera Tool", "Alt+4"),
    ]
}

fn command_for_shortcut_name(name: &str) -> Option<Cmd> {
    Some(match name {
        "Zoom In" => Cmd::ZoomIn,
        "Zoom Out" => Cmd::ZoomOut,
        "Fit to Window" => Cmd::Fit,
        "Reset Pan" => Cmd::ResetPan,
        "Reset View" => Cmd::ResetView,
        "Reset Rotation" => Cmd::ResetRotation,
        "Reset Zoom" => Cmd::ResetZoom,
        "Rotate View CW (30°)" => Cmd::RotateCW,
        "Rotate View CCW (30°)" => Cmd::RotateCCW,
        "Toggle Full Screen" => Cmd::ToggleFullscreen,
        "Play / Pause" => Cmd::Play,
        "Play Selection" => Cmd::PlaySelection,
        "Go to First Frame of Selection" => Cmd::FirstFrameSel,
        "First Panel" => Cmd::FirstPanel,
        "Previous Panel" => Cmd::PrevPanel,
        "Next Panel" => Cmd::NextPanel,
        "Last Panel" => Cmd::LastPanel,
        "New Panel" => Cmd::NewPanel,
        "Duplicate Panel" => Cmd::DupPanel,
        "Delete Panel" => Cmd::DelPanel,
        "New Scene" => Cmd::NewScene,
        "Open..." => Cmd::Open,
        "Save" => Cmd::Save,
        "Save As..." => Cmd::SaveAs,
        "Undo" => Cmd::Undo,
        "Redo" => Cmd::Redo,
        "Cut" => Cmd::Cut,
        "Copy" => Cmd::Copy,
        "Paste" => Cmd::Paste,
        "Select All" => Cmd::SelectAll,
        "Search Captions..." => Cmd::FindCaptions,
        "Import Images as Scenes..." => Cmd::ImportImagesAsScenes,
        "Import Images as Layers..." => Cmd::ImportImagesAsLayers,
        "Import Sound..." => Cmd::ImportAudio,
        "New Audio Track" => Cmd::AddTrack,
        "Audio Playback" => Cmd::TogglePlaySound,
        "Preferences..." => Cmd::Preferences,
        "Onion Skin" => Cmd::ToggleOnion,
        "Light Table" => Cmd::ToggleLightTable,
        "Timeline" => Cmd::ShowTimeline,
        "Thumbnails Strip" => Cmd::ShowThumbnails,
        "Thumbnail Grid" => Cmd::ToggleGrid,
        "Brush Tool" => Cmd::SetTool(Tool::Brush),
        "Pencil Tool" => Cmd::SetTool(Tool::Pencil),
        "Eraser Tool" => Cmd::SetTool(Tool::Eraser),
        "Paint Tool" => Cmd::SetTool(Tool::Paint),
        "Select Tool" => Cmd::SetTool(Tool::Select),
        "Contour Editor" => Cmd::SetTool(Tool::Contour),
        "Camera Tool" => Cmd::SetTool(Tool::Camera),
        _ => return None,
    })
}

pub fn capture_key_combo(inp: &Input) -> Option<String> {
    let k = inp.keys.first().copied()?;
    if matches!(k, KeyCode::LeftControl | KeyCode::RightControl | KeyCode::LeftShift | KeyCode::RightShift | KeyCode::LeftAlt | KeyCode::RightAlt) {
        return None;
    }
    if k == KeyCode::Escape {
        return Some("Escape".into());
    }
    let key_name = format!("{:?}", k);
    let key_name = key_name.strip_prefix("Key").unwrap_or(&key_name);
    let mut parts = vec![];
    if inp.ctrl {
        parts.push("Ctrl");
    }
    if inp.alt {
        parts.push("Alt");
    }
    if inp.shift {
        parts.push("Shift");
    }
    parts.push(key_name);
    Some(parts.join("+"))
}
