//! Story data: project > sequences (optional act label) > scenes > panels > layers,
//! plus audio tracks with clips. Pixel and sound data are shared copy-on-write
//! (Arc) so that undo snapshots of the whole project are cheap.

use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

pub type Id = u64;

static NEXT_ID: AtomicU64 = AtomicU64::new(1);
static NEXT_VERSION: AtomicU64 = AtomicU64::new(1);

pub fn new_id() -> Id {
    NEXT_ID.fetch_add(1, Ordering::Relaxed)
}
pub fn ensure_ids_above(v: Id) {
    let mut cur = NEXT_ID.load(Ordering::Relaxed);
    while cur <= v {
        match NEXT_ID.compare_exchange(cur, v + 1, Ordering::Relaxed, Ordering::Relaxed) {
            Ok(_) => break,
            Err(c) => cur = c,
        }
    }
}
/// Every change to a layer's pixels gets a globally unique version number.
pub fn new_version() -> u64 {
    NEXT_VERSION.fetch_add(1, Ordering::Relaxed)
}

/// Naming and timing preferences (set from Preferences each frame).
pub static SCENE_INCREMENT: AtomicU64 = AtomicU64::new(1);
pub static SCENE_DIGITS: AtomicU64 = AtomicU64::new(1);
/// 0 = one second at the project's frame rate
pub static NEW_PANEL_FRAMES: AtomicU64 = AtomicU64::new(0);

pub fn scene_label(n: u64) -> String {
    let digits = SCENE_DIGITS.load(Ordering::Relaxed).clamp(1, 6) as usize;
    format!("{:0width$}", n, width = digits)
}
pub fn new_panel_frames(fps: u32) -> u32 {
    match NEW_PANEL_FRAMES.load(Ordering::Relaxed) {
        0 => fps,
        n => n as u32,
    }
}
pub const SAMPLE_RATE: u32 = 44100;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LayerKind {
    /// Pixel drawing (phase 1).
    Bitmap,
    /// Folder that holds other layers (phase 1).
    Group,
    /// Stroke-based drawing (reserved for phase 3).
    Vector,
    /// Imported 3D model (reserved for phase 4).
    Model3D,
}

/// Keyframe for layer animation: where the layer is moved to (pixels), its scale, rotation
/// (degrees, counter-clockwise) and opacity at a frame of its panel.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct LayerKey {
    pub frame: u32,
    pub x: f32,
    pub y: f32,
    pub scale: f32,
    pub rotation: f32,
    pub opacity: f32,
    /// vertical scale when it differs from `scale` (Layer Transform: Scale X / Y)
    #[serde(default)]
    pub sy: Option<f32>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Layer {
    pub id: Id,
    pub name: String,
    pub kind: LayerKind,
    pub visible: bool,
    pub opacity: f32,
    #[serde(default)]
    pub parent: Option<Id>,
    #[serde(default)]
    pub collapsed: bool,
    #[serde(default)]
    pub keys: Vec<LayerKey>,
    /// Index of the pixel blob in a saved file (only used while saving/loading).
    #[serde(default)]
    pub blob: Option<u32>,
    /// RGBA, straight alpha, project width x height. None = still empty.
    #[serde(skip)]
    pub pixels: Option<Arc<Vec<u8>>>,
    #[serde(skip)]
    pub version: u64,
    /// Editable lines drawn on top of `base` (reshaped with the Contour Editor).
    #[serde(default)]
    pub strokes: Arc<Vec<VStroke>>,
    /// Flattened picture under the editable lines. None = transparent.
    #[serde(skip)]
    pub base: Option<Arc<Vec<u8>>>,
    /// Bitmap layers: pixel density (1.0 = 100 %, enough to show the drawing at its normal size).
    #[serde(default = "one_f32")]
    pub density: f32,
    /// Bitmap layers above 100 %: the drawing at full density (see hires.rs).
    #[serde(skip)]
    pub hires: Option<Arc<Vec<u8>>>,
    /// The project-size pixels `hires` matches (changes since then are copied in).
    #[serde(skip)]
    pub hires_src: Option<Arc<Vec<u8>>>,
    /// changes whenever `hires` changes (for the stage texture)
    #[serde(skip)]
    pub hires_gen: u64,
    /// Index of the full-density picture in a saved file.
    #[serde(default)]
    pub hires_blob: Option<u32>,
    /// Background layers are left out of the Onion Skin. None = the default (only "BG" is one).
    #[serde(default)]
    pub background: Option<bool>,
    /// locked: nothing can be drawn on or changed on it (Layers panel)
    #[serde(default)]
    pub locked: bool,
    /// layer animation enabled (Layers panel)
    #[serde(default)]
    pub animate: bool,
    /// Layer Transform: frames the movement takes to speed up at its start and slow down at its end
    #[serde(default)]
    pub ease_in: u32,
    #[serde(default)]
    pub ease_out: u32,
    /// Layer Transform: the point the layer turns and scales around (None = centre of the camera frame)
    #[serde(default)]
    pub pivot: Option<(f32, f32)>,
    /// Edit > Group Drawing Selection: lines on this layer that select and move together
    #[serde(default)]
    pub stroke_groups: Vec<Vec<Id>>,
}

fn one_f32() -> f32 {
    1.0
}

