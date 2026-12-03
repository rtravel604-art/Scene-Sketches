//! Review exports: a PDF storyboard and an MP4 animatic.
//! MP4 uses FFmpeg (H.264 + AAC) when it is installed; otherwise a built-in
//! H.264 writer makes a silent MP4 and puts the mixed sound next to it as WAV.

use crate::audio;
use crate::model::{Project, timecode};
use crate::raster;
use std::io::{Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Default)]
pub struct Progress {
    pub done: AtomicU32,
    pub total: AtomicU32,
    pub finished: AtomicBool,
    pub result: Mutex<Option<Result<String, String>>>,
}

impl Progress {
    pub fn fraction(&self) -> f32 {
        let t = self.total.load(Ordering::Relaxed).max(1);
        self.done.load(Ordering::Relaxed) as f32 / t as f32
    }
    pub fn finish(&self, r: Result<String, String>) {
        *self.result.lock().unwrap() = Some(r);
        self.finished.store(true, Ordering::SeqCst);
    }
}

pub fn spawn<F>(f: F) -> Arc<Progress>
where
    F: FnOnce(&Progress) -> Result<String, String> + Send + 'static,
{
    let p = Arc::new(Progress::default());
    let p2 = p.clone();
    std::thread::spawn(move || {
        let r = f(&p2);
        p2.finish(r);
    });
    p
}

// ================================================================ PDF

const HELV: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556, 556, 556, 556, 556, 556, 556, 556, 278, 278, 584, 584, 584,
    556, 1015, 667, 667, 722, 722, 667, 611, 778, 722, 278, 500, 667, 556, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 278, 278,
    278, 469, 556, 333, 556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500, 222, 833, 556, 556, 556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500,
    334, 260, 334, 584,
];

fn char_w(c: char, size: f32, bold: bool) -> f32 {
    let base = if (' '..='~').contains(&c) { HELV[c as usize - 32] as f32 } else { 556.0 };
    base * size / 1000.0 * if bold { 1.06 } else { 1.0 }
}
fn text_w(s: &str, size: f32, bold: bool) -> f32 {
    s.chars().map(|c| char_w(c, size, bold)).sum()
}

fn wrap(text: &str, width: f32, size: f32) -> Vec<String> {
    let mut lines = vec![];
    for para in text.split('\n') {
        let mut line = String::new();
        for word in para.split(' ') {
            let cand = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
            if text_w(&cand, size, false) <= width || line.is_empty() {
                // very long word: hard-break it
                if text_w(&cand, size, false) > width && line.is_empty() {
                    let mut chunk = String::new();
                    for ch in word.chars() {
                        if text_w(&format!("{chunk}{ch}"), size, false) > width && !chunk.is_empty() {
                            lines.push(std::mem::take(&mut chunk));
                        }
                        chunk.push(ch);
                    }
                    line = chunk;
                } else {
                    line = cand;
                }
            } else {
                lines.push(std::mem::take(&mut line));
                line = word.to_string();
            }
        }
        lines.push(line);
    }
    while lines.last().map(|l| l.is_empty()).unwrap_or(false) {
        lines.pop();
    }
    lines
}

fn pdf_str(s: &str) -> String {
    let mut o = String::from("(");
    for c in s.chars() {
        match c {
            '(' | ')' | '\\' => {
                o.push('\\');
                o.push(c);
            }
            ' '..='~' => o.push(c),
            '\u{2018}' => o.push_str("\\221"),
            '\u{2019}' => o.push_str("\\222"),
            '\u{201C}' => o.push_str("\\223"),
            '\u{201D}' => o.push_str("\\224"),
            '\u{2013}' => o.push_str("\\226"),
            '\u{2014}' => o.push_str("\\227"),
            '\u{2026}' => o.push_str("\\205"),
            '\u{20AC}' => o.push_str("\\200"),
            c if (c as u32) >= 0xA0 && (c as u32) <= 0xFF => o.push_str(&format!("\\{:03o}", c as u32)),
            '\t' => o.push(' '),
            _ => o.push('?'),
        }
    }
    o.push(')');
    o
}

struct Pdf {
    objs: Vec<Vec<u8>>,
}

