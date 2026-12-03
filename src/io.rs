//! Project files (.scenesketch; older .inkreel files open too): a small header, the story data as JSON, then
//! compressed blobs for each drawing layer and each sound.
//!
//! Layout: "INKREEL\0" | u32 format | u32 json length | json | u32 blob count |
//! (u32 length | deflate bytes) per blob.

use crate::model::{self, Project};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

const MAGIC: &[u8; 8] = b"INKREEL\0";
const FORMAT: u32 = 1;

/// Compressed layers keyed by layer version, so unchanged drawings are not recompressed.
#[derive(Default, Clone)]
pub struct BlobCache(pub Arc<Mutex<HashMap<u64, Arc<Vec<u8>>>>>);

pub fn app_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local").join("share")))
        .unwrap_or_else(std::env::temp_dir);
    let d = base.join("Scene Sketches");
    let _ = std::fs::create_dir_all(&d);
    d
}

pub fn autosave_path() -> PathBuf {
    app_dir().join("autosave.scenesketch")
}

/// Autosave written by earlier versions (before the rename), used if there is no newer one.
pub fn legacy_autosave() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local").join("share")))
        .unwrap_or_else(std::env::temp_dir);
    base.join("Inkreel").join("autosave.inkreel")
}

pub fn remember_last_file(p: Option<&Path>) {
    let f = app_dir().join("last-file.txt");
    match p {
        Some(p) => {
            let _ = std::fs::write(f, p.to_string_lossy().as_bytes());
        }
        None => {
            let _ = std::fs::remove_file(f);
        }
    }
}

pub fn last_file() -> Option<PathBuf> {
    let s = std::fs::read_to_string(app_dir().join("last-file.txt")).ok()?;
    let p = PathBuf::from(s.trim());
    if p.as_os_str().is_empty() { None } else { Some(p) }
}

fn is_blank(px: &[u8]) -> bool {
    !px.chunks_exact(4).any(|c| c[3] != 0)
}

