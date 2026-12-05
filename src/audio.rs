//! Sound: decoding, mixing the project's tracks, WAV writing and waveform peaks.

use crate::model::{Project, SAMPLE_RATE};
use std::path::Path;
use std::process::{Command, Stdio};

#[cfg(windows)]
pub fn hidden(cmd: &mut Command) -> &mut Command {
    use std::os::windows::process::CommandExt;
    cmd.creation_flags(0x0800_0000)
}
#[cfg(not(windows))]
pub fn hidden(cmd: &mut Command) -> &mut Command {
    cmd
}

/// Is FFmpeg available on this computer? (used for MP3/M4A import and H.264+AAC export)
pub fn ffmpeg_available() -> bool {
    static CACHE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *CACHE.get_or_init(|| {
        hidden(Command::new("ffmpeg").arg("-version").stdout(Stdio::null()).stderr(Stdio::null()))
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    })
}

fn to_stereo_44k(frames: Vec<f32>, channels: usize, rate: u32) -> Vec<f32> {
    let mut st: Vec<f32> = match channels {
        1 => frames.iter().flat_map(|s| [*s, *s]).collect(),
        2 => frames,
        n => frames.chunks_exact(n).flat_map(|c| [c[0], c[1]]).collect(),
    };
    if rate != SAMPLE_RATE && rate > 0 {
        let n_in = st.len() / 2;
        let n_out = ((n_in as f64) * SAMPLE_RATE as f64 / rate as f64) as usize;
        let mut out = vec![0f32; n_out * 2];
        for i in 0..n_out {
            let pos = i as f64 * rate as f64 / SAMPLE_RATE as f64;
            let i0 = pos.floor() as usize;
            let t = (pos - i0 as f64) as f32;
            let i1 = (i0 + 1).min(n_in.saturating_sub(1));
            for c in 0..2 {
                let a = st.get(i0 * 2 + c).copied().unwrap_or(0.0);
                let b = st.get(i1 * 2 + c).copied().unwrap_or(0.0);
                out[i * 2 + c] = a + (b - a) * t;
            }
        }
        st = out;
    }
    st
}

pub fn decode_bytes(bytes: &[u8]) -> Result<Vec<f32>, String> {
    let mut reader = audrey::Reader::new(std::io::Cursor::new(bytes)).map_err(|e| format!("{e:?}"))?;
    let desc = reader.description();
    let ch = desc.channel_count() as usize;
    let rate = desc.sample_rate();
    let mut frames = Vec::new();
    for s in reader.samples::<f32>() {
        frames.push(s.map_err(|e| format!("{e:?}"))?);
    }
    if ch == 0 {
        return Err("no channels".into());
    }
    Ok(to_stereo_44k(frames, ch, rate))
}

/// Decode a sound file to stereo 44.1 kHz. WAV, OGG and FLAC are read directly;
/// other formats (MP3, M4A, AAC...) go through FFmpeg when it is installed.
pub fn decode_file(path: &Path) -> Result<Vec<f32>, String> {
    let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    if matches!(ext.as_str(), "wav" | "wave" | "ogg" | "flac") {
        let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
        if let Ok(s) = decode_bytes(&bytes) {
            return Ok(s);
        }
    }
    if ffmpeg_available() {
        let out = hidden(
            Command::new("ffmpeg")
                .args(["-v", "error", "-i"])
                .arg(path)
                .args(["-vn", "-f", "wav", "-acodec", "pcm_s16le", "-ac", "2", "-ar", "44100", "-"])
                .stdout(Stdio::piped())
                .stderr(Stdio::null()),
        )
        .output()
        .map_err(|e| e.to_string())?;
        if out.status.success() && !out.stdout.is_empty() {
            return parse_wav16(&out.stdout).ok_or_else(|| "could not read converted sound".to_string());
        }
        return Err("FFmpeg could not read this sound file".into());
    }
    Err(format!("Can't read .{ext} files here. Use WAV, OGG or FLAC (or install FFmpeg for MP3/M4A)."))
}

/// Minimal reader for 16-bit stereo 44.1k WAV produced by FFmpeg (data size may be unknown).
fn parse_wav16(b: &[u8]) -> Option<Vec<f32>> {
    let mut i = 12;
    while i + 8 <= b.len() {
        let id = &b[i..i + 4];
        let len = u32::from_le_bytes([b[i + 4], b[i + 5], b[i + 6], b[i + 7]]) as usize;
        if id == b"data" {
            let start = i + 8;
            let end = if len == 0 || len == 0xFFFF_FFFF || start + len > b.len() { b.len() } else { start + len };
            let d = &b[start..end];
            return Some(d.chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.0).collect());
        }
        i += 8 + len + (len & 1);
    }
    None
}

pub fn encode_wav(samples: &[f32]) -> Vec<u8> {
    encode_wav_fmt(samples, SAMPLE_RATE, 16, true)
}