impl Pdf {
    fn reserve(&mut self) -> usize {
        self.objs.push(vec![]);
        self.objs.len()
    }
    fn set(&mut self, id: usize, body: Vec<u8>) {
        self.objs[id - 1] = body;
    }
    fn add(&mut self, body: Vec<u8>) -> usize {
        self.objs.push(body);
        self.objs.len()
    }
    fn stream(dict: &str, data: &[u8]) -> Vec<u8> {
        let mut v = format!("<<{dict}/Length {}>>\nstream\n", data.len()).into_bytes();
        v.extend_from_slice(data);
        v.extend_from_slice(b"\nendstream");
        v
    }
    fn finish(&self) -> Vec<u8> {
        let mut out = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
        let mut offs = vec![];
        for (i, o) in self.objs.iter().enumerate() {
            offs.push(out.len());
            out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
            out.extend_from_slice(o);
            out.extend_from_slice(b"\nendobj\n");
        }
        let xref = out.len();
        out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", self.objs.len() + 1).as_bytes());
        for o in offs {
            out.extend_from_slice(format!("{:010} 00000 n \n", o).as_bytes());
        }
        out.extend_from_slice(format!("trailer\n<</Size {}/Root 1 0 R/Info {} 0 R>>\nstartxref\n{}\n%%EOF\n", self.objs.len() + 1, self.objs.len(), xref).as_bytes());
        out
    }
}

/// PDF layout choices (set in the PDF View workspace).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PdfOptions {
    /// panels per page: 2, 3 or 4
    pub per_page: usize,
    /// print Dialogue, Action, Slugging, Notes
    pub fields: [bool; 4],
}

impl Default for PdfOptions {
    fn default() -> Self {
        PdfOptions { per_page: 3, fields: [true; 4] }
    }
}

/// Image size (points) for a row of the given height.
pub fn pdf_image_size(p: &Project, per_page: usize, row_h: f32) -> (f32, f32) {
    let max_w = if per_page <= 2 { 330.0 } else { 240.0 };
    let h = (max_w * p.height as f32 / p.width as f32).min(row_h - 28.0).max(20.0);
    (h * p.width as f32 / p.height as f32, h)
}

pub fn export_pdf(p: &Project, path: &Path, prog: &Progress) -> Result<String, String> {
    export_pdf_with(p, path, prog, &PdfOptions::default())
}

