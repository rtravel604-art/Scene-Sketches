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
    ExportPdf,
    ExportMp4,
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
    ResetRotation,
    ToggleOnion,
    ToggleSafe,
    ShowTimeline,
    ShowThumbnails,
    ToggleGrid,
    Play,
    Stop,
    FirstPanel,
    PrevPanel,
    NextPanel,
    LastPanel,
    ToggleLoop,
    NewPanel,
    DupPanel,
    DelPanel,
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
    ToggleCameraToolbar,
    NewBitmapLayer,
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
    Find,
    SetTool(Tool),
    Shortcuts,
    About,
}

pub const SHORTCUTS: &str = "Tools: V Select, A Contour Editor, C Cutter, W Select by Colour, G Edit Gradient/Texture, B Brush, J Stencil Brush, K Stamp, P Pencil, T Text, E Eraser, F or Alt+I Paint, N Paint Unpainted, U Unpaint, Q Close Gap, L Line, R Rectangle, O Ellipse, Y Polyline, I Dropper, H Hand, Z Zoom, M Layer Transform, Ctrl+Alt+R Rotate View.\n\
[ and ] change the brush size. Alt+click picks a colour while drawing. Paint tools: click a zone, or drag a lasso/marquee to paint every zone inside it (hold Alt for the other mode). Shift keeps shapes square and lines straight.\n\
Space: play/pause (hold it and drag on the canvas to pan). Mouse wheel zooms the canvas; middle mouse pans.\n\
Left/Right: previous/next panel. Comma/Period: step one frame. Home/End: first/last panel.\n\
Ctrl+P new panel, Ctrl+D duplicate panel, Ctrl+Del delete panel, Ctrl+Shift+P new scene.\n\
Ctrl+Z undo, Ctrl+Y redo, Ctrl+S save, Ctrl+O open, Ctrl+I import sound, Ctrl+F find in captions.\n\
Ctrl+A selects the whole layer, Enter applies a selection, Esc cancels, Del deletes a selection or sound clip.\n\
Alt+O onion skin. F2 timeline, F3 thumbnails, F4 thumbnail grid.\n\
Timeline: drag a panel's right edge to retime it, drag panels to reorder them, drag sound clips to move them, their ends to trim and the yellow line to set the volume. Ctrl+wheel zooms the timeline.";

impl App {
    fn file_dialog(&self) -> rfd::FileDialog {
        let mut d = rfd::FileDialog::new();
        if let Some(p) = &self.path {
            if let Some(dir) = p.parent() {
                d = d.set_directory(dir);
            }
        }
        d
    }