/// How a pencil property (size or opacity) changes along a line: pen pressure, tilt and speed
/// (each can be inverted), tapers at the start and end (in pixels or % of the line) and a fade.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Dynamics {
    /// the smallest value, as a part (0..1) of the maximum
    pub min: f32,
    pub pressure: bool,
    pub pressure_inv: bool,
    pub tilt: bool,
    pub tilt_inv: bool,
    pub speed: bool,
    pub speed_inv: bool,
    /// how fast the line must be drawn to reach the minimum (0..1)
    pub speed_sens: f32,
    /// tapers measured in % of the line instead of pixels
    pub taper_pct: bool,
    pub start_taper: bool,
    pub start_len: f32,
    pub end_taper: bool,
    pub end_len: f32,
    pub fade: bool,
    pub fade_len: f32,
}

impl Dynamics {
    pub const fn new(min: f32, pressure: bool) -> Dynamics {
        Dynamics {
            min,
            pressure,
            pressure_inv: false,
            tilt: false,
            tilt_inv: false,
            speed: false,
            speed_inv: false,
            speed_sens: 0.5,
            taper_pct: false,
            start_taper: false,
            start_len: 100.0,
            end_taper: false,
            end_len: 100.0,
            fade: false,
            fade_len: 1000.0,
        }
    }
}

/// A pencil line's size and opacity behaviour, and its contour smoothing (0..100).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PenDyn {
    pub size: Dynamics,
    pub opacity: Dynamics,
    #[serde(default)]
    pub contour: f32,
}

/// Corner style of a pencil line where it turns sharply.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Join {
    #[default]
    Round,
    Mitre,
    Bevel,
}

/// How a line ends where part of it was removed.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Default)]
pub enum Cap {
    #[default]
    Round,
    Flat,
    /// cut at an angle: the direction across the cut (the Cutter's stroke)
    Bevel(f32, f32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum StrokeKind {
    Brush,
    Pencil,
    Eraser,
    Stencil,
    /// Stamp shape index (see raster::StampShape::ALL)
    Stamp(u8),
    /// Line, rectangle, ellipse and polyline outlines
    Shape,
    /// Paint / Paint Unpainted / Unpaint click (seed point = points[0])
    Fill,
    /// Invisible line from the Close Gap tool: closes zones for painting
    Gap,
}

/// One point of an editable line. Handles are offsets from the point (Bezier controls).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct VPoint {
    pub x: f32,
    pub y: f32,
    pub p: f32,
    #[serde(default)]
    pub hin: (f32, f32),
    #[serde(default)]
    pub hout: (f32, f32),
}

/// An editable line: the points, its look, and how it was drawn.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct VStroke {
    pub id: Id,
    pub kind: StrokeKind,
    pub color: [u8; 3],
    pub opacity: f32,
    pub size: f32,
    #[serde(default)]
    pub hardness: f32,
    #[serde(default)]
    pub pressure_size: bool,
    #[serde(default)]
    pub pressure_opacity: bool,
    #[serde(default)]
    pub spacing: f32,
    #[serde(default)]
    pub closed: bool,
    #[serde(default)]
    pub filled: bool,
    #[serde(default)]
    pub cap_start: Cap,
    #[serde(default)]
    pub cap_end: Cap,
    pub points: Vec<VPoint>,
    #[serde(default)]
    pub fill: Option<FillSpec>,
    /// Pencil lines: size / opacity dynamics (None = the older fixed pressure response)
    #[serde(default)]
    pub pen: Option<PenDyn>,
    /// Pencil lines: drawing speed (pixels per second) at each point
    #[serde(default)]
    pub speeds: Vec<f32>,
    /// Pencil lines: corner style
    #[serde(default)]
    pub join: Join,
    /// Brush lines: tip, smoothing, transparency, dual tip and paper texture (None = older brush lines)
    #[serde(default)]
    pub brush: Option<Box<crate::brush::BrushLook>>,
    /// Stencil brush lines: Repaint (true) or Overlay (false)
    #[serde(default)]
    pub repaint: bool,
    /// Procedural texture index: 0 = Solid, 1 = Paper Grain, 2 = Charcoal, 3 = Chalk, 4 = Stipple
    #[serde(default)]
    pub texture: u8,
    #[serde(default = "d_tex_scale")]
    pub texture_scale: f32,
    #[serde(default = "d_tex_strength")]
    pub texture_strength: f32,
}

fn d_tex_scale() -> f32 { 1.0 }
fn d_tex_strength() -> f32 { 0.65 }

impl LayerKind {
    /// Layers you can draw on.
    pub fn drawable(&self) -> bool {
        matches!(self, LayerKind::Bitmap | LayerKind::Vector)
    }
}

/// Gradient used by the Paint tools (edited with Edit Gradient/Texture).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Gradient {
    pub radial: bool,
    pub a: (f32, f32),
    pub b: (f32, f32),
    pub c2: [u8; 3],
}

/// A recorded Paint-tool click on a vector layer (replayed so fills follow edited lines).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FillSpec {
    /// 0 Paint, 1 Paint Unpainted, 2 Unpaint
    pub mode: u8,
    pub tolerance: u8,
    pub gap: u32,
    #[serde(default)]
    pub grad: Option<Gradient>,
}