/// Encode stereo 44.1 kHz samples to a WAV file with chosen sample rate, bit depth (8 or 16), and Mono/Stereo channels.
pub fn encode_wav_fmt(samples: &[f32], out_rate: u32, bits: u16, stereo: bool) -> Vec<u8> {
    let out_rate = out_rate.clamp(8000, 96000);
    let bits: u16 = if bits == 8 { 8 } else { 16 };
    let ch: u16 = if stereo { 2 } else { 1 };
    let in_frames = samples.len() / 2;
    let out_frames = if out_rate == SAMPLE_RATE {
        in_frames
    } else {
        ((in_frames as f64 * out_rate as f64 / SAMPLE_RATE as f64).round() as usize).max(1)
    };
    let bytes_per_sample = (bits / 8) as u32;
    let data_len = (out_frames as u32) * (ch as u32) * bytes_per_sample;
    let byte_rate = out_rate * (ch as u32) * bytes_per_sample;
    let block_align = ch * (bits / 8);

    let mut v = Vec::with_capacity(44 + data_len as usize);
    v.extend_from_slice(b"RIFF");
    v.extend_from_slice(&(36 + data_len).to_le_bytes());
    v.extend_from_slice(b"WAVEfmt ");
    v.extend_from_slice(&16u32.to_le_bytes());
    v.extend_from_slice(&1u16.to_le_bytes()); // PCM
    v.extend_from_slice(&ch.to_le_bytes());
    v.extend_from_slice(&out_rate.to_le_bytes());
    v.extend_from_slice(&byte_rate.to_le_bytes());
    v.extend_from_slice(&block_align.to_le_bytes());
    v.extend_from_slice(&bits.to_le_bytes());
    v.extend_from_slice(b"data");
    v.extend_from_slice(&data_len.to_le_bytes());

    let push_sample = |out: &mut Vec<u8>, s: f32| {
        let clamped = s.clamp(-1.0, 1.0);
        if bits == 8 {
            out.push(((clamped * 127.0 + 128.0).round() as u8).clamp(0, 255));
        } else {
            out.extend_from_slice(&((clamped * 32767.0) as i16).to_le_bytes());
        }
    };

    for of in 0..out_frames {
        let (l, r) = if in_frames == 0 {
            (0.0, 0.0)
        } else if out_rate == SAMPLE_RATE {
            (samples[of * 2], samples[of * 2 + 1])
        } else {
            let src_pos = (of as f64 * SAMPLE_RATE as f64 / out_rate as f64).min((in_frames - 1) as f64);
            let i0 = src_pos.floor() as usize;
            let i1 = (i0 + 1).min(in_frames - 1);
            let frac = (src_pos - i0 as f64) as f32;
            let l = samples[i0 * 2] * (1.0 - frac) + samples[i1 * 2] * frac;
            let r = samples[i0 * 2 + 1] * (1.0 - frac) + samples[i1 * 2 + 1] * frac;
            (l, r)
        };
        if stereo {
            push_sample(&mut v, l);
            push_sample(&mut v, r);
        } else {
            push_sample(&mut v, (l + r) * 0.5);
        }
    }
    v
}

/// Mix every unmuted track (or a specific track index) from `from` to `to` seconds (stereo 44.1k).
pub fn mix_tracks(p: &Project, only_track: Option<usize>, from: f64, to: f64) -> Vec<f32> {
    let n = (((to - from).max(0.0)) * SAMPLE_RATE as f64).round() as usize;
    let mut out = vec![0f32; n * 2];
    let any_solo = only_track.is_none() && p.audio_tracks.iter().any(|t| t.solo);
    for (ti, t) in p.audio_tracks.iter().enumerate() {
        if let Some(target) = only_track {
            if ti != target {
                continue;
            }
        } else if t.muted || (any_solo && !t.solo) {
            continue;
        }
        for c in &t.clips {
            let Some(src) = p.source(c.source) else { continue };
            let s = &src.samples;
            let src_frames = s.len() / 2;
            let clip_start = ((c.start - from) * SAMPLE_RATE as f64).round() as i64;
            let in_frame = (c.trim_in * SAMPLE_RATE as f64).round() as i64;
            let len = (c.length() * SAMPLE_RATE as f64).round() as i64;
            let a = clip_start.max(0);
            let b = (clip_start + len).min(n as i64);
            let vol = c.volume;
            for o in a..b {
                let si = in_frame + (o - clip_start);
                if si < 0 || si as usize >= src_frames {
                    continue;
                }
                let si = si as usize;
                out[o as usize * 2] += s[si * 2] * vol;
                out[o as usize * 2 + 1] += s[si * 2 + 1] * vol;
            }
        }
    }
    for v in out.iter_mut() {
        *v = v.clamp(-1.0, 1.0);
    }
    out
}

/// Mix every unmuted track from `from` to `to` seconds (stereo 44.1k).
pub fn mixdown(p: &Project, from: f64, to: f64) -> Vec<f32> {
    mix_tracks(p, None, from, to)
}

pub fn has_audio(p: &Project) -> bool {
    p.audio_tracks.iter().any(|t| !t.muted && !t.clips.is_empty())
}

/// End of the last clip, in seconds.
pub fn audio_end(p: &Project) -> f64 {
    p.audio_tracks.iter().flat_map(|t| t.clips.iter()).map(|c| c.end()).fold(0.0, f64::max)
}

/// Peak level per 1/100 s for drawing waveforms.
pub fn peaks(samples: &[f32]) -> Vec<f32> {
    let per = (SAMPLE_RATE / 100) as usize * 2;
    samples.chunks(per).map(|c| c.iter().fold(0f32, |m, v| m.max(v.abs()))).collect()
}

/// A short tone, used by the self-test and as a sync beep.
pub fn tone(seconds: f64, freq: f32, level: f32) -> Vec<f32> {
    let n = (seconds * SAMPLE_RATE as f64) as usize;
    let mut v = Vec::with_capacity(n * 2);
    for i in 0..n {
        let t = i as f32 / SAMPLE_RATE as f32;
        let env = (t * 50.0).min(1.0) * (((n - i) as f32 / SAMPLE_RATE as f32) * 50.0).min(1.0);
        let s = (t * freq * std::f32::consts::TAU).sin() * level * env;
        v.push(s);
        v.push(s);
    }
    v
}