    fn start_job(&mut self, label: &str, prog: Arc<export::Progress>) {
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
                self.load(Project::new("Untitled storyboard", w, h, 24), None);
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
            Cmd::ImportAudio => {
                if !interactive {
                    return;
                }
                if let Some(f) = self.file_dialog().add_filter("Sound", &["wav", "ogg", "flac", "mp3", "m4a", "aac", "aif", "aiff"]).pick_file() {
                    self.import_sound_file(&f);
                }
            }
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
                    let p = self.proj.clone();
                    let prog = export::spawn(move |pr| export::export_mp4(&p, &f, pr, true));
                    self.start_job("Exporting MP4 animatic", prog);
                }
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
                    self.floating = Some(Floating { px, w, h, m, orig_m: m, tex, panel: self.sel, layer: self.layer });
                    if !self.tool.selects() {
                        self.tool = Tool::Select;
                    }
                    self.touch();
                }
            }
            Cmd::Delete => {
                if self.tool == Tool::Contour && self.contour.has_selection() {
                    self.contour_delete();
                } else if self.floating.is_some() {
                    self.floating = None;
                    self.touch();
                    self.say("Deleted selection");
                }
            }
            Cmd::SelectAll => {
                self.commit_pending();
                self.lift_all();
                if !self.tool.selects() {
                    self.tool = Tool::Select;
                }
            }
            Cmd::Deselect => self.commit_pending(),
            Cmd::ZoomIn => {
                let c = self.view.center;
                self.zoom_by(1.25, c)
            }
            Cmd::ZoomOut => {
                let c = self.view.center;
                self.zoom_by(0.8, c)
            }
            Cmd::Fit => self.fit_pending = true,
            Cmd::ResetRotation => self.view.rot = 0.0,
            Cmd::ToggleOnion => {
                self.onion = !self.onion;
                self.say(if self.onion { "Onion skin on" } else { "Onion skin off" });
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
            Cmd::CamReset => self.cam_reset(),
            Cmd::ToggleCameraToolbar => self.camera_toolbar = !self.camera_toolbar,
            Cmd::ToggleFlatTools => self.toggle_flat_tools(),
            Cmd::ShowView(v) => self.show_view(v),
            Cmd::ResetLayout => self.reset_layout(),
            Cmd::LoadWorkspace(n) => self.load_workspace(&n),
            Cmd::SaveWorkspace => {
                let v = if crate::workspaces::BUILTIN.contains(&self.workspace_name.as_str()) { format!("My {}", self.workspace_name) } else { self.workspace_name.clone() };
                self.modal = Some(Modal::Prompt { title: "Save Workspace As".into(), value: v });
            }
            Cmd::DeleteWorkspace => self.delete_workspace(),
            Cmd::Play => self.play(),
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
            Cmd::NewPanel => {
                self.commit_pending();
                self.checkpoint();
                let id = self.proj.add_panel_after(self.sel);
                self.select_panel(id);
                self.touch();
                self.say("New panel");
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
            Cmd::NewLayer | Cmd::NewBitmapLayer | Cmd::NewGroup => {
                self.commit_pending();
                self.checkpoint();
                let layer = self.layer;
                let p = self.panel_mut();
                let idx = p.layers.iter().position(|l| l.id == layer).unwrap_or(0);
                let parent = p.layers.get(idx).and_then(|l| if l.kind == LayerKind::Group { Some(l.id) } else { l.parent });
                let n = p.layers.len() + 1;
                let mut nl = match cmd {
                    Cmd::NewGroup => Layer::group(&format!("Group {n}")),
                    Cmd::NewBitmapLayer => Layer::bitmap(&format!("Bitmap {n}")),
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
                self.proj.audio_tracks.push(AudioTrack { id: new_id(), name: format!("A{n}"), muted: false, clips: vec![] });
                self.dock_tab = DockTab::Timeline;
                self.touch();
            }
            Cmd::DelClip => {
                if let Some(c) = self.sel_clip {
                    self.checkpoint();
                    for t in self.proj.audio_tracks.iter_mut() {
                        t.clips.retain(|x| x.id != c);
                    }
                    self.sel_clip = None;
                    self.touch();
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
            Cmd::Find => self.right_tab = RightTab::Find,
            Cmd::SetTool(t) => self.set_tool(t),
            Cmd::Shortcuts => self.modal = Some(Modal::Message { title: "Keyboard shortcuts".into(), text: SHORTCUTS.into() }),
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
                    (t("Import Sound..."), "Ctrl+I", Cmd::ImportAudio),
                    (t("Export PDF Storyboard..."), "", Cmd::ExportPdf),
                    (t("Export MP4 Animatic..."), "", Cmd::ExportMp4),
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
                ],
            ),
            (
                "View",
                vec![
                    (t("Zoom In"), "Ctrl+=", Cmd::ZoomIn),
                    (t("Zoom Out"), "Ctrl+-", Cmd::ZoomOut),
                    (t("Fit to Window"), "Ctrl+0", Cmd::Fit),
                    (t("Reset View Rotation"), "", Cmd::ResetRotation),
                    (format!("{} Onion Skin", if self.onion { "Hide" } else { "Show" }), "Alt+O", Cmd::ToggleOnion),
                    (format!("{} Safe Areas", if self.safe_area { "Hide" } else { "Show" }), "", Cmd::ToggleSafe),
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
                    (t("Stop"), "", Cmd::Stop),
                    (t("First Panel"), "Home", Cmd::FirstPanel),
                    (t("Previous Panel"), "Left", Cmd::PrevPanel),
                    (t("Next Panel"), "Right", Cmd::NextPanel),
                    (t("Last Panel"), "End", Cmd::LastPanel),
                    (format!("Loop: {}", if self.looping { "On" } else { "Off" }), "", Cmd::ToggleLoop),
                ],
            ),
            (
                "Storyboard",
                vec![
                    (t("New Panel"), "Ctrl+P", Cmd::NewPanel),
                    (t("Duplicate Panel"), "Ctrl+D", Cmd::DupPanel),
                    (t("Delete Panel"), "Ctrl+Del", Cmd::DelPanel),
                    (t("New Scene"), "Ctrl+Shift+P", Cmd::NewScene),
                    (t("Start New Scene Here"), "", Cmd::SplitScene),
                    (t("Join Scene with Previous"), "", Cmd::JoinScene),
                    (t("Duplicate Scene"), "", Cmd::DupScene),
                    (t("Delete Scene"), "", Cmd::DelScene),
                    (t("Move Scene Earlier"), "", Cmd::SceneEarlier),
                    (t("Move Scene Later"), "", Cmd::SceneLater),
                    (t("Start New Sequence Here"), "", Cmd::SplitSequence),
                    (t("Join Sequence with Previous"), "", Cmd::JoinSequence),
                    (t("Renumber Scenes"), "", Cmd::Renumber),
                ],
            ),
            (
                "Layer",
                vec![
                    (t("New Vector Layer"), "Ctrl+L", Cmd::NewLayer),
                    (t("New Bitmap Layer"), "", Cmd::NewBitmapLayer),
                    (t("New Group"), "", Cmd::NewGroup),
                    (t("Duplicate Layer"), "", Cmd::DupLayer),
                    (t("Delete Layer"), "", Cmd::DelLayer),
                    (t("Move Layer Up"), "Ctrl+]", Cmd::LayerUp),
                    (t("Move Layer Down"), "Ctrl+[", Cmd::LayerDown),
                    (t("Put Layer in a Group"), "Ctrl+G", Cmd::GroupLayer),
                    (t("Ungroup"), "", Cmd::Ungroup),
                    (t("Merge Down"), "", Cmd::MergeDown),
                    (t("Clear Layer"), "", Cmd::ClearLayer),
                ],
            ),
            (
                "Camera",
                vec![
                    (t("Camera Tool"), "Alt+4", Cmd::SetTool(Tool::Camera)),
                    (t("Add Keyframe at Beginning of Panel"), "", Cmd::CamKeyBegin),
                    (t("Add Keyframe at Current Frame"), "", Cmd::CamKeyCurrent),
                    (t("Add Keyframe at End of Panel"), "", Cmd::CamKeyEnd),
                    (t("Copy Camera from Selected Panel"), "", Cmd::CamCopy),
                    (t("Paste and Fit on Selected Panel"), "", Cmd::CamPaste),
                    (t("Delete Keyframe at Playhead"), "", Cmd::CamDeleteKey),
                    (t("Reset Camera of Panel"), "", Cmd::CamReset),
                ],
            ),
            (
                "Sound",
                vec![
                    (t("Import Sound..."), "Ctrl+I", Cmd::ImportAudio),
                    (t("Add Audio Track"), "", Cmd::AddTrack),
                    (t("Link/Unlink Clip to Panel"), "", Cmd::LinkClip),
                    (t("Delete Clip"), "Del", Cmd::DelClip),
                ],
            ),
            ("Caption", vec![(t("Find in Captions"), "Ctrl+F", Cmd::Find)]),
            ("Tools", Tool::ALL.iter().map(|t| (t.name().to_string(), t.key(), Cmd::SetTool(*t))).collect()),
            (
                "Windows",
                vec![
                    (format!("Toolbars > Camera: {}", if self.camera_toolbar { "Shown" } else { "Hidden" }), "", Cmd::ToggleCameraToolbar),
                    (format!("Toolbars > Flat Tools: {}", if self.flat_tools { "On" } else { "Off" }), "", Cmd::ToggleFlatTools),
                ]
                .into_iter()
                .chain(self.workspace_names().into_iter().map(|n| (format!("Workspace: {n}"), "", Cmd::LoadWorkspace(n))))
                .chain([("Save Workspace As...".to_string(), "", Cmd::SaveWorkspace), ("Delete Current Workspace".to_string(), "", Cmd::DeleteWorkspace)])
                .chain(self.view_menu_items())
                .collect(),
            ),
            ("Help", vec![(t("Keyboard Shortcuts"), "F1", Cmd::Shortcuts), (t("About Scene Sketches"), "", Cmd::About)]),
        ]
    }

    pub fn shortcuts(&mut self, ui: &mut Ui) {
        if ui.focus != 0 || self.text_edit.is_some() || self.modal.is_some() || self.rename_layer.is_some() {
            return;
        }
        let i = ui.inp.clone();
        let k = |c: KeyCode| i.key(c);
        let mut cmd: Option<Cmd> = None;
        if i.ctrl {
            if k(KeyCode::Z) {
                cmd = Some(if i.shift { Cmd::Redo } else { Cmd::Undo });
            } else if k(KeyCode::Y) {
                cmd = Some(Cmd::Redo);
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
            } else if k(KeyCode::F) {
                cmd = Some(Cmd::Find);
            } else if k(KeyCode::L) {
                cmd = Some(Cmd::NewLayer);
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
        } else if i.alt {
            if k(KeyCode::O) {
                cmd = Some(Cmd::ToggleOnion);
            } else if k(KeyCode::I) {
                cmd = Some(Cmd::SetTool(Tool::Paint));
            } else if k(KeyCode::Key4) {
                cmd = Some(Cmd::SetTool(Tool::Camera));
            }
        } else {
            for t in Tool::ALL {
                if let Some(kc) = t.keycode() {
                    if k(kc) {
                        cmd = Some(Cmd::SetTool(t));
                    }
                }
            }
            if k(KeyCode::Left) {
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
                cmd = Some(if self.floating.is_none() && !(self.tool == Tool::Contour && self.contour.has_selection()) && self.sel_clip.is_some() && self.dock_tab == DockTab::Timeline { Cmd::DelClip } else { Cmd::Delete });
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
        if let Some(c) = cmd {
            self.run(c);
        }
    }
}