pub fn save_project(p: &Project, path: &Path, cache: &BlobCache) -> Result<(), String> {
    let mut meta = p.clone();
    let mut blobs: Vec<Arc<Vec<u8>>> = vec![];
    let mut used = std::collections::HashSet::new();
    for s in meta.sequences.iter_mut() {
        for c in s.scenes.iter_mut() {
            for pn in c.panels.iter_mut() {
                for l in pn.layers.iter_mut() {
                    l.blob = None;
                    if !l.strokes.is_empty() {
                        // editable lines are stored as points; only the flattened part underneath is a picture
                        if let Some(b) = &l.base {
                            if !is_blank(b) {
                                l.blob = Some(blobs.len() as u32);
                                blobs.push(Arc::new(miniz_oxide::deflate::compress_to_vec(b, 3)));
                            }
                        }
                        continue;
                    }
                    let Some(px) = &l.pixels else { continue };
                    let key = l.version;
                    used.insert(key);
                    let cached = cache.0.lock().unwrap().get(&key).cloned();
                    let data = match cached {
                        Some(d) => d,
                        None => {
                            if is_blank(px) {
                                continue;
                            }
                            let d = Arc::new(miniz_oxide::deflate::compress_to_vec(px, 3));
                            cache.0.lock().unwrap().insert(key, d.clone());
                            d
                        }
                    };
                    l.blob = Some(blobs.len() as u32);
                    blobs.push(data);
                }
            }
        }
    }
    for src in meta.sources.iter_mut() {
        let key = src.id | (1u64 << 63);
        used.insert(key);
        let cached = cache.0.lock().unwrap().get(&key).cloned();
        let data = match cached {
            Some(d) => d,
            None => {
                let raw: Vec<u8> = src.samples.iter().flat_map(|s| ((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()).collect();
                let d = Arc::new(miniz_oxide::deflate::compress_to_vec(&raw, 3));
                cache.0.lock().unwrap().insert(key, d.clone());
                d
            }
        };
        src.blob = Some(blobs.len() as u32);
        blobs.push(data);
    }
    cache.0.lock().unwrap().retain(|k, _| used.contains(k));
    meta.format_version = FORMAT;
    let json = serde_json::to_vec(&meta).map_err(|e| e.to_string())?;

    let tmp = path.with_extension("scenesketch-tmp");
    {
        let f = std::fs::File::create(&tmp).map_err(|e| format!("Can't write {}: {e}", tmp.display()))?;
        let mut w = std::io::BufWriter::new(f);
        let mut put = |b: &[u8]| w.write_all(b).map_err(|e| e.to_string());
        put(MAGIC)?;
        put(&FORMAT.to_le_bytes())?;
        put(&(json.len() as u32).to_le_bytes())?;
        put(&json)?;
        put(&(blobs.len() as u32).to_le_bytes())?;
        for b in &blobs {
            put(&(b.len() as u32).to_le_bytes())?;
            put(b)?;
        }
        w.flush().map_err(|e| e.to_string())?;
    }
    // keep the previous version as a backup
    if path.exists() {
        let _ = std::fs::copy(path, path.with_extension("scenesketch.bak"));
    }
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn load_project(path: &Path) -> Result<Project, String> {
    let mut f = std::fs::File::open(path).map_err(|e| format!("Can't open {}: {e}", path.display()))?;
    let mut all = vec![];
    f.read_to_end(&mut all).map_err(|e| e.to_string())?;
    load_bytes(&all)
}

pub fn load_bytes(all: &[u8]) -> Result<Project, String> {
    let bad = || "This is not a Scene Sketches project file (or it is damaged).".to_string();
    if all.len() < 16 || &all[0..8] != MAGIC {
        return Err(bad());
    }
    let rd = |i: usize| -> Option<u32> { all.get(i..i + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])) };
    let _format = rd(8).ok_or_else(bad)?;
    let jlen = rd(12).ok_or_else(bad)? as usize;
    let json = all.get(16..16 + jlen).ok_or_else(bad)?;
    let mut p: Project = serde_json::from_slice(json).map_err(|e| format!("Project data unreadable: {e}"))?;
    let mut i = 16 + jlen;
    let n = rd(i).ok_or_else(bad)? as usize;
    i += 4;
    let mut blobs: Vec<&[u8]> = Vec::with_capacity(n);
    for _ in 0..n {
        let l = rd(i).ok_or_else(bad)? as usize;
        i += 4;
        blobs.push(all.get(i..i + l).ok_or_else(bad)?);
        i += l;
    }
    let expect = (p.width * p.height * 4) as usize;
    for s in p.sequences.iter_mut() {
        for c in s.scenes.iter_mut() {
            for pn in c.panels.iter_mut() {
                for l in pn.layers.iter_mut() {
                    l.version = model::new_version();
                    if let Some(b) = l.blob.take() {
                        let data = blobs.get(b as usize).ok_or_else(bad)?;
                        let px = miniz_oxide::inflate::decompress_to_vec(data).map_err(|_| bad())?;
                        if px.len() == expect {
                            if l.strokes.is_empty() {
                                l.pixels = Some(Arc::new(px));
                            } else {
                                l.base = Some(Arc::new(px));
                            }
                        }
                    }
                    if !l.strokes.is_empty() {
                        crate::vector::rerender(l, p.width, p.height);
                    }
                }
            }
        }
    }
    for src in p.sources.iter_mut() {
        if let Some(b) = src.blob.take() {
            let data = blobs.get(b as usize).ok_or_else(bad)?;
            let raw = miniz_oxide::inflate::decompress_to_vec(data).map_err(|_| bad())?;
            src.samples = Arc::new(raw.chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.0).collect());
        }
    }
    if p.sequences.is_empty() || p.panel_count() == 0 {
        return Err(bad());
    }
    model::ensure_ids_above(p.max_id());
    Ok(p)
}
