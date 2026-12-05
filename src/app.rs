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
    pub const ALL: [Tool; 24] = [
        Tool::Select,
        Tool::Contour,
        Tool::Cutter,
        Tool::SelectColour,
        Tool::EditGradient,
        Tool::Brush,
        Tool::Stencil,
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
            Tool::Cutter => "C or Alt+T",
            Tool::SelectColour => "W",
            Tool::EditGradient => "G",
            Tool::PaintUnpainted => "N",
            Tool::Unpaint => "U",
            Tool::CloseGap => "Q",
            Tool::Brush => "B",
            Tool::Stencil => "J",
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
        matches!(self, Tool::Brush | Tool::Stencil | Tool::Pencil | Tool::Eraser)
    }
    /// The Paint family fills closed zones.
    pub fn paints(&self) -> bool {
        matches!(self, Tool::Paint | Tool::PaintUnpainted | Tool::Unpaint)
    }
    /// Which layer types a tool works on (vector layers: every tool; bitmap layers: no Contour Editor or Close Gap).
    pub fn works_on(&self, kind: LayerKind) -> bool {
        match self {
            Tool::Hand | Tool::Zoom | Tool::RotateView | Tool::Dropper | Tool::Camera => true,
            // pencil lines are vector outlines: only vector layers take them
            // editable gradients live on vector paint, so Edit Gradient/Texture needs a vector layer too
            Tool::Contour | Tool::CloseGap | Tool::Pencil | Tool::EditGradient => kind == LayerKind::Vector,
            _ => kind.drawable(),
        }
    }
    pub fn selects(&self) -> bool {
        matches!(self, Tool::Select | Tool::Cutter | Tool::SelectColour | Tool::LayerTransform)
    }
}

/// Tools that share one button in the Tools toolbar (Select with Cutter and Select by Colour).
pub const SELECT_GROUP: [Tool; 3] = [Tool::Select, Tool::Cutter, Tool::SelectColour];
/// The colour-filling tools share one button too.
pub const PAINT_GROUP: [Tool; 4] = [Tool::Paint, Tool::PaintUnpainted, Tool::Unpaint, Tool::CloseGap];
/// Brush and Stencil Brush share one button.
pub const BRUSH_GROUP: [Tool; 2] = [Tool::Brush, Tool::Stencil];
/// Rectangle, Ellipse, Line and Polyline share one button (Rectangle holds it).
pub const SHAPE_GROUP: [Tool; 4] = [Tool::Rect, Tool::Ellipse, Tool::Line, Tool::Polyline];
/// Hand, Zoom and Rotate View share one button (Hand holds it).
pub const NAV_GROUP: [Tool; 3] = [Tool::Hand, Tool::Zoom, Tool::RotateView];

/// The shared toolbar button a tool belongs to, if any.
pub fn tool_group(t: Tool) -> Option<&'static [Tool]> {
    if SELECT_GROUP.contains(&t) {
        Some(&SELECT_GROUP)
    } else if PAINT_GROUP.contains(&t) {
        Some(&PAINT_GROUP)
    } else if BRUSH_GROUP.contains(&t) {
        Some(&BRUSH_GROUP)
    } else if SHAPE_GROUP.contains(&t) {
        Some(&SHAPE_GROUP)
    } else if NAV_GROUP.contains(&t) {
        Some(&NAV_GROUP)
    } else {
        None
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
    /// Select tool: Selection Mode (false = Lasso, true = Marquee), Easy Drag, Scale Pencil Line Thickness
    pub select_marquee: bool,
    pub easy_drag: bool,
    pub scale_pencil: bool,
    /// Cutter tool: Marquee instead of Lasso, Use Mouse Gesture (single / multiple lines),
    /// Tip Style (0 Bevel, 1 Flat, 2 Round), Antialiasing (bitmap layers)
    pub cutter_marquee: bool,
    pub cutter_gesture: bool,
    pub cutter_multi: bool,
    pub cutter_tip: u8,
    pub cutter_aa: bool,
    pub shape_fill: bool,
    pub text_size: f32,
    /// Paint tool selection mode: false = Lasso, true = Marquee
    pub paint_marquee: bool,
    /// Paint tool Bitmap Options (attachments/picture-73..77): Alpha threshold (0..255),
    /// Colour Tolerance (0..255), Maximum Overlap (px), and Antialiasing.
    pub paint_alpha: u8,
    pub paint_tol: u8,
    pub paint_overlap: u8,
    pub paint_aa: bool,
    /// Minimum size ratio (0..1) for pressure taper, plus brush/pencil texture & presets
    pub min_size: f32,
    pub texture: u8,
    pub texture_scale: f32,
    pub texture_strength: f32,
    pub brush_preset: usize,
    pub pencil_preset: usize,
}

