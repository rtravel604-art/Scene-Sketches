//! Extended Export Dialogs & Dockable Views:
//! - Export to PDF (+ Profile Editor + .sbpdf Export/Import + Document Security)
//! - Panel PDF Options & PDF Export dockable views
//! - Export Bitmap, Export Audio, Export Layout dialogs

use crate::app::App;
use crate::export::{CaptionPos, CaptionSource, ColourSpace, ExportRange};
use crate::export_extra::*;
use crate::model::{Id, PanelPdfOverride};
use crate::movieui::{color_presets_modal, dd_button, dd_popup, framed_box, radio, scenes_picker_modal};
use crate::ui::*;
use macroquad::prelude::*;

#[derive(Clone, Debug)]
pub struct PdfProfileEditor {
    pub edit_idx: Option<usize>,
    pub profile: PdfProfile,
    pub dd: Option<u8>,
}

#[derive(Clone, Debug)]
pub struct ExportUiState {
    pub pdf_profiles: Vec<PdfProfile>,
    // Export to PDF dialog
    pub pdf_open: bool,
    pub pdf_tab: usize,
    pub pdf_opts: PdfExportDlgOpts,
    pub pdf_menu_open: bool,
    pub pdf_editor: Option<PdfProfileEditor>,
    pub sbpdf_export: Option<Vec<bool>>,
    // PDF Export dockable view + Analysis
    pub pdf_range_expanded: bool,
    pub pdf_view_dd: Option<u8>,
    pub pdf_filters_open: bool,
    pub filter_overflow: bool,
    pub filter_overlap: bool,
    pub filter_pan: bool,
    pub filter_ignored: bool,
    pub analysis_issues: Vec<PdfAnalysisIssue>,
    pub analysis_sel: Vec<usize>,
    pub panel_cap_picker: bool,
    // Export Bitmap
    pub bmp_open: bool,
    pub bmp_tab: usize,
    pub bmp_dd: Option<u8>,
    pub bmp_col_menu: Option<u8>,
    pub bmp_opts: BitmapExportOpts,
    // Export Audio
    pub aud_open: bool,
    pub aud_dd: Option<u8>,
    pub aud_opts: AudioExportOpts,
    // Export Layout
    pub lay_open: bool,
    pub lay_dd: Option<u8>,
    pub lay_opts: LayoutExportOpts,
    // Shared Scenes Picker (0=none, 1=pdf, 2=bmp, 3=aud, 4=lay)
    pub picker_for: u8,
    pub picker_fseq: String,
    pub picker_fsc: String,
    pub picker_sel: Vec<Id>,
    pub picker_last: Option<usize>,
}

impl Default for ExportUiState {
    fn default() -> Self {
        Self::new(true)
    }
}

impl ExportUiState {
    pub fn new(load_disk: bool) -> Self {
        let pdf_profiles = if load_disk { load_pdf_profiles() } else { builtin_pdf_profiles() };
        Self {
            pdf_profiles,
            pdf_open: false,
            pdf_tab: 0,
            pdf_opts: PdfExportDlgOpts::default(),
            pdf_menu_open: false,
            pdf_editor: None,
            sbpdf_export: None,
            pdf_range_expanded: false,
            pdf_view_dd: None,
            pdf_filters_open: false,
            filter_overflow: true,
            filter_overlap: true,
            filter_pan: true,
            filter_ignored: false,
            analysis_issues: vec![],
            analysis_sel: vec![],
            panel_cap_picker: false,
            bmp_open: false,
            bmp_tab: 0,
            bmp_dd: None,
            bmp_col_menu: None,
            bmp_opts: BitmapExportOpts::default(),
            aud_open: false,
            aud_dd: None,
            aud_opts: AudioExportOpts::default(),
            lay_open: false,
            lay_dd: None,
            lay_opts: LayoutExportOpts::default(),
            picker_for: 0,
            picker_fseq: String::new(),
            picker_fsc: String::new(),
            picker_sel: vec![],
            picker_last: None,
        }
    }

    pub fn active_profile(&self) -> PdfProfile {
        let i = self.pdf_opts.selected_profile.min(self.pdf_profiles.len().saturating_sub(1));
        self.pdf_profiles.get(i).cloned().unwrap_or_default()
    }
}

fn stepper_u32(ui: &mut Ui, key: &str, r: Rect, val: &mut u32, min_v: u32, max_v: u32, step: u32, enabled: bool) -> bool {
    let bw = 18.0;
    let nr = Rect::new(r.x, r.y, (r.w - bw * 2.0 - 2.0).max(28.0), r.h);
    draw_rectangle(nr.x, nr.y, nr.w, nr.h, if enabled { Color::new(0.14, 0.14, 0.15, 1.0) } else { Color::new(0.18, 0.18, 0.19, 1.0) });
    draw_rectangle_lines(nr.x, nr.y, nr.w, nr.h, 1.0, C_BORDER);
    ui.text(&val.to_string(), nr.x + 6.0, nr.y + 14.0, 12.0, if enabled { C_TEXT } else { C_DISABLED });
    let mut chg = false;
    if enabled && ui.button(&format!("{key}_m"), Rect::new(nr.x + nr.w + 2.0, r.y, bw, r.h), "-", false) {
        *val = val.saturating_sub(step).max(min_v);
        chg = true;
    }
    if enabled && ui.button(&format!("{key}_p"), Rect::new(nr.x + nr.w + bw + 2.0, r.y, bw, r.h), "+", false) {
        *val = (*val + step).min(max_v);
        chg = true;
    }
    ui.rects.insert(key.into(), r);
    chg
}

fn draw_range_controls(
    ui: &mut Ui,
    prefix: &str,
    r: Rect,
    range: &mut ExportRange,
    sel_scenes: &[Id],
    tracked_cnt: usize,
    show_panel_and_tracked: bool,
    proj: &crate::model::Project,
) -> bool {
    let mut open_picker = false;
    let mut y = r.y;
    if radio(ui, &format!("{prefix}_all"), Rect::new(r.x, y, 160.0, 20.0), "All", *range == ExportRange::All, true) {
        *range = ExportRange::All;
    }
    y += 22.0;
    if radio(ui, &format!("{prefix}_selsc"), Rect::new(r.x, y, 130.0, 20.0), "Selected Scenes", *range == ExportRange::SelectedScenes, true) {
        *range = ExportRange::SelectedScenes;
    }
    let names: Vec<String> = proj.sequences.iter().flat_map(|s| s.scenes.iter()).filter(|sc| sel_scenes.contains(&sc.id)).map(|sc| sc.name.clone()).collect();
    let box_r = Rect::new(r.x + 138.0, y, (r.w - 208.0).max(60.0), 20.0);
    draw_rectangle(box_r.x, box_r.y, box_r.w, box_r.h, Color::new(0.14, 0.14, 0.15, 1.0));
    draw_rectangle_lines(box_r.x, box_r.y, box_r.w, box_r.h, 1.0, C_BORDER);
    let txt = if names.is_empty() { String::new() } else { ui.fit(&names.join(", "), 11.0, box_r.w - 8.0) };
    ui.text(&txt, box_r.x + 5.0, box_r.y + 14.0, 11.0, C_TEXT);
    let sel_btn = Rect::new(box_r.x + box_r.w + 6.0, y, 60.0, 20.0);
    if *range == ExportRange::SelectedScenes {
        if ui.button(&format!("{prefix}_pick"), sel_btn, "Select", false) {
            open_picker = true;
        }
    } else {
        draw_rectangle_lines(sel_btn.x, sel_btn.y, sel_btn.w, sel_btn.h, 1.0, C_BORDER);
        ui.text("Select", sel_btn.x + 12.0, sel_btn.y + 14.0, 11.0, C_DISABLED);
    }
    y += 22.0;
    if radio(ui, &format!("{prefix}_cursc"), Rect::new(r.x, y, 160.0, 20.0), "Current Scene", *range == ExportRange::CurrentScene, true) {
        *range = ExportRange::CurrentScene;
    }
    if show_panel_and_tracked {
        y += 22.0;
        if radio(ui, &format!("{prefix}_curpn"), Rect::new(r.x, y, 160.0, 20.0), "Current Panel", *range == ExportRange::CurrentPanel, true) {
            *range = ExportRange::CurrentPanel;
        }
        y += 22.0;
        let lbl = format!("Tracked Panels - [{tracked_cnt} panel{}]", if tracked_cnt == 1 { "" } else { "s" });
        if radio(ui, &format!("{prefix}_tracked"), Rect::new(r.x, y, 220.0, 20.0), &lbl, *range == ExportRange::TrackedPanels, tracked_cnt > 0) {
            *range = ExportRange::TrackedPanels;
        }
    }
    open_picker
}

fn draw_profile_thumb(r: Rect, pr: &PdfProfile) {
    draw_rectangle(r.x, r.y, r.w, r.h, WHITE);
    draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.0, Color::new(0.2, 0.2, 0.2, 1.0));
    let cols = pr.cols.clamp(1, 5) as f32;
    let rows = pr.rows.clamp(1, 5) as f32;
    let pad = 3.0;
    let cw = (r.w - pad * 2.0) / cols;
    let ch = (r.h - pad * 2.0) / rows;
    let col = Color::new(0.55, 0.65, 0.78, 1.0);
    for rr in 0..pr.rows.clamp(1, 5) {
        for cc in 0..pr.cols.clamp(1, 5) {
            let bx = r.x + pad + cc as f32 * cw + 1.0;
            let by = r.y + pad + rr as f32 * ch + 1.0;
            if pr.layout == PdfLayoutKind::HorizontalRows {
                draw_rectangle_lines(bx, by, (cw - 2.0) * 0.45, (ch - 2.0).max(3.0), 1.0, col);
                draw_line(bx + (cw - 2.0) * 0.52, by + 2.0, bx + cw - 3.0, by + 2.0, 1.0, col);
            } else {
                draw_rectangle_lines(bx, by, (cw - 2.0).max(3.0), (ch - 2.0).max(3.0), 1.0, col);
            }
        }
    }
}

impl App {
    pub fn export_modal_open(&self) -> bool {
        self.exp_ui.pdf_open || self.exp_ui.bmp_open || self.exp_ui.aud_open || self.exp_ui.lay_open || self.exp_ui.panel_cap_picker
    }

    pub fn open_pdf_export_dialog(&mut self) {
        self.commit_pending();
        let name = sanitize_stem(&self.proj.name);
        if self.exp_ui.pdf_opts.dest_path.ends_with("output.pdf") {
            self.exp_ui.pdf_opts.dest_path = format!("{}\\{name}.pdf", default_docs_dir());
        }
        self.exp_ui.pdf_open = true;
        self.exp_ui.pdf_menu_open = false;
        self.exp_ui.pdf_editor = None;
        self.exp_ui.sbpdf_export = None;
    }

    pub fn open_bitmap_export_dialog(&mut self) {
        self.commit_pending();
        self.exp_ui.bmp_open = true;
        self.exp_ui.bmp_dd = None;
        self.exp_ui.bmp_col_menu = None;
    }

    pub fn open_audio_export_dialog(&mut self) {
        self.commit_pending();
        self.exp_ui.aud_open = true;
        self.exp_ui.aud_dd = None;
    }

