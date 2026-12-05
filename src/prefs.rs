//! Preferences: ten tabs of settings, five preference sets, and your own overrides.
//! Changing a preference by hand saves it as an override that wins over every set;
//! switching sets only changes the preferences you haven't customised.

use serde::{Deserialize, Serialize};

pub const SETS: [&str; 5] = ["Basic", "Standard", "Animatic", "3D", "Pitch"];
pub const TABS: [&str; 12] = ["General", "Project Settings", "Naming", "Colours", "Global UI", "Camera", "Tools", "Import/Export", "Pitch Mode", "Playback", "Advanced", "Display"];
pub const DISPLAY_TAB: usize = 11;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Hash)]
pub enum Pref {
    PreserveLength,
    Terminology,
    AutosaveSecs,
    UndoLevels,
    NoNameLimit,
    DefaultFps,
    DefaultPanelFrames,
    SceneIncrement,
    SceneZeros,
    StageGrey,
    OnionPrev,
    OnionNext,
    CompactInfo,
    Tooltips,
    SafeAreas,
    ZoomSlider,
    CameraFrameAlways,
    BrushSize,
    PencilSize,
    Smoothing,
    PressureSize,
    UseFfmpeg,
    PdfPerPage,
    LoopDefault,
    PlaySound,
    CameraPlayback,
    OptimizedDrawings,
    PreloadFrames,
    PreloadPanels,
    TextureCache,
    // Advanced (as laid out in the reference picture)
    PanelsInCache,
    AutosaveMinutes,
    ThumbDelay,
    RealisticPreview,
    SmoothTextures,
    Mipmaps,
    Premultiply,
    Fsaa,
    FsaaSamples,
    Threads,
    AsyncLoading,
    PreloadDrawings,
    // Pitch Mode
    PitchControls,
    PitchDialogue,
    PitchBackground,
    // Display tab
    RenderMode,
    Renderer,
    MarqueeTouches,
    WindowGraphics,
    // Camera tab: Onion Skin
    OnionMax,
    OnionStyle,
    // Global UI: the Layer toolbar in the toolbar row (takes effect after a restart)
    LayerBarHorizontal,
}

