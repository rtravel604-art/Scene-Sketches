//! Review exports: a PDF storyboard and an MP4 animatic.
//! MP4 uses FFmpeg (H.264 + AAC) when it is installed; otherwise a built-in
//! H.264 writer makes a silent MP4 and puts the mixed sound next to it as WAV.

use crate::audio;
use crate::model::{Id, Project, Sequence, timecode};
use crate::movie_enc;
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
pub(crate) fn text_w(s: &str, size: f32, bold: bool) -> f32 {
    s.chars().map(|c| char_w(c, size, bold)).sum()
}

pub(crate) fn wrap(text: &str, width: f32, size: f32) -> Vec<String> {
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

pub(crate) fn pdf_str(s: &str) -> String {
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

pub(crate) struct Pdf {
    pub(crate) objs: Vec<Vec<u8>>,
}

impl Pdf {
    pub(crate) fn reserve(&mut self) -> usize {
        self.objs.push(vec![]);
        self.objs.len()
    }
    pub(crate) fn set(&mut self, id: usize, body: Vec<u8>) {
        self.objs[id - 1] = body;
    }
    pub(crate) fn add(&mut self, body: Vec<u8>) -> usize {
        self.objs.push(body);
        self.objs.len()
    }
    pub(crate) fn stream(dict: &str, data: &[u8]) -> Vec<u8> {
        let mut v = format!("<<{dict}/Length {}>>\nstream\n", data.len()).into_bytes();
        v.extend_from_slice(data);
        v.extend_from_slice(b"\nendstream");
        v
    }
    pub(crate) fn finish(&self) -> Vec<u8> {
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

/// Threads used to prepare pictures for export (Preferences > Advanced > Number of threads).
pub static EXPORT_THREADS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(2);

/// Every panel's picture, prepared on several threads.
#[allow(dead_code)]
fn panel_frames(p: &Project) -> Vec<(Vec<u8>, crate::model::Panel)> {
    let panels: Vec<crate::model::Panel> = p.panels().iter().map(|pn| (*pn).clone()).collect();
    let threads = EXPORT_THREADS.load(Ordering::Relaxed).clamp(1, 16);
    let chunk = panels.len().div_ceil(threads).max(1);
    let (w, h) = (p.width, p.height);
    let mut out: Vec<(Vec<u8>, crate::model::Panel)> = Vec::with_capacity(panels.len());
    std::thread::scope(|sc| {
        let handles: Vec<_> = panels
            .chunks(chunk)
            .map(|part| sc.spawn(move || part.iter().map(|pn| (raster::composite(pn, w, h, Some([255, 255, 255])), pn.clone())).collect::<Vec<_>>()))
            .collect();
        for hd in handles {
            out.extend(hd.join().unwrap_or_default());
        }
    });
    out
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
            // every frame of the animatic: camera moves, layer animation, transitions, video track
            let mut fr = crate::animatic::FrameRenderer::new(p);
            let mut last: Option<(u64, Vec<u8>)> = None;
            for gf in 0..p.total_frames() {
                let key = fr.key(gf);
                if last.as_ref().map(|(k, _)| *k != key).unwrap_or(true) {
                    let img = fr.frame(gf);
                    last = Some((key, img.chunks_exact(4).flat_map(|c| [c[0], c[1], c[2]]).collect()));
                }
                let rgb = &last.as_ref().unwrap().1;
                if stdin.write_all(rgb).is_err() {
                    ok = false;
                    break;
                }
                prog.done.fetch_add(1, Ordering::Relaxed);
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
    {
        // every frame of the animatic: camera moves, layer animation, transitions, video track
        let mut fr = crate::animatic::FrameRenderer::new(p);
        let mut cur: Option<(u64, (Vec<u8>, Vec<u8>, Vec<u8>))> = None;
        let mut cache: [Option<Vec<u8>>; 2] = [None, None];
        for gf in 0..p.total_frames() {
            // a new picture is coded when the frame looks different; a still frame repeats the last one
            let key = fr.key(gf);
            let changed = cur.as_ref().map(|(k, _)| *k != key).unwrap_or(true);
            if changed {
                let img = fr.frame(gf);
                cur = Some((key, rgba_to_yuv(&img, w, h, enc.mbw, enc.mbh)));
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

// ================================================================ Export to Movie (full dialog options)

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MovieFormat {
    QuickTimeMov,
    H264Mov,
    Wmv,
    H264Mp4,
    Flash,
    Jpeg,
    Tga,
    Png,
    Scripted,
}

impl MovieFormat {
    pub const ALL: [MovieFormat; 9] = [
        MovieFormat::QuickTimeMov,
        MovieFormat::Wmv,
        MovieFormat::H264Mov,
        MovieFormat::H264Mp4,
        MovieFormat::Flash,
        MovieFormat::Jpeg,
        MovieFormat::Tga,
        MovieFormat::Png,
        MovieFormat::Scripted,
    ];
    pub fn label(self) -> &'static str {
        match self {
            MovieFormat::QuickTimeMov => "QuickTime Movie (*.mov)",
            MovieFormat::Wmv => "Windows Media Video (*.wmv)",
            MovieFormat::H264Mov => "H.264/MPEG-4 (*.mov)",
            MovieFormat::H264Mp4 => "MP4 Video (*.mp4)",
            MovieFormat::Flash => "Flash (*.swf)",
            MovieFormat::Jpeg => "Jpeg (*.jpg)",
            MovieFormat::Tga => "Targa (*.tga)",
            MovieFormat::Png => "Portable Network Graphics (*.png)",
            MovieFormat::Scripted => "Scripted Movie",
        }
    }
    pub fn ext(self) -> &'static str {
        match self {
            MovieFormat::QuickTimeMov | MovieFormat::H264Mov => "mov",
            MovieFormat::Wmv => "wmv",
            MovieFormat::H264Mp4 => "mp4",
            MovieFormat::Flash => "swf",
            MovieFormat::Jpeg => "jpg",
            MovieFormat::Tga => "tga",
            MovieFormat::Png | MovieFormat::Scripted => "png",
        }
    }
    pub fn is_sequence(self) -> bool {
        matches!(self, MovieFormat::Jpeg | MovieFormat::Tga | MovieFormat::Png | MovieFormat::Scripted)
    }
    pub fn supports_alpha(self) -> bool {
        matches!(self, MovieFormat::QuickTimeMov | MovieFormat::Tga | MovieFormat::Png)
    }
    pub fn has_options(self) -> bool {
        !matches!(self, MovieFormat::H264Mov | MovieFormat::Jpeg | MovieFormat::Tga | MovieFormat::Png)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportRes {
    Full,
    Half,
    Quarter,
}

impl ExportRes {
    pub const ALL: [ExportRes; 3] = [ExportRes::Full, ExportRes::Half, ExportRes::Quarter];
    pub fn label(self, pw: u32, ph: u32) -> String {
        let (w, h) = self.dims(pw, ph);
        match self {
            ExportRes::Full => format!("Full Size ({w} x {h})"),
            ExportRes::Half => format!("Half Size ({w} x {h})"),
            ExportRes::Quarter => format!("Quarter Size ({w} x {h})"),
        }
    }
    pub fn dims(self, pw: u32, ph: u32) -> (u32, u32) {
        let div = match self {
            ExportRes::Full => 1,
            ExportRes::Half => 2,
            ExportRes::Quarter => 4,
        };
        (((pw / div).max(16)) & !1, ((ph / div).max(16)) & !1)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColourSpace {
    Project,
    Srgb,
    Rec709,
}

impl ColourSpace {
    pub const ALL: [ColourSpace; 3] = [ColourSpace::Project, ColourSpace::Srgb, ColourSpace::Rec709];
    pub fn label(self) -> &'static str {
        match self {
            ColourSpace::Project => "Project Working Colour Space",
            ColourSpace::Srgb => "sRGB",
            ColourSpace::Rec709 => "Rec. 709",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OneClip {
    PerProject,
    PerSequence,
    PerScene,
}

impl OneClip {
    pub const ALL: [OneClip; 3] = [OneClip::PerProject, OneClip::PerSequence, OneClip::PerScene];
    pub fn label(self) -> &'static str {
        match self {
            OneClip::PerProject => "per Project",
            OneClip::PerSequence => "per Sequence",
            OneClip::PerScene => "per Scene",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportRange {
    All,
    SelectedScenes,
    CurrentScene,
    CurrentPanel,
    TrackedPanels,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BurnUnits {
    TimeCode,
    Frames,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BurnRepeat {
    PerPanel,
    PerScene,
    PerSequence,
}

impl BurnRepeat {
    pub const ALL: [BurnRepeat; 3] = [BurnRepeat::PerPanel, BurnRepeat::PerScene, BurnRepeat::PerSequence];
    pub fn label(self) -> &'static str {
        match self {
            BurnRepeat::PerPanel => "per Panel",
            BurnRepeat::PerScene => "per Scene",
            BurnRepeat::PerSequence => "per Sequence",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaptionSource {
    None,
    Dialogue,
    ActionNotes,
    Slugging,
    Notes,
}

impl CaptionSource {
    pub const ALL: [CaptionSource; 5] = [CaptionSource::None, CaptionSource::Dialogue, CaptionSource::ActionNotes, CaptionSource::Slugging, CaptionSource::Notes];
    pub fn label(self) -> &'static str {
        match self {
            CaptionSource::None => "None",
            CaptionSource::Dialogue => "Dialog",
            CaptionSource::ActionNotes => "Action Notes",
            CaptionSource::Slugging => "Slugging",
            CaptionSource::Notes => "Notes",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaptionPos {
    TopLeft,
    TopCentre,
    TopRight,
    BottomLeft,
    BottomCentre,
    BottomRight,
}

impl CaptionPos {
    pub const ALL: [CaptionPos; 6] = [CaptionPos::TopLeft, CaptionPos::TopCentre, CaptionPos::TopRight, CaptionPos::BottomLeft, CaptionPos::BottomCentre, CaptionPos::BottomRight];
    pub fn label(self) -> &'static str {
        match self {
            CaptionPos::TopLeft => "Top Left",
            CaptionPos::TopCentre => "Top Centre",
            CaptionPos::TopRight => "Top Right",
            CaptionPos::BottomLeft => "Bottom Left",
            CaptionPos::BottomCentre => "Bottom Centre",
            CaptionPos::BottomRight => "Bottom Right",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QtCodec {
    H264,
    ProRes422,
    ProRes4444,
    Animation,
    Mpeg4,
}

impl QtCodec {
    pub const ALL: [QtCodec; 5] = [QtCodec::H264, QtCodec::ProRes422, QtCodec::ProRes4444, QtCodec::Animation, QtCodec::Mpeg4];
    pub fn label(self) -> &'static str {
        match self {
            QtCodec::H264 => "H.264",
            QtCodec::ProRes422 => "Apple ProRes 422",
            QtCodec::ProRes4444 => "Apple ProRes 4444 (Alpha)",
            QtCodec::Animation => "Animation (Alpha)",
            QtCodec::Mpeg4 => "MPEG-4",
        }
    }
    pub fn has_alpha(self) -> bool {
        matches!(self, QtCodec::ProRes4444 | QtCodec::Animation)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WmvAudioProfile {
    Hz22050Stereo,
    Hz22050Mono,
    Hz44100Stereo,
    Hz16000Stereo,
    Hz8000Mono,
}

impl WmvAudioProfile {
    pub const ALL: [WmvAudioProfile; 5] = [
        WmvAudioProfile::Hz22050Stereo,
        WmvAudioProfile::Hz22050Mono,
        WmvAudioProfile::Hz44100Stereo,
        WmvAudioProfile::Hz16000Stereo,
        WmvAudioProfile::Hz8000Mono,
    ];
    pub fn label(self) -> &'static str {
        match self {
            WmvAudioProfile::Hz22050Stereo => "22050 Hz 16 bits Stereo",
            WmvAudioProfile::Hz22050Mono => "22050 Hz 16 bits Mono",
            WmvAudioProfile::Hz44100Stereo => "44100 Hz 16 bits Stereo",
            WmvAudioProfile::Hz16000Stereo => "16000 Hz 16 bits Stereo",
            WmvAudioProfile::Hz8000Mono => "8000 Hz 16 bits Mono",
        }
    }
    pub fn rate_ch(self) -> (&'static str, &'static str) {
        match self {
            WmvAudioProfile::Hz22050Stereo => ("22050", "2"),
            WmvAudioProfile::Hz22050Mono => ("22050", "1"),
            WmvAudioProfile::Hz44100Stereo => ("44100", "2"),
            WmvAudioProfile::Hz16000Stereo => ("16000", "2"),
            WmvAudioProfile::Hz8000Mono => ("8000", "1"),
        }
    }
}

#[derive(Clone, Debug)]
pub struct MovieExportOpts {
    pub dest_dir: String,
    pub file_pattern: String,
    pub fmt: MovieFormat,
    pub transparent_bg: bool,
    pub res: ExportRes,
    pub colour_space: ColourSpace,
    pub one_clip: OneClip,
    pub include_trans: bool,
    pub range: ExportRange,
    pub selected_scenes: Vec<Id>,
    // Burn-In
    pub burn_tc: bool,
    pub burn_scene_panel: bool,
    pub burn_dur: bool,
    pub burn_units: BurnUnits,
    pub burn_repeat: BurnRepeat,
    // Camera Grids
    pub grid_title_safe: bool,
    pub grid_action_safe: bool,
    pub grid_43_safe: bool,
    pub grid_43_ref: bool,
    // Captions
    pub cap_source: CaptionSource,
    pub cap_font: String,
    pub cap_height_pct: u32,
    pub cap_pos: CaptionPos,
    pub cap_max_lines: u32,
    pub cap_text_color: [u8; 3],
    pub cap_use_bg: bool,
    pub cap_bg_color: [u8; 3],
    // Movie Options (WMV / Flash / QuickTime / Scripted)
    pub wmv_quality: u8,
    pub wmv_sound: bool,
    pub wmv_profile: WmvAudioProfile,
    pub swf_protect: bool,
    pub swf_compress: bool,
    pub swf_jpeg_quality: u8,
    pub qt_codec: QtCodec,
    pub qt_sound: bool,
    pub script_cmd: String,
    pub open_after: bool,
}

impl Default for MovieExportOpts {
    fn default() -> Self {
        let docs = std::env::var("USERPROFILE").map(|u| format!("{u}\\Documents")).unwrap_or_else(|_| ".".into());
        Self {
            dest_dir: docs,
            file_pattern: String::new(),
            fmt: if cfg!(windows) { MovieFormat::H264Mp4 } else { MovieFormat::QuickTimeMov },
            transparent_bg: false,
            res: ExportRes::Full,
            colour_space: ColourSpace::Project,
            one_clip: OneClip::PerProject,
            include_trans: true,
            range: ExportRange::All,
            selected_scenes: vec![],
            burn_tc: false,
            burn_scene_panel: false,
            burn_dur: false,
            burn_units: BurnUnits::TimeCode,
            burn_repeat: BurnRepeat::PerPanel,
            grid_title_safe: false,
            grid_action_safe: false,
            grid_43_safe: false,
            grid_43_ref: false,
            cap_source: CaptionSource::None,
            cap_font: "Arial".into(),
            cap_height_pct: 3,
            cap_pos: CaptionPos::BottomCentre,
            cap_max_lines: 2,
            cap_text_color: [255, 255, 255],
            cap_use_bg: true,
            cap_bg_color: [0, 0, 0],
            wmv_quality: 80,
            wmv_sound: true,
            wmv_profile: WmvAudioProfile::Hz22050Stereo,
            swf_protect: false,
            swf_compress: true,
            swf_jpeg_quality: 80,
            qt_codec: QtCodec::H264,
            qt_sound: true,
            script_cmd: String::new(),
            open_after: true,
        }
    }
}

struct ClipSlice {
    stem: String,
    sub: Project,
    /// per panel: (scene_name, panel_idx_in_scene, scene_panel_count, seq_id, global_start_frame)
    meta: Vec<(String, usize, usize, Id, u32)>,
}

fn build_clips(p: &Project, sel_panel: Id, opts: &MovieExportOpts) -> Vec<ClipSlice> {
    let cur_scene_id = p.scene_of(sel_panel).map(|s| s.id);
    let mut seq_groups: Vec<(String, Vec<(String, usize, usize, Id, u32, crate::model::Panel)>)> = vec![];
    let mut gf = 0u32;
    for seq in &p.sequences {
        let mut items = vec![];
        for sc in &seq.scenes {
            let count = sc.panels.len();
            for (pi, pn) in sc.panels.iter().enumerate() {
                let keep = match opts.range {
                    ExportRange::All => true,
                    ExportRange::SelectedScenes => opts.selected_scenes.contains(&sc.id),
                    ExportRange::CurrentScene => Some(sc.id) == cur_scene_id,
                    ExportRange::CurrentPanel => pn.id == sel_panel,
                    ExportRange::TrackedPanels => pn.revised,
                };
                if keep {
                    let mut p2 = pn.clone();
                    if !opts.include_trans {
                        p2.transition = None;
                    }
                    items.push((sc.name.clone(), pi + 1, count, seq.id, gf, p2));
                }
                gf += pn.duration;
            }
        }
        if !items.is_empty() {
            seq_groups.push((seq.name.clone(), items));
        }
    }

    let sanitize = |s: &str| -> String {
        let t: String = s.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect();
        if t.is_empty() { "clip".into() } else { t }
    };
    let base = if opts.file_pattern.trim().is_empty() { sanitize(&p.name) } else { sanitize(opts.file_pattern.trim()) };

    let mk_slice = |stem: String, entries: Vec<(String, usize, usize, Id, u32, crate::model::Panel)>| -> ClipSlice {
        let mut sub = Project::new(&p.name, p.width, p.height, p.fps);
        sub.audio_tracks = p.audio_tracks.clone();
        let mut meta = vec![];
        let mut scenes: Vec<crate::model::Scene> = vec![];
        for (sname, pnum, pcnt, sqid, gstart, pn) in entries {
            meta.push((sname.clone(), pnum, pcnt, sqid, gstart));
            if scenes.last().map(|s| s.name == sname).unwrap_or(false) {
                scenes.last_mut().unwrap().panels.push(pn);
            } else {
                scenes.push(crate::model::Scene { id: crate::model::new_id(), name: sname, panels: vec![pn] });
            }
        }
        sub.sequences = vec![Sequence { id: crate::model::new_id(), act: String::new(), name: "Export".into(), scenes }];
        ClipSlice { stem, sub, meta }
    };

    match opts.one_clip {
        OneClip::PerProject => {
            let all: Vec<_> = seq_groups.into_iter().flat_map(|(_, v)| v).collect();
            if all.is_empty() { vec![] } else { vec![mk_slice(base, all)] }
        }
        OneClip::PerSequence => seq_groups
            .into_iter()
            .enumerate()
            .map(|(i, (sname, v))| mk_slice(format!("{base}_{}_{}", i + 1, sanitize(&sname)), v))
            .collect(),
        OneClip::PerScene => {
            let mut by_scene: Vec<(String, Vec<_>)> = vec![];
            for (_, v) in seq_groups {
                for item in v {
                    if by_scene.last().map(|(n, _)| *n == item.0).unwrap_or(false) {
                        by_scene.last_mut().unwrap().1.push(item);
                    } else {
                        let nm = item.0.clone();
                        by_scene.push((nm, vec![item]));
                    }
                }
            }
            by_scene.into_iter().map(|(sn, v)| mk_slice(format!("{base}_Sc{}", sanitize(&sn)), v)).collect()
        }
    }
}

fn render_clip_frames(clip: &ClipSlice, opts: &MovieExportOpts, prog: &Progress, font: Option<&fontdue::Font>) -> Vec<(Vec<u8>, u32, u32)> {
    let p = &clip.sub;
    let (rw, rh) = opts.res.dims(p.width, p.height);
    let bg = if opts.transparent_bg && opts.fmt.supports_alpha() { None } else { Some([255, 255, 255]) };
    let mut fr = crate::animatic::FrameRenderer::new_with_bg(p, bg);
    let panels = p.panels();
    let mut starts = vec![];
    let mut f = 0u32;
    for pn in &panels {
        starts.push(f);
        f += pn.duration;
    }
    let total = p.total_frames();
    let mut out = Vec::with_capacity(total as usize);
    for gf in 0..total {
        let pidx = match starts.binary_search(&gf) {
            Ok(i) => i,
            Err(i) => i.saturating_sub(1),
        }
        .min(panels.len().saturating_sub(1));
        let pn = panels[pidx];
        let local = gf - starts[pidx];
        let (ref sname, pnum, pcnt, sqid, gstart) = clip.meta[pidx];
        let scene_start = clip.meta.iter().zip(starts.iter()).find(|(m, _)| m.0 == *sname).map(|(_, s)| *s).unwrap_or(0);
        let seq_start = clip.meta.iter().zip(starts.iter()).find(|(m, _)| m.3 == sqid).map(|(_, s)| *s).unwrap_or(0);

        let mut img = fr.frame(gf);
        if rw != p.width || rh != p.height {
            img = raster::downscale(&img, p.width, p.height, rw, rh);
        }
        let cap_txt = match opts.cap_source {
            CaptionSource::None => "",
            CaptionSource::Dialogue => pn.dialogue.as_str(),
            CaptionSource::ActionNotes => pn.action.as_str(),
            CaptionSource::Slugging => pn.slugging.as_str(),
            CaptionSource::Notes => pn.notes.as_str(),
        };
        let meta = movie_enc::FrameOverlayMeta {
            global_frame: gstart + local,
            panel_elapsed: local,
            scene_elapsed: gf - scene_start,
            seq_elapsed: gf - seq_start,
            fps: p.fps,
            scene_name: sname,
            panel_num: pnum,
            panel_count: pcnt,
            caption_text: cap_txt,
        };
        movie_enc::apply_frame_overlays(&mut img, rw, rh, &meta, opts, font);
        out.push((img, rw, rh));
        prog.done.fetch_add(1, Ordering::Relaxed);
    }
    out
}

fn export_video_with_ffmpeg(p: &Project, frames: &[(Vec<u8>, u32, u32)], path: &Path, opts: &MovieExportOpts) -> Result<(), String> {
    let (w, h) = (frames[0].1, frames[0].2);
    let secs = p.seconds(p.total_frames());
    let tmpdir = std::env::temp_dir();
    let wav = tmpdir.join(format!("scenesketches-mov-{}.wav", std::process::id()));
    let want_audio = audio::has_audio(p) && match opts.fmt {
        MovieFormat::Wmv => opts.wmv_sound,
        MovieFormat::QuickTimeMov => opts.qt_sound,
        _ => true,
    };
    if want_audio {
        std::fs::write(&wav, audio::encode_wav(&audio::mixdown(p, 0.0, secs))).map_err(|e| e.to_string())?;
    }
    let alpha = opts.transparent_bg && opts.fmt.supports_alpha();
    let mut cmd = Command::new("ffmpeg");
    cmd.args(["-y", "-v", "error", "-f", "rawvideo", "-pix_fmt", "rgba", "-s"])
        .arg(format!("{w}x{h}"))
        .arg("-r")
        .arg(p.fps.to_string())
        .args(["-i", "-"]);
    if want_audio {
        cmd.arg("-i").arg(&wav);
    }
    match opts.fmt {
        MovieFormat::Wmv => {
            let q = ((100 - opts.wmv_quality.clamp(1, 100)) as f32 / 100.0 * 28.0 + 2.0).round() as u32;
            cmd.args(["-c:v", "wmv2", "-q:v"]).arg(q.to_string());
            if want_audio {
                let (sr, ch) = opts.wmv_profile.rate_ch();
                cmd.args(["-c:a", "wmav2", "-ar", sr, "-ac", ch]);
            }
        }
        MovieFormat::H264Mov => {
            cmd.args(["-c:v", "libx264", "-preset", "veryfast", "-crf", "18", "-pix_fmt", "yuv420p"]);
            if want_audio {
                cmd.args(["-c:a", "pcm_s16le", "-ar", "22050", "-ac", "2"]);
            }
        }
        MovieFormat::QuickTimeMov => {
            match opts.qt_codec {
                QtCodec::ProRes422 => {
                    cmd.args(["-c:v", "prores_ks", "-profile:v", "2", "-pix_fmt", "yuv422p10le"]);
                }
                QtCodec::ProRes4444 => {
                    cmd.args(["-c:v", "prores_ks", "-profile:v", "4", "-pix_fmt", if alpha { "yuva444p10le" } else { "yuv444p10le" }]);
                }
                QtCodec::Animation => {
                    cmd.args(["-c:v", "qtrle", "-pix_fmt", if alpha { "argb" } else { "rgb24" }]);
                }
                QtCodec::Mpeg4 => {
                    cmd.args(["-c:v", "mpeg4", "-q:v", "2", "-pix_fmt", "yuv420p"]);
                }
                QtCodec::H264 => {
                    cmd.args(["-c:v", "libx264", "-preset", "veryfast", "-crf", "18", "-pix_fmt", "yuv420p"]);
                }
            }
            if want_audio {
                cmd.args(["-c:a", "pcm_s16le", "-ar", "44100", "-ac", "2"]);
            }
        }
        _ => {
            cmd.args(["-c:v", "libx264", "-preset", "veryfast", "-crf", "18", "-pix_fmt", "yuv420p"]);
            if want_audio {
                cmd.args(["-c:a", "aac", "-b:a", "192k"]);
            }
            cmd.args(["-movflags", "+faststart"]);
        }
    }
    cmd.arg("-t").arg(format!("{:.3}", secs)).arg(path);
    let mut child = audio::hidden(cmd.stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped())).spawn().map_err(|e| e.to_string())?;
    let mut ok = true;
    if let Some(mut stdin) = child.stdin.take() {
        for (fr, _, _) in frames {
            if stdin.write_all(fr).is_err() {
                ok = false;
                break;
            }
        }
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(&wav);
    if ok && out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).to_string())
    }
}

fn write_builtin_video(p: &Project, frames: &[(Vec<u8>, u32, u32)], path: &Path) -> Result<(), String> {
    let (w, h) = (frames[0].1 & !1, frames[0].2 & !1);
    let enc = H264 { w, h, mbw: w.div_ceil(16), mbh: h.div_ceil(16) };
    let sps = enc.sps();
    let pps = enc.pps();
    let f = std::fs::File::create(path).map_err(|e| format!("Can't write movie: {e}"))?;
    let mut f = std::io::BufWriter::new(f);
    let brand = if path.extension().map(|e| e.eq_ignore_ascii_case("mov")).unwrap_or(false) { b"qt  " } else { b"isom" };
    let ftyp = bx(b"ftyp", &[brand.as_slice(), &be32(512), b"isom", b"iso2", b"avc1", b"mp41"].concat());
    let werr = |e: std::io::Error| e.to_string();
    f.write_all(&ftyp).map_err(werr)?;
    let mdat_pos = ftyp.len() as u64;
    f.write_all(&[0, 0, 0, 1]).map_err(werr)?;
    f.write_all(b"mdat").map_err(werr)?;
    f.write_all(&0u64.to_be_bytes()).map_err(werr)?;
    let mut off = mdat_pos + 16;
    let mut sizes = vec![];
    let mut offsets = vec![];
    let mut sync = vec![];
    let mut idr_id = 0u32;
    let mut since_idr = 0u32;
    let mut prev_yuv: Option<(Vec<u8>, (Vec<u8>, Vec<u8>, Vec<u8>))> = None;
    let mut cache: [Option<Vec<u8>>; 2] = [None, None];
    for (img, _, _) in frames {
        let changed = prev_yuv.as_ref().map(|(prev, _)| prev.as_slice() != img.as_slice()).unwrap_or(true);
        if changed {
            prev_yuv = Some((img.clone(), rgba_to_yuv(img, w, h, enc.mbw, enc.mbh)));
            cache = [None, None];
        }
        let (y, u, v) = &prev_yuv.as_ref().unwrap().1;
        let nalu = if changed || since_idr >= 240 {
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
    }
    let mdat_size = off - mdat_pos;
    let n = sizes.len() as u32;
    let timescale = p.fps * 1000;
    let delta = 1000u32;
    let dur_media = n * delta;
    let dur_ms = (n as u64 * 1000 / p.fps as u64) as u32;
    let mut mvhd = vec![];
    for v in [0, 0, 1000, dur_ms, 0x10000] { mvhd.extend_from_slice(&be32(v)); }
    mvhd.extend_from_slice(&[1, 0]);
    mvhd.extend_from_slice(&[0; 10]);
    for m in MATRIX { mvhd.extend_from_slice(&be32(m)); }
    mvhd.extend_from_slice(&[0; 24]);
    mvhd.extend_from_slice(&be32(2));
    let mvhd = fullbox(b"mvhd", 0, 0, &mvhd);
    let mut tkhd = vec![];
    for v in [0, 0, 1, 0, dur_ms, 0, 0] { tkhd.extend_from_slice(&be32(v)); }
    tkhd.extend_from_slice(&[0; 8]);
    for m in MATRIX { tkhd.extend_from_slice(&be32(m)); }
    tkhd.extend_from_slice(&be32(w << 16));
    tkhd.extend_from_slice(&be32(h << 16));
    let tkhd = fullbox(b"tkhd", 0, 3, &tkhd);
    let mut mdhd = vec![];
    for v in [0, 0, timescale, dur_media] { mdhd.extend_from_slice(&be32(v)); }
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
    cname[0] = 13;
    cname[1..14].copy_from_slice(b"SceneSketches");
    avc1.extend_from_slice(&cname);
    avc1.extend_from_slice(&[0, 0x18, 0xFF, 0xFF]);
    avc1.extend_from_slice(&avcc);
    let avc1 = bx(b"avc1", &avc1);
    let stsd = fullbox(b"stsd", 0, 0, &[&be32(1)[..], &avc1].concat());
    let stts = fullbox(b"stts", 0, 0, &[be32(1), be32(n), be32(delta)].concat());
    let mut stss = be32(sync.len() as u32).to_vec();
    for s in &sync { stss.extend_from_slice(&be32(*s)); }
    let stss = fullbox(b"stss", 0, 0, &stss);
    let stsc = fullbox(b"stsc", 0, 0, &[be32(1), be32(1), be32(1), be32(1)].concat());
    let mut stsz = vec![];
    stsz.extend_from_slice(&be32(0));
    stsz.extend_from_slice(&be32(n));
    for s in &sizes { stsz.extend_from_slice(&be32(*s)); }
    let stsz = fullbox(b"stsz", 0, 0, &stsz);
    let mut co64 = be32(n).to_vec();
    for o in &offsets { co64.extend_from_slice(&o.to_be_bytes()); }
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
    Ok(())
}

/// Export using the full Export to Movie settings (movie, image sequence, Flash, or scripted).
pub fn export_movie_opts(p: &Project, sel_panel: Id, opts: &MovieExportOpts, prog: &Progress, allow_ffmpeg: bool, allow_open: bool) -> Result<String, String> {
    let slices = build_clips(p, sel_panel, opts);
    if slices.is_empty() {
        return Err("Nothing in the chosen Export Range".into());
    }
    let total_frames: u32 = slices.iter().map(|s| s.sub.total_frames()).sum();
    prog.total.store(total_frames.max(1), Ordering::Relaxed);
    let dest = PathBuf::from(&opts.dest_dir);
    std::fs::create_dir_all(&dest).map_err(|e| format!("Can't create folder {}: {e}", dest.display()))?;
    let font = movie_enc::load_export_font(&opts.cap_font);
    let alpha = opts.transparent_bg && opts.fmt.supports_alpha();
    let mut outputs: Vec<PathBuf> = vec![];

    for clip in &slices {
        let frames = render_clip_frames(clip, opts, prog, font.as_ref());
        if frames.is_empty() {
            continue;
        }
        let (w, h) = (frames[0].1, frames[0].2);
        match opts.fmt {
            MovieFormat::Png | MovieFormat::Tga | MovieFormat::Jpeg | MovieFormat::Scripted => {
                let ext = opts.fmt.ext();
                for (fi, (rgba, fw, fh)) in frames.iter().enumerate() {
                    let fpath = dest.join(format!("{}_{:04}.{ext}", clip.stem, fi + 1));
                    match opts.fmt {
                        MovieFormat::Jpeg => movie_enc::write_jpeg_file(&fpath, rgba, *fw, *fh, 90)?,
                        MovieFormat::Tga => movie_enc::write_tga_file(&fpath, rgba, *fw, *fh, alpha)?,
                        _ => movie_enc::write_png_file(&fpath, rgba, *fw, *fh, alpha)?,
                    }
                    if fi == 0 {
                        outputs.push(fpath);
                    }
                }
                if opts.fmt == MovieFormat::Scripted && !opts.script_cmd.trim().is_empty() {
                    let _ = Command::new("cmd").args(["/C", opts.script_cmd.trim()]).current_dir(&dest).status();
                }
            }
            MovieFormat::Flash => {
                let fpath = dest.join(format!("{}.swf", clip.stem));
                let raw_frames: Vec<Vec<u8>> = frames.into_iter().map(|(v, _, _)| v).collect();
                movie_enc::write_swf(&fpath, w, h, clip.sub.fps, &raw_frames, opts.swf_protect, opts.swf_compress, opts.swf_jpeg_quality)?;
                outputs.push(fpath);
            }
            MovieFormat::Wmv => {
                let fpath = dest.join(format!("{}.wmv", clip.stem));
                if !(allow_ffmpeg && audio::ffmpeg_available()) {
                    return Err("Windows Media Video (.wmv) export requires FFmpeg to be installed".into());
                }
                export_video_with_ffmpeg(&clip.sub, &frames, &fpath, opts)?;
                outputs.push(fpath);
            }
            MovieFormat::QuickTimeMov | MovieFormat::H264Mov | MovieFormat::H264Mp4 => {
                let fpath = dest.join(format!("{}.{}", clip.stem, opts.fmt.ext()));
                if allow_ffmpeg && audio::ffmpeg_available() {
                    if export_video_with_ffmpeg(&clip.sub, &frames, &fpath, opts).is_err() {
                        write_builtin_video(&clip.sub, &frames, &fpath)?;
                    }
                } else {
                    write_builtin_video(&clip.sub, &frames, &fpath)?;
                }
                outputs.push(fpath);
            }
        }
    }

    if allow_open && opts.open_after {
        if let Some(first) = outputs.first() {
            let target = if opts.fmt.is_sequence() || outputs.len() > 1 { dest.as_os_str() } else { first.as_os_str() };
            #[cfg(windows)]
            let _ = Command::new("cmd").arg("/C").arg("start").arg("").arg(target).spawn();
        }
    }
    Ok(format!("Exported {} ({} file{}, {} frames)", opts.fmt.label(), outputs.len(), if outputs.len() == 1 { "" } else { "s" }, total_frames))
}