impl Layer {
    pub fn vector(name: &str) -> Layer {
        let mut l = Layer::bitmap(name);
        l.kind = LayerKind::Vector;
        l
    }
    /// Flatten the editable lines into the picture (used before pixel-only tools).
    pub fn bake(&mut self) {
        if !self.strokes.is_empty() {
            self.base = self.pixels.clone();
            self.strokes = Arc::new(vec![]);
        }
    }
    pub fn bitmap(name: &str) -> Layer {
        Layer {
            id: new_id(),
            name: name.to_string(),
            kind: LayerKind::Bitmap,
            visible: true,
            opacity: 1.0,
            parent: None,
            collapsed: false,
            keys: vec![],
            blob: None,
            pixels: None,
            version: new_version(),
            strokes: Arc::new(vec![]),
            base: None,
            density: 1.0,
            hires: None,
            hires_src: None,
            hires_gen: 0,
            hires_blob: None,
            background: None,
            locked: false,
            animate: false,
            ease_in: 0,
            ease_out: 0,
            pivot: None,
            stroke_groups: vec![],
        }
    }
    /// Left out of the Onion Skin? The BG layer a panel starts with is, unless changed.
    pub fn is_background(&self) -> bool {
        self.kind != LayerKind::Group && self.background.unwrap_or(self.name == "BG")
    }
    pub fn group(name: &str) -> Layer {
        let mut l = Layer::bitmap(name);
        l.kind = LayerKind::Group;
        l
    }
    pub fn deep_clone_new_id(&self) -> Layer {
        let mut l = self.clone();
        l.id = new_id();
        l
    }
    pub fn is_empty(&self) -> bool {
        match &self.pixels {
            None => true,
            Some(p) => !p.chunks_exact(4).any(|c| c[3] != 0),
        }
    }
}

/// Camera keyframe: where the camera looks at a frame of the panel (frame counted from the panel's start).
/// x, y = centre of the camera frame on the drawing; zoom 1 = the whole frame, 2 = twice as close;
/// rotation in radians.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CameraKey {
    pub frame: u32,
    pub x: f32,
    pub y: f32,
    pub zoom: f32,
    pub rotation: f32,
    /// lens focal length in millimetres (36 = normal); longer lenses frame tighter
    #[serde(default = "default_focal")]
    pub focal: f32,
}

fn default_focal() -> f32 {
    36.0
}

/// Camera distance from the drawing at zoom 1, in fields (used for the Offset Z truck in/out).
pub const CAMERA_FIELDS: f32 = 12.0;

impl CameraKey {
    pub fn home(w: u32, h: u32) -> CameraKey {
        CameraKey { frame: 0, x: w as f32 / 2.0, y: h as f32 / 2.0, zoom: 1.0, rotation: 0.0, focal: 36.0 }
    }
    /// How much bigger the drawing looks: the truck (zoom) times the lens.
    pub fn eff_zoom(&self) -> f32 {
        let f = if self.focal > 0.0 { self.focal } else { 36.0 };
        (self.zoom * f / 36.0).max(0.01)
    }
    /// Offset Z in fields: 0 at the normal distance, positive moves the camera in.
    pub fn z(&self) -> f32 {
        CAMERA_FIELDS - CAMERA_FIELDS / self.zoom.max(0.01)
    }
    pub fn set_z(&mut self, z: f32) {
        let z = z.clamp(-120.0, CAMERA_FIELDS - 1.2);
        self.zoom = CAMERA_FIELDS / (CAMERA_FIELDS - z);
    }
    pub fn same_view(&self, o: &CameraKey) -> bool {
        (self.x - o.x).abs() < 1e-3 && (self.y - o.y).abs() < 1e-3 && (self.eff_zoom() - o.eff_zoom()).abs() < 1e-5 && (self.rotation - o.rotation).abs() < 1e-5
    }
    pub fn is_home(&self, w: u32, h: u32) -> bool {
        self.same_view(&CameraKey::home(w, h))
    }
    /// Maps drawing coordinates to output-frame coordinates (what the camera sees fills the frame).
    pub fn to_output(&self, w: u32, h: u32) -> crate::raster::Affine {
        use crate::raster::Affine;
        Affine::translate(-self.x, -self.y)
            .then(&Affine::rotate(-self.rotation))
            .then(&Affine::scale(self.eff_zoom(), self.eff_zoom()))
            .then(&Affine::translate(w as f32 / 2.0, h as f32 / 2.0))
    }
}