pub enum Kind {
    Bool,
    Int { min: f32, max: f32, step: f32 },
    Choice(&'static [&'static str]),
    /// a slider with a value box; `zero` is shown instead of 0 (e.g. "Never")
    Slider { min: f32, max: f32, step: f32, zero: &'static str },
    /// round option buttons, each with an explanation; `false` = not available (greyed)
    Radio(&'static [(&'static str, &'static str, bool)]),
    /// a tick box with an explanation under it
    Check(&'static str),
}

pub const ONION_COLOURS: [&str; 5] = ["Red", "Green", "Blue", "Orange", "Purple"];
pub const ONION_RGB: [[u8; 3]; 5] = [[215, 50, 50], [40, 150, 80], [50, 90, 210], [235, 130, 30], [140, 70, 190]];
/// How the Onion Skin draws neighbouring panels (Camera tab)
pub const ONION_STYLES: [&str; 3] = ["Washed-out colour", "Actual colours", "Outlines only"];

/// (tab, group, preference, label, control, column 0 left / 1 right)
pub fn rows() -> Vec<(usize, &'static str, Pref, &'static str, Kind, u8)> {
    use Kind::*;
    use Pref::*;
    vec![
        (0, "Options", PreserveLength, "Preserve project length when adding transitions", Bool, 0),
        (0, "Options", Terminology, "Terminology style", Choice(&["Animation", "Live Action"]), 0),
        (1, "Project", NoNameLimit, "Disable project name length limitation (30 characters)", Bool, 0),
        (1, "New projects", DefaultFps, "Frame rate", Choice(&["12", "24", "25", "30"]), 0),
        (1, "New projects", DefaultPanelFrames, "Duration of new panels (frames)", Int { min: 1.0, max: 240.0, step: 1.0 }, 0),
        (2, "Scene Name", SceneIncrement, "Increment name by", Int { min: 1.0, max: 100.0, step: 1.0 }, 0),
        (2, "Scene Name", SceneZeros, "Automatically add leading zeros (digits)", Int { min: 1.0, max: 5.0, step: 1.0 }, 0),
        (3, "Stage", StageGrey, "Background brightness (%)", Slider { min: 20.0, max: 100.0, step: 1.0, zero: "" }, 0),
        (3, "Onion Skin", OnionPrev, "Panels before", Choice(&ONION_COLOURS), 0),
        (3, "Onion Skin", OnionNext, "Panels after", Choice(&ONION_COLOURS), 0),
        (4, "Information", CompactInfo, "Compact Information Style", Bool, 0),
        (4, "Information", Tooltips, "Show tooltips", Bool, 1),
        (4, "Toolbars", LayerBarHorizontal, "Display the Layer toolbar horizontally (requires relaunch)", Bool, 1),
        (4, "Stage", SafeAreas, "Show safe areas", Bool, 0),
        (5, "Camera", ZoomSlider, "Zoom Slider", Bool, 0),
        (5, "Camera", CameraFrameAlways, "Always show the camera frame", Bool, 1),
        (5, "Onion Skin", OnionMax, "Maximum panels before / after", Int { min: 1.0, max: 3.0, step: 1.0 }, 0),
        (5, "Onion Skin", OnionStyle, "Show neighbouring panels as", Choice(&ONION_STYLES), 1),
        (6, "Drawing Tools", BrushSize, "Default brush size (px)", Int { min: 1.0, max: 200.0, step: 1.0 }, 0),
        (6, "Drawing Tools", PencilSize, "Default pencil size (px)", Int { min: 1.0, max: 100.0, step: 1.0 }, 1),
        (6, "Drawing Tools", Smoothing, "Default smoothing (%)", Int { min: 0.0, max: 100.0, step: 5.0 }, 0),
        (6, "Drawing Tools", PressureSize, "Pen pressure changes the line width", Bool, 1),
        (7, "Movie Export", UseFfmpeg, "Use FFmpeg for MP4 export when installed (sound inside the video)", Bool, 0),
        (7, "PDF Export", PdfPerPage, "Panels per page", Int { min: 2.0, max: 4.0, step: 1.0 }, 0),
        (8, "Pitch Mode", PitchControls, "Show the playback controls bar", Bool, 0),
        (8, "Pitch Mode", PitchDialogue, "Show the dialogue under the picture", Bool, 1),
        (8, "Pitch Mode", PitchBackground, "Background", Choice(&["Black", "Dark grey", "White"]), 0),
        (9, "Playback", LoopDefault, "Loop playback", Bool, 0),
        (9, "Playback", PlaySound, "Play sound during playback", Bool, 1),
        (9, "Playback", CameraPlayback, "Show the camera view while playing", Bool, 0),
        (10, "Memory", UndoLevels, "Levels of Undo", Int { min: 5.0, max: 200.0, step: 5.0 }, 0),
        (10, "Memory", PanelsInCache, "Panels in Cache", Int { min: 5.0, max: 100.0, step: 1.0 }, 0),
        (10, "Memory", AutosaveMinutes, "Auto-save (minutes)", Slider { min: 0.0, max: 60.0, step: 1.0, zero: "Never" }, 0),
        (10, "Drawing", ThumbDelay, "Delay Before Updating Thumbnails (ms)", Slider { min: 0.0, max: 5000.0, step: 100.0, zero: "0" }, 0),
        (10, "OpenGL", RealisticPreview, "Realistic Preview while Drawing", Bool, 0),
        (10, "OpenGL", SmoothTextures, "Smooth Textures on Vector Layers", Bool, 1),
        (10, "OpenGL", Mipmaps, "Enable Mipmapping on Bitmap Layers", Bool, 0),
        (10, "OpenGL", Premultiply, "Premultiply alpha in Bitmap Layers", Bool, 1),
        (10, "Full Scene Antialiasing", Fsaa, "Enable (Requires relaunch)", Bool, 0),
        (10, "Full Scene Antialiasing", FsaaSamples, "Number of Samples (Requires relaunch)", Int { min: 2.0, max: 8.0, step: 2.0 }, 1),
        (10, "Optimized Playback", OptimizedDrawings, "Use Optimized Drawings", Bool, 0),
        (10, "Optimized Playback", AsyncLoading, "Asynchronous Drawing Loading", Bool, 0),
        (10, "Optimized Playback", PreloadDrawings, "Preload Drawings", Bool, 0),
        (10, "Optimized Playback", Threads, "Number of threads (export)", Int { min: 1.0, max: 16.0, step: 1.0 }, 1),
        (10, "Optimized Playback", PreloadFrames, "Number of Frames to Preload", Int { min: 0.0, max: 1000.0, step: 10.0 }, 1),
        (10, "Optimized Playback", PreloadPanels, "Number of Panels to Preload", Int { min: 0.0, max: 20.0, step: 1.0 }, 1),
        (
            DISPLAY_TAB,
            "Rendering",
            RenderMode,
            "",
            Radio(&[
                ("Auto", "Edits show immediately; heavy redraws happen in the background with an outline preview.", true),
                ("Immediate", "Every edit redraws before the next frame. Lowest latency; can stutter on very heavy panels.", true),
                ("Background", "Always redraw away from the window's work. The window never waits; the picture can trail by a frame.", true),
            ]),
            0,
        ),
        (
            DISPLAY_TAB,
            "Renderer",
            Renderer,
            "",
            Radio(&[
                ("Graphics card (GPU)", "Draws the stage on the graphics card. The picture is the same either way.", true),
                ("CPU (reference)", "The reference renderer: slower on large stages. Exports always use it.", true),
            ]),
            0,
        ),
        (DISPLAY_TAB, "Selection", MarqueeTouches, "The marquee takes objects it touches", Check("Off, dragging a box with the Select tool takes only the lines that are wholly inside it. Drawing that isn't made of editable lines is cut at the box's edges either way."), 0),
        (
            DISPLAY_TAB,
            "Window graphics",
            WindowGraphics,
            "",
            Radio(&[
                ("Automatic", "Scene Sketches tries the best way for this computer first, and the next one if a way doesn't work.", true),
                ("DirectX 12", "Not available yet in Scene Sketches.", false),
                ("Vulkan", "Not available yet in Scene Sketches.", false),
                ("OpenGL", "Works with most graphics drivers. The stage is drawn with OpenGL on the graphics card.", true),
            ]),
            0,
        ),
    ]
}

/// The value a preference set gives (before your overrides).
pub fn base(set: usize, p: Pref) -> f32 {
    // sets: 0 Basic, 1 Standard, 2 Animatic, 3 3D, 4 Pitch
    let by = |v: [f32; 5]| v[set.min(4)];
    use Pref::*;
    match p {
        PreserveLength => by([0.0, 0.0, 1.0, 1.0, 0.0]),
        Terminology => by([0.0, 0.0, 0.0, 1.0, 0.0]),
        NoNameLimit => by([0.0, 0.0, 0.0, 1.0, 0.0]),
        SceneIncrement => by([1.0, 1.0, 1.0, 10.0, 1.0]),
        SceneZeros => by([1.0, 2.0, 2.0, 3.0, 2.0]),
        CompactInfo => by([0.0, 0.0, 1.0, 1.0, 1.0]),
        ZoomSlider => by([0.0, 0.0, 1.0, 1.0, 0.0]),
        OptimizedDrawings => by([0.0, 0.0, 1.0, 1.0, 1.0]),
        PreloadFrames => by([120.0, 120.0, 200.0, 200.0, 200.0]),
        PreloadPanels => by([2.0, 2.0, 4.0, 4.0, 4.0]),
        AutosaveSecs => 20.0,
        UndoLevels => 50.0,
        DefaultFps => 1.0, // index into 12/24/25/30
        DefaultPanelFrames => 24.0,
        StageGrey => 93.0,
        OnionPrev => 0.0,
        OnionNext => 1.0,
        OnionMax => 3.0,
        OnionStyle => 0.0,
        Tooltips => 1.0,
        SafeAreas => 1.0,
        CameraFrameAlways => 0.0,
        BrushSize => 8.0,
        PencilSize => 3.0,
        Smoothing => 35.0,
        PressureSize => 1.0,
        UseFfmpeg => 1.0,
        PdfPerPage => 3.0,
        LoopDefault => 0.0,
        PlaySound => 1.0,
        CameraPlayback => 1.0,
        TextureCache => 90.0,
        PanelsInCache => 20.0,
        // the reference picture shows "Never"; one minute keeps the brief's autosave on by default
        AutosaveMinutes => 1.0,
        ThumbDelay => 2000.0,
        RealisticPreview => 0.0,
        SmoothTextures => 0.0,
        Mipmaps => 1.0,
        Premultiply => 1.0,
        Fsaa => 1.0,
        FsaaSamples => 4.0,
        Threads => 2.0,
        AsyncLoading => 1.0,
        PreloadDrawings => 1.0,
        PitchControls => 1.0,
        PitchDialogue => 1.0,
        PitchBackground => 0.0,
        RenderMode => 0.0,
        Renderer => 0.0,
        MarqueeTouches => 1.0,
        WindowGraphics => 0.0,
        LayerBarHorizontal => 0.0,
    }
}

#[derive(Clone, Serialize, Deserialize, Debug, Default)]
pub struct Prefs {
    pub set: usize,
    pub overrides: Vec<(Pref, f32)>,
}

impl Prefs {
    pub fn get(&self, p: Pref) -> f32 {
        self.overrides.iter().find(|(k, _)| *k == p).map(|(_, v)| *v).unwrap_or_else(|| base(self.set, p))
    }
    pub fn on(&self, p: Pref) -> bool {
        self.get(p) >= 0.5
    }
    pub fn is_custom(&self, p: Pref) -> bool {
        self.overrides.iter().any(|(k, _)| *k == p)
    }
    /// A change made by hand: an override for every preference set.
    pub fn set_value(&mut self, p: Pref, v: f32) {
        if let Some(e) = self.overrides.iter_mut().find(|(k, _)| *k == p) {
            e.1 = v;
        } else {
            self.overrides.push((p, v));
        }
    }
    pub fn restore_defaults(&mut self) {
        self.overrides.clear();
        self.set = 0;
    }
    fn path() -> std::path::PathBuf {
        crate::io::app_dir().join("preferences.json")
    }
    pub fn load() -> Prefs {
        std::fs::read_to_string(Self::path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }
    pub fn save(&self) {
        if let Ok(s) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(Self::path(), s);
        }
    }
    pub fn to_file(&self, path: &std::path::Path) -> Result<(), String> {
        let s = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(path, s).map_err(|e| e.to_string())
    }
    pub fn from_file(path: &std::path::Path) -> Result<Prefs, String> {
        let s = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        serde_json::from_str(&s).map_err(|_| "This is not a preferences file.".to_string())
    }
    pub fn fps(&self) -> u32 {
        [12, 24, 25, 30][(self.get(Pref::DefaultFps) as usize).min(3)]
    }
}