pub const BRUSH_PRESETS: [(&str, f32, f32, f32, f32, u8, f32, f32); 5] = [
    ("Hard Round", 8.0, 0.25, 0.90, 0.35, 0, 1.0, 0.65),
    ("Soft Round", 18.0, 0.20, 0.35, 0.45, 0, 1.0, 0.65),
    ("Charcoal Brush", 22.0, 0.30, 0.65, 0.30, 2, 1.2, 0.80),
    ("Pastel Chalk", 26.0, 0.35, 0.70, 0.25, 3, 1.4, 0.75),
    ("Paper Texture", 16.0, 0.25, 0.80, 0.35, 1, 1.0, 0.70),
];

pub const PENCIL_PRESETS: [(&str, f32, f32, f32, u8, f32, f32); 5] = [
    ("Clean Pencil", 3.0, 0.30, 0.35, 0, 1.0, 0.65),
    ("Sketch Pencil", 4.0, 0.25, 0.25, 1, 1.0, 0.65),
    ("Textured Charcoal", 6.0, 0.30, 0.30, 2, 1.2, 0.80),
    ("Textured Chalk", 7.0, 0.35, 0.25, 3, 1.3, 0.75),
    ("Stipple Line", 5.0, 0.40, 0.35, 4, 1.1, 0.80),
];