impl Panel {
    /// The camera at a frame of this panel: held before the first keyframe and after the last;
    /// in between it moves at a steady speed, with the panel's Ease In / Ease Out (frames) at the ends.
    pub fn camera_at(&self, f: f32, w: u32, h: u32) -> CameraKey {
        let keys = &self.camera_keys;
        if keys.is_empty() {
            return CameraKey::home(w, h);
        }
        if f <= keys[0].frame as f32 {
            return keys[0];
        }
        let last = keys[keys.len() - 1];
        if f >= last.frame as f32 {
            return last;
        }
        // eased time: speed ramps up over ease-in frames and down over ease-out frames
        let first = keys[0].frame as f32;
        let total = (last.frame as f32 - first).max(1.0);
        let mut a = self.camera_ease_in as f32;
        let mut b = self.camera_ease_out as f32;
        if a + b > total {
            let k = total / (a + b);
            a *= k;
            b *= k;
        }
        let t = f - first;
        let vmax = total / (total - a / 2.0 - b / 2.0).max(1e-3);
        let s = if a > 0.0 && t < a {
            vmax * t * t / (2.0 * a)
        } else if b > 0.0 && t > total - b {
            total - vmax * (total - t) * (total - t) / (2.0 * b)
        } else {
            vmax * (a / 2.0 + (t - a))
        };
        let f = first + s.clamp(0.0, total);
        for k in 1..keys.len() {
            let (a, b) = (keys[k - 1], keys[k]);
            if f <= b.frame as f32 {
                let span = (b.frame - a.frame).max(1) as f32;
                let t = ((f - a.frame as f32) / span).clamp(0.0, 1.0);
                let l = |p: f32, q: f32| p + (q - p) * t;
                return CameraKey { frame: f as u32, x: l(a.x, b.x), y: l(a.y, b.y), zoom: l(a.zoom, b.zoom), rotation: l(a.rotation, b.rotation), focal: l(a.focal, b.focal) };
            }
        }
        last
    }
    /// Add or replace a keyframe and keep them in order.
    pub fn set_camera_key(&mut self, k: CameraKey) {
        self.camera_keys.retain(|x| x.frame != k.frame);
        self.camera_keys.push(k);
        self.camera_keys.sort_by_key(|x| x.frame);
    }
}

/// Transition into this panel from the one before: "Dissolve", "Wipe" or "Slide" over `frames`.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Transition {
    pub kind: String,
    pub frames: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PanelPdfOverride {
    pub customized: bool,
    pub export_to_pdf: bool,
    pub force_new_page: bool,
    pub full_page: bool,
    pub max_height_pct: u32,
    pub expand: bool,
    pub zoom_pct: u32,
    pub export_all_captions: bool,
    /// Selected captions: [Dialogue, Action Notes, Slugging, Notes]
    pub fields: [bool; 4],
    pub spread_captions: bool,
    pub font_scale_pct: u32,
    pub shrink_to_fit: bool,
    pub export_sketch: bool,
}