pub fn export_pdf_with(p: &Project, path: &Path, prog: &Progress, opts: &PdfOptions) -> Result<String, String> {
    let refs = p.refs();
    prog.total.store(refs.len() as u32, Ordering::Relaxed);
    let (pw, ph) = (792.0f32, 612.0f32);
    let margin = 36.0;
    let per_page = opts.per_page.clamp(1, 6);
    let pages = refs.len().div_ceil(per_page);
    let mut pdf = Pdf { objs: vec![] };
    let catalog = pdf.reserve();
    let pages_id = pdf.reserve();
    let f1 = pdf.add(b"<</Type/Font/Subtype/Type1/BaseFont/Helvetica/Encoding/WinAnsiEncoding>>".to_vec());
    let f2 = pdf.add(b"<</Type/Font/Subtype/Type1/BaseFont/Helvetica-Bold/Encoding/WinAnsiEncoding>>".to_vec());
    pdf.set(catalog, format!("<</Type/Catalog/Pages {pages_id} 0 R>>").into_bytes());

    // image size inside the PDF (points) and in pixels
    let row_h0 = (ph - margin - 40.0 - (margin + 14.0)) / per_page as f32;
    let (img_w_pt, img_h_pt) = pdf_image_size(p, per_page, row_h0);
    let tw = 640u32;
    let th = (640 * p.height / p.width).max(1);

    let total_frames = p.total_frames();
    let mut kids = vec![];
    for page in 0..pages {
        let mut content = String::new();
        let mut xobjs = String::new();
        // header
        let top = ph - margin;
        content += &format!("BT /F2 14 Tf {} {} Td {} Tj ET\n", margin, top - 12.0, pdf_str(&p.name));
        let right = format!("Page {} of {}", page + 1, pages);
        content += &format!("BT /F1 9 Tf {} {} Td {} Tj ET\n", pw - margin - text_w(&right, 9.0, false), top - 10.0, pdf_str(&right));
        let sub = format!("{} panels  |  {} scenes  |  {} at {} fps", refs.len(), p.scene_count(), timecode(total_frames, p.fps), p.fps);
        content += &format!("BT /F1 8 Tf {} {} Td {} Tj ET\n", margin, top - 26.0, pdf_str(&sub));
        content += &format!("0.6 G 0.8 w {} {} m {} {} l S\n", margin, top - 32.0, pw - margin, top - 32.0);
        let area_top = top - 40.0;
        let area_bottom = margin + 14.0;
        let row_h = (area_top - area_bottom) / per_page as f32;
        for slot in 0..per_page {
            let idx = page * per_page + slot;
            if idx >= refs.len() {
                break;
            }
            let r = refs[idx];
            let panel = p.panel_at(r);
            let scene = &p.sequences[r.seq].scenes[r.scene];
            let seq = &p.sequences[r.seq];
            let rt = area_top - slot as f32 * row_h;
            // image
            let comp = raster::composite(panel, p.width, p.height, Some([255, 255, 255]));
            let small = raster::downscale(&comp, p.width, p.height, tw, th);
            let rgb: Vec<u8> = small.chunks_exact(4).flat_map(|c| [c[0], c[1], c[2]]).collect();
            let z = miniz_oxide::deflate::compress_to_vec_zlib(&rgb, 6);
            let im = pdf.add(Pdf::stream(&format!("/Type/XObject/Subtype/Image/Width {tw}/Height {th}/ColorSpace/DeviceRGB/BitsPerComponent 8/Filter/FlateDecode"), &z));
            let name = format!("Im{}", slot + 1);
            xobjs += &format!("/{name} {im} 0 R");
            let iy = rt - 18.0 - img_h_pt;
            let label = format!(
                "{}Scene {}   Panel {} of {}   {}",
                if seq.act.is_empty() { String::new() } else { format!("{}  /  ", seq.act) },
                scene.name,
                r.panel + 1,
                scene.panels.len(),
                timecode(panel.duration, p.fps)
            );
            content += &format!("BT /F2 9 Tf {} {} Td {} Tj ET\n", margin, rt - 11.0, pdf_str(&label));
            content += &format!("q {} 0 0 {} {} {} cm /{} Do Q\n", img_w_pt, img_h_pt, margin, iy, name);
            content += &format!("0 G 0.7 w {} {} {} {} re S\n", margin, iy, img_w_pt, img_h_pt);
            // captions in two columns
            let x0 = margin + img_w_pt + 18.0;
            let col_w = (pw - margin - x0 - 14.0) / 2.0;
            let f = |i: usize, t: &String| -> String { if opts.fields[i] { t.clone() } else { String::new() } };
            let (d, a, sl, n) = (f(0, &panel.dialogue), f(1, &panel.action), f(2, &panel.slugging), f(3, &panel.notes));
            let columns = [[("DIALOGUE", &d), ("ACTION", &a)], [("SLUGGING", &sl), ("NOTES", &n)]];
            for (ci, col) in columns.iter().enumerate() {
                let cx = x0 + ci as f32 * (col_w + 14.0);
                let mut y = rt - 11.0;
                let bottom = rt - row_h + 10.0;
                for (title, text) in col.iter() {
                    if text.trim().is_empty() {
                        continue;
                    }
                    if y < bottom + 12.0 {
                        break;
                    }
                    content += &format!("0.35 g BT /F2 7.5 Tf {} {} Td {} Tj ET 0 g\n", cx, y, pdf_str(title));
                    y -= 11.0;
                    for line in wrap(text, col_w, 9.0) {
                        if y < bottom {
                            break;
                        }
                        content += &format!("BT /F1 9 Tf {} {} Td {} Tj ET\n", cx, y, pdf_str(&line));
                        y -= 11.0;
                    }
                    y -= 5.0;
                }
            }
            if slot + 1 < per_page && idx + 1 < refs.len() {
                let ly = rt - row_h + 3.0;
                content += &format!("0.8 G 0.5 w {} {} m {} {} l S\n", margin, ly, pw - margin, ly);
            }
            prog.done.fetch_add(1, Ordering::Relaxed);
        }
        let foot = "Made with Scene Sketches";
        content += &format!("0.5 g BT /F1 7 Tf {} {} Td {} Tj ET 0 g\n", margin, margin - 4.0, pdf_str(foot));
        let cz = miniz_oxide::deflate::compress_to_vec_zlib(content.as_bytes(), 6);
        let cid = pdf.add(Pdf::stream("/Filter/FlateDecode", &cz));
        let pid = pdf.add(
            format!(
                "<</Type/Page/Parent {pages_id} 0 R/MediaBox[0 0 {pw} {ph}]/Resources<</Font<</F1 {f1} 0 R/F2 {f2} 0 R>>/XObject<<{xobjs}>>>>/Contents {cid} 0 R>>"
            )
            .into_bytes(),
        );
        kids.push(pid);
    }
    let kid_s: Vec<String> = kids.iter().map(|k| format!("{k} 0 R")).collect();
    pdf.set(pages_id, format!("<</Type/Pages/Kids[{}]/Count {}>>", kid_s.join(" "), kids.len()).into_bytes());
    pdf.add(format!("<</Title {}/Producer (Scene Sketches)>>", pdf_str(&p.name)).into_bytes());
    std::fs::write(path, pdf.finish()).map_err(|e| format!("Can't write the PDF: {e}"))?;
    Ok(format!("PDF saved: {} ({} pages)", path.display(), pages))
}