impl Props {
    pub fn new() -> Props {
        let mut size = HashMap::new();
        for (t, s) in [
            (Tool::Brush, 8.0),
            (Tool::Stencil, 24.0),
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
            select_marquee: false,
            easy_drag: false,
            scale_pencil: false,
            cutter_marquee: false,
            cutter_gesture: true,
            cutter_multi: false,
            cutter_tip: 0,
            cutter_aa: false,
            shape_fill: false,
            text_size: 48.0,
            paint_marquee: false,
            paint_alpha: 255,
            paint_tol: 0,
            paint_overlap: 0,
            paint_aa: true,
            min_size: 0.20,
            texture: 0,
            texture_scale: 1.0,
            texture_strength: 0.65,
            brush_preset: 0,
            pencil_preset: 0,
        }
    }
    pub fn size_of(&self, t: Tool) -> f32 {
        *self.size.get(&t).unwrap_or(&8.0)
    }
    pub fn apply_brush_preset(&mut self, idx: usize) {
        if let Some(&(_, sz, min_sz, hard, smooth, tex, ts, tst)) = BRUSH_PRESETS.get(idx) {
            self.brush_preset = idx;
            self.size.insert(Tool::Brush, sz);
            self.min_size = min_sz;
            self.hardness = hard;
            self.smoothing = smooth;
            self.texture = tex;
            self.texture_scale = ts;
            self.texture_strength = tst;
        }
    }
    pub fn apply_pencil_preset(&mut self, idx: usize) {
        if let Some(&(_, sz, min_sz, smooth, tex, ts, tst)) = PENCIL_PRESETS.get(idx) {
            self.pencil_preset = idx;
            self.size.insert(Tool::Pencil, sz);
            self.min_size = min_sz;
            self.smoothing = smooth;
            self.texture = tex;
            self.texture_scale = ts;
            self.texture_strength = tst;
        }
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
    /// selected editable lines (vector layers), with their places in the layer; empty = pixels
    pub strokes: Vec<(usize, VStroke)>,
    /// Select All in Scene: the transform also applies to the same layer in the scene's other panels
    pub scene_wide: bool,
    /// Cutter with Ctrl: artwork cut from the other visible layers (same box, moves with `m`)
    pub others: Vec<(Id, Vec<u8>, Texture2D)>,
    /// the point it turns and flips around, in the selection's own pixels (None = its centre)
    pub pivot: Option<(f32, f32)>,
    /// other selected panels: the same change applies to the artwork in the same box on the
    /// layer of the same name there
    pub multi: Vec<Id>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Handle {
    Move,
    Corner(usize),
    Side(usize),
    Rotate,
    /// the selection's pivot point
    Pivot,
}

#[derive(Clone)]
pub struct XformDrag {
    pub handle: Handle,
    pub m0: Affine,
    pub start: Vec2,
    pub skew: bool,
    /// Alt: scale from the pivot point instead of the opposite side
    pub from_pivot: bool,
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
    pub arc_s: f32,
    pub straight: bool,
    /// Pencil: drawing speed at each point (pixels per second), the time of the last sample,
    /// the time each sample of this frame stands for, and the area drawn last
    pub speeds: Vec<f32>,
    pub dt: f32,
    pub live: raster::IRect,
    /// the id the finished line gets (its random brush marks follow it)
    pub id: Id,
    /// Brush: the stamps so far
    pub brush_live: Option<Box<crate::brush::LiveBrush>>,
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
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TlDrag {
    Scrub,
    Resize { panel: Id, dur0: u32, x0: f32 },
    MovePanel { panel: Id, x0: f32, moved: bool },
    Clip { clip: Id, kind: ClipDrag, x0: f32, start0: f64, in0: f64, out0: f64, vol0: f32, y0: f32 },
    /// a picture on the video track: moved or trimmed
    VClip { clip: Id, kind: ClipDrag, x0: f32, start0: u32, len0: u32 },
    /// a transition's length
    Trans { panel: Id, f0: u32, x0: f32 },
    /// a scene's length (its panels keep their proportions)
    SceneEnd { scene: Id, x0: f32, total0: u32 },
    /// the timeline's scrollbar
    ScrollBar { x0: f32, s0: f32 },
    /// Space + drag or middle-mouse drag panning
    Pan { x0: f32, y0: f32, s0: f32, v0: f32 },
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
    /// a short bit of sound at this time (Audio Scrubbing)
    Snippet(f64),
}

pub struct TexCache {
    pub map: HashMap<Id, (u64, Texture2D, u64)>,
    pub frame: u64,
    /// how many drawings may stay in graphics memory (Preferences > Advanced)
    pub limit: usize,
    /// Preferences > Advanced > OpenGL / Optimized Playback
    pub mipmaps: bool,
    pub premultiply: bool,
    pub async_loading: bool,
    /// new drawings uploaded this frame (asynchronous loading spreads them over frames)
    pub uploads: usize,
}

impl TexCache {
    /// Pixels as the graphics card gets them (premultiplied alpha if chosen).
    pub fn upload_bytes(&self, px: &[u8]) -> Vec<u8> {
        if !self.premultiply {
            return px.to_vec();
        }
        let mut out = px.to_vec();
        for c in out.chunks_exact_mut(4) {
            let a = c[3] as u32;
            if a < 255 {
                c[0] = (c[0] as u32 * a / 255) as u8;
                c[1] = (c[1] as u32 * a / 255) as u8;
                c[2] = (c[2] as u32 * a / 255) as u8;
            }
        }
        out
    }

    /// Rebuild the smaller copies used when zoomed out (Enable Mipmapping).
    pub fn refresh_mipmaps(&self, t: &Texture2D) {
        let id = t.raw_miniquad_id();
        let ctx = unsafe { get_internal_gl() }.quad_context;
        if self.mipmaps {
            ctx.texture_generate_mipmaps(id);
            ctx.texture_set_min_filter(id, miniquad::FilterMode::Linear, miniquad::MipmapFilterMode::Linear);
        } else {
            ctx.texture_set_min_filter(id, miniquad::FilterMode::Linear, miniquad::MipmapFilterMode::None);
        }
    }

    pub fn get(&mut self, l: &Layer, w: u32, h: u32) -> Option<Texture2D> {
        let px = l.pixels.as_ref()?;
        let frame = self.frame;
        if let Some((v, t, used)) = self.map.get_mut(&l.id) {
            *used = frame;
            if *v != l.version {
                let t = t.clone();
                let ver = l.version;
                let bytes = self.upload_bytes(px);
                t.update_from_bytes(w, h, &bytes);
                self.refresh_mipmaps(&t);
                if let Some(e) = self.map.get_mut(&l.id) {
                    e.0 = ver;
                }
                return Some(t);
            }
            return Some(t.clone());
        }
        // asynchronous loading: only a few new drawings per frame, the rest follow
        if self.async_loading && self.uploads >= 3 {
            return None;
        }
        self.uploads += 1;
        let bytes = self.upload_bytes(px);
        let t = Texture2D::from_rgba8(w as u16, h as u16, &bytes);
        t.set_filter(FilterMode::Linear);
        self.refresh_mipmaps(&t);
        self.map.insert(l.id, (l.version, t.clone(), frame));
        if self.map.len() > self.limit.max(20) {
            // drop the least recently used drawings
            let mut v: Vec<(Id, u64)> = self.map.iter().map(|(k, (_, _, u))| (*k, *u)).collect();
            v.sort_by_key(|x| x.1);
            let extra = self.map.len() - self.limit.max(20);
            for (k, u) in v.into_iter().take(extra + 4) {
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
    /// the last selection of lines (panel, layer, line ids): it comes back on that panel
    pub kept_sel: Option<(Id, Id, Vec<Id>)>,
    /// a Select tool press waiting to become a click, lasso or marquee
    pub sel_press: Option<crate::selecttool::SelPress>,
    /// a Cutter press, and the mask of the last cut (Shift+Alt takes areas out of it)
    pub cut_press: Option<crate::cutter::CutPress>,
    pub cut_mask: Option<(Vec<u8>, crate::raster::IRect)>,
    /// the outlines (lasso or box, canvas points) of the cut in place: they stay on screen around it
    pub cut_outlines: Vec<Vec<Vec2>>,
    /// a Cutter cut on a vector layer: the layer's lines before it was split, and the cut pieces' ids
    pub cut_restore: Option<(Id, Id, std::sync::Arc<Vec<VStroke>>, Vec<Id>)>,
    /// Alignment guides: shown, locked, and whether tools snap to them (all tools at once)
    pub guides_shown: bool,
    pub guides_locked: bool,
    pub snap_guides: bool,
    /// a guide being dragged (index in the panel's guides)
    pub guide_drag: Option<usize>,
    /// other panels selected together with the current one (Shift / Ctrl+Shift click), and the
    /// panel the range starts from
    pub panel_sel: Vec<Id>,
    pub panel_anchor: Option<Id>,
    /// Layer > Copy Layers: (where it came from, the layer)
    pub layer_clip: Vec<(String, Layer)>,
    /// Layer > Paste Layer Special dialog
    pub paste_special: Option<crate::editops::PasteSpecial>,
    pub onion: bool,
    /// Light Table: every layer but the selected one shows washed out on the stage
    pub light_table: bool,
    /// Onion Skin: how many panels before / after (0-3), and its other settings (onion.rs)
    pub onion_prev: u32,
    pub onion_next: u32,
    pub onion_selected_only: bool,
    /// flip slider / Flip Forward: show the onion panel at this offset (0 = the current panel)
    pub onion_flip: i32,
    pub onion_flip_hold: Option<f64>,
    pub onion_expand: Option<crate::onion::Expand>,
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
    /// Selected audio track index in Timeline
    pub sel_track: usize,
    /// selected picture on the video track, and the panel whose transition is selected
    pub sel_vclip: Option<Id>,
    pub sel_trans: Option<Id>,
    /// Timeline options (bottom bar) and its scene lengths while a scene is being retimed
    pub tl: crate::timeline::TlOpts,
    pub tl_scene_durs: Vec<(Id, u32)>,
    /// pictures of the video track on the graphics card
    pub vclip_tex: HashMap<Id, Texture2D>,
    /// the panel before a transition, as shown while playing (panel id, its look, picture)
    pub trans_tex: Option<(Id, u64, Texture2D)>,
    /// Thumbnails view: scenes shown folded to their first panel
    pub collapsed_scenes: Vec<Id>,
    pub th_scroll: f32,
    pub th_drag: Option<(Id, Vec2)>,
    pub drop_index: Option<usize>,
    pub grid_view: bool,
    pub menu_open: Option<usize>,
    pub ctx_menu: Option<(Vec2, Vec<(String, crate::commands::Cmd)>)>,
    pub modal: Option<Modal>,
    pub status: (String, f64),
    /// every message shown in the status bar (Windows > Message Log)
    pub log: Vec<(f64, String)>,
    /// the open submenu of the open menu (menus with "Name > item" entries)
    pub menu_sub: Option<String>,
    pub search: String,
    pub search_fields: [bool; 4],
    pub tex: TexCache,
    pub thumbs: HashMap<Id, (u64, Texture2D)>,
    pub onion_tex: HashMap<(Id, u8), (u64, Texture2D)>,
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
    pub lt: crate::ltui::LtSettings,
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
    /// a menu to open after the floating windows are drawn
    pub ctx_menu_pending: Option<crate::commands::Cmd>,
    /// where the next pop-up menu opens (the pointer when it was asked for)
    pub menu_at: Option<Vec2>,
    /// the tab being renamed (Add View menu > Rename Tab...)
    pub rename_view: Option<crate::docking::View>,
    /// Stage view bar options (stagebar.rs)
    pub stage_opts: crate::stagebar::StageOpts,
    /// the Toolbar Manager window (toolbars.rs)
    pub tb_manager: Option<crate::toolbars::TbManager>,
    /// copied camera keyframes and the length of the panel they came from
    pub cam_clip: Option<(Vec<CameraKey>, u32)>,
    /// camera keyframe picked in Tool Properties (panel-local frame)
    pub cam_sel: Option<u32>,
    pub fe_open: bool,
    pub fe_param: usize,
    pub fe_drag: Option<(usize, u32)>,
    pub cam_drag: Option<(crate::camera::CamDrag, CameraKey, Vec2)>,
    /// where every view is docked or floating
    pub docking: crate::docking::Docking,
    /// PDF layout choices (PDF View workspace)
    pub pdf_opts: crate::export::PdfOptions,
    /// Export to Movie options and dialog state
    pub movie_opts: crate::export::MovieExportOpts,
    pub movie_dlg: crate::movieui::MovieDlgState,
    /// Extended Export UI (Export to PDF, Bitmap, Audio, Layout, PDF Profiles, Analysis)
    pub exp_ui: crate::exportui::ExportUiState,
    /// Image and sound import dialogs & drop-target geometry
    pub import_ui: crate::import::ImportState,
    /// Welcome Screen (Create project, presets, recent projects, tutorials & help)
    pub welcome: crate::welcome::WelcomeState,
    /// Panel View collapsible Selection Information toggle
    pub sel_info_open: bool,
    /// page shown in the board and PDF views
    pub board_page: usize,
    /// name of the loaded workspace, and the one to return to after Pitch Mode
    pub workspace_name: String,
    pub workspace_prev: String,
    pub custom_workspaces: Vec<(String, crate::docking::Layout)>,
    /// preferences (Edit > Preferences)
    pub prefs: crate::prefs::Prefs,
    pub prefs_open: bool,
    pub prefs_tab: usize,
    pub prefs_confirm: bool,
    /// Preference Set drop-down open
    pub prefs_dd: bool,
    /// preferences when the dialog opened (Cancel restores them)
    pub prefs_backup: Option<crate::prefs::Prefs>,
    /// background redraws, CPU renderer picture, graphics card name (Preferences > Display)
    pub bg: crate::display::BgRender,
    /// sharp pictures for zooming in (vector layers, bitmap layers above 100 %)
    pub detail: crate::hires::Detail,
    /// pixel density last picked for a new bitmap layer, and the New Layer window
    pub new_density: f32,
    pub new_layer_dlg: Option<bool>,
    /// Spread Layer Motion window: (all panels after this one in the scene, how many otherwise)
    pub spread_dlg: Option<(bool, f32)>,
    /// the Layer toolbar sits in the toolbar row (preference read when the app starts)
    pub layer_bar_horizontal: bool,
    /// the selection tool the shared Select button shows
    pub select_group_tool: Tool,
    /// the paint tool the shared Paint button shows
    pub paint_group_tool: Tool,
    /// the brush the shared Brush button shows
    pub brush_group_tool: Tool,
    /// the shape tool the shared Shapes button shows
    pub shape_group_tool: Tool,
    /// the navigation tool the shared Hand button shows
    pub nav_group_tool: Tool,
    /// full-screen window state (View > Toggle Full Screen)
    pub fullscreen: bool,
    /// Space + middle-mouse drag zoom state (anchor screen pos, start zoom)
    pub space_zoom: Option<(Vec2, f32)>,
    /// Function Editor zoom and pan
    pub fe_zoom: f32,
    pub fe_pan: Vec2,
    pub fe_pan_drag: Option<(Vec2, Vec2)>,
    /// Play Selection range [start_frame, end_frame_exclusive)
    pub play_range: Option<(u32, u32)>,
    /// Keyboard Shortcuts dialog state (search, selected row, listening for new key)
    pub shortcuts_dlg: Option<(String, Option<usize>, bool)>,
    /// Custom keyboard shortcut overrides (command label -> shortcut text)
    pub custom_keys: HashMap<String, String>,
    /// Project Properties dialog (name, width, height, fps)
    pub proj_dlg: Option<(String, String, String, u32)>,
    /// Find in Captions dialog open
    pub find_dlg: bool,
    /// Brush/Pencil Properties dialog open
    pub brush_props_open: bool,
    /// the Pencil tool's settings and presets
    pub pencil: crate::pencil::PencilSettings,
    /// the Brush tool's settings and presets
    pub brush: crate::brush::BrushSettings,
    /// Hold O + drag to resize current drawing tool (tap O switches to Ellipse)
    pub o_down: bool,
    pub o_used: bool,
    pub o_drag: Option<(Vec2, f32, Tool)>,
    /// Alt + press on a drawing tool waits briefly to distinguish click (dropper) vs drag (snap stroke)
    pub alt_dropper: Option<(Vec2, Vec2)>,
    /// Selected swatch index in Colour view for + / - swatch controls
    pub sel_swatch: usize,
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
            kept_sel: None,
            sel_press: None,
            cut_press: None,
            cut_mask: None,
            cut_outlines: vec![],
            cut_restore: None,
            guides_shown: true,
            guides_locked: false,
            snap_guides: true,
            guide_drag: None,
            panel_sel: vec![],
            panel_anchor: None,
            layer_clip: vec![],
            paste_special: None,
            onion: false,
            light_table: false,
            onion_prev: 1,
            onion_next: 1,
            onion_selected_only: false,
            onion_flip: 0,
            onion_flip_hold: None,
            onion_expand: None,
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
            sel_track: 0,
            sel_vclip: None,
            sel_trans: None,
            tl: Default::default(),
            tl_scene_durs: vec![],
            vclip_tex: HashMap::new(),
            trans_tex: None,
            collapsed_scenes: vec![],
            th_scroll: 0.0,
            th_drag: None,
            drop_index: None,
            grid_view: false,
            menu_open: None,
            ctx_menu: None,
            modal: None,
            status: (String::new(), 0.0),
            log: vec![],
            menu_sub: None,
            search: String::new(),
            search_fields: [true; 4],
            tex: TexCache { map: HashMap::new(), frame: 0, limit: 90, mipmaps: true, premultiply: true, async_loading: true, uploads: 0 },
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
            lt: Default::default(),
            color2: [120, 190, 240],
            swatch: 0,
            edit_c2: false,
            flat_tools: false,
            grad_edit: None,
            picker: None,
            picker_tex: None,
            ctx_menu_pending: None,
            menu_at: None,
            rename_view: None,
            stage_opts: Default::default(),
            tb_manager: None,
            cam_clip: None,
            cam_sel: None,
            fe_open: false,
            fe_param: 0,
            fe_drag: None,
            cam_drag: None,
            pdf_opts: Default::default(),
            movie_opts: Default::default(),
            movie_dlg: Default::default(),
            prefs: if mode == RunMode::Normal { crate::prefs::Prefs::load() } else { Default::default() },
            prefs_open: false,
            prefs_tab: 0,
            prefs_confirm: false,
            prefs_dd: false,
            prefs_backup: None,
            bg: Default::default(),
            detail: Default::default(),
            new_density: 1.0,
            new_layer_dlg: None,
            spread_dlg: None,
            layer_bar_horizontal: mode == RunMode::Normal && crate::prefs::Prefs::load().on(crate::prefs::Pref::LayerBarHorizontal),
            select_group_tool: Tool::Select,
            paint_group_tool: Tool::Paint,
            brush_group_tool: Tool::Brush,
            shape_group_tool: Tool::Rect,
            nav_group_tool: Tool::Hand,
            fullscreen: false,
            space_zoom: None,
            fe_zoom: 1.0,
            fe_pan: Vec2::ZERO,
            fe_pan_drag: None,
            play_range: None,
            shortcuts_dlg: None,
            custom_keys: HashMap::new(),
            proj_dlg: None,
            find_dlg: false,
            brush_props_open: false,
            pencil: crate::pencil::PencilSettings::new(mode == RunMode::Normal),
            brush: crate::brush::BrushSettings::new(mode == RunMode::Normal),
            exp_ui: crate::exportui::ExportUiState::new(mode == RunMode::Normal),
            import_ui: Default::default(),
            welcome: crate::welcome::WelcomeState::new(mode, mode == RunMode::Normal),
            sel_info_open: false,
            o_down: false,
            o_used: false,
            o_drag: None,
            alt_dropper: None,
            sel_swatch: 0,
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
        let s = s.into();
        if !s.is_empty() && self.log.last().map(|l| l.1 != s).unwrap_or(true) {
            self.log.push((get_time(), s.clone()));
            if self.log.len() > 500 {
                self.log.remove(0);
            }
        }
        self.status = (s, get_time());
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
        // a plain pick ends a multi-panel selection
        self.panel_sel.clear();
        self.panel_anchor = None;
        if id != self.sel {
            self.commit_pending();
            self.follow_layer_to(id);
            // a selection made on that panel comes back (until a new selection is made)
            self.restore_kept_selection();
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
        if self.undo.len() > self.prefs.get(crate::prefs::Pref::UndoLevels).max(5.0) as usize {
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

    /// Is the layer at this index the selected layer, or inside the selected group? (Light Table)
    pub fn is_selected_layer_or_child(&self, li: usize) -> bool {
        let p = self.panel();
        let Some(l) = p.layers.get(li) else { return false };
        let mut cur = Some(l.id);
        let mut guard = 0;
        while let Some(id) = cur {
            if id == self.layer {
                return true;
            }
            cur = p.layer(id).and_then(|x| x.parent);
            guard += 1;
            if guard > 64 {
                break;
            }
        }
        false
    }

    pub fn active_kind(&self) -> LayerKind {
        self.panel().layer(self.layer).map(|l| l.kind).unwrap_or(LayerKind::Group)
    }
    pub fn tool_available(&self, t: Tool) -> bool {
        // a locked layer can only be looked at
        if self.active_locked() && !matches!(t, Tool::Hand | Tool::Zoom | Tool::RotateView | Tool::Camera | Tool::Dropper) {
            return false;
        }
        t.works_on(self.active_kind())
    }
    pub fn active_locked(&self) -> bool {
        self.panel().layer(self.layer).map(|l| l.locked).unwrap_or(false)
    }
    pub fn unavailable_message(&self, t: Tool) -> String {
        if self.active_locked() {
            return "This layer is locked - unlock it in the Layers panel (padlock under the eye) to change it".to_string();
        }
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
        self.play_range = None;
        if self.frame + 1 >= self.total_frames() {
            self.frame = 0;
        }
        self.playing = true;
        self.play_t0 = get_time();
        self.play_f0 = self.frame;
        self.audio_req = Some(AudioReq::Start(self.proj.seconds(self.frame)));
    }
    pub fn play_selection(&mut self) {
        self.commit_pending();
        let start = self.proj.panel_start(self.sel);
        let len = self.panel().duration.max(1);
        let end = start + len;
        self.frame = start;
        self.play_range = Some((start, end));
        self.playing = true;
        self.play_t0 = get_time();
        self.play_f0 = start;
        self.audio_req = Some(AudioReq::Start(self.proj.seconds(start)));
    }
    pub fn pause(&mut self) {
        self.playing = false;
        self.play_range = None;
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
        let (r0, r1) = self.play_range.unwrap_or((0, self.total_frames()));
        if f >= r1 as f64 {
            if self.looping {
                self.frame = r0;
                self.play_f0 = r0;
                self.play_t0 = get_time();
                self.audio_req = Some(AudioReq::Start(self.proj.seconds(r0)));
            } else {
                self.frame = r1.saturating_sub(1);
                self.playing = false;
                self.play_range = None;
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
            self.proj.audio_tracks.push(AudioTrack { id: new_id(), name: "A1".into(), muted: false, solo: false, locked: false, clips: vec![] });
        }
        // first track that is free at the playhead
        let ti = match self.proj.audio_tracks.iter().position(|t| !t.clips.iter().any(|c| c.start < at + secs && c.end() > at)) {
            Some(i) => i,
            None => {
                let n = self.proj.audio_tracks.len() + 1;
                self.proj.audio_tracks.push(AudioTrack { id: new_id(), name: format!("A{n}"), muted: false, solo: false, locked: false, clips: vec![] });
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
        // Auto-save (minutes): 0 = Never
        let minutes = self.prefs.get(crate::prefs::Pref::AutosaveMinutes);
        if minutes < 0.5 {
            return;
        }
        if self.dirty && self.stroke.is_none() && now - self.changed_at > 3.0 && now - self.saved_at > minutes as f64 * 60.0 {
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
        if SELECT_GROUP.contains(&t) {
            self.select_group_tool = t;
        }
        if PAINT_GROUP.contains(&t) {
            self.paint_group_tool = t;
        }
        if BRUSH_GROUP.contains(&t) {
            self.brush_group_tool = t;
        }
        if SHAPE_GROUP.contains(&t) {
            self.shape_group_tool = t;
        }
        if NAV_GROUP.contains(&t) {
            self.nav_group_tool = t;
        }
        if t != self.tool {
            if !t.selects() || t == Tool::LayerTransform || self.tool == Tool::LayerTransform {
                self.commit_floating();
            }
            self.lt.snap_cache = None;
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