    pub fn open_layout_export_dialog(&mut self) {
        self.commit_pending();
        self.exp_ui.lay_open = true;
        self.exp_ui.lay_dd = None;
    }

    pub fn run_current_image_export(&mut self) {
        self.commit_pending();
        let def_name = format!("{}.png", sanitize_stem(&self.proj.name));
        let Some(mut f) = self
            .file_dialog()
            .add_filter("Portable Network Graphics (*.png)", &["png"])
            .add_filter("Targa (*.tga)", &["tga"])
            .add_filter("Jpeg (*.jpg)", &["jpg", "jpeg"])
            .add_filter("Photoshop (*.psd)", &["psd"])
            .set_file_name(&def_name)
            .save_file()
        else {
            return;
        };
        if f.extension().is_none() {
            f.set_extension("png");
        }
        let opts = CurrentImageOpts { path: f, preserve_layers: true, transparent_bg: true };
        match export_current_image(&self.proj, self.sel, &opts) {
            Ok(msg) => self.say(msg),
            Err(e) => self.modal = Some(crate::app::Modal::Message { title: "Export Current Image".into(), text: e }),
        }
    }

    fn open_scenes_picker_for(&mut self, which: u8, existing: &[Id]) {
        self.exp_ui.picker_for = which;
        self.exp_ui.picker_sel = existing.to_vec();
        self.exp_ui.picker_fseq.clear();
        self.exp_ui.picker_fsc.clear();
        self.exp_ui.picker_last = None;
    }

    fn preview_selected_panel_pdf(&mut self) {
        let refs = self.proj.refs();
        let pos = refs.iter().position(|r| r.id == self.sel).unwrap_or(0);
        let prof = self.exp_ui.active_profile();
        let per = prof.per_page().max(1);
        self.board_page = pos / per;
        self.load_workspace("PDF View");
        self.say(format!("Previewing PDF page {} ({})", self.board_page + 1, prof.name));
    }

    /// Dockable Panel PDF Options view (matches attachments/picture-93.png & 94.png).
    pub fn panel_pdf_options_view(&mut self, ui: &mut Ui, r: Rect) {
        ui.drawn.insert("panel_pdf_options");
        let prof = self.exp_ui.active_profile();
        let cur = self.panel().pdf.clone();
        let mut eff = if cur.customized { cur } else { prof.to_panel_override() };
        let mut changed = false;

        let mut y = r.y;
        ui.text_bold("Selected Panel", r.x, y + 14.0, 12.5, WHITE);
        y += 22.0;

        // Options section
        let opt_h = 84.0;
        framed_box(ui, Rect::new(r.x, y, r.w, opt_h), "Options");
        changed |= ui.checkbox("pp_export", Rect::new(r.x + 12.0, y + 18.0, r.w - 20.0, 19.0), "Export to pdf", &mut eff.export_to_pdf);
        changed |= ui.checkbox("pp_force", Rect::new(r.x + 12.0, y + 38.0, r.w - 20.0, 19.0), "Force new page", &mut eff.force_new_page);
        changed |= ui.checkbox("pp_full", Rect::new(r.x + 12.0, y + 58.0, r.w - 20.0, 19.0), "Full Page", &mut eff.full_page);
        y += opt_h + 8.0;

        // Image section
        let img_h = 92.0;
        framed_box(ui, Rect::new(r.x, y, r.w, img_h), "Image");
        ui.text("Maximum height for fullpage (%)", r.x + 10.0, y + 31.0, 11.5, C_DIM);
        changed |= stepper_u32(ui, "pp_maxh", Rect::new(r.x + r.w - 94.0, y + 17.0, 84.0, 20.0), &mut eff.max_height_pct, 20, 95, 5, eff.full_page);
        changed |= ui.checkbox("pp_expand", Rect::new(r.x + 12.0, y + 41.0, r.w - 20.0, 19.0), "Expand", &mut eff.expand);
        ui.text("Zoom Level (%)", r.x + 10.0, y + 76.0, 11.5, C_DIM);
        changed |= stepper_u32(ui, "pp_zoom", Rect::new(r.x + r.w - 94.0, y + 62.0, 84.0, 20.0), &mut eff.zoom_pct, 25, 200, 5, true);
        y += img_h + 8.0;

        // Caption section
        let cap_h = 156.0;
        framed_box(ui, Rect::new(r.x, y, r.w, cap_h), "Caption");
        changed |= ui.checkbox("pp_allcap", Rect::new(r.x + 12.0, y + 18.0, r.w - 20.0, 19.0), "Export All Captions", &mut eff.export_all_captions);
        ui.text("Caption List", r.x + 12.0, y + 53.0, 11.5, C_DIM);
        let list_r = Rect::new(r.x + 90.0, y + 39.0, (r.w - 130.0).max(50.0), 20.0);
        draw_rectangle(list_r.x, list_r.y, list_r.w, list_r.h, Color::new(0.14, 0.14, 0.15, 1.0));
        draw_rectangle_lines(list_r.x, list_r.y, list_r.w, list_r.h, 1.0, C_BORDER);
        let cap_names = ["Dialogue", "Action Notes", "Slugging", "Notes"];
        let active_caps: Vec<&str> = cap_names.iter().enumerate().filter(|(i, _)| eff.export_all_captions || eff.fields[*i]).map(|(_, n)| *n).collect();
        let fit_caps = ui.fit(&active_caps.join(", "), 11.0, list_r.w - 8.0);
        ui.text(&fit_caps, list_r.x + 5.0, list_r.y + 14.0, 11.0, C_TEXT);
        if ui.button("pp_cap_pick", Rect::new(list_r.x + list_r.w + 4.0, y + 39.0, 26.0, 20.0), "...", false) {
            self.exp_ui.panel_cap_picker = true;
        }
        changed |= ui.checkbox("pp_spread", Rect::new(r.x + 12.0, y + 65.0, r.w - 20.0, 19.0), "Spread Captions", &mut eff.spread_captions);
        ui.text("Caption Font Scale (%)", r.x + 12.0, y + 100.0, 11.5, C_DIM);
        changed |= stepper_u32(ui, "pp_fscale", Rect::new(r.x + r.w - 94.0, y + 86.0, 84.0, 20.0), &mut eff.font_scale_pct, 50, 200, 10, true);
        changed |= ui.checkbox("pp_shrink", Rect::new(r.x + 12.0, y + 110.0, r.w - 20.0, 19.0), "Shrink Text to Fit", &mut eff.shrink_to_fit);
        changed |= ui.checkbox("pp_sketch", Rect::new(r.x + 12.0, y + 131.0, r.w - 20.0, 19.0), "Export Sketch", &mut eff.export_sketch);
        y += cap_h + 10.0;

        if changed {
            eff.customized = true;
            self.panel_mut().pdf = eff.clone();
            self.pdf_opts.fields = eff.fields;
            self.touch();
        }

        let bw = ((r.w - 8.0) / 2.0).max(90.0);
        if ui.button("pp_preview", Rect::new(r.x, y, bw * 0.72, 24.0), "Preview...", false) {
            self.preview_selected_panel_pdf();
        }
        if ui.button("pp_restore", Rect::new(r.x + bw * 0.72 + 6.0, y, r.w - bw * 0.72 - 6.0, 24.0), "Restore All From Profile", false) {
            self.panel_mut().pdf = PanelPdfOverride { customized: false, ..prof.to_panel_override() };
            self.say("Restored panel PDF options from profile");
        }
    }