// ================================================================ MP4

fn panel_frames(p: &Project) -> Vec<(Vec<u8>, crate::model::Panel)> {
    p.panels().iter().map(|pn| (raster::composite(pn, p.width, p.height, Some([255, 255, 255])), (*pn).clone())).collect()
}

/// What the camera sees: the panel picture moved, zoomed and rotated to fill the frame.
pub fn camera_frame(comp: &[u8], w: u32, h: u32, cam: &crate::model::CameraKey) -> Vec<u8> {
    if cam.is_home(w, h) {
        return comp.to_vec();
    }
    let mut out = vec![0u8; comp.len()];
    for px in out.chunks_exact_mut(4) {
        px.copy_from_slice(&[255, 255, 255, 255]);
    }
    raster::draw_affine(&mut out, w, h, comp, w, h, &cam.to_output(w, h));
    out
}

pub fn export_mp4(p: &Project, path: &Path, prog: &Progress, allow_ffmpeg: bool) -> Result<String, String> {
    let total = p.total_frames();
    prog.total.store(total, Ordering::Relaxed);
    if allow_ffmpeg && audio::ffmpeg_available() {
        match export_mp4_ffmpeg(p, path, prog) {
            Ok(m) => return Ok(m),
            Err(e) => {
                eprintln!("FFmpeg export failed, using built-in writer: {e}");
                prog.done.store(0, Ordering::Relaxed);
            }
        }
    }
    export_mp4_builtin(p, path, prog)
}

