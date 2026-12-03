//! Application state, playback, sound import and saving.

use crate::audio;
use crate::export::{self, Progress};
use crate::io::{self, BlobCache};
use crate::model::*;
use crate::raster::{self, Affine, StampShape};
use crate::ui::*;
use macroquad::prelude::*;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tool {
    Select,
    Contour,
    Cutter,
    SelectColour,
    EditGradient,
    Brush,
    Stencil,
    Stamp,
    Pencil,
    Text,
    Eraser,
    Paint,
    PaintUnpainted,
    Unpaint,
    CloseGap,
    Line,
    Rect,
    Ellipse,
    Polyline,
    Dropper,
    Hand,
    Zoom,
    RotateView,
    LayerTransform,
    Camera,
}

impl Tool {
    /// Toolbar order follows the reference tool list (tools not in this version are left out).
    pub const ALL: [Tool; 25] = [
        Tool::Select,
        Tool::Contour,
        Tool::Cutter,
        Tool::SelectColour,
        Tool::EditGradient,
        Tool::Brush,
        Tool::Stencil,
        Tool::Stamp,
        Tool::Pencil,
        Tool::Text,
        Tool::Eraser,
        Tool::Paint,
        Tool::PaintUnpainted,
        Tool::Unpaint,
        Tool::CloseGap,
        Tool::Line,
        Tool::Rect,
        Tool::Ellipse,
        Tool::Polyline,
        Tool::Dropper,
        Tool::Hand,
        Tool::Zoom,
        Tool::RotateView,
        Tool::LayerTransform,
        Tool::Camera,
    ];
    pub fn name(&self) -> &'static str {
        match self {
            Tool::Select => "Select",
            Tool::Contour => "Contour Editor",
            Tool::Cutter => "Cutter",
            Tool::SelectColour => "Select by Colour",
            Tool::EditGradient => "Edit Gradient/Texture",
            Tool::PaintUnpainted => "Paint Unpainted",
            Tool::Unpaint => "Unpaint",
            Tool::CloseGap => "Close Gap",
            Tool::Brush => "Brush",
            Tool::Stencil => "Stencil Brush",
            Tool::Stamp => "Stamp",
            Tool::Pencil => "Pencil",
            Tool::Text => "Text",
            Tool::Eraser => "Eraser",
            Tool::Paint => "Paint",
            Tool::Line => "Line",
            Tool::Rect => "Rectangle",
            Tool::Ellipse => "Ellipse",
            Tool::Polyline => "Polyline",
            Tool::Dropper => "Dropper",
            Tool::Hand => "Hand",
            Tool::Zoom => "Zoom",
            Tool::RotateView => "Rotate View",
            Tool::LayerTransform => "Layer Transform",
            Tool::Camera => "Camera",
        }
    }
    pub fn icon(&self) -> Icon {
        match self {
            Tool::Select => Icon::Select,
            Tool::Contour => Icon::Contour,
            Tool::Cutter => Icon::Cutter,
            Tool::SelectColour => Icon::SelectColour,
            Tool::EditGradient => Icon::Gradient,
            Tool::PaintUnpainted => Icon::PaintUnpainted,
            Tool::Unpaint => Icon::Unpaint,
            Tool::CloseGap => Icon::CloseGap,
            Tool::Brush => Icon::Brush,
            Tool::Stencil => Icon::Stencil,
            Tool::Stamp => Icon::Stamp,
            Tool::Pencil => Icon::Pencil,
            Tool::Text => Icon::Text,
            Tool::Eraser => Icon::Eraser,
            Tool::Paint => Icon::Paint,
            Tool::Line => Icon::Line,
            Tool::Rect => Icon::Rect,
            Tool::Ellipse => Icon::Ellipse,
            Tool::Polyline => Icon::Polyline,
            Tool::Dropper => Icon::Dropper,
            Tool::Hand => Icon::Hand,
            Tool::Zoom => Icon::Zoom,
            Tool::RotateView => Icon::RotateView,
            Tool::LayerTransform => Icon::LayerTransform,
            Tool::Camera => Icon::Camera,
        }
    }
    pub fn key(&self) -> &'static str {
        match self {
            Tool::Select => "V",
            Tool::Contour => "A",
            Tool::Cutter => "C",
            Tool::SelectColour => "W",
            Tool::EditGradient => "G",
            Tool::PaintUnpainted => "N",
            Tool::Unpaint => "U",
            Tool::CloseGap => "Q",
            Tool::Brush => "B",
            Tool::Stencil => "J",
            Tool::Stamp => "K",
            Tool::Pencil => "P",
            Tool::Text => "T",
            Tool::Eraser => "E",
            Tool::Paint => "Alt+I",
            Tool::Line => "L",
            Tool::Rect => "R",
            Tool::Ellipse => "O",
            Tool::Polyline => "Y",
            Tool::Dropper => "I",
            Tool::Hand => "H",
            Tool::Zoom => "Z",
            Tool::RotateView => "Ctrl+Alt+R",
            Tool::LayerTransform => "M",
            Tool::Camera => "Alt+4",
        }
    }
    pub fn keycode(&self) -> Option<KeyCode> {
        Some(match self {
            Tool::Select => KeyCode::V,
            Tool::Contour => KeyCode::A,
            Tool::Cutter => KeyCode::C,
            Tool::SelectColour => KeyCode::W,
            Tool::EditGradient => KeyCode::G,
            Tool::PaintUnpainted => KeyCode::N,
            Tool::Unpaint => KeyCode::U,
            Tool::CloseGap => KeyCode::Q,
            Tool::Brush => KeyCode::B,
            Tool::Stencil => KeyCode::J,
            Tool::Stamp => KeyCode::K,
            Tool::Pencil => KeyCode::P,
            Tool::Text => KeyCode::T,
            Tool::Eraser => KeyCode::E,
            Tool::Paint => KeyCode::F,
            Tool::Line => KeyCode::L,
            Tool::Rect => KeyCode::R,
            Tool::Ellipse => KeyCode::O,
            Tool::Polyline => KeyCode::Y,
            Tool::Dropper => KeyCode::I,
            Tool::Hand => KeyCode::H,
            Tool::Zoom => KeyCode::Z,
            Tool::LayerTransform => KeyCode::M,
            Tool::RotateView | Tool::Camera => return None,
        })
    }
    pub fn draws(&self) -> bool {
        matches!(self, Tool::Brush | Tool::Stencil | Tool::Stamp | Tool::Pencil | Tool::Eraser)
    }
    /// The Paint family fills closed zones.
    pub fn paints(&self) -> bool {
        matches!(self, Tool::Paint | Tool::PaintUnpainted | Tool::Unpaint)
    }
    /// Which layer types a tool works on (vector layers: every tool; bitmap layers: no Contour Editor or Close Gap).
    pub fn works_on(&self, kind: LayerKind) -> bool {
        match self {
            Tool::Hand | Tool::Zoom | Tool::RotateView | Tool::Dropper | Tool::Camera => true,
            Tool::Contour | Tool::CloseGap => kind == LayerKind::Vector,
            _ => kind.drawable(),
        }
    }
    pub fn selects(&self) -> bool {
        matches!(self, Tool::Select | Tool::Cutter | Tool::SelectColour | Tool::LayerTransform)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaintMode {
    Paint,
    PaintUnpainted,
    Unpaint,
}

pub struct Props {
    pub size: HashMap<Tool, f32>,
    pub opacity: f32,
    pub hardness: f32,
    pub smoothing: f32,
    pub pressure_size: bool,
    pub pressure_opacity: bool,
    pub stamp: StampShape,
    pub stamp_spacing: f32,
    pub tolerance: f32,
    pub gap: f32,
    pub sample_all: bool,
    pub paint_mode: PaintMode,
    pub shape_fill: bool,
    pub text_size: f32,
    /// Paint tool selection mode: false = Lasso, true = Marquee
    pub paint_marquee: bool,
}

impl Props {
    pub fn new() -> Props {
        let mut size = HashMap::new();
        for (t, s) in [
            (Tool::Brush, 8.0),
            (Tool::Stencil, 24.0),
            (Tool::Stamp, 28.0),
            (Tool::Pencil, 3.0),
            (Tool::Eraser, 24.0),
            (Tool::Line, 4.0),
            (Tool::Rect, 4.0),
            (Tool::Ellipse, 4.0),
            (Tool::Polyline, 4.0),
        ] {
            size.insert(t, s);
        }
        Props {
            size,
            opacity: 1.0,
            hardness: 0.75,
            smoothing: 0.35,
            pressure_size: true,
            pressure_opacity: false,
            stamp: StampShape::Star,
            stamp_spacing: 1.4,
            tolerance: 32.0,
            gap: 0.0,
            sample_all: true,
            paint_mode: PaintMode::Paint,
            shape_fill: false,
            text_size: 48.0,
            paint_marquee: false,
        }
    }
    pub fn size_of(&self, t: Tool) -> f32 {
        *self.size.get(&t).unwrap_or(&8.0)
    }
}

pub struct View {
    pub zoom: f32,
    pub pan: Vec2,
    pub rot: f32,
    pub center: Vec2,
}

impl View {
    pub fn to_screen(&self, c: Vec2) -> Vec2 {
        let d = (c - self.pan) * self.zoom;
        let (s, co) = self.rot.sin_cos();
        self.center + vec2(d.x * co - d.y * s, d.x * s + d.y * co)
    }
    pub fn to_canvas(&self, p: Vec2) -> Vec2 {
        let d = p - self.center;
        let (s, co) = (-self.rot).sin_cos();
        self.pan + vec2(d.x * co - d.y * s, d.x * s + d.y * co) / self.zoom
    }
}

pub struct Snap {
    pub proj: Project,
    pub sel: Id,
    pub layer: Id,
}

pub struct Floating {
    pub px: Vec<u8>,
    pub w: u32,
    pub h: u32,
    pub m: Affine,
    pub orig_m: Affine,
    pub tex: Texture2D,
    pub panel: Id,
    pub layer: Id,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Handle {
    Move,
    Corner(usize),
    Side(usize),
    Rotate,
}

pub struct XformDrag {
    pub handle: Handle,
    pub m0: Affine,
    pub start: Vec2,
    pub skew: bool,
}

pub struct Stroke {
    pub panel: Id,
    pub layer: Id,
    pub orig: Arc<Vec<u8>>,
    pub mask: Vec<u8>,
    pub last: Vec2,
    pub last_p: f32,
    pub smooth: Vec2,
    pub carry: f32,
    pub dirty: raster::IRect,
    pub angle: f32,
    /// the points of the line as drawn, kept so it stays editable
    pub pts: Vec<VPoint>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DockTab {
    Timeline,
    Thumbnails,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RightTab {
    Panel,
    Colour,
    Storyboard,
    Tool,
    Find,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TlDrag {
    Scrub,
    Resize { panel: Id, dur0: u32, x0: f32 },
    MovePanel { panel: Id, x0: f32, moved: bool },
    Clip { clip: Id, kind: ClipDrag, x0: f32, start0: f64, in0: f64, out0: f64, vol0: f32, y0: f32 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ClipDrag {
    Move,
    TrimIn,
    TrimOut,
    Volume,
}

pub enum Modal {
    Message { title: String, text: String },
    Confirm { text: String, then: crate::commands::Cmd },
    Job { label: String, prog: Arc<Progress> },
    /// asks for a name (used by Save Workspace As)
    Prompt { title: String, value: String },
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RunMode {
    Normal,
    Screenshot,
    SelfTest,
}

pub enum AudioReq {
    Start(f64),
    Stop,
}

pub struct TexCache {
    pub map: HashMap<Id, (u64, Texture2D, u64)>,
    pub frame: u64,
}

impl TexCache {
    pub fn get(&mut self, l: &Layer, w: u32, h: u32) -> Option<Texture2D> {
        let px = l.pixels.as_ref()?;
        let frame = self.frame;
        if let Some((v, t, used)) = self.map.get_mut(&l.id) {
            *used = frame;
            if *v != l.version {
                t.update_from_bytes(w, h, px);
                *v = l.version;
            }
            return Some(t.clone());
        }
        let t = Texture2D::from_rgba8(w as u16, h as u16, px);
        t.set_filter(FilterMode::Linear);
        self.map.insert(l.id, (l.version, t.clone(), frame));
        if self.map.len() > 90 {
            // drop the least recently used textures
            let mut v: Vec<(Id, u64)> = self.map.iter().map(|(k, (_, _, u))| (*k, *u)).collect();
            v.sort_by_key(|x| x.1);
            for (k, u) in v.into_iter().take(20) {
                if u + 2 < frame {
                    self.map.remove(&k);
                }
            }
        }
        Some(t)
    }
}

pub struct App {
    pub proj: Project,
    pub path: Option<PathBuf>,
    pub dirty: bool,
    pub changed_at: f64,
    pub saved_at: f64,
    pub sel: Id,
    pub layer: Id,
    pub undo: Vec<Snap>,
    pub redo: Vec<Snap>,
    pub tool: Tool,
    pub props: Props,
    pub color: [u8; 3],
    pub palette: Vec<[u8; 3]>,
    pub view: View,
    pub stage: Rect,
    pub fit_pending: bool,
    pub stroke: Option<Stroke>,
    pub shape: Option<(Vec2, Vec2)>,
    pub poly: Vec<Vec2>,
    pub floating: Option<Floating>,
    pub xform: Option<XformDrag>,
    pub marquee: Option<(Vec2, Vec2)>,
    pub lasso: Vec<Vec2>,
    pub text_edit: Option<(Vec2, String)>,
    pub clipboard: Option<(Vec<u8>, u32, u32, Affine)>,
    pub pan_drag: Option<(Vec2, Vec2, f32, f32)>,
    pub onion: bool,
    pub onion_count: u32,
    pub safe_area: bool,
    pub playing: bool,
    pub looping: bool,
    pub frame: u32,
    pub play_t0: f64,
    pub play_f0: u32,
    pub audio_req: Option<AudioReq>,
    pub dock_tab: DockTab,
    pub right_tab: RightTab,
    pub dock_h: f32,
    pub right_w: f32,
    pub ppf: f32,
    pub tl_scroll: f32,
    pub tl_vscroll: f32,
    pub tl_drag: Option<TlDrag>,
    pub sel_clip: Option<Id>,
    pub th_scroll: f32,
    pub th_drag: Option<(Id, Vec2)>,
    pub drop_index: Option<usize>,
    pub grid_view: bool,
    pub menu_open: Option<usize>,
    pub ctx_menu: Option<(Vec2, Vec<(String, crate::commands::Cmd)>)>,
    pub modal: Option<Modal>,
    pub status: (String, f64),
    pub search: String,
    pub search_fields: [bool; 4],
    pub tex: TexCache,
    pub thumbs: HashMap<Id, (u64, Texture2D)>,
    pub onion_tex: HashMap<Id, (u64, Texture2D, bool)>,
    pub peaks: HashMap<Id, Vec<f32>>,
    pub autosaver: Option<Arc<Progress>>,
    pub blobs: BlobCache,
    pub mode: RunMode,
    pub text_font: Option<fontdue::Font>,
    pub space_used: bool,
    pub space_down: bool,
    pub rename_layer: Option<(Id, String)>,
    pub dur_edit: String,
    pub quit: bool,
    pub zoom_drag: Option<(Vec2, f32, Vec2)>,
    pub rot_drag: Option<(f32, f32)>,
    pub contour: crate::contour::Contour,
    /// second colour of a gradient swatch
    pub color2: [u8; 3],
    /// 0 solid, 1 linear gradient, 2 radial gradient
    pub swatch: u8,
    /// the colour sliders edit the gradient's end colour
    pub edit_c2: bool,
    /// Tools toolbar shown as a horizontal row
    pub flat_tools: bool,
    /// gradient fill picked with Edit Gradient/Texture, and the handle being dragged (0 start, 1 end)
    pub grad_edit: Option<(Id, Option<u8>)>,
    /// Colour Picker window: hue, saturation, value and the colour before opening
    pub picker: Option<(f32, f32, f32, [u8; 3])>,
    pub picker_tex: Option<(f32, Texture2D)>,
    /// Camera toolbar shown (Windows > Toolbars > Camera)
    pub camera_toolbar: bool,
    /// copied camera keyframes and the length of the panel they came from
    pub cam_clip: Option<(Vec<CameraKey>, u32)>,
    pub cam_drag: Option<(crate::camera::CamDrag, CameraKey, Vec2)>,
    /// where every view is docked or floating
    pub docking: crate::docking::Docking,
    /// PDF layout choices (PDF View workspace)
    pub pdf_opts: crate::export::PdfOptions,
    /// page shown in the board and PDF views
    pub board_page: usize,
    /// name of the loaded workspace, and the one to return to after Pitch Mode
    pub workspace_name: String,
    pub workspace_prev: String,
    pub custom_workspaces: Vec<(String, crate::docking::Layout)>,
}

impl App {
    pub fn new(mode: RunMode) -> App {
        let mut proj = Project::new("Untitled storyboard", 1280, 720, 24);
        let mut path = None;
        if mode == RunMode::Normal {
            // Reopen where the artist left off: the autosave is always the newest state.
            if let Ok(p) = io::load_project(&io::autosave_path()).or_else(|_| io::load_project(&io::legacy_autosave())) {
                proj = p;
                path = io::last_file();
            }
        }
        let sel = proj.panels()[0].id;
        let layer = proj.panels()[0].layers[0].id;
        let text_font = ["C:/Windows/Fonts/arial.ttf", "C:/Windows/Fonts/segoeui.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", "/System/Library/Fonts/Supplemental/Arial.ttf"]
            .iter()
            .find_map(|p| std::fs::read(p).ok())
            .and_then(|b| fontdue::Font::from_bytes(b, fontdue::FontSettings::default()).ok());
        App {
            proj,
            path,
            dirty: false,
            changed_at: 0.0,
            saved_at: 0.0,
            sel,
            layer,
            undo: vec![],
            redo: vec![],
            tool: Tool::Brush,
            props: Props::new(),
            color: [20, 20, 24],
            palette: vec![
                [20, 20, 24],
                [90, 90, 96],
                [160, 160, 166],
                [255, 255, 255],
                [200, 40, 40],
                [235, 120, 40],
                [245, 200, 60],
                [70, 160, 70],
                [40, 140, 160],
                [50, 90, 200],
                [120, 70, 170],
                [230, 120, 170],
                [140, 90, 50],
                [240, 210, 170],
                [110, 180, 230],
                [180, 220, 120],
            ],
            view: View { zoom: 0.5, pan: vec2(640.0, 360.0), rot: 0.0, center: vec2(400.0, 300.0) },
            stage: Rect::new(0.0, 0.0, 10.0, 10.0),
            fit_pending: true,
            stroke: None,
            shape: None,
            poly: vec![],
            floating: None,
            xform: None,
            marquee: None,
            lasso: vec![],
            text_edit: None,
            clipboard: None,
            pan_drag: None,
            onion: false,
            onion_count: 1,
            safe_area: true,
            playing: false,
            looping: false,
            frame: 0,
            play_t0: 0.0,
            play_f0: 0,
            audio_req: None,
            dock_tab: DockTab::Thumbnails,
            right_tab: RightTab::Panel,
            dock_h: 232.0,
            right_w: 400.0,
            ppf: 4.0,
            tl_scroll: 0.0,
            tl_vscroll: 0.0,
            tl_drag: None,
            sel_clip: None,
            th_scroll: 0.0,
            th_drag: None,
            drop_index: None,
            grid_view: false,
            menu_open: None,
            ctx_menu: None,
            modal: None,
            status: (String::new(), 0.0),
            search: String::new(),
            search_fields: [true; 4],
            tex: TexCache { map: HashMap::new(), frame: 0 },
            thumbs: HashMap::new(),
            onion_tex: HashMap::new(),
            peaks: HashMap::new(),
            autosaver: None,
            blobs: BlobCache::default(),
            mode,
            text_font,
            space_used: false,
            space_down: false,
            rename_layer: None,
            dur_edit: String::new(),
            quit: false,
            zoom_drag: None,
            rot_drag: None,
            contour: Default::default(),
            color2: [120, 190, 240],
            swatch: 0,
            edit_c2: false,
            flat_tools: false,
            grad_edit: None,
            picker: None,
            picker_tex: None,
            camera_toolbar: true,
            cam_clip: None,
            cam_drag: None,
            pdf_opts: Default::default(),
            board_page: 0,
            workspace_name: "Drawing".into(),
            workspace_prev: "Drawing".into(),
            custom_workspaces: if mode == RunMode::Normal { crate::workspaces::load_custom() } else { vec![] },
            docking: {
                let mut d = crate::docking::Docking::default();
                if mode == RunMode::Normal {
                    if let Some(l) = crate::docking::load_layout() {
                        d.layout = l;
                    }
                }
                d
            },
        }
    }

    // ------------------------------------------------------------ helpers
    pub fn say(&mut self, s: impl Into<String>) {
        self.status = (s.into(), get_time());
    }
    pub fn panel(&self) -> &Panel {
        self.proj.panel(self.sel).unwrap_or_else(|| self.proj.panels()[0])
    }
    pub fn panel_mut(&mut self) -> &mut Panel {
        if self.proj.panel(self.sel).is_none() {
            self.sel = self.proj.panels()[0].id;
        }
        let id = self.sel;
        self.proj.panel_mut(id).unwrap()
    }
    pub fn fix_selection(&mut self) {
        if self.proj.panel(self.sel).is_none() {
            self.sel = self.proj.panels()[0].id;
        }
        let p = self.panel();
        if p.layer(self.layer).is_none() {
            let first = p.layers.iter().find(|l| l.kind.drawable()).or(p.layers.first()).map(|l| l.id).unwrap_or(0);
            self.layer = first;
        }
    }
    fn follow_layer_to(&mut self, id: Id) {
        // keep the same layer position when moving between panels
        let idx = self.panel().layers.iter().position(|l| l.id == self.layer).unwrap_or(0);
        self.sel = id;
        let p = self.panel();
        self.layer = p.layers.get(idx).or(p.layers.first()).map(|l| l.id).unwrap_or(0);
        self.fix_selection();
    }
    /// Select a panel (and move the playhead to its first frame).
    pub fn select_panel(&mut self, id: Id) {
        if self.proj.panel(id).is_none() {
            return;
        }
        if id != self.sel {
            self.commit_pending();
            self.follow_layer_to(id);
        }
        if !self.playing {
            self.frame = self.proj.panel_start(id);
        }
    }
    pub fn touch(&mut self) {
        self.dirty = true;
        self.changed_at = get_time();
        self.proj.update_linked_clips();
        if self.playing {
            self.audio_req = Some(AudioReq::Start(self.proj.seconds(self.frame)));
            self.play_t0 = get_time();
            self.play_f0 = self.frame;
        }
    }
    pub fn checkpoint(&mut self) {
        self.undo.push(Snap { proj: self.proj.clone(), sel: self.sel, layer: self.layer });
        if self.undo.len() > 60 {
            self.undo.remove(0);
        }
        self.redo.clear();
    }
    pub fn do_undo(&mut self) {
        self.floating = None;
        self.xform = None;
        self.stroke = None;
        if let Some(s) = self.undo.pop() {
            self.redo.push(Snap { proj: std::mem::replace(&mut self.proj, s.proj), sel: self.sel, layer: self.layer });
            self.sel = s.sel;
            self.layer = s.layer;
            self.fix_selection();
            self.touch();
            self.say("Undo");
        }
    }
    pub fn do_redo(&mut self) {
        self.commit_pending();
        if let Some(s) = self.redo.pop() {
            self.undo.push(Snap { proj: std::mem::replace(&mut self.proj, s.proj), sel: self.sel, layer: self.layer });
            self.sel = s.sel;
            self.layer = s.layer;
            self.fix_selection();
            self.touch();
            self.say("Redo");
        }
    }

    /// Finish anything half-done on the canvas (floating selection, text, polyline).
    pub fn commit_pending(&mut self) {
        self.commit_floating();
        self.commit_text();
        if self.poly.len() >= 2 {
            self.finish_polyline(false);
        }
        self.poly.clear();
    }

    pub fn layer_pixels_mut(&mut self, panel: Id, layer: Id) -> Option<&mut Vec<u8>> {
        let (w, h) = (self.proj.width, self.proj.height);
        let l = self.proj.panel_mut(panel)?.layer_mut(layer)?;
        if !l.kind.drawable() {
            return None;
        }
        // pixel-only tools flatten the editable lines first
        l.bake();
        l.version = new_version();
        let px = l.pixels.get_or_insert_with(|| Arc::new(vec![0u8; (w * h * 4) as usize]));
        Some(Arc::make_mut(px))
    }

    pub fn active_kind(&self) -> LayerKind {
        self.panel().layer(self.layer).map(|l| l.kind).unwrap_or(LayerKind::Group)
    }
    pub fn tool_available(&self, t: Tool) -> bool {
        t.works_on(self.active_kind())
    }
    pub fn unavailable_message(&self, t: Tool) -> String {
        match self.active_kind() {
            LayerKind::Bitmap => format!("{} works on vector layers only - pick a vector layer or add one (Layer > New Vector Layer)", t.name()),
            LayerKind::Group => format!("{} needs a drawing layer - groups only hold layers", t.name()),
            _ => format!("{} isn't available on this layer", t.name()),
        }
    }
    pub fn active_is_bitmap(&self) -> bool {
        self.panel().layer(self.layer).map(|l| l.kind.drawable()).unwrap_or(false)
    }

    pub fn total_frames(&self) -> u32 {
        self.proj.total_frames().max(1)
    }

    // ------------------------------------------------------------ playback
    pub fn play(&mut self) {
        self.commit_pending();
        if self.playing {
            self.pause();
            return;
        }
        if self.frame + 1 >= self.total_frames() {
            self.frame = 0;
        }
        self.playing = true;
        self.play_t0 = get_time();
        self.play_f0 = self.frame;
        self.audio_req = Some(AudioReq::Start(self.proj.seconds(self.frame)));
    }
    pub fn pause(&mut self) {
        self.playing = false;
        self.audio_req = Some(AudioReq::Stop);
    }
    pub fn stop(&mut self) {
        self.pause();
        self.frame = self.proj.panel_start(self.sel);
    }
    pub fn tick_playback(&mut self) {
        if !self.playing {
            return;
        }
        let fps = self.proj.fps as f64;
        let f = self.play_f0 as f64 + (get_time() - self.play_t0) * fps;
        let total = self.total_frames();
        if f >= total as f64 {
            if self.looping {
                self.frame = 0;
                self.play_f0 = 0;
                self.play_t0 = get_time();
                self.audio_req = Some(AudioReq::Start(0.0));
            } else {
                self.frame = total - 1;
                self.playing = false;
                self.audio_req = Some(AudioReq::Stop);
            }
        } else {
            self.frame = f.floor() as u32;
        }
        let (pid, _) = self.proj.panel_at_frame(self.frame);
        if pid != self.sel {
            self.follow_layer_to(pid);
        }
    }
    pub fn scrub_to(&mut self, f: u32) {
        if self.playing {
            self.pause();
        }
        self.frame = f.min(self.total_frames() - 1);
        let (pid, _) = self.proj.panel_at_frame(self.frame);
        if pid != self.sel {
            let keep = self.frame;
            self.select_panel(pid);
            self.frame = keep;
        }
    }

    // ------------------------------------------------------------ audio
    pub fn add_sound(&mut self, name: &str, samples: Vec<f32>, at: f64) -> Id {
        self.checkpoint();
        let sid = new_id();
        let secs = samples.len() as f64 / 2.0 / SAMPLE_RATE as f64;
        self.peaks.insert(sid, audio::peaks(&samples));
        self.proj.sources.push(AudioSource { id: sid, name: name.to_string(), blob: None, samples: Arc::new(samples) });
        if self.proj.audio_tracks.is_empty() {
            self.proj.audio_tracks.push(AudioTrack { id: new_id(), name: "A1".into(), muted: false, clips: vec![] });
        }
        // first track that is free at the playhead
        let ti = match self.proj.audio_tracks.iter().position(|t| !t.clips.iter().any(|c| c.start < at + secs && c.end() > at)) {
            Some(i) => i,
            None => {
                let n = self.proj.audio_tracks.len() + 1;
                self.proj.audio_tracks.push(AudioTrack { id: new_id(), name: format!("A{n}"), muted: false, clips: vec![] });
                n - 1
            }
        };
        let cid = new_id();
        self.proj.audio_tracks[ti].clips.push(AudioClip {
            id: cid,
            source: sid,
            name: name.to_string(),
            start: at,
            trim_in: 0.0,
            trim_out: secs,
            volume: 1.0,
            linked_panel: None,
            link_offset: 0.0,
        });
        self.sel_clip = Some(cid);
        self.touch();
        cid
    }

    pub fn import_sound_file(&mut self, path: &Path) {
        match audio::decode_file(path) {
            Ok(s) => {
                let name = path.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "sound".into());
                let at = self.proj.seconds(self.frame);
                self.add_sound(&name, s, at);
                self.dock_tab = DockTab::Timeline;
                self.say(format!("Imported sound \"{name}\""));
            }
            Err(e) => self.modal = Some(Modal::Message { title: "Couldn't import sound".into(), text: e }),
        }
    }

    pub fn peaks_for(&mut self, sid: Id) -> Option<&Vec<f32>> {
        if !self.peaks.contains_key(&sid) {
            let p = audio::peaks(&self.proj.source(sid)?.samples);
            self.peaks.insert(sid, p);
        }
        self.peaks.get(&sid)
    }

    // ------------------------------------------------------------ files
    pub fn load(&mut self, p: Project, path: Option<PathBuf>) {
        self.proj = p;
        self.path = path;
        self.undo.clear();
        self.redo.clear();
        self.floating = None;
        self.stroke = None;
        self.thumbs.clear();
        self.onion_tex.clear();
        self.peaks.clear();
        self.tex.map.clear();
        self.sel = self.proj.panels()[0].id;
        self.layer = 0;
        self.fix_selection();
        self.frame = 0;
        self.playing = false;
        self.audio_req = Some(AudioReq::Stop);
        self.dirty = false;
        self.fit_pending = true;
        self.sel_clip = None;
    }

    pub fn save_to(&mut self, path: &Path) -> Result<(), String> {
        self.commit_pending();
        io::save_project(&self.proj, path, &self.blobs)?;
        if self.mode == RunMode::Normal {
            let _ = io::save_project(&self.proj, &io::autosave_path(), &self.blobs);
            io::remember_last_file(Some(path));
        }
        self.path = Some(path.to_path_buf());
        self.dirty = false;
        self.saved_at = get_time();
        Ok(())
    }

    pub fn autosave_tick(&mut self) {
        if self.mode != RunMode::Normal {
            return;
        }
        if let Some(a) = &self.autosaver {
            if a.finished.load(std::sync::atomic::Ordering::SeqCst) {
                self.autosaver = None;
            } else {
                return;
            }
        }
        let now = get_time();
        // save 3 s after the last change, at most every 20 s while working
        if self.dirty && self.stroke.is_none() && now - self.changed_at > 3.0 && now - self.saved_at > 20.0 {
            self.saved_at = now;
            let p = self.proj.clone();
            let cache = self.blobs.clone();
            let file = self.path.clone();
            self.autosaver = Some(export::spawn(move |_| {
                io::save_project(&p, &io::autosave_path(), &cache)?;
                io::remember_last_file(file.as_deref());
                Ok("autosaved".into())
            }));
        }
    }

    pub fn save_now_blocking(&mut self) {
        if self.mode != RunMode::Normal {
            return;
        }
        let _ = io::save_project(&self.proj, &io::autosave_path(), &self.blobs);
        io::remember_last_file(self.path.as_deref());
    }

    pub fn open_path(&mut self, f: &Path) {
        match io::load_project(f) {
            Ok(p) => {
                self.load(p, Some(f.to_path_buf()));
                self.save_now_blocking();
                if self.mode == RunMode::Normal {
                    io::remember_last_file(Some(f));
                }
                self.say(format!("Opened {}", f.display()));
            }
            Err(e) => self.modal = Some(Modal::Message { title: "Couldn't open project".into(), text: e }),
        }
    }

    pub fn set_tool(&mut self, t: Tool) {
        if !self.tool_available(t) {
            let m = self.unavailable_message(t);
            self.say(m);
            return;
        }
        if t != self.tool {
            if !t.selects() {
                self.commit_floating();
            }
            self.commit_text();
            if self.poly.len() >= 2 {
                self.finish_polyline(false);
            }
            self.poly.clear();
            self.tool = t;
        }
    }

    pub fn zoom_by(&mut self, f: f32, at: Vec2) {
        let before = self.view.to_canvas(at);
        self.view.zoom = (self.view.zoom * f).clamp(0.05, 16.0);
        let after = self.view.to_canvas(at);
        self.view.pan += before - after;
    }

    pub fn bump_size(&mut self, d: f32) {
        if self.tool == Tool::Text {
            self.props.text_size = (self.props.text_size + d * 4.0).clamp(8.0, 300.0);
            return;
        }
        let t = self.tool;
        if let Some(s) = self.props.size.get_mut(&t) {
            let step = if *s < 10.0 { 1.0 } else { (*s * 0.15).round() };
            *s = (*s + d * step).clamp(1.0, 300.0);
        }
    }
}