impl Default for PanelPdfOverride {
    fn default() -> Self {
        Self {
            customized: false,
            export_to_pdf: true,
            force_new_page: false,
            full_page: false,
            max_height_pct: 60,
            expand: false,
            zoom_pct: 85,
            export_all_captions: true,
            fields: [true; 4],
            spread_captions: false,
            font_scale_pct: 100,
            shrink_to_fit: false,
            export_sketch: true,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Panel {
    pub id: Id,
    pub duration: u32,
    pub dialogue: String,
    pub action: String,
    #[serde(default)]
    pub slugging: String,
    pub notes: String,
    pub layers: Vec<Layer>,
    #[serde(default)]
    pub camera_keys: Vec<CameraKey>,
    /// Ease In / Ease Out of the camera move, in frames
    #[serde(default)]
    pub camera_ease_in: u32,
    #[serde(default)]
    pub camera_ease_out: u32,
    #[serde(default)]
    pub transition: Option<Transition>,
    /// Track changes flag (reserved for phase 3).
    #[serde(default)]
    pub revised: bool,
    #[serde(default)]
    pub pdf: PanelPdfOverride,
    /// alignment guides of this panel (each panel has its own)
    #[serde(default)]
    pub guides: Vec<Guide>,
}

/// An alignment guide: a horizontal or vertical ruler across the stage (canvas pixels).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Guide {
    pub vertical: bool,
    pub pos: f32,
}

impl Panel {
    pub fn new(duration: u32) -> Panel {
        Panel {
            id: new_id(),
            duration,
            dialogue: String::new(),
            action: String::new(),
            slugging: String::new(),
            notes: String::new(),
            layers: vec![Layer::vector("A"), Layer::vector("BG")],
            camera_keys: vec![],
            camera_ease_in: 0,
            camera_ease_out: 0,
            transition: None,
            revised: false,
            pdf: PanelPdfOverride::default(),
            guides: vec![],
        }
    }
    /// A copy with fresh ids; drawings are shared until one of them is edited.
    pub fn duplicate(&self) -> Panel {
        let mut p = self.clone();
        p.id = new_id();
        let mut map = std::collections::HashMap::new();
        for l in p.layers.iter_mut() {
            let nid = new_id();
            map.insert(l.id, nid);
            l.id = nid;
        }
        for l in p.layers.iter_mut() {
            if let Some(par) = l.parent {
                l.parent = map.get(&par).copied();
            }
        }
        p
    }
    pub fn layer(&self, id: Id) -> Option<&Layer> {
        self.layers.iter().find(|l| l.id == id)
    }
    pub fn layer_mut(&mut self, id: Id) -> Option<&mut Layer> {
        self.layers.iter_mut().find(|l| l.id == id)
    }
    /// Sum of layer versions; changes whenever any drawing or visibility changes.
    pub fn look_key(&self) -> u64 {
        let mut k: u64 = 1469598103934665603;
        for l in &self.layers {
            k = k.wrapping_mul(1099511628211) ^ l.version;
            k = k.wrapping_mul(1099511628211) ^ (l.visible as u64);
            k = k.wrapping_mul(1099511628211) ^ (l.opacity * 1000.0) as u64;
            k = k.wrapping_mul(1099511628211) ^ l.parent.unwrap_or(0);
            k = k.wrapping_mul(1099511628211) ^ l.id;
        }
        k
    }
    /// Layers in the order they appear in the layer list (top first), with depth.
    pub fn display_order(&self) -> Vec<(usize, usize)> {
        let mut out = vec![];
        fn walk(p: &Panel, parent: Option<Id>, depth: usize, out: &mut Vec<(usize, usize)>) {
            for (i, l) in p.layers.iter().enumerate() {
                if l.parent == parent {
                    out.push((i, depth));
                    if l.kind == LayerKind::Group && depth < 8 {
                        walk(p, Some(l.id), depth + 1, out);
                    }
                }
            }
        }
        walk(self, None, 0, &mut out);
        // Layers whose parent went missing still show at the top level.
        for (i, l) in self.layers.iter().enumerate() {
            if !out.iter().any(|(j, _)| *j == i) {
                let _ = l;
                out.push((i, 0));
            }
        }
        out
    }
    /// Drawable layers from bottom to top with their effective opacity (groups applied).
    pub fn render_stack(&self) -> Vec<(usize, f32)> {
        let order = self.display_order();
        let mut out = vec![];
        for &(i, _) in order.iter().rev() {
            let l = &self.layers[i];
            if !l.kind.drawable() {
                continue;
            }
            let mut vis = l.visible;
            let mut op = l.opacity;
            let mut par = l.parent;
            let mut guard = 0;
            while let Some(pid) = par {
                guard += 1;
                if guard > 10 {
                    break;
                }
                if let Some(g) = self.layer(pid) {
                    vis &= g.visible;
                    op *= g.opacity;
                    par = g.parent;
                } else {
                    break;
                }
            }
            if vis && op > 0.0 && l.pixels.is_some() {
                out.push((i, op));
            }
        }
        out
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Scene {
    pub id: Id,
    pub name: String,
    pub panels: Vec<Panel>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Sequence {
    pub id: Id,
    pub name: String,
    /// Optional act label (acts are an optional level above sequences).
    #[serde(default)]
    pub act: String,
    pub scenes: Vec<Scene>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AudioClip {
    pub id: Id,
    pub source: Id,
    pub name: String,
    /// Where the clip begins on the timeline, in seconds.
    pub start: f64,
    /// Trim points inside the source sound, in seconds.
    pub trim_in: f64,
    pub trim_out: f64,
    /// 1.0 = original level, up to 2.0.
    pub volume: f32,
    /// When set, the clip follows this panel when panels are retimed or reordered.
    #[serde(default)]
    pub linked_panel: Option<Id>,
    /// Offset from the linked panel's start, in seconds.
    #[serde(default)]
    pub link_offset: f64,
}

impl AudioClip {
    pub fn length(&self) -> f64 {
        (self.trim_out - self.trim_in).max(0.0)
    }
    pub fn end(&self) -> f64 {
        self.start + self.length()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AudioTrack {
    pub id: Id,
    pub name: String,
    #[serde(default)]
    pub muted: bool,
    /// Solo: while any track is soloed, only soloed tracks are heard
    #[serde(default)]
    pub solo: bool,
    /// Locked: its clips can't be moved, trimmed or deleted
    #[serde(default)]
    pub locked: bool,
    pub clips: Vec<AudioClip>,
}

/// A picture on the video track of the animatic (shown full frame over the panels).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct VideoClip {
    pub id: Id,
    pub name: String,
    /// first frame on the timeline, and how many frames it shows
    pub start: u32,
    pub len: u32,
    pub w: u32,
    pub h: u32,
    /// picture blob in a saved file
    #[serde(default)]
    pub blob: Option<u32>,
    /// RGBA, w x h
    #[serde(skip)]
    pub px: Option<Arc<Vec<u8>>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AudioSource {
    pub id: Id,
    pub name: String,
    #[serde(default)]
    pub blob: Option<u32>,
    /// Interleaved stereo, 44.1 kHz.
    #[serde(skip)]
    pub samples: Arc<Vec<f32>>,
}

impl AudioSource {
    pub fn seconds(&self) -> f64 {
        self.samples.len() as f64 / 2.0 / SAMPLE_RATE as f64
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Project {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub sequences: Vec<Sequence>,
    pub audio_tracks: Vec<AudioTrack>,
    pub sources: Vec<AudioSource>,
    #[serde(default)]
    pub format_version: u32,
    /// the video track (V1): pictures placed over the panels in the animatic
    #[serde(default)]
    pub video_clips: Vec<VideoClip>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PanelRef {
    pub seq: usize,
    pub scene: usize,
    pub panel: usize,
    pub id: Id,
}

impl Project {
    pub fn new(name: &str, width: u32, height: u32, fps: u32) -> Project {
        Project {
            name: name.to_string(),
            width,
            height,
            fps,
            sequences: vec![Sequence {
                id: new_id(),
                name: "Sequence 1".into(),
                act: String::new(),
                scenes: vec![Scene { id: new_id(), name: scene_label(SCENE_INCREMENT.load(Ordering::Relaxed).max(1)), panels: vec![Panel::new(new_panel_frames(fps))] }],
            }],
            audio_tracks: vec![
                AudioTrack { id: new_id(), name: "A1".into(), muted: false, solo: false, locked: false, clips: vec![] },
                AudioTrack { id: new_id(), name: "A2".into(), muted: false, solo: false, locked: false, clips: vec![] },
            ],
            sources: vec![],
            format_version: 1,
            video_clips: vec![],
        }
    }

    pub fn refs(&self) -> Vec<PanelRef> {
        let mut v = vec![];
        for (si, s) in self.sequences.iter().enumerate() {
            for (ci, c) in s.scenes.iter().enumerate() {
                for (pi, p) in c.panels.iter().enumerate() {
                    v.push(PanelRef { seq: si, scene: ci, panel: pi, id: p.id });
                }
            }
        }
        v
    }
    pub fn panel_count(&self) -> usize {
        self.sequences.iter().flat_map(|s| s.scenes.iter()).map(|c| c.panels.len()).sum()
    }
    pub fn scene_count(&self) -> usize {
        self.sequences.iter().map(|s| s.scenes.len()).sum()
    }
    pub fn find(&self, id: Id) -> Option<PanelRef> {
        self.refs().into_iter().find(|r| r.id == id)
    }
    pub fn panel_at(&self, r: PanelRef) -> &Panel {
        &self.sequences[r.seq].scenes[r.scene].panels[r.panel]
    }
    pub fn panel(&self, id: Id) -> Option<&Panel> {
        for s in &self.sequences {
            for c in &s.scenes {
                for p in &c.panels {
                    if p.id == id {
                        return Some(p);
                    }
                }
            }
        }
        None
    }
    pub fn panel_mut(&mut self, id: Id) -> Option<&mut Panel> {
        for s in &mut self.sequences {
            for c in &mut s.scenes {
                for p in &mut c.panels {
                    if p.id == id {
                        return Some(p);
                    }
                }
            }
        }
        None
    }
    pub fn panels(&self) -> Vec<&Panel> {
        self.sequences.iter().flat_map(|s| s.scenes.iter()).flat_map(|c| c.panels.iter()).collect()
    }
    pub fn scene_of(&self, id: Id) -> Option<&Scene> {
        self.find(id).map(|r| &self.sequences[r.seq].scenes[r.scene])
    }
    pub fn scene_of_mut(&mut self, id: Id) -> Option<&mut Scene> {
        let r = self.find(id)?;
        Some(&mut self.sequences[r.seq].scenes[r.scene])
    }
    pub fn total_frames(&self) -> u32 {
        self.panels().iter().map(|p| p.duration).sum()
    }
    pub fn panel_start(&self, id: Id) -> u32 {
        let mut f = 0;
        for p in self.panels() {
            if p.id == id {
                return f;
            }
            f += p.duration;
        }
        f
    }
    /// The panel shown at a frame, and the frame it starts on.
    pub fn panel_at_frame(&self, frame: u32) -> (Id, u32) {
        let mut f = 0;
        let ps = self.panels();
        for p in &ps {
            if frame < f + p.duration {
                return (p.id, f);
            }
            f += p.duration;
        }
        let last = ps.last().unwrap();
        (last.id, f - last.duration)
    }
    pub fn flat_index(&self, id: Id) -> usize {
        self.refs().iter().position(|r| r.id == id).unwrap_or(0)
    }
    pub fn source(&self, id: Id) -> Option<&AudioSource> {
        self.sources.iter().find(|s| s.id == id)
    }
    pub fn clip_mut(&mut self, id: Id) -> Option<&mut AudioClip> {
        self.audio_tracks.iter_mut().flat_map(|t| t.clips.iter_mut()).find(|c| c.id == id)
    }
    pub fn clip(&self, id: Id) -> Option<&AudioClip> {
        self.audio_tracks.iter().flat_map(|t| t.clips.iter()).find(|c| c.id == id)
    }
    pub fn seconds(&self, frames: u32) -> f64 {
        frames as f64 / self.fps as f64
    }

    // ---------- panel operations ----------

    pub fn add_panel_after(&mut self, id: Id) -> Id {
        let fps = self.fps;
        let r = self.find(id).unwrap();
        let mut np = Panel::new(new_panel_frames(fps));
        // Keep the same layer names as the panel we came from.
        let src = self.panel_at(r);
        np.layers = src
            .layers
            .iter()
            .map(|l| {
                let mut n = match l.kind {
                    LayerKind::Group => Layer::group(&l.name),
                    LayerKind::Bitmap => Layer::bitmap(&l.name),
                    _ => Layer::vector(&l.name),
                };
                n.id = l.id; // remapped below
                n.parent = l.parent;
                n.visible = l.visible;
                n.opacity = l.opacity;
                n.density = l.density;
                n.background = l.background;
                n
            })
            .collect();
        let mut map = std::collections::HashMap::new();
        for l in np.layers.iter_mut() {
            let nid = new_id();
            map.insert(l.id, nid);
            l.id = nid;
        }
        for l in np.layers.iter_mut() {
            l.parent = l.parent.and_then(|p| map.get(&p).copied());
        }
        let nid = np.id;
        self.sequences[r.seq].scenes[r.scene].panels.insert(r.panel + 1, np);
        nid
    }

    pub fn duplicate_panel(&mut self, id: Id) -> Id {
        let r = self.find(id).unwrap();
        let np = self.panel_at(r).duplicate();
        let nid = np.id;
        self.sequences[r.seq].scenes[r.scene].panels.insert(r.panel + 1, np);
        nid
    }

    /// Removes a panel and returns the panel to select next. Keeps at least one panel.
    pub fn delete_panel(&mut self, id: Id) -> Option<Id> {
        if self.panel_count() <= 1 {
            return None;
        }
        let refs = self.refs();
        let idx = refs.iter().position(|r| r.id == id)?;
        let next = if idx + 1 < refs.len() { refs[idx + 1].id } else { refs[idx - 1].id };
        let r = refs[idx];
        self.sequences[r.seq].scenes[r.scene].panels.remove(r.panel);
        self.prune_empty();
        Some(next)
    }

    fn prune_empty(&mut self) {
        for s in self.sequences.iter_mut() {
            s.scenes.retain(|c| !c.panels.is_empty());
        }
        self.sequences.retain(|s| !s.scenes.is_empty());
    }

    /// Move a panel so that it lands at flat position `to` (0..=count-1 after removal).
    /// It joins the scene of the panel it is dropped in front of (or the last scene).
    pub fn move_panel(&mut self, id: Id, to: usize) {
        let Some(r) = self.find(id) else { return };
        let p = self.sequences[r.seq].scenes[r.scene].panels.remove(r.panel);
        let scene_empty = self.sequences[r.seq].scenes[r.scene].panels.is_empty();
        let refs = self.refs();
        if refs.is_empty() {
            // It was the only panel; put it back.
            self.sequences[r.seq].scenes[r.scene].panels.push(p);
            return;
        }
        if to < refs.len() {
            let t = refs[to];
            // Dropping right after the end of the old scene keeps it in that scene.
            self.sequences[t.seq].scenes[t.scene].panels.insert(t.panel, p);
        } else {
            let t = *refs.last().unwrap();
            self.sequences[t.seq].scenes[t.scene].panels.insert(t.panel + 1, p);
        }
        if scene_empty {
            self.prune_empty();
        }
    }

    // ---------- scene operations ----------

    pub fn next_scene_name_pub(&self) -> String {
        self.next_scene_name()
    }

    fn next_scene_name(&self) -> String {
        let mut max = 0;
        for s in &self.sequences {
            for c in &s.scenes {
                if let Ok(n) = c.name.trim().parse::<u64>() {
                    max = max.max(n);
                }
            }
        }
        let inc = SCENE_INCREMENT.load(Ordering::Relaxed).max(1);
        // next multiple of the increment after the highest number
        scene_label((max / inc + 1) * inc)
    }

    /// New scene with one empty panel right after the scene holding `id`.
    pub fn new_scene_after(&mut self, id: Id) -> Id {
        let r = self.find(id).unwrap();
        let name = self.next_scene_name();
        let p = Panel::new(new_panel_frames(self.fps));
        let pid = p.id;
        self.sequences[r.seq].scenes.insert(r.scene + 1, Scene { id: new_id(), name, panels: vec![p] });
        pid
    }

    /// Start a new scene at this panel: it and the panels after it move into the new scene.
    pub fn split_scene_at(&mut self, id: Id) -> bool {
        let r = self.find(id).unwrap();
        if r.panel == 0 {
            return false;
        }
        let name = self.next_scene_name();
        let rest: Vec<Panel> = self.sequences[r.seq].scenes[r.scene].panels.drain(r.panel..).collect();
        self.sequences[r.seq].scenes.insert(r.scene + 1, Scene { id: new_id(), name, panels: rest });
        true
    }

    /// Join the scene holding `id` onto the scene before it.
    pub fn join_scene_with_previous(&mut self, id: Id) -> bool {
        let r = self.find(id).unwrap();
        if r.scene == 0 {
            return false;
        }
        let c = self.sequences[r.seq].scenes.remove(r.scene);
        self.sequences[r.seq].scenes[r.scene - 1].panels.extend(c.panels);
        true
    }

    pub fn duplicate_scene(&mut self, id: Id) -> Id {
        let r = self.find(id).unwrap();
        let src = &self.sequences[r.seq].scenes[r.scene];
        let panels: Vec<Panel> = src.panels.iter().map(|p| p.duplicate()).collect();
        let first = panels[0].id;
        let name = format!("{} copy", src.name);
        self.sequences[r.seq].scenes.insert(r.scene + 1, Scene { id: new_id(), name, panels });
        first
    }

    pub fn delete_scene(&mut self, id: Id) -> Option<Id> {
        if self.scene_count() <= 1 {
            return None;
        }
        let r = self.find(id)?;
        let ids: Vec<Id> = self.sequences[r.seq].scenes[r.scene].panels.iter().map(|p| p.id).collect();
        let refs = self.refs();
        let first = refs.iter().position(|x| x.id == ids[0]).unwrap();
        let last = refs.iter().position(|x| x.id == *ids.last().unwrap()).unwrap();
        let next = if last + 1 < refs.len() { refs[last + 1].id } else { refs[first - 1].id };
        self.sequences[r.seq].scenes.remove(r.scene);
        self.prune_empty();
        Some(next)
    }

    /// Move the whole scene one place earlier (-1) or later (+1), crossing sequences if needed.
    pub fn move_scene(&mut self, id: Id, dir: i32) -> bool {
        let r = self.find(id).unwrap();
        let n = self.sequences[r.seq].scenes.len();
        if dir < 0 {
            if r.scene > 0 {
                self.sequences[r.seq].scenes.swap(r.scene, r.scene - 1);
                return true;
            } else if r.seq > 0 {
                let c = self.sequences[r.seq].scenes.remove(0);
                self.sequences[r.seq - 1].scenes.push(c);
                self.prune_empty();
                return true;
            }
        } else if r.scene + 1 < n {
            self.sequences[r.seq].scenes.swap(r.scene, r.scene + 1);
            return true;
        } else if r.seq + 1 < self.sequences.len() {
            let c = self.sequences[r.seq].scenes.remove(r.scene);
            self.sequences[r.seq + 1].scenes.insert(0, c);
            self.prune_empty();
            return true;
        }
        false
    }

    /// Start a new sequence at the scene holding `id` (that scene and the ones after it move).
    pub fn split_sequence_at(&mut self, id: Id) -> bool {
        let r = self.find(id).unwrap();
        if r.scene == 0 {
            return false;
        }
        let rest: Vec<Scene> = self.sequences[r.seq].scenes.drain(r.scene..).collect();
        let act = self.sequences[r.seq].act.clone();
        let name = format!("Sequence {}", self.sequences.len() + 1);
        self.sequences.insert(r.seq + 1, Sequence { id: new_id(), name, act, scenes: rest });
        true
    }

    pub fn join_sequence_with_previous(&mut self, id: Id) -> bool {
        let r = self.find(id).unwrap();
        if r.seq == 0 {
            return false;
        }
        let s = self.sequences.remove(r.seq);
        self.sequences[r.seq - 1].scenes.extend(s.scenes);
        true
    }

    pub fn renumber_scenes(&mut self) {
        let inc = SCENE_INCREMENT.load(Ordering::Relaxed).max(1);
        let mut n = inc;
        for s in self.sequences.iter_mut() {
            for c in s.scenes.iter_mut() {
                c.name = scene_label(n);
                n += inc;
            }
        }
    }

    /// Keep panel-linked sound clips in place after retiming or reordering.
    pub fn update_linked_clips(&mut self) {
        let starts: std::collections::HashMap<Id, f64> = {
            let mut m = std::collections::HashMap::new();
            let mut f = 0u32;
            for p in self.panels() {
                m.insert(p.id, f as f64 / self.fps as f64);
                f += p.duration;
            }
            m
        };
        for t in self.audio_tracks.iter_mut() {
            for c in t.clips.iter_mut() {
                if let Some(pid) = c.linked_panel {
                    match starts.get(&pid) {
                        Some(s) => c.start = (s + c.link_offset).max(0.0),
                        None => c.linked_panel = None,
                    }
                }
            }
        }
    }

    pub fn max_id(&self) -> Id {
        let mut m = 0;
        for s in &self.sequences {
            m = m.max(s.id);
            for c in &s.scenes {
                m = m.max(c.id);
                for p in &c.panels {
                    m = m.max(p.id);
                    for l in &p.layers {
                        m = m.max(l.id);
                    }
                }
            }
        }
        for t in &self.audio_tracks {
            m = m.max(t.id);
            for c in &t.clips {
                m = m.max(c.id);
            }
        }
        for s in &self.sources {
            m = m.max(s.id);
        }
        m
    }
}

/// "HH:MM:SS:FF" timecode.
pub fn timecode(frames: u32, fps: u32) -> String {
    let fps = fps.max(1);
    let ff = frames % fps;
    let total_s = frames / fps;
    format!("{:02}:{:02}:{:02}:{:02}", total_s / 3600, (total_s / 60) % 60, total_s % 60, ff)
}

/// Short "SS:FF" form used on thumbnails.
pub fn short_time(frames: u32, fps: u32) -> String {
    let fps = fps.max(1);
    let s = frames / fps;
    if s >= 60 {
        format!("{}:{:02}:{:02}", s / 60, s % 60, frames % fps)
    } else {
        format!("{:02}:{:02}", s, frames % fps)
    }
}

/// Accepts "HH:MM:SS:FF", "SS:FF", "2.5s", "36f" or a plain number of frames.
pub fn parse_duration(text: &str, fps: u32) -> Option<u32> {
    let t = text.trim().to_lowercase();
    if t.is_empty() {
        return None;
    }
    if let Some(s) = t.strip_suffix('s') {
        let v: f64 = s.trim().parse().ok()?;
        return Some((v * fps as f64).round().max(1.0) as u32);
    }
    if let Some(f) = t.strip_suffix('f') {
        return f.trim().parse::<u32>().ok().map(|v| v.max(1));
    }
    if t.contains(':') {
        let parts: Vec<u32> = t.split(':').map(|p| p.trim().parse::<u32>()).collect::<Result<_, _>>().ok()?;
        let mut total = 0u32;
        let n = parts.len();
        for (i, v) in parts.iter().enumerate() {
            let from_end = n - 1 - i;
            total += match from_end {
                0 => *v,
                1 => v * fps,
                2 => v * fps * 60,
                _ => v * fps * 3600,
            };
        }
        return Some(total.max(1));
    }
    t.parse::<u32>().ok().map(|v| v.max(1))
}