fn export_mp4_ffmpeg(p: &Project, path: &Path, prog: &Progress) -> Result<String, String> {
    let secs = p.seconds(p.total_frames());
    let tmpdir = std::env::temp_dir();
    let wav = tmpdir.join(format!("scenesketches-mix-{}.wav", std::process::id()));
    let with_audio = audio::has_audio(p);
    if with_audio {
        std::fs::write(&wav, audio::encode_wav(&audio::mixdown(p, 0.0, secs))).map_err(|e| e.to_string())?;
    }
    let frames = panel_frames(p);
    let log = tmpdir.join(format!("scenesketches-ffmpeg-{}.log", std::process::id()));
    let mut last_err = String::new();
    for codec in [["-c:v", "libx264", "-preset", "veryfast", "-crf", "18"], ["-c:v", "h264_mf", "-b:v", "8M", "-preset", "veryfast"], ["-c:v", "mpeg4", "-q:v", "2", "-preset", "veryfast"]] {
        prog.done.store(0, Ordering::Relaxed);
        let mut cmd = Command::new("ffmpeg");
        cmd.args(["-y", "-v", "error", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s"])
            .arg(format!("{}x{}", p.width, p.height))
            .arg("-r")
            .arg(p.fps.to_string())
            .args(["-i", "-"]);
        if with_audio {
            cmd.arg("-i").arg(&wav);
        }
        let c: Vec<&str> = if codec[1] == "mpeg4" { codec[..4].to_vec() } else if codec[1] == "h264_mf" { codec[..4].to_vec() } else { codec.to_vec() };
        cmd.args(&c).args(["-pix_fmt", "yuv420p"]);
        if with_audio {
            cmd.args(["-c:a", "aac", "-b:a", "192k"]);
        }
        cmd.args(["-movflags", "+faststart", "-t"]).arg(format!("{:.3}", secs)).arg(path);
        let logf = std::fs::File::create(&log).map_err(|e| e.to_string())?;
        let mut child = audio::hidden(cmd.stdin(Stdio::piped()).stdout(Stdio::null()).stderr(logf)).spawn().map_err(|e| e.to_string())?;
        let mut ok = true;
        {
            let mut stdin = child.stdin.take().unwrap();
            'outer: for (rgba, pn) in &frames {
                let mut last: Option<(crate::model::CameraKey, Vec<u8>)> = None;
                for fi in 0..pn.duration {
                    let cam = pn.camera_at(fi as f32, p.width, p.height);
                    if last.as_ref().map(|(c, _)| !c.same_view(&cam)).unwrap_or(true) {
                        let img = camera_frame(rgba, p.width, p.height, &cam);
                        last = Some((cam, img.chunks_exact(4).flat_map(|c| [c[0], c[1], c[2]]).collect()));
                    }
                    let rgb = &last.as_ref().unwrap().1;
                    if stdin.write_all(rgb).is_err() {
                        ok = false;
                        break 'outer;
                    }
                    prog.done.fetch_add(1, Ordering::Relaxed);
                }
            }
        }
        let status = child.wait().map_err(|e| e.to_string())?;
        if ok && status.success() {
            let _ = std::fs::remove_file(&wav);
            let _ = std::fs::remove_file(&log);
            return Ok(format!(
                "MP4 saved: {} ({}, {}{})",
                path.display(),
                timecode(p.total_frames(), p.fps),
                if codec[1] == "mpeg4" { "MPEG-4 video" } else { "H.264 video" },
                if with_audio { " + AAC sound" } else { ", no sound" }
            ));
        }
        last_err = std::fs::read_to_string(&log).unwrap_or_default();
    }
    let _ = std::fs::remove_file(&wav);
    Err(last_err)
}

// ---------------------------------------------------------------- built-in H.264 (I_PCM + skip frames)

struct Bits {
    buf: Vec<u8>,
    acc: u32,
    n: u32,
}

impl Bits {
    fn new() -> Bits {
        Bits { buf: vec![], acc: 0, n: 0 }
    }
    fn u(&mut self, bits: u32, v: u32) {
        for i in (0..bits).rev() {
            self.acc = (self.acc << 1) | ((v >> i) & 1);
            self.n += 1;
            if self.n == 8 {
                self.buf.push(self.acc as u8);
                self.acc = 0;
                self.n = 0;
            }
        }
    }
    fn ue(&mut self, v: u32) {
        let x = v + 1;
        let len = 32 - x.leading_zeros();
        self.u(len - 1, 0);
        self.u(len, x);
    }
    fn se(&mut self, v: i32) {
        self.ue(if v > 0 { (2 * v - 1) as u32 } else { (-2 * v) as u32 });
    }
    fn align_zero(&mut self) {
        while self.n != 0 {
            self.u(1, 0);
        }
    }
    fn trailing(&mut self) {
        self.u(1, 1);
        self.align_zero();
    }
    fn raw(&mut self, b: &[u8]) {
        debug_assert!(self.n == 0);
        self.buf.extend_from_slice(b);
    }
}

fn nal(header: u8, rbsp: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(rbsp.len() + rbsp.len() / 64 + 1);
    out.push(header);
    let mut zeros = 0;
    for &b in rbsp {
        if zeros >= 2 && b <= 3 {
            out.push(3);
            zeros = 0;
        }
        out.push(b);
        zeros = if b == 0 { zeros + 1 } else { 0 };
    }
    out
}

struct H264 {
    w: u32,
    h: u32,
    mbw: u32,
    mbh: u32,
}

impl H264 {
    fn sps(&self) -> Vec<u8> {
        let mut b = Bits::new();
        b.u(8, 66); // baseline
        b.u(8, 0xC0); // constraint_set0/1
        b.u(8, 40); // level 4.0
        b.ue(0);
        b.ue(12); // log2_max_frame_num - 4 -> 16 bits
        b.ue(2); // pic_order_cnt_type
        b.ue(1); // max_num_ref_frames
        b.u(1, 0);
        b.ue(self.mbw - 1);
        b.ue(self.mbh - 1);
        b.u(1, 1); // frame_mbs_only
        b.u(1, 1); // direct_8x8_inference
        let cr = (self.mbw * 16 - self.w) / 2;
        let cb = (self.mbh * 16 - self.h) / 2;
        if cr > 0 || cb > 0 {
            b.u(1, 1);
            b.ue(0);
            b.ue(cr);
            b.ue(0);
            b.ue(cb);
        } else {
            b.u(1, 0);
        }
        b.u(1, 0); // no VUI
        b.trailing();
        nal(0x67, &b.buf)
    }
    fn pps(&self) -> Vec<u8> {
        let mut b = Bits::new();
        b.ue(0);
        b.ue(0);
        b.u(1, 0); // CAVLC
        b.u(1, 0);
        b.ue(0);
        b.ue(0);
        b.ue(0);
        b.u(1, 0);
        b.u(2, 0);
        b.se(0);
        b.se(0);
        b.se(0);
        b.u(1, 1); // deblocking control present
        b.u(1, 0);
        b.u(1, 0);
        b.trailing();
        nal(0x68, &b.buf)
    }
    /// Lossless intra frame from planar YUV 4:2:0 (padded to macroblocks).
    fn idr(&self, y: &[u8], u: &[u8], v: &[u8], idr_id: u32) -> Vec<u8> {
        let mut b = Bits::new();
        b.ue(0);
        b.ue(7); // I slice
        b.ue(0);
        b.u(16, 0); // frame_num
        b.ue(idr_id);
        b.u(1, 0);
        b.u(1, 0); // dec_ref_pic_marking
        b.se(0);
        b.ue(1); // deblocking off
        let yw = (self.mbw * 16) as usize;
        let cw = (self.mbw * 8) as usize;
        let mut mb = [0u8; 384];
        for my in 0..self.mbh as usize {
            for mx in 0..self.mbw as usize {
                b.ue(25); // I_PCM
                b.align_zero();
                for r in 0..16 {
                    let s = (my * 16 + r) * yw + mx * 16;
                    mb[r * 16..r * 16 + 16].copy_from_slice(&y[s..s + 16]);
                }
                for r in 0..8 {
                    let s = (my * 8 + r) * cw + mx * 8;
                    mb[256 + r * 8..256 + r * 8 + 8].copy_from_slice(&u[s..s + 8]);
                    mb[320 + r * 8..320 + r * 8 + 8].copy_from_slice(&v[s..s + 8]);
                }
                b.raw(&mb);
            }
        }
        b.trailing();
        nal(0x65, &b.buf)
    }
    /// A frame identical to the previous one (every macroblock skipped).
    fn repeat(&self, frame_num: u32) -> Vec<u8> {
        let mut b = Bits::new();
        b.ue(0);
        b.ue(5); // P slice
        b.ue(0);
        b.u(16, frame_num & 0xFFFF);
        b.u(1, 0); // num_ref_idx_override
        b.u(1, 0); // ref_pic_list_modification
        b.u(1, 0); // adaptive_ref_pic_marking
        b.se(0);
        b.ue(1);
        b.ue(self.mbw * self.mbh); // mb_skip_run
        b.trailing();
        nal(0x41, &b.buf)
    }
}

fn rgba_to_yuv(rgba: &[u8], w: u32, h: u32, mbw: u32, mbh: u32) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    let (pw, ph) = ((mbw * 16) as usize, (mbh * 16) as usize);
    let (w, h) = (w as usize, h as usize);
    let mut y = vec![0u8; pw * ph];
    let (kr, kb) = (0.2126f32, 0.0722f32);
    let kg = 1.0 - kr - kb;
    let px = |x: usize, yy: usize| -> (f32, f32, f32) {
        let i = (yy.min(h - 1) * w + x.min(w - 1)) * 4;
        (rgba[i] as f32, rgba[i + 1] as f32, rgba[i + 2] as f32)
    };
    for yy in 0..ph {
        for x in 0..pw {
            let (r, g, b) = px(x, yy);
            let l = kr * r + kg * g + kb * b;
            y[yy * pw + x] = (16.0 + l * 219.0 / 255.0).round().clamp(1.0, 254.0) as u8;
        }
    }
    let (cw, ch) = (pw / 2, ph / 2);
    let mut u = vec![0u8; cw * ch];
    let mut v = vec![0u8; cw * ch];
    for cy in 0..ch {
        for cx in 0..cw {
            let mut acc = (0.0, 0.0, 0.0);
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let (r, g, b) = px(cx * 2 + dx, cy * 2 + dy);
                acc.0 += r / 4.0;
                acc.1 += g / 4.0;
                acc.2 += b / 4.0;
            }
            let l = kr * acc.0 + kg * acc.1 + kb * acc.2;
            let cb = 128.0 + (acc.2 - l) / (2.0 * (1.0 - kb)) * 224.0 / 255.0;
            let cr = 128.0 + (acc.0 - l) / (2.0 * (1.0 - kr)) * 224.0 / 255.0;
            u[cy * cw + cx] = cb.round().clamp(1.0, 254.0) as u8;
            v[cy * cw + cx] = cr.round().clamp(1.0, 254.0) as u8;
        }
    }
    (y, u, v)
}