    /// Dockable PDF Export view (matches attachments/picture-97.png & 98.png).
    pub fn pdf_export_view(&mut self, ui: &mut Ui, r: Rect) {
        ui.drawn.insert("pdf_export_view");
        let mut y = r.y;
        let prof_name = self.exp_ui.active_profile().name;
        ui.text("Profile", r.x, y + 15.0, 12.0, C_DIM);
        let prof_r = Rect::new(r.x + 48.0, y, (r.w - 118.0).max(80.0), 22.0);
        if dd_button(ui, "pe_prof_dd", prof_r, &prof_name, true) {
            self.exp_ui.pdf_view_dd = if self.exp_ui.pdf_view_dd == Some(1) { None } else { Some(1) };
        }
        if ui.button("pe_edit", Rect::new(prof_r.x + prof_r.w + 6.0, y, 60.0, 22.0), "Edit...", false) {
            let i = self.exp_ui.pdf_opts.selected_profile.min(self.exp_ui.pdf_profiles.len().saturating_sub(1));
            let pr = self.exp_ui.active_profile();
            self.exp_ui.pdf_open = true;
            self.exp_ui.pdf_editor = Some(PdfProfileEditor { edit_idx: Some(i), profile: pr, dd: None });
        }
        y += 28.0;

        // Collapsible Export Range
        let er_hdr = Rect::new(r.x, y, r.w, 22.0);
        let arrow = if self.exp_ui.pdf_range_expanded { "v Export Range" } else { "> Export Range" };
        if ui.button("pe_er_toggle", er_hdr, arrow, false) {
            self.exp_ui.pdf_range_expanded = !self.exp_ui.pdf_range_expanded;
        }
        y += 24.0;
        if self.exp_ui.pdf_range_expanded {
            let tr = self.proj.panels().iter().filter(|pn| pn.revised).count();
            let mut rng = self.exp_ui.pdf_opts.range;
            let picked = self.exp_ui.pdf_opts.selected_scenes.clone();
            if draw_range_controls(ui, "pe_rng", Rect::new(r.x + 8.0, y, r.w - 12.0, 112.0), &mut rng, &picked, tr, true, &self.proj) {
                self.open_scenes_picker_for(1, &picked);
            }
            self.exp_ui.pdf_opts.range = rng;
            y += 116.0;
        }

        // Analysis section
        let footer_h = 34.0;
        let ana_h = (r.y + r.h - footer_h - y - 6.0).max(160.0);
        framed_box(ui, Rect::new(r.x, y, r.w, ana_h), "Analysis");
        let btn_y = y + 18.0;
        if ui.button("pe_analyse", Rect::new(r.x + 8.0, btn_y, 88.0, 22.0), "Analyse", false) {
            let prof = self.exp_ui.active_profile();
            self.exp_ui.analysis_issues = analyse_pdf(&self.proj, self.sel, self.exp_ui.pdf_opts.range, &self.exp_ui.pdf_opts.selected_scenes, &prof);
            self.exp_ui.analysis_sel.clear();
            self.say(format!("PDF Analysis found {} issue(s)", self.exp_ui.analysis_issues.len()));
        }
        let filt_r = Rect::new(r.x + r.w - 92.0, btn_y, 82.0, 22.0);
        if dd_button(ui, "pe_filters", filt_r, "Filters", false == false) {
            self.exp_ui.pdf_filters_open = !self.exp_ui.pdf_filters_open;
        }

        let tbl_y = btn_y + 28.0;
        let tbl_h = (ana_h - 84.0).max(60.0);
        let tbl = Rect::new(r.x + 8.0, tbl_y, r.w - 16.0, tbl_h);
        draw_rectangle(tbl.x, tbl.y, tbl.w, tbl.h, Color::new(0.14, 0.14, 0.15, 1.0));
        draw_rectangle_lines(tbl.x, tbl.y, tbl.w, tbl.h, 1.0, C_BORDER);
        draw_rectangle(tbl.x, tbl.y, tbl.w, 20.0, C_HEADER);
        ui.text("Scene", tbl.x + 6.0, tbl.y + 14.0, 11.0, C_DIM);
        ui.text("Panel", tbl.x + 56.0, tbl.y + 14.0, 11.0, C_DIM);
        ui.text("Page", tbl.x + 98.0, tbl.y + 14.0, 11.0, C_DIM);
        ui.text("Description", tbl.x + 136.0, tbl.y + 14.0, 11.0, C_DIM);

        let vis_indices: Vec<usize> = self
            .exp_ui
            .analysis_issues
            .iter()
            .enumerate()
            .filter(|(_, iss)| {
                if iss.ignored && !self.exp_ui.filter_ignored {
                    return false;
                }
                match iss.kind {
                    PdfIssueKind::TextOverflow => self.exp_ui.filter_overflow,
                    PdfIssueKind::TextOverlap => self.exp_ui.filter_overlap,
                    PdfIssueKind::CameraPan => self.exp_ui.filter_pan,
                }
            })
            .map(|(i, _)| i)
            .collect();

        let mut ry = tbl.y + 22.0;
        for idx in &vis_indices {
            if ry + 20.0 > tbl.y + tbl.h {
                break;
            }
            let iss = self.exp_ui.analysis_issues[*idx].clone();
            let sel = self.exp_ui.analysis_sel.contains(idx);
            let rr = Rect::new(tbl.x + 2.0, ry, tbl.w - 4.0, 19.0);
            if sel {
                draw_rectangle(rr.x, rr.y, rr.w, rr.h, C_ACCENT);
            }
            let tcol = if iss.ignored { C_DISABLED } else { C_TEXT };
            ui.text(&iss.scene, tbl.x + 6.0, ry + 14.0, 11.0, tcol);
            ui.text(&iss.panel_num.to_string(), tbl.x + 56.0, ry + 14.0, 11.0, tcol);
            ui.text(&iss.page.to_string(), tbl.x + 98.0, ry + 14.0, 11.0, tcol);
            let desc = ui.fit(&iss.description, 11.0, (tbl.w - 142.0).max(40.0));
            ui.text(&desc, tbl.x + 136.0, ry + 14.0, 11.0, tcol);
            if ui.clicked(hid(&format!("pe_row_{idx}")), rr) {
                self.exp_ui.analysis_sel = vec![*idx];
                self.select_panel(iss.panel_id);
            }
            ry += 20.0;
        }

        let act_y = tbl.y + tbl.h + 6.0;
        if ui.button("pe_sel_all", Rect::new(r.x + 8.0, act_y, 74.0, 22.0), "Select All", false) {
            self.exp_ui.analysis_sel = vis_indices;
        }
        let abw = 88.0;
        if ui.button("pe_restore_ign", Rect::new(r.x + r.w - abw * 2.0 - 14.0, act_y, abw + 6.0, 22.0), "Restore Ignored", false) {
            for &i in &self.exp_ui.analysis_sel {
                if let Some(iss) = self.exp_ui.analysis_issues.get_mut(i) {
                    iss.ignored = false;
                }
            }
        }
        if ui.button("pe_ignore", Rect::new(r.x + r.w - abw - 4.0, act_y, abw - 4.0, 22.0), "Ignore", false) {
            for &i in &self.exp_ui.analysis_sel {
                if let Some(iss) = self.exp_ui.analysis_issues.get_mut(i) {
                    iss.ignored = true;
                }
            }
        }

        // Bottom Preview / Export buttons
        let by = r.y + r.h - 26.0;
        if ui.button("pe_preview", Rect::new(r.x + r.w - 178.0, by, 84.0, 24.0), "Preview...", false) {
            self.preview_selected_panel_pdf();
        }
        if ui.button("pe_export", Rect::new(r.x + r.w - 88.0, by, 84.0, 24.0), "Export...", true) {
            self.open_pdf_export_dialog();
        }

        // Floating dropdowns over PDF Export view
        if self.exp_ui.pdf_view_dd == Some(1) {
            let items: Vec<String> = self.exp_ui.pdf_profiles.iter().map(|p| p.name.clone()).collect();
            if let Some(p) = dd_popup(ui, "pe_prof_opt", prof_r, &items, self.exp_ui.pdf_opts.selected_profile) {
                self.exp_ui.pdf_opts.selected_profile = p;
                self.pdf_opts.per_page = self.exp_ui.active_profile().per_page();
                self.exp_ui.pdf_view_dd = None;
            } else if ui.inp.pressed[0] {
                self.exp_ui.pdf_view_dd = None;
            }
        }
        if self.exp_ui.pdf_filters_open {
            let fr = Rect::new(filt_r.x - 60.0, filt_r.y + filt_r.h + 2.0, 150.0, 108.0);
            draw_rectangle(fr.x, fr.y, fr.w, fr.h, C_PANEL);
            draw_rectangle_lines(fr.x, fr.y, fr.w, fr.h, 1.0, C_ACCENT_HI);
            ui.checkbox("pe_f_ovf", Rect::new(fr.x + 8.0, fr.y + 6.0, fr.w - 14.0, 20.0), "Text Overflow", &mut self.exp_ui.filter_overflow);
            ui.checkbox("pe_f_ovl", Rect::new(fr.x + 8.0, fr.y + 28.0, fr.w - 14.0, 20.0), "Text Overlap", &mut self.exp_ui.filter_overlap);
            ui.checkbox("pe_f_pan", Rect::new(fr.x + 8.0, fr.y + 50.0, fr.w - 14.0, 20.0), "Camera Pan", &mut self.exp_ui.filter_pan);
            draw_line(fr.x + 6.0, fr.y + 76.0, fr.x + fr.w - 6.0, fr.y + 76.0, 1.0, C_BORDER);
            ui.checkbox("pe_f_ign", Rect::new(fr.x + 8.0, fr.y + 82.0, fr.w - 14.0, 20.0), "Show Ignored", &mut self.exp_ui.filter_ignored);
            if fr.contains(ui.inp.mouse) && ui.inp.pressed[0] {
                ui.inp.pressed[0] = false;
            } else if ui.inp.pressed[0] && !filt_r.contains(ui.inp.mouse) {
                self.exp_ui.pdf_filters_open = false;
            }
        }
    }

    /// Overlay entrypoint called from main.rs.
    pub fn extended_export_overlays(&mut self, ui: &mut Ui) {
        let (sw, sh) = (screen_width(), screen_height());
        if self.export_modal_open() {
            ui.overlay.push(Rect::new(0.0, 0.0, sw, sh));
        }
        if self.exp_ui.panel_cap_picker {
            self.panel_caption_picker_modal(ui, sw, sh);
        }
        if self.exp_ui.pdf_open {
            self.export_pdf_modal(ui, sw, sh);
        }
        if self.exp_ui.bmp_open {
            self.export_bitmap_modal(ui, sw, sh);
        }
        if self.exp_ui.aud_open {
            self.export_audio_modal(ui, sw, sh);
        }
        if self.exp_ui.lay_open {
            self.export_layout_modal(ui, sw, sh);
        }
        if self.exp_ui.picker_for != 0 {
            if let Some(ok) = scenes_picker_modal(
                ui,
                &self.proj,
                sw,
                sh,
                &mut self.exp_ui.picker_fseq,
                &mut self.exp_ui.picker_fsc,
                &mut self.exp_ui.picker_sel,
                &mut self.exp_ui.picker_last,
            ) {
                if ok {
                    let picked = self.exp_ui.picker_sel.clone();
                    match self.exp_ui.picker_for {
                        1 => self.exp_ui.pdf_opts.selected_scenes = picked,
                        2 => self.exp_ui.bmp_opts.selected_scenes = picked,
                        3 => self.exp_ui.aud_opts.selected_scenes = picked,
                        4 => self.exp_ui.lay_opts.selected_scenes = picked,
                        _ => {}
                    }
                }
                self.exp_ui.picker_for = 0;
            }
        }
    }