fn bx(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut v = ((body.len() + 8) as u32).to_be_bytes().to_vec();
    v.extend_from_slice(kind);
    v.extend_from_slice(body);
    v
}
fn fullbox(kind: &[u8; 4], version: u8, flags: u32, body: &[u8]) -> Vec<u8> {
    let mut b = vec![version, (flags >> 16) as u8, (flags >> 8) as u8, flags as u8];
    b.extend_from_slice(body);
    bx(kind, &b)
}
fn be32(v: u32) -> [u8; 4] {
    v.to_be_bytes()
}
const MATRIX: [u32; 9] = [0x10000, 0, 0, 0, 0x10000, 0, 0, 0, 0x4000_0000];

pub fn export_mp4_builtin(p: &Project, path: &Path, prog: &Progress) -> Result<String, String> {
    let (w, h) = (p.width & !1, p.height & !1);
    let enc = H264 { w, h, mbw: w.div_ceil(16), mbh: h.div_ceil(16) };
    let sps = enc.sps();
    let pps = enc.pps();
    let f = std::fs::File::create(path).map_err(|e| format!("Can't write the MP4: {e}"))?;
    let mut f = std::io::BufWriter::new(f);
    let ftyp = bx(b"ftyp", &[b"isom".as_slice(), &be32(512), b"isom", b"iso2", b"avc1", b"mp41"].concat());
    let werr = |e: std::io::Error| e.to_string();
    f.write_all(&ftyp).map_err(werr)?;
    let mdat_pos = ftyp.len() as u64;
    f.write_all(&[0, 0, 0, 1]).map_err(werr)?;
    f.write_all(b"mdat").map_err(werr)?;
    f.write_all(&0u64.to_be_bytes()).map_err(werr)?;
    let mut off = mdat_pos + 16;
    let mut sizes: Vec<u32> = vec![];
    let mut offsets: Vec<u64> = vec![];
    let mut sync: Vec<u32> = vec![];
    let mut idr_id = 0;
    let mut since_idr = 0u32;
    const GOP: u32 = 240;
    for pn in p.panels() {
        let comp = raster::composite(pn, p.width, p.height, Some([255, 255, 255]));
        let mut cur: Option<(crate::model::CameraKey, (Vec<u8>, Vec<u8>, Vec<u8>))> = None;
        let mut cache: [Option<Vec<u8>>; 2] = [None, None];
        for fi in 0..pn.duration {
            // a camera move makes a new picture; a still camera repeats the last one
            let cam = pn.camera_at(fi as f32, p.width, p.height);
            let changed = cur.as_ref().map(|(c, _)| !c.same_view(&cam)).unwrap_or(true);
            if changed {
                let img = camera_frame(&comp, p.width, p.height, &cam);
                cur = Some((cam, rgba_to_yuv(&img, w, h, enc.mbw, enc.mbh)));
                cache = [None, None];
            }
            let (y, u, v) = &cur.as_ref().unwrap().1;
            let nalu = if changed || since_idr >= GOP {
                since_idr = 0;
                sync.push(sizes.len() as u32 + 1);
                let par = (idr_id % 2) as usize;
                if cache[par].is_none() {
                    cache[par] = Some(enc.idr(y, u, v, par as u32));
                }
                idr_id += 1;
                cache[par].clone().unwrap()
            } else {
                enc.repeat(since_idr)
            };
            since_idr += 1;
            f.write_all(&(nalu.len() as u32).to_be_bytes()).map_err(werr)?;
            f.write_all(&nalu).map_err(werr)?;
            sizes.push(nalu.len() as u32 + 4);
            offsets.push(off);
            off += nalu.len() as u64 + 4;
            prog.done.fetch_add(1, Ordering::Relaxed);
        }
    }
    let mdat_size = off - mdat_pos;
    // moov
    let n = sizes.len() as u32;
    let timescale = p.fps * 1000;
    let delta = 1000u32;
    let dur_media = n * delta;
    let dur_ms = (n as u64 * 1000 / p.fps as u64) as u32;
    let mut mvhd = vec![];
    for v in [0, 0, 1000, dur_ms, 0x10000] {
        mvhd.extend_from_slice(&be32(v));
    }
    mvhd.extend_from_slice(&[1, 0]);
    mvhd.extend_from_slice(&[0; 10]);
    for m in MATRIX {
        mvhd.extend_from_slice(&be32(m));
    }
    mvhd.extend_from_slice(&[0; 24]);
    mvhd.extend_from_slice(&be32(2));
    let mvhd = fullbox(b"mvhd", 0, 0, &mvhd);

    let mut tkhd = vec![];
    for v in [0, 0, 1, 0, dur_ms, 0, 0] {
        tkhd.extend_from_slice(&be32(v));
    }
    tkhd.extend_from_slice(&[0; 8]);
    for m in MATRIX {
        tkhd.extend_from_slice(&be32(m));
    }
    tkhd.extend_from_slice(&be32(w << 16));
    tkhd.extend_from_slice(&be32(h << 16));
    let tkhd = fullbox(b"tkhd", 0, 3, &tkhd);

    let mut mdhd = vec![];
    for v in [0, 0, timescale, dur_media] {
        mdhd.extend_from_slice(&be32(v));
    }
    mdhd.extend_from_slice(&[0x55, 0xC4, 0, 0]);
    let mdhd = fullbox(b"mdhd", 0, 0, &mdhd);
    let hdlr = fullbox(b"hdlr", 0, 0, &[&be32(0)[..], b"vide", &[0; 12], b"VideoHandler\0"].concat());
    let vmhd = fullbox(b"vmhd", 0, 1, &[0; 8]);
    let dref = fullbox(b"dref", 0, 0, &[&be32(1)[..], &fullbox(b"url ", 0, 1, &[])].concat());
    let dinf = bx(b"dinf", &dref);

    let mut avcc = vec![1, 66, 0xC0, 40, 0xFF, 0xE1];
    avcc.extend_from_slice(&(sps.len() as u16).to_be_bytes());
    avcc.extend_from_slice(&sps);
    avcc.push(1);
    avcc.extend_from_slice(&(pps.len() as u16).to_be_bytes());
    avcc.extend_from_slice(&pps);
    let avcc = bx(b"avcC", &avcc);
    let mut avc1 = vec![0; 6];
    avc1.extend_from_slice(&[0, 1]);
    avc1.extend_from_slice(&[0; 16]);
    avc1.extend_from_slice(&(w as u16).to_be_bytes());
    avc1.extend_from_slice(&(h as u16).to_be_bytes());
    avc1.extend_from_slice(&be32(0x0048_0000));
    avc1.extend_from_slice(&be32(0x0048_0000));
    avc1.extend_from_slice(&be32(0));
    avc1.extend_from_slice(&[0, 1]);
    let mut cname = [0u8; 32];
    let label = b"SceneSketches";
    cname[0] = label.len() as u8;
    cname[1..1 + label.len()].copy_from_slice(label);
    avc1.extend_from_slice(&cname);
    avc1.extend_from_slice(&[0, 0x18, 0xFF, 0xFF]);
    avc1.extend_from_slice(&avcc);
    let avc1 = bx(b"avc1", &avc1);
    let stsd = fullbox(b"stsd", 0, 0, &[&be32(1)[..], &avc1].concat());
    let stts = fullbox(b"stts", 0, 0, &[be32(1), be32(n), be32(delta)].concat());
    let mut stss = be32(sync.len() as u32).to_vec();
    for s in &sync {
        stss.extend_from_slice(&be32(*s));
    }
    let stss = fullbox(b"stss", 0, 0, &stss);
    let stsc = fullbox(b"stsc", 0, 0, &[be32(1), be32(1), be32(1), be32(1)].concat());
    let mut stsz = vec![];
    stsz.extend_from_slice(&be32(0));
    stsz.extend_from_slice(&be32(n));
    for s in &sizes {
        stsz.extend_from_slice(&be32(*s));
    }
    let stsz = fullbox(b"stsz", 0, 0, &stsz);
    let mut co64 = be32(n).to_vec();
    for o in &offsets {
        co64.extend_from_slice(&o.to_be_bytes());
    }
    let co64 = fullbox(b"co64", 0, 0, &co64);
    let stbl = bx(b"stbl", &[stsd, stts, stss, stsc, stsz, co64].concat());
    let minf = bx(b"minf", &[vmhd, dinf, stbl].concat());
    let mdia = bx(b"mdia", &[mdhd, hdlr, minf].concat());
    let trak = bx(b"trak", &[tkhd, mdia].concat());
    let moov = bx(b"moov", &[mvhd, trak].concat());
    f.write_all(&moov).map_err(werr)?;
    let mut f = f.into_inner().map_err(|e| e.to_string())?;
    f.seek(SeekFrom::Start(mdat_pos + 8)).map_err(werr)?;
    f.write_all(&mdat_size.to_be_bytes()).map_err(werr)?;
    drop(f);

    let mut msg = format!("MP4 saved: {} ({}, built-in H.264 video)", path.display(), timecode(p.total_frames(), p.fps));
    if audio::has_audio(p) {
        let wav: PathBuf = path.with_extension("wav");
        std::fs::write(&wav, audio::encode_wav(&audio::mixdown(p, 0.0, p.seconds(p.total_frames())))).map_err(|e| e.to_string())?;
        msg += &format!(". Sound saved beside it as {} (install FFmpeg to get sound inside the MP4)", wav.file_name().unwrap().to_string_lossy());
    }
    Ok(msg)
}