    fn panel_caption_picker_modal(&mut self, ui: &mut Ui, sw: f32, sh: f32) {
        draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.0, 0.0, 0.0, 0.45));
        let win = Rect::new(((sw - 250.0) / 2.0).round(), ((sh - 190.0) / 2.0).round(), 250.0, 190.0);
        draw_rectangle(win.x, win.y, win.w, win.h, C_PANEL);
        draw_rectangle_lines(win.x, win.y, win.w, win.h, 1.0, C_ACCENT_HI);
        ui.text_bold("Caption List", win.x + 12.0, win.y + 22.0, 13.0, WHITE);
        let mut fields = self.panel().pdf.fields;
        for (i, n) in ["Dialogue", "Action Notes", "Slugging", "Notes"].iter().enumerate() {
            if ui.checkbox(&format!("pcp_{i}"), Rect::new(win.x + 16.0, win.y + 38.0 + i as f32 * 24.0, 200.0, 20.0), n, &mut fields[i]) {
                let p = self.panel_mut();
                p.pdf.fields = fields;
                p.pdf.export_all_captions = false;
                p.pdf.customized = true;
                self.pdf_opts.fields = fields;
            }
        }
        if ui.button("pcp_ok", Rect::new(win.x + win.w - 86.0, win.y + win.h - 34.0, 74.0, 24.0), "Close", true) || ui.inp.key(KeyCode::Escape) {
            self.exp_ui.panel_cap_picker = false;
        }
    }

    // ---------------------------------------------------------------- Export to PDF modal
    fn export_pdf_modal(&mut self, ui: &mut Ui, sw: f32, sh: f32) {
        draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.0, 0.0, 0.0, 0.45));
        let (ww, wh) = (520.0f32, 610.0f32.min(sh - 20.0));
        let win = Rect::new(((sw - ww) / 2.0).round(), ((sh - wh) / 2.0).round(), ww, wh);
        draw_rectangle(win.x, win.y, win.w, win.h, C_PANEL);
        draw_rectangle_lines(win.x, win.y, win.w, win.h, 1.0, C_ACCENT_HI);
        draw_rectangle(win.x, win.y, win.w, 28.0, C_HEADER);
        ui.text_bold("Export to PDF", win.x + 12.0, win.y + 19.0, 13.0, WHITE);
        ui.drawn.insert("export_pdf_dlg");

        let ix = win.x + 14.0;
        let iw = win.w - 28.0;
        let mut y = win.y + 38.0;

        // Destination Path
        framed_box(ui, Rect::new(ix, y, iw, 48.0), "Destination Path");
        ui.text_line("epdf_dest", Rect::new(ix + 10.0, y + 18.0, iw - 54.0, 22.0), &mut self.exp_ui.pdf_opts.dest_path);
        if ui.button("epdf_browse", Rect::new(ix + iw - 36.0, y + 18.0, 26.0, 22.0), "...", false) {
            if let Some(mut f) = self.file_dialog().add_filter("PDF", &["pdf"]).set_file_name(format!("{}.pdf", sanitize_stem(&self.proj.name))).save_file() {
                if f.extension().is_none() {
                    f.set_extension("pdf");
                }
                self.exp_ui.pdf_opts.dest_path = f.to_string_lossy().into_owned();
            }
        }
        y += 56.0;

        // PDF Export Parameters (profiles list + 5 buttons)
        let list_h = 266.0;
        framed_box(ui, Rect::new(ix, y, iw, list_h), "PDF Export Parameters");
        let box_r = Rect::new(ix + 10.0, y + 18.0, iw - 20.0, list_h - 56.0);
        draw_rectangle(box_r.x, box_r.y, box_r.w, box_r.h, Color::new(0.08, 0.08, 0.09, 1.0));
        draw_rectangle_lines(box_r.x, box_r.y, box_r.w, box_r.h, 1.0, C_BORDER);
        let row_h = 40.0;
        let sel_idx = self.exp_ui.pdf_opts.selected_profile.min(self.exp_ui.pdf_profiles.len().saturating_sub(1));
        for (i, pr) in self.exp_ui.pdf_profiles.iter().enumerate() {
            let ry = box_r.y + 2.0 + i as f32 * row_h;
            if ry + row_h > box_r.y + box_r.h {
                break;
            }
            let rr = Rect::new(box_r.x + 2.0, ry, box_r.w - 4.0, row_h - 2.0);
            if i == sel_idx {
                draw_rectangle(rr.x, rr.y, rr.w, rr.h, Color::new(0.18, 0.56, 0.68, 1.0));
            }
            draw_profile_thumb(Rect::new(rr.x + 6.0, rr.y + 4.0, 40.0, 30.0), pr);
            ui.text(&pr.name, rr.x + 56.0, rr.y + 23.0, 12.5, if i == sel_idx { WHITE } else { C_TEXT });
            if ui.clicked(hid(&format!("epdf_prof_{i}")), rr) {
                self.exp_ui.pdf_opts.selected_profile = i;
            }
        }

        // Toolbar buttons under profile list: New, Delete, Duplicate, Edit, Menu
        let by = y + list_h - 30.0;
        let bx0 = ix + iw - 190.0;
        if ui.button("epdf_new", Rect::new(bx0, by, 34.0, 22.0), "New", false) {
            let pr = PdfProfile { name: "Custom Profile".into(), built_in: false, ..PdfProfile::default() };
            self.exp_ui.pdf_editor = Some(PdfProfileEditor { edit_idx: None, profile: pr, dd: None });
        }
        let can_del = self.exp_ui.pdf_profiles.get(sel_idx).map(|p| !p.built_in).unwrap_or(false);
        if ui.button("epdf_del", Rect::new(bx0 + 38.0, by, 34.0, 22.0), "Del", false) && can_del {
            self.exp_ui.pdf_profiles.remove(sel_idx);
            self.exp_ui.pdf_opts.selected_profile = sel_idx.min(self.exp_ui.pdf_profiles.len().saturating_sub(1));
            save_pdf_profiles(&self.exp_ui.pdf_profiles);
        }
        if ui.button("epdf_dup", Rect::new(bx0 + 76.0, by, 34.0, 22.0), "Dup", false) {
            if let Some(src) = self.exp_ui.pdf_profiles.get(sel_idx).cloned() {
                let copy = PdfProfile { name: format!("{} Copy", src.name), built_in: false, ..src };
                self.exp_ui.pdf_profiles.push(copy);
                self.exp_ui.pdf_opts.selected_profile = self.exp_ui.pdf_profiles.len() - 1;
                save_pdf_profiles(&self.exp_ui.pdf_profiles);
            }
        }
        if ui.button("epdf_edit", Rect::new(bx0 + 114.0, by, 34.0, 22.0), "Edit", false) {
            if let Some(pr) = self.exp_ui.pdf_profiles.get(sel_idx).cloned() {
                self.exp_ui.pdf_editor = Some(PdfProfileEditor { edit_idx: Some(sel_idx), profile: pr, dd: None });
            }
        }
        let menu_btn = Rect::new(bx0 + 152.0, by, 30.0, 22.0);
        if ui.button("epdf_menu", menu_btn, "=", false) {
            self.exp_ui.pdf_menu_open = !self.exp_ui.pdf_menu_open;
        }
        y += list_h + 10.0;

        // Export Range | Document Security tabs
        for (ti, title) in ["Export Range", "Document Security"].iter().enumerate() {
            let tr = Rect::new(ix + ti as f32 * 124.0, y, 120.0, 22.0);
            if ui.button(&format!("epdf_tab_{ti}"), tr, title, self.exp_ui.pdf_tab == ti) {
                self.exp_ui.pdf_tab = ti;
            }
        }
        y += 22.0;
        let box_h = 136.0;
        draw_rectangle_lines(ix, y, iw, box_h, 1.0, Color::new(0.38, 0.38, 0.38, 1.0));
        if self.exp_ui.pdf_tab == 0 {
            let tr = self.proj.panels().iter().filter(|pn| pn.revised).count();
            let mut rng = self.exp_ui.pdf_opts.range;
            let picked = self.exp_ui.pdf_opts.selected_scenes.clone();
            if draw_range_controls(ui, "epdf_rng", Rect::new(ix + 12.0, y + 10.0, iw - 24.0, box_h - 14.0), &mut rng, &picked, tr, true, &self.proj) {
                self.open_scenes_picker_for(1, &picked);
            }
            self.exp_ui.pdf_opts.range = rng;
        } else {
            let sec = &mut self.exp_ui.pdf_opts.security;
            ui.checkbox("epdf_reqpw", Rect::new(ix + 12.0, y + 12.0, 230.0, 20.0), "Require password to open document", &mut sec.require_open_password);
            if sec.require_open_password {
                ui.text_line("epdf_opw", Rect::new(ix + 248.0, y + 12.0, iw - 260.0, 20.0), &mut sec.open_password);
            }
            ui.checkbox("epdf_resperm", Rect::new(ix + 12.0, y + 40.0, 230.0, 20.0), "Restrict permissions password:", &mut sec.restrict_permissions);
            if sec.restrict_permissions {
                ui.text_line("epdf_ppw", Rect::new(ix + 248.0, y + 40.0, iw - 260.0, 20.0), &mut sec.permissions_password);
            }
            ui.checkbox("epdf_aprt", Rect::new(ix + 24.0, y + 72.0, 150.0, 20.0), "Allow Printing", &mut sec.allow_printing);
            ui.checkbox("epdf_acpy", Rect::new(ix + 180.0, y + 72.0, 150.0, 20.0), "Allow Copying", &mut sec.allow_copying);
            ui.checkbox("epdf_achg", Rect::new(ix + 336.0, y + 72.0, 150.0, 20.0), "Allow Changes", &mut sec.allow_changes);
        }

        // Bottom bar
        let bot_y = win.y + win.h - 36.0;
        ui.checkbox("epdf_openafter", Rect::new(ix, bot_y + 2.0, 210.0, 20.0), "Open document after export", &mut self.exp_ui.pdf_opts.open_after);
        if ui.button("epdf_export", Rect::new(win.x + win.w - 170.0, bot_y, 74.0, 24.0), "Export", true) {
            let p = self.proj.clone();
            let sel_p = self.sel;
            let dest = std::path::PathBuf::from(&self.exp_ui.pdf_opts.dest_path);
            let prof = self.exp_ui.active_profile();
            let rng = self.exp_ui.pdf_opts.range;
            let scs = self.exp_ui.pdf_opts.selected_scenes.clone();
            let sec = self.exp_ui.pdf_opts.security.clone();
            let open_after = self.exp_ui.pdf_opts.open_after;
            let allow_open = self.mode == crate::app::RunMode::Normal;
            let prog = crate::export::spawn(move |pr| export_pdf_with_profile(&p, sel_p, &dest, pr, &prof, rng, &scs, &sec, open_after, allow_open));
            self.start_job("Exporting PDF", prog);
            self.exp_ui.pdf_open = false;
        }
        if ui.button("epdf_close", Rect::new(win.x + win.w - 88.0, bot_y, 74.0, 24.0), "Close", false)
            || (self.exp_ui.pdf_editor.is_none() && self.exp_ui.sbpdf_export.is_none() && self.exp_ui.picker_for == 0 && ui.inp.key(KeyCode::Escape))
        {
            self.exp_ui.pdf_open = false;
            self.exp_ui.pdf_menu_open = false;
        }

        if self.exp_ui.pdf_menu_open {
            let mr = Rect::new(menu_btn.x - 90.0, menu_btn.y - 52.0, 128.0, 50.0);
            draw_rectangle(mr.x, mr.y, mr.w, mr.h, C_PANEL);
            draw_rectangle_lines(mr.x, mr.y, mr.w, mr.h, 1.0, C_ACCENT_HI);
            if ui.button("epdf_m_exp", Rect::new(mr.x + 2.0, mr.y + 2.0, mr.w - 4.0, 22.0), "Export Profile...", false) {
                self.exp_ui.sbpdf_export = Some(vec![false; self.exp_ui.pdf_profiles.len()]);
                if let Some(first) = self.exp_ui.sbpdf_export.as_mut().and_then(|v| v.get_mut(sel_idx)) {
                    *first = true;
                }
                self.exp_ui.pdf_menu_open = false;
            }
            if ui.button("epdf_m_imp", Rect::new(mr.x + 2.0, mr.y + 26.0, mr.w - 4.0, 22.0), "Import Profile...", false) {
                self.exp_ui.pdf_menu_open = false;
                if let Some(f) = self.file_dialog().add_filter("PDF Profile (*.sbpdf)", &["sbpdf"]).pick_file() {
                    match import_sbpdf(&f, &mut self.exp_ui.pdf_profiles) {
                        Ok(n) => self.say(format!("Imported {n} PDF profile(s)")),
                        Err(e) => self.modal = Some(crate::app::Modal::Message { title: "Import Profile".into(), text: e }),
                    }
                }
            }
        }

        if self.exp_ui.pdf_editor.is_some() {
            self.pdf_profile_editor_subdlg(ui, sw, sh);
        }
        if self.exp_ui.sbpdf_export.is_some() {
            self.sbpdf_export_subdlg(ui, sw, sh);
        }
    }

    fn pdf_profile_editor_subdlg(&mut self, ui: &mut Ui, sw: f32, sh: f32) {
        let Some(mut ed) = self.exp_ui.pdf_editor.take() else { return };
        draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.0, 0.0, 0.0, 0.5));
        let win = Rect::new(((sw - 420.0) / 2.0).round(), ((sh - 430.0) / 2.0).round(), 420.0, 430.0);
        draw_rectangle(win.x, win.y, win.w, win.h, C_PANEL);
        draw_rectangle_lines(win.x, win.y, win.w, win.h, 1.0, C_ACCENT_HI);
        draw_rectangle(win.x, win.y, win.w, 26.0, C_HEADER);
        ui.text_bold("PDF Profile Editor", win.x + 10.0, win.y + 18.0, 13.0, WHITE);

        let ix = win.x + 14.0;
        let iw = win.w - 28.0;
        let mut y = win.y + 38.0;
        ui.text("Profile Name:", ix, y + 15.0, 12.0, C_DIM);
        ui.text_line("ped_name", Rect::new(ix + 100.0, y, iw - 100.0, 22.0), &mut ed.profile.name);
        y += 30.0;
        ui.text("Layout:", ix, y + 15.0, 12.0, C_DIM);
        let lay_r = Rect::new(ix + 100.0, y, iw - 100.0, 22.0);
        if dd_button(ui, "ped_lay", lay_r, ed.profile.layout.label(), true) {
            ed.dd = if ed.dd == Some(1) { None } else { Some(1) };
        }
        y += 28.0;
        ui.text("Page Size:", ix, y + 15.0, 12.0, C_DIM);
        let ps_r = Rect::new(ix + 100.0, y, 130.0, 22.0);
        if dd_button(ui, "ped_ps", ps_r, ed.profile.page_size.label(), true) {
            ed.dd = if ed.dd == Some(2) { None } else { Some(2) };
        }
        ui.checkbox("ped_land", Rect::new(ix + 244.0, y + 1.0, 130.0, 20.0), "Landscape", &mut ed.profile.landscape);
        y += 30.0;

        let (mut cols, mut rows) = (ed.profile.cols as u32, ed.profile.rows as u32);
        ui.text("Columns:", ix, y + 15.0, 12.0, C_DIM);
        stepper_u32(ui, "ped_cols", Rect::new(ix + 64.0, y, 86.0, 20.0), &mut cols, 1, 10, 1, true);
        ui.text("Rows:", ix + 180.0, y + 15.0, 12.0, C_DIM);
        stepper_u32(ui, "ped_rows", Rect::new(ix + 224.0, y, 86.0, 20.0), &mut rows, 1, 12, 1, true);
        ed.profile.cols = cols as usize;
        ed.profile.rows = rows as usize;
        y += 30.0;

        framed_box(ui, Rect::new(ix, y, iw, 94.0), "Captions & Formatting");
        for (i, n) in ["Dialogue", "Action Notes", "Slugging", "Notes"].iter().enumerate() {
            let cx = ix + 12.0 + (i % 2) as f32 * 185.0;
            let cy = y + 18.0 + (i / 2) as f32 * 22.0;
            ui.checkbox(&format!("ped_f_{i}"), Rect::new(cx, cy, 175.0, 20.0), n, &mut ed.profile.fields[i]);
        }
        ui.checkbox("ped_shrink", Rect::new(ix + 12.0, y + 64.0, 175.0, 20.0), "Shrink Text to Fit", &mut ed.profile.shrink_text_to_fit);
        ui.checkbox("ped_cam", Rect::new(ix + 197.0, y + 64.0, 175.0, 20.0), "Camera Frames", &mut ed.profile.show_camera_frames);
        y += 102.0;

        framed_box(ui, Rect::new(ix, y, iw, 82.0), "Options");
        ui.checkbox("ped_sketch", Rect::new(ix + 12.0, y + 18.0, 175.0, 20.0), "Export Sketch", &mut ed.profile.export_sketch);
        ui.checkbox("ped_hdr", Rect::new(ix + 197.0, y + 18.0, 175.0, 20.0), "Page Header & Footer", &mut ed.profile.show_header);
        ed.profile.show_footer = ed.profile.show_header;
        ui.text("Zoom Level (%):", ix + 12.0, y + 60.0, 12.0, C_DIM);
        stepper_u32(ui, "ped_zoom", Rect::new(ix + 120.0, y + 46.0, 90.0, 20.0), &mut ed.profile.zoom_pct, 25, 150, 5, true);

        if let Some(dd) = ed.dd {
            if dd == 1 {
                let items: Vec<String> = PdfLayoutKind::ALL.iter().map(|x| x.label().into()).collect();
                let cur = PdfLayoutKind::ALL.iter().position(|x| *x == ed.profile.layout).unwrap_or(0);
                if let Some(p) = dd_popup(ui, "ped_lay_opt", lay_r, &items, cur) {
                    ed.profile.layout = PdfLayoutKind::ALL[p];
                    ed.dd = None;
                }
            } else if dd == 2 {
                let items: Vec<String> = PdfPageSize::ALL.iter().map(|x| x.label().into()).collect();
                let cur = PdfPageSize::ALL.iter().position(|x| *x == ed.profile.page_size).unwrap_or(0);
                if let Some(p) = dd_popup(ui, "ped_ps_opt", ps_r, &items, cur) {
                    ed.profile.page_size = PdfPageSize::ALL[p];
                    ed.dd = None;
                }
            }
        }

        let mut keep = true;
        if ui.button("ped_ok", Rect::new(win.x + win.w - 170.0, win.y + win.h - 36.0, 74.0, 24.0), "OK", true) {
            ed.profile.built_in = false;
            if let Some(i) = ed.edit_idx {
                if let Some(slot) = self.exp_ui.pdf_profiles.get_mut(i) {
                    *slot = ed.profile.clone();
                }
            } else {
                self.exp_ui.pdf_profiles.push(ed.profile.clone());
                self.exp_ui.pdf_opts.selected_profile = self.exp_ui.pdf_profiles.len() - 1;
            }
            save_pdf_profiles(&self.exp_ui.pdf_profiles);
            keep = false;
        }
        if ui.button("ped_cancel", Rect::new(win.x + win.w - 88.0, win.y + win.h - 36.0, 74.0, 24.0), "Cancel", false) || ui.inp.key(KeyCode::Escape) {
            keep = false;
        }
        if keep {
            self.exp_ui.pdf_editor = Some(ed);
        }
    }

    /// Export PDF Profiles (.sbpdf) sub-dialog (matches attachments/picture-99.png & 100.png).
    fn sbpdf_export_subdlg(&mut self, ui: &mut Ui, sw: f32, sh: f32) {
        let Some(mut checks) = self.exp_ui.sbpdf_export.take() else { return };
        checks.resize(self.exp_ui.pdf_profiles.len(), false);
        draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.0, 0.0, 0.0, 0.5));
        let win = Rect::new(((sw - 340.0) / 2.0).round(), ((sh - 320.0) / 2.0).round(), 340.0, 320.0);
        draw_rectangle(win.x, win.y, win.w, win.h, C_PANEL);
        draw_rectangle_lines(win.x, win.y, win.w, win.h, 1.0, C_ACCENT_HI);
        draw_rectangle(win.x, win.y, win.w, 26.0, C_HEADER);
        ui.text_bold("Export PDF Profiles", win.x + 10.0, win.y + 18.0, 13.0, WHITE);

        let ix = win.x + 12.0;
        let iw = win.w - 24.0;
        let list_r = Rect::new(ix, win.y + 38.0, iw, win.h - 110.0);
        draw_rectangle(list_r.x, list_r.y, list_r.w, list_r.h, Color::new(0.14, 0.14, 0.15, 1.0));
        draw_rectangle_lines(list_r.x, list_r.y, list_r.w, list_r.h, 1.0, C_BORDER);
        for (i, pr) in self.exp_ui.pdf_profiles.iter().enumerate() {
            let ry = list_r.y + 4.0 + i as f32 * 22.0;
            if ry + 20.0 > list_r.y + list_r.h {
                break;
            }
            ui.checkbox(&format!("sb_chk_{i}"), Rect::new(list_r.x + 8.0, ry, list_r.w - 16.0, 20.0), &pr.name, &mut checks[i]);
        }

        let mut all_on = checks.iter().all(|c| *c);
        if ui.checkbox("sb_all", Rect::new(ix, win.y + win.h - 62.0, 180.0, 20.0), "Select / deselect all", &mut all_on) {
            checks.fill(all_on);
        }

        let mut keep = true;
        if ui.button("sb_export", Rect::new(win.x + win.w - 170.0, win.y + win.h - 34.0, 74.0, 24.0), "Export", true) {
            let sel: Vec<PdfProfile> = self.exp_ui.pdf_profiles.iter().zip(checks.iter()).filter(|(_, c)| **c).map(|(p, _)| p.clone()).collect();
            if let Some(mut f) = self.file_dialog().add_filter("PDF Profiles (*.sbpdf)", &["sbpdf"]).set_file_name("profiles.sbpdf").save_file() {
                if f.extension().is_none() {
                    f.set_extension("sbpdf");
                }
                match export_sbpdf(&f, &sel) {
                    Ok(m) => self.say(m),
                    Err(e) => self.modal = Some(crate::app::Modal::Message { title: "Export Profiles".into(), text: e }),
                }
                keep = false;
            }
        }
        if ui.button("sb_cancel", Rect::new(win.x + win.w - 88.0, win.y + win.h - 34.0, 74.0, 24.0), "Cancel", false) || ui.inp.key(KeyCode::Escape) {
            keep = false;
        }
        if keep {
            self.exp_ui.sbpdf_export = Some(checks);
        }
    }

    // ---------------------------------------------------------------- Export to Bitmap modal
    fn export_bitmap_modal(&mut self, ui: &mut Ui, sw: f32, sh: f32) {
        draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.0, 0.0, 0.0, 0.45));
        let (ww, wh) = (510.0f32, 650.0f32.min(sh - 16.0));
        let win = Rect::new(((sw - ww) / 2.0).round(), ((sh - wh) / 2.0).round(), ww, wh);
        draw_rectangle(win.x, win.y, win.w, win.h, C_PANEL);
        draw_rectangle_lines(win.x, win.y, win.w, win.h, 1.0, C_ACCENT_HI);
        draw_rectangle(win.x, win.y, win.w, 26.0, C_HEADER);
        ui.text_bold("Export to Bitmap", win.x + 12.0, win.y + 18.0, 13.0, WHITE);
        ui.drawn.insert("export_bitmap_dlg");

        let ix = win.x + 14.0;
        let iw = win.w - 28.0;
        let mut y = win.y + 34.0;

        framed_box(ui, Rect::new(ix, y, iw, 82.0), "Destination Path");
        ui.text_line("eb_dest", Rect::new(ix + 10.0, y + 18.0, iw - 54.0, 22.0), &mut self.exp_ui.bmp_opts.dest_dir);
        if ui.button("eb_browse", Rect::new(ix + iw - 36.0, y + 18.0, 26.0, 22.0), "...", false) {
            if let Some(dir) = self.file_dialog().pick_folder() {
                self.exp_ui.bmp_opts.dest_dir = dir.to_string_lossy().into_owned();
            }
        }
        ui.text("File Pattern", ix + 10.0, y + 52.0, 11.5, C_DIM);
        ui.text_line("eb_pat", Rect::new(ix + 10.0, y + 56.0, iw - 20.0, 20.0), &mut self.exp_ui.bmp_opts.file_pattern);
        y += 88.0;

        // Setup Bitmap Export Parameters
        let psd_extra = if self.exp_ui.bmp_opts.fmt == BitmapFormat::Psd { 22.0 } else { 0.0 };
        let par_h = 310.0 + psd_extra;
        framed_box(ui, Rect::new(ix, y, iw, par_h), "Setup Bitmap Export Parameters");
        let lx = ix + 12.0;
        let cx = ix + 162.0;
        let cw = iw - 174.0;
        let mut py = y + 18.0;

        ui.text("Bitmap Format:", lx, py + 15.0, 12.0, C_DIM);
        let fmt_r = Rect::new(cx, py, cw, 22.0);
        if dd_button(ui, "eb_fmt", fmt_r, self.exp_ui.bmp_opts.fmt.label(), true) {
            self.exp_ui.bmp_dd = if self.exp_ui.bmp_dd == Some(1) { None } else { Some(1) };
        }
        py += 26.0;
        if self.exp_ui.bmp_opts.fmt == BitmapFormat::Psd {
            ui.checkbox("eb_pres_layers", Rect::new(cx, py, cw, 20.0), "Preserve Layers", &mut self.exp_ui.bmp_opts.preserve_layers);
            py += 22.0;
        }
        ui.text("Resolution:", lx, py + 15.0, 12.0, C_DIM);
        let res_r = Rect::new(cx, py, cw, 22.0);
        if dd_button(ui, "eb_res", res_r, &self.exp_ui.bmp_opts.res.label(self.proj.width, self.proj.height), true) {
            self.exp_ui.bmp_dd = if self.exp_ui.bmp_dd == Some(2) { None } else { Some(2) };
        }
        py += 25.0;
        let is_custom = self.exp_ui.bmp_opts.res == BitmapRes::Custom;
        let (dw, dh) = self.exp_ui.bmp_opts.res.dims(self.proj.width, self.proj.height, self.exp_ui.bmp_opts.custom_w, self.exp_ui.bmp_opts.custom_h);
        let (mut cw_v, mut ch_v) = (dw, dh);
        ui.text("W:", cx, py + 14.0, 11.5, C_DIM);
        if stepper_u32(ui, "eb_cw", Rect::new(cx + 22.0, py, 96.0, 20.0), &mut cw_v, 64, 4096, 16, is_custom) {
            self.exp_ui.bmp_opts.custom_w = cw_v;
            self.exp_ui.bmp_opts.custom_h = ((cw_v as f32 * self.proj.height as f32 / self.proj.width as f32).round() as u32).clamp(64, 4096);
        }
        ui.text("H:", cx + 128.0, py + 14.0, 11.5, C_DIM);
        if stepper_u32(ui, "eb_ch", Rect::new(cx + 150.0, py, 96.0, 20.0), &mut ch_v, 64, 4096, 16, is_custom) {
            self.exp_ui.bmp_opts.custom_h = ch_v;
            self.exp_ui.bmp_opts.custom_w = ((ch_v as f32 * self.proj.width as f32 / self.proj.height as f32).round() as u32).clamp(64, 4096);
        }
        py += 24.0;
        ui.text("Image Zoom Level (%):", lx, py + 14.0, 12.0, C_DIM);
        stepper_u32(ui, "eb_zoom", Rect::new(cx, py, cw, 20.0), &mut self.exp_ui.bmp_opts.zoom_pct, 10, 400, 5, true);
        py += 24.0;
        ui.text("Colour Space:", lx, py + 15.0, 12.0, C_DIM);
        let cs_r = Rect::new(cx, py, cw, 22.0);
        if dd_button(ui, "eb_cs", cs_r, self.exp_ui.bmp_opts.colour_space.label(), true) {
            self.exp_ui.bmp_dd = if self.exp_ui.bmp_dd == Some(3) { None } else { Some(3) };
        }
        py += 28.0;

        // 2-column checkboxes matching picture-102.png
        let rcol = cx + 18.0;
        let alpha_ok = self.exp_ui.bmp_opts.fmt.supports_alpha();
        if alpha_ok {
            ui.checkbox("eb_tbg", Rect::new(lx, py, 165.0, 19.0), "Transparent Background", &mut self.exp_ui.bmp_opts.transparent_bg);
        } else {
            ui.text("Transparent Background", lx + 22.0, py + 14.0, 11.5, C_DISABLED);
        }
        ui.checkbox("eb_camsc", Rect::new(rcol, py, 210.0, 19.0), "Allow Camera Scaling", &mut self.exp_ui.bmp_opts.allow_camera_scaling);
        py += 21.0;
        ui.checkbox("eb_pcf", Rect::new(lx, py, 165.0, 19.0), "Print Camera Frame", &mut self.exp_ui.bmp_opts.print_camera_frame);
        ui.checkbox("eb_msz", Rect::new(rcol, py, 210.0, 19.0), "Maintain Size Through Scene", &mut self.exp_ui.bmp_opts.maintain_size_through_scene);
        py += 21.0;
        ui.checkbox("eb_pacf", Rect::new(lx, py, 165.0, 19.0), "Print All Camera Frames", &mut self.exp_ui.bmp_opts.print_all_camera_frames);
        ui.checkbox("eb_expsc", Rect::new(rcol, py, 230.0, 19.0), "Expand Render Area to Scene Camera", &mut self.exp_ui.bmp_opts.expand_to_scene_camera);
        py += 21.0;
        ui.checkbox("eb_rect", Rect::new(lx, py, 165.0, 19.0), "Rectify Static Camera", &mut self.exp_ui.bmp_opts.rectify_static_camera);
        ui.checkbox("eb_expart", Rect::new(rcol, py, 230.0, 19.0), "Expand Render Area to Artwork", &mut self.exp_ui.bmp_opts.expand_to_artwork);
        py += 21.0;
        ui.checkbox("eb_cpath", Rect::new(lx, py, 165.0, 19.0), "Include Camera Path", &mut self.exp_ui.bmp_opts.include_camera_path);
        ui.text("Expand Render Area By:", rcol + 4.0, py + 14.0, 11.5, C_DIM);
        stepper_u32(ui, "eb_exppct", Rect::new(rcol + 148.0, py, 78.0, 19.0), &mut self.exp_ui.bmp_opts.expand_pct, 0, 100, 5, true);
        py += 22.0;
        ui.checkbox("eb_snaps", Rect::new(rcol, py, 190.0, 19.0), "Export All Snapshots", &mut self.exp_ui.bmp_opts.export_all_snapshots);
        py += 21.0;
        ui.text("Snapshot Pattern:", rcol + 6.0, py + 14.0, 11.0, C_DIM);
        ui.text_line("eb_snappat", Rect::new(rcol + 108.0, py, 100.0, 19.0), &mut self.exp_ui.bmp_opts.snapshot_pattern);
        y += par_h + 8.0;

        // Tabs: Export Range | Burn-In | Captions
        for (ti, tname) in ["Export Range", "Burn-In", "Captions"].iter().enumerate() {
            if ui.button(&format!("eb_tab_{ti}"), Rect::new(ix + ti as f32 * 96.0, y, 92.0, 22.0), tname, self.exp_ui.bmp_tab == ti) {
                self.exp_ui.bmp_tab = ti;
            }
        }
        y += 22.0;
        let tab_h = (win.y + win.h - 40.0 - y).max(115.0);
        draw_rectangle_lines(ix, y, iw, tab_h, 1.0, Color::new(0.38, 0.38, 0.38, 1.0));
        let (mut dd_cap_src, mut dd_cap_font, mut dd_cap_pos) = (Rect::default(), Rect::default(), Rect::default());
        match self.exp_ui.bmp_tab {
            0 => {
                let tr = self.proj.panels().iter().filter(|pn| pn.revised).count();
                let mut rng = self.exp_ui.bmp_opts.range;
                let picked = self.exp_ui.bmp_opts.selected_scenes.clone();
                if draw_range_controls(ui, "eb_rng", Rect::new(ix + 12.0, y + 6.0, iw - 24.0, tab_h - 10.0), &mut rng, &picked, tr, true, &self.proj) {
                    self.open_scenes_picker_for(2, &picked);
                }
                self.exp_ui.bmp_opts.range = rng;
            }
            1 => {
                ui.checkbox("eb_burn_sp", Rect::new(ix + 14.0, y + 18.0, 300.0, 20.0), "Print Scene Names and Panel Numbers", &mut self.exp_ui.bmp_opts.burn_scene_panel);
            }
            _ => {
                let mut cy = y + 8.0;
                ui.text("Print Captions", ix + 12.0, cy + 14.0, 11.5, C_DIM);
                dd_cap_src = Rect::new(ix + 110.0, cy, 170.0, 20.0);
                if dd_button(ui, "eb_capsrc", dd_cap_src, self.exp_ui.bmp_opts.cap_source.label(), true) {
                    self.exp_ui.bmp_dd = if self.exp_ui.bmp_dd == Some(4) { None } else { Some(4) };
                }
                ui.text("Max Lines", ix + 294.0, cy + 14.0, 11.5, C_DIM);
                stepper_u32(ui, "eb_maxl", Rect::new(ix + 360.0, cy, 90.0, 20.0), &mut self.exp_ui.bmp_opts.cap_max_lines, 1, 8, 1, true);
                cy += 24.0;
                ui.text("Font", ix + 12.0, cy + 14.0, 11.5, C_DIM);
                dd_cap_font = Rect::new(ix + 110.0, cy, 170.0, 20.0);
                if dd_button(ui, "eb_capfnt", dd_cap_font, &self.exp_ui.bmp_opts.cap_font, true) {
                    self.exp_ui.bmp_dd = if self.exp_ui.bmp_dd == Some(5) { None } else { Some(5) };
                }
                ui.text("Height %", ix + 294.0, cy + 14.0, 11.5, C_DIM);
                stepper_u32(ui, "eb_caph", Rect::new(ix + 360.0, cy, 90.0, 20.0), &mut self.exp_ui.bmp_opts.cap_height_pct, 1, 15, 1, true);
                cy += 24.0;
                ui.text("Position", ix + 12.0, cy + 14.0, 11.5, C_DIM);
                dd_cap_pos = Rect::new(ix + 110.0, cy, 170.0, 20.0);
                if dd_button(ui, "eb_cappos", dd_cap_pos, self.exp_ui.bmp_opts.cap_pos.label(), true) {
                    self.exp_ui.bmp_dd = if self.exp_ui.bmp_dd == Some(6) { None } else { Some(6) };
                }
                ui.text("Text Colour", ix + 294.0, cy + 14.0, 11.5, C_DIM);
                let tc_r = Rect::new(ix + 368.0, cy + 2.0, 20.0, 18.0);
                let tc = self.exp_ui.bmp_opts.cap_text_color;
                draw_rectangle(tc_r.x, tc_r.y, tc_r.w, tc_r.h, Color::from_rgba(tc[0], tc[1], tc[2], 255));
                draw_rectangle_lines(tc_r.x, tc_r.y, tc_r.w, tc_r.h, 1.0, C_TEXT);
                if ui.clicked(hid("eb_tc_btn"), tc_r) {
                    self.exp_ui.bmp_col_menu = Some(0);
                }
                cy += 24.0;
                ui.checkbox("eb_usebg", Rect::new(ix + 290.0, cy, 82.0, 18.0), "Bg Colour", &mut self.exp_ui.bmp_opts.cap_use_bg);
                let bg_r = Rect::new(ix + 378.0, cy, 20.0, 18.0);
                let bc = self.exp_ui.bmp_opts.cap_bg_color;
                draw_rectangle(bg_r.x, bg_r.y, bg_r.w, bg_r.h, Color::from_rgba(bc[0], bc[1], bc[2], 255));
                draw_rectangle_lines(bg_r.x, bg_r.y, bg_r.w, bg_r.h, 1.0, C_TEXT);
                if ui.clicked(hid("eb_bg_btn"), bg_r) {
                    self.exp_ui.bmp_col_menu = Some(1);
                }
            }
        }

        // Bottom bar
        let bot_y = win.y + win.h - 32.0;
        ui.checkbox("eb_openafter", Rect::new(ix, bot_y + 2.0, 200.0, 20.0), "Open folder after export", &mut self.exp_ui.bmp_opts.open_after);
        if ui.button("eb_export", Rect::new(win.x + win.w - 170.0, bot_y, 74.0, 24.0), "Export", true) {
            let p = self.proj.clone();
            let sel_p = self.sel;
            let opts = self.exp_ui.bmp_opts.clone();
            let allow_open = self.mode == crate::app::RunMode::Normal;
            let prog = crate::export::spawn(move |pr| export_bitmap(&p, sel_p, &opts, pr, allow_open));
            self.start_job("Exporting Bitmaps", prog);
            self.exp_ui.bmp_open = false;
        }
        if ui.button("eb_close", Rect::new(win.x + win.w - 88.0, bot_y, 74.0, 24.0), "Close", false)
            || (self.exp_ui.picker_for == 0 && self.exp_ui.bmp_col_menu.is_none() && ui.inp.key(KeyCode::Escape))
        {
            self.exp_ui.bmp_open = false;
        }

        if let Some(dd) = self.exp_ui.bmp_dd {
            let mut close = false;
            match dd {
                1 => {
                    let items: Vec<String> = BitmapFormat::ALL.iter().map(|x| x.label().into()).collect();
                    let cur = BitmapFormat::ALL.iter().position(|x| *x == self.exp_ui.bmp_opts.fmt).unwrap_or(0);
                    if let Some(p) = dd_popup(ui, "eb_fmt_opt", fmt_r, &items, cur) {
                        self.exp_ui.bmp_opts.fmt = BitmapFormat::ALL[p];
                        close = true;
                    }
                }
                2 => {
                    let items: Vec<String> = BitmapRes::ALL.iter().map(|x| x.label(self.proj.width, self.proj.height)).collect();
                    let cur = BitmapRes::ALL.iter().position(|x| *x == self.exp_ui.bmp_opts.res).unwrap_or(0);
                    if let Some(p) = dd_popup(ui, "eb_res_opt", res_r, &items, cur) {
                        self.exp_ui.bmp_opts.res = BitmapRes::ALL[p];
                        close = true;
                    }
                }
                3 => {
                    let items: Vec<String> = ColourSpace::ALL.iter().map(|x| x.label().into()).collect();
                    let cur = ColourSpace::ALL.iter().position(|x| *x == self.exp_ui.bmp_opts.colour_space).unwrap_or(0);
                    if let Some(p) = dd_popup(ui, "eb_cs_opt", cs_r, &items, cur) {
                        self.exp_ui.bmp_opts.colour_space = ColourSpace::ALL[p];
                        close = true;
                    }
                }
                4 => {
                    let items: Vec<String> = CaptionSource::ALL.iter().map(|x| x.label().into()).collect();
                    let cur = CaptionSource::ALL.iter().position(|x| *x == self.exp_ui.bmp_opts.cap_source).unwrap_or(0);
                    if let Some(p) = dd_popup(ui, "eb_csrc_opt", dd_cap_src, &items, cur) {
                        self.exp_ui.bmp_opts.cap_source = CaptionSource::ALL[p];
                        close = true;
                    }
                }
                5 => {
                    let fonts = ["Arial", "Calibri", "Segoe UI", "Verdana"];
                    let items: Vec<String> = fonts.iter().map(|s| (*s).into()).collect();
                    let cur = fonts.iter().position(|f| *f == self.exp_ui.bmp_opts.cap_font).unwrap_or(0);
                    if let Some(p) = dd_popup(ui, "eb_cfnt_opt", dd_cap_font, &items, cur) {
                        self.exp_ui.bmp_opts.cap_font = fonts[p].into();
                        close = true;
                    }
                }
                6 => {
                    let items: Vec<String> = CaptionPos::ALL.iter().map(|x| x.label().into()).collect();
                    let cur = CaptionPos::ALL.iter().position(|x| *x == self.exp_ui.bmp_opts.cap_pos).unwrap_or(4);
                    if let Some(p) = dd_popup(ui, "eb_cpos_opt", dd_cap_pos, &items, cur) {
                        self.exp_ui.bmp_opts.cap_pos = CaptionPos::ALL[p];
                        close = true;
                    }
                }
                _ => {}
            }
            if close || ui.inp.pressed[0] {
                self.exp_ui.bmp_dd = None;
            }
        }
        if let Some(wcol) = self.exp_ui.bmp_col_menu {
            let target = if wcol == 0 { &mut self.exp_ui.bmp_opts.cap_text_color } else { &mut self.exp_ui.bmp_opts.cap_bg_color };
            if color_presets_modal(ui, sw, sh, if wcol == 0 { "Caption Text Colour" } else { "Caption Background Colour" }, target) {
                self.exp_ui.bmp_col_menu = None;
            }
        }
    }

    // ---------------------------------------------------------------- Export Audio modal
    fn export_audio_modal(&mut self, ui: &mut Ui, sw: f32, sh: f32) {
        draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.0, 0.0, 0.0, 0.45));
        let win = Rect::new(((sw - 420.0) / 2.0).round(), ((sh - 470.0) / 2.0).round(), 420.0, 470.0);
        draw_rectangle(win.x, win.y, win.w, win.h, C_PANEL);
        draw_rectangle_lines(win.x, win.y, win.w, win.h, 1.0, C_ACCENT_HI);
        draw_rectangle(win.x, win.y, win.w, 26.0, C_HEADER);
        ui.text_bold("Export Audio", win.x + 12.0, win.y + 18.0, 13.0, WHITE);
        ui.drawn.insert("export_audio_dlg");

        let ix = win.x + 14.0;
        let iw = win.w - 28.0;
        let mut y = win.y + 36.0;
        framed_box(ui, Rect::new(ix, y, iw, 84.0), "Destination Path");
        ui.text_line("ea_dest", Rect::new(ix + 10.0, y + 18.0, iw - 54.0, 22.0), &mut self.exp_ui.aud_opts.dest_dir);
        if ui.button("ea_browse", Rect::new(ix + iw - 36.0, y + 18.0, 26.0, 22.0), "...", false) {
            if let Some(dir) = self.file_dialog().pick_folder() {
                self.exp_ui.aud_opts.dest_dir = dir.to_string_lossy().into_owned();
            }
        }
        ui.text("File Pattern", ix + 10.0, y + 52.0, 11.5, C_DIM);
        ui.text_line("ea_pat", Rect::new(ix + 10.0, y + 56.0, iw - 20.0, 20.0), &mut self.exp_ui.aud_opts.file_pattern);
        y += 92.0;

        framed_box(ui, Rect::new(ix, y, iw, 74.0), "Options");
        let tm_r = Rect::new(ix + 12.0, y + 18.0, iw - 24.0, 22.0);
        if dd_button(ui, "ea_tm", tm_r, self.exp_ui.aud_opts.track_mode.label(), true) {
            self.exp_ui.aud_dd = if self.exp_ui.aud_dd == Some(1) { None } else { Some(1) };
        }
        let bm_r = Rect::new(ix + 12.0, y + 44.0, iw - 24.0, 22.0);
        if dd_button(ui, "ea_bm", bm_r, self.exp_ui.aud_opts.break_mode.label(), true) {
            self.exp_ui.aud_dd = if self.exp_ui.aud_dd == Some(2) { None } else { Some(2) };
        }
        y += 82.0;

        framed_box(ui, Rect::new(ix, y, iw, 102.0), "Sound Settings");
        ui.text("Sample Rate:", ix + 14.0, y + 34.0, 12.0, C_DIM);
        let sr_r = Rect::new(ix + 126.0, y + 18.0, 100.0, 22.0);
        let sr_lbl = format!("{:.3}", self.exp_ui.aud_opts.sample_rate as f32 / 1000.0);
        if dd_button(ui, "ea_sr", sr_r, &sr_lbl, true) {
            self.exp_ui.aud_dd = if self.exp_ui.aud_dd == Some(3) { None } else { Some(3) };
        }
        ui.text("kHz", ix + 234.0, y + 34.0, 12.0, C_DIM);

        ui.text("Bit Depth:", ix + 14.0, y + 61.0, 12.0, C_DIM);
        if radio(ui, "ea_8b", Rect::new(ix + 126.0, y + 45.0, 64.0, 20.0), "8 bit", self.exp_ui.aud_opts.bits == 8, true) {
            self.exp_ui.aud_opts.bits = 8;
        }
        if radio(ui, "ea_16b", Rect::new(ix + 196.0, y + 45.0, 74.0, 20.0), "16 bit", self.exp_ui.aud_opts.bits == 16, true) {
            self.exp_ui.aud_opts.bits = 16;
        }

        ui.text("Channels:", ix + 14.0, y + 87.0, 12.0, C_DIM);
        if radio(ui, "ea_mono", Rect::new(ix + 126.0, y + 71.0, 68.0, 20.0), "Mono", !self.exp_ui.aud_opts.stereo, true) {
            self.exp_ui.aud_opts.stereo = false;
        }
        if radio(ui, "ea_stereo", Rect::new(ix + 196.0, y + 71.0, 78.0, 20.0), "Stereo", self.exp_ui.aud_opts.stereo, true) {
            self.exp_ui.aud_opts.stereo = true;
        }
        y += 110.0;

        framed_box(ui, Rect::new(ix, y, iw, 92.0), "Export Range");
        let mut rng = self.exp_ui.aud_opts.range;
        let picked = self.exp_ui.aud_opts.selected_scenes.clone();
        if draw_range_controls(ui, "ea_rng", Rect::new(ix + 12.0, y + 18.0, iw - 24.0, 68.0), &mut rng, &picked, 0, false, &self.proj) {
            self.open_scenes_picker_for(3, &picked);
        }
        self.exp_ui.aud_opts.range = rng;

        let bot_y = win.y + win.h - 34.0;
        ui.checkbox("ea_openafter", Rect::new(ix, bot_y + 2.0, 190.0, 20.0), "Open folder after export", &mut self.exp_ui.aud_opts.open_after);
        if ui.button("ea_export", Rect::new(win.x + win.w - 170.0, bot_y, 74.0, 24.0), "Export", true) {
            let p = self.proj.clone();
            let sel_p = self.sel;
            let opts = self.exp_ui.aud_opts.clone();
            let allow_open = self.mode == crate::app::RunMode::Normal;
            let prog = crate::export::spawn(move |pr| export_audio(&p, sel_p, &opts, pr, allow_open));
            self.start_job("Exporting Audio", prog);
            self.exp_ui.aud_open = false;
        }
        if ui.button("ea_close", Rect::new(win.x + win.w - 88.0, bot_y, 74.0, 24.0), "Close", false) || (self.exp_ui.picker_for == 0 && ui.inp.key(KeyCode::Escape)) {
            self.exp_ui.aud_open = false;
        }

        if let Some(dd) = self.exp_ui.aud_dd {
            let mut close = false;
            match dd {
                1 => {
                    let items: Vec<String> = AudioTrackMode::ALL.iter().map(|x| x.label().into()).collect();
                    let cur = AudioTrackMode::ALL.iter().position(|x| *x == self.exp_ui.aud_opts.track_mode).unwrap_or(1);
                    if let Some(p) = dd_popup(ui, "ea_tm_opt", tm_r, &items, cur) {
                        self.exp_ui.aud_opts.track_mode = AudioTrackMode::ALL[p];
                        close = true;
                    }
                }
                2 => {
                    let items: Vec<String> = AudioBreakMode::ALL.iter().map(|x| x.label().into()).collect();
                    let cur = AudioBreakMode::ALL.iter().position(|x| *x == self.exp_ui.aud_opts.break_mode).unwrap_or(0);
                    if let Some(p) = dd_popup(ui, "ea_bm_opt", bm_r, &items, cur) {
                        self.exp_ui.aud_opts.break_mode = AudioBreakMode::ALL[p];
                        close = true;
                    }
                }
                3 => {
                    let rates = [8000u32, 11025, 22050, 44100, 48000];
                    let items: Vec<String> = rates.iter().map(|r| format!("{:.3} kHz", *r as f32 / 1000.0)).collect();
                    let cur = rates.iter().position(|r| *r == self.exp_ui.aud_opts.sample_rate).unwrap_or(4);
                    if let Some(p) = dd_popup(ui, "ea_sr_opt", sr_r, &items, cur) {
                        self.exp_ui.aud_opts.sample_rate = rates[p];
                        close = true;
                    }
                }
                _ => {}
            }
            if close || ui.inp.pressed[0] {
                self.exp_ui.aud_dd = None;
            }
        }
    }

    // ---------------------------------------------------------------- Export Layout modal
    fn export_layout_modal(&mut self, ui: &mut Ui, sw: f32, sh: f32) {
        draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.0, 0.0, 0.0, 0.45));
        let (ww, wh) = (450.0f32, 570.0f32.min(sh - 16.0));
        let win = Rect::new(((sw - ww) / 2.0).round(), ((sh - wh) / 2.0).round(), ww, wh);
        draw_rectangle(win.x, win.y, win.w, win.h, C_PANEL);
        draw_rectangle_lines(win.x, win.y, win.w, win.h, 1.0, C_ACCENT_HI);
        draw_rectangle(win.x, win.y, win.w, 26.0, C_HEADER);
        ui.text_bold("Export Layout", win.x + 12.0, win.y + 18.0, 13.0, WHITE);
        ui.drawn.insert("export_layout_dlg");

        let ix = win.x + 14.0;
        let iw = win.w - 28.0;
        let mut y = win.y + 34.0;

        framed_box(ui, Rect::new(ix, y, iw, 84.0), "Destination Path");
        ui.text_line("el_dest", Rect::new(ix + 10.0, y + 18.0, iw - 54.0, 22.0), &mut self.exp_ui.lay_opts.dest_dir);
        if ui.button("el_browse", Rect::new(ix + iw - 36.0, y + 18.0, 26.0, 22.0), "...", false) {
            if let Some(dir) = self.file_dialog().pick_folder() {
                self.exp_ui.lay_opts.dest_dir = dir.to_string_lossy().into_owned();
            }
        }
        ui.text("File Pattern", ix + 10.0, y + 52.0, 11.5, C_DIM);
        ui.text_line("el_pat", Rect::new(ix + 10.0, y + 56.0, iw - 20.0, 20.0), &mut self.exp_ui.lay_opts.file_pattern);
        y += 90.0;

        let psd_extra = if self.exp_ui.lay_opts.fmt == BitmapFormat::Psd { 22.0 } else { 0.0 };
        let opt_h = 286.0 + psd_extra;
        framed_box(ui, Rect::new(ix, y, iw, opt_h), "Options");
        let lx = ix + 12.0;
        let cx = ix + 148.0;
        let cw = iw - 160.0;
        let mut py = y + 18.0;

        ui.text("File Format:", lx, py + 15.0, 12.0, C_DIM);
        let fmt_r = Rect::new(cx, py, cw, 22.0);
        if dd_button(ui, "el_fmt", fmt_r, self.exp_ui.lay_opts.fmt.label(), true) {
            self.exp_ui.lay_dd = if self.exp_ui.lay_dd == Some(1) { None } else { Some(1) };
        }
        py += 26.0;
        if self.exp_ui.lay_opts.fmt == BitmapFormat::Psd {
            ui.checkbox("el_tbg", Rect::new(cx, py, cw, 20.0), "Transparent Background", &mut self.exp_ui.lay_opts.transparent_bg);
            py += 22.0;
        }
        ui.text("Base Image Size:", lx, py + 15.0, 12.0, C_DIM);
        let bs_r = Rect::new(cx, py, cw, 22.0);
        if dd_button(ui, "el_bs", bs_r, &self.exp_ui.lay_opts.base_size.label(self.proj.width, self.proj.height), true) {
            self.exp_ui.lay_dd = if self.exp_ui.lay_dd == Some(2) { None } else { Some(2) };
        }
        py += 26.0;
        ui.text("Colour Space:", lx, py + 15.0, 12.0, C_DIM);
        let cs_r = Rect::new(cx, py, cw, 22.0);
        if dd_button(ui, "el_cs", cs_r, self.exp_ui.lay_opts.colour_space.label(), true) {
            self.exp_ui.lay_dd = if self.exp_ui.lay_dd == Some(3) { None } else { Some(3) };
        }
        py += 28.0;

        ui.checkbox("el_exp", Rect::new(lx, py, 160.0, 20.0), "Expand Render Area:", &mut self.exp_ui.lay_opts.expand_render_area);
        let exp_on = self.exp_ui.lay_opts.expand_render_area;
        stepper_u32(ui, "el_exp_pct", Rect::new(lx + 166.0, py, 86.0, 20.0), &mut self.exp_ui.lay_opts.expand_pct, 0, 100, 5, exp_on);
        ui.text("%", lx + 258.0, py + 14.0, 12.0, C_DIM);
        py += 24.0;
        ui.checkbox("el_scale", Rect::new(lx, py, iw - 24.0, 20.0), "Scale Image Up to Smallest Camera Frame", &mut self.exp_ui.lay_opts.scale_to_smallest_cam);
        py += 22.0;
        ui.checkbox("el_lim", Rect::new(lx + 18.0, py, 145.0, 20.0), "Limit Image Size:", &mut self.exp_ui.lay_opts.limit_image_size);
        let lim_on = self.exp_ui.lay_opts.limit_image_size;
        stepper_u32(ui, "el_lim_px", Rect::new(lx + 166.0, py, 86.0, 20.0), &mut self.exp_ui.lay_opts.limit_px, 512, 4096, 256, lim_on);
        ui.text("px", lx + 258.0, py + 14.0, 12.0, C_DIM);
        py += 24.0;
        ui.checkbox("el_oneper", Rect::new(lx, py, iw - 24.0, 20.0), "Export One Image Per Layer", &mut self.exp_ui.lay_opts.one_image_per_layer);
        py += 22.0;
        if self.exp_ui.lay_opts.one_image_per_layer {
            ui.checkbox("el_lcam", Rect::new(lx + 18.0, py, iw - 42.0, 20.0), "Apply Layer Motion to Camera", &mut self.exp_ui.lay_opts.apply_layer_motion_to_camera);
        } else {
            ui.text("Apply Layer Motion to Camera", lx + 40.0, py + 14.0, 12.0, C_DISABLED);
        }
        py += 24.0;
        ui.checkbox("el_pcf", Rect::new(lx, py, iw - 24.0, 20.0), "Print Camera Frames", &mut self.exp_ui.lay_opts.print_camera_frames);
        py += 22.0;
        ui.checkbox("el_eachk", Rect::new(lx + 18.0, py, iw - 42.0, 20.0), "Print a Frame for Each Camera Keyframe", &mut self.exp_ui.lay_opts.print_each_keyframe);
        py += 22.0;
        ui.checkbox("el_clbl", Rect::new(lx + 18.0, py, iw - 42.0, 20.0), "Print Camera Labels", &mut self.exp_ui.lay_opts.print_camera_labels);
        y += opt_h + 8.0;

        framed_box(ui, Rect::new(ix, y, iw, 92.0), "Export Range");
        let mut rng = self.exp_ui.lay_opts.range;
        let picked = self.exp_ui.lay_opts.selected_scenes.clone();
        if draw_range_controls(ui, "el_rng", Rect::new(ix + 12.0, y + 18.0, iw - 24.0, 68.0), &mut rng, &picked, 0, false, &self.proj) {
            self.open_scenes_picker_for(4, &picked);
        }
        self.exp_ui.lay_opts.range = rng;

        let bot_y = win.y + win.h - 32.0;
        ui.checkbox("el_openafter", Rect::new(ix, bot_y + 2.0, 190.0, 20.0), "Open folder after export", &mut self.exp_ui.lay_opts.open_after);
        if ui.button("el_export", Rect::new(win.x + win.w - 170.0, bot_y, 74.0, 24.0), "Export", true) {
            let p = self.proj.clone();
            let sel_p = self.sel;
            let opts = self.exp_ui.lay_opts.clone();
            let allow_open = self.mode == crate::app::RunMode::Normal;
            let prog = crate::export::spawn(move |pr| export_layout(&p, sel_p, &opts, pr, allow_open));
            self.start_job("Exporting Layout", prog);
            self.exp_ui.lay_open = false;
        }
        if ui.button("el_close", Rect::new(win.x + win.w - 88.0, bot_y, 74.0, 24.0), "Close", false) || (self.exp_ui.picker_for == 0 && ui.inp.key(KeyCode::Escape)) {
            self.exp_ui.lay_open = false;
        }

        if let Some(dd) = self.exp_ui.lay_dd {
            let mut close = false;
            match dd {
                1 => {
                    let items: Vec<String> = BitmapFormat::ALL.iter().map(|x| x.label().into()).collect();
                    let cur = BitmapFormat::ALL.iter().position(|x| *x == self.exp_ui.lay_opts.fmt).unwrap_or(1);
                    if let Some(p) = dd_popup(ui, "el_fmt_opt", fmt_r, &items, cur) {
                        self.exp_ui.lay_opts.fmt = BitmapFormat::ALL[p];
                        close = true;
                    }
                }
                2 => {
                    let items: Vec<String> = LayoutBaseSize::ALL.iter().map(|x| x.label(self.proj.width, self.proj.height)).collect();
                    let cur = LayoutBaseSize::ALL.iter().position(|x| *x == self.exp_ui.lay_opts.base_size).unwrap_or(0);
                    if let Some(p) = dd_popup(ui, "el_bs_opt", bs_r, &items, cur) {
                        self.exp_ui.lay_opts.base_size = LayoutBaseSize::ALL[p];
                        close = true;
                    }
                }
                3 => {
                    let items: Vec<String> = ColourSpace::ALL.iter().map(|x| x.label().into()).collect();
                    let cur = ColourSpace::ALL.iter().position(|x| *x == self.exp_ui.lay_opts.colour_space).unwrap_or(0);
                    if let Some(p) = dd_popup(ui, "el_cs_opt", cs_r, &items, cur) {
                        self.exp_ui.lay_opts.colour_space = ColourSpace::ALL[p];
                        close = true;
                    }
                }
                _ => {}
            }
            if close || ui.inp.pressed[0] {
                self.exp_ui.lay_dd = None;
            }
        }
    }
}
