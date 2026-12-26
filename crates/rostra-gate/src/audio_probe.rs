//! Zero-dependency RIFF/WAVE header duration probe with optional `ffprobe`/`ffmpeg` fallback.

use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};

/// Explicit unavailable reason code emitted when compressed audio cannot be probed.
pub const AUDIO_PROBE_UNAVAILABLE: &str = "AUDIO_PROBE_UNAVAILABLE";

/// Result of probing an audio track's duration in milliseconds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum AudioProbeResult {
    DurationMs { duration_ms: u64, method: String },
    Unavailable { reason: String },
}

fn unavailable() -> AudioProbeResult {
    AudioProbeResult::Unavailable {
        reason: AUDIO_PROBE_UNAVAILABLE.to_owned(),
    }
}

/// Probe audio duration using pure-Rust RIFF/WAVE parsing for WAV files, falling back to
/// `ffprobe`/`ffmpeg` when `ffmpeg_bin` is explicitly provided.
pub fn probe_audio_duration_ms(path: &Path, ffmpeg_bin: Option<&Path>) -> AudioProbeResult {
    let is_wav_ext = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("wav") || e.eq_ignore_ascii_case("wave"));
    if is_wav_ext || has_riff_wave_header(path) {
        return match parse_wav_duration_ms(path) {
            Some(duration_ms) => AudioProbeResult::DurationMs {
                duration_ms,
                method: "riff-wav".to_owned(),
            },
            None => unavailable(),
        };
    }

    let Some(bin) = ffmpeg_bin else {
        return unavailable();
    };
    if !path.is_file() {
        return unavailable();
    }

    if let Some(duration_ms) = probe_with_ffprobe(bin, path) {
        return AudioProbeResult::DurationMs {
            duration_ms,
            method: "ffprobe".to_owned(),
        };
    }
    if let Some(duration_ms) = probe_with_ffmpeg_stderr(bin, path) {
        return AudioProbeResult::DurationMs {
            duration_ms,
            method: "ffmpeg".to_owned(),
        };
    }
    unavailable()
}

fn has_riff_wave_header(path: &Path) -> bool {
    let Ok(mut file) = File::open(path) else {
        return false;
    };
    let mut header = [0u8; 12];
    file.read_exact(&mut header).is_ok() && &header[0..4] == b"RIFF" && &header[8..12] == b"WAVE"
}

fn parse_wav_duration_ms(path: &Path) -> Option<u64> {
    let file_len = fs::metadata(path).ok()?.len();
    let mut file = File::open(path).ok()?;
    let mut header = [0u8; 12];
    file.read_exact(&mut header).ok()?;
    if &header[0..4] != b"RIFF" || &header[8..12] != b"WAVE" {
        return None;
    }

    let mut byte_rate: Option<u64> = None;
    let mut data_size: Option<u64> = None;
    let mut offset: u64 = 12;

    while offset.checked_add(8)? <= file_len {
        file.seek(SeekFrom::Start(offset)).ok()?;
        let mut chunk_hdr = [0u8; 8];
        file.read_exact(&mut chunk_hdr).ok()?;
        let id = &chunk_hdr[0..4];
        let raw_size =
            u32::from_le_bytes([chunk_hdr[4], chunk_hdr[5], chunk_hdr[6], chunk_hdr[7]]) as u64;
        let payload_start = offset.checked_add(8)?;

        if id == b"fmt " && raw_size >= 16 && payload_start.checked_add(16)? <= file_len {
            let mut fmt = [0u8; 16];
            file.read_exact(&mut fmt).ok()?;
            let channels = u16::from_le_bytes([fmt[2], fmt[3]]) as u64;
            let sample_rate = u32::from_le_bytes([fmt[4], fmt[5], fmt[6], fmt[7]]) as u64;
            let br = u32::from_le_bytes([fmt[8], fmt[9], fmt[10], fmt[11]]) as u64;
            let bits = u16::from_le_bytes([fmt[14], fmt[15]]) as u64;
            let computed = if br > 0 {
                br
            } else {
                sample_rate.saturating_mul(channels).saturating_mul(bits) / 8
            };
            if computed > 0 {
                byte_rate = Some(computed);
            }
        } else if id == b"data" {
            let available = file_len.saturating_sub(payload_start);
            let clamped = raw_size.min(available);
            data_size = Some(data_size.unwrap_or(0).saturating_add(clamped));
        }

        let padded = raw_size.checked_add(raw_size & 1)?;
        offset = payload_start.checked_add(padded)?;
    }

    let rate = byte_rate? as u128;
    let bytes = data_size? as u128;
    if rate == 0 {
        return None;
    }
    let ms = bytes.checked_mul(1000)?.checked_add(rate / 2)? / rate;
    u64::try_from(ms).ok()
}

fn candidate_ffprobe(ffmpeg_bin: &Path) -> PathBuf {
    let name = ffmpeg_bin
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("");
    if name.contains("ffprobe") {
        return ffmpeg_bin.to_path_buf();
    }
    let probe_name = if name.ends_with(".exe") {
        "ffprobe.exe"
    } else {
        "ffprobe"
    };
    match ffmpeg_bin.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.join(probe_name),
        _ => PathBuf::from(probe_name),
    }
}

fn probe_with_ffprobe(ffmpeg_bin: &Path, path: &Path) -> Option<u64> {
    let ffprobe = candidate_ffprobe(ffmpeg_bin);
    let output = Command::new(ffprobe)
        .args([
            "-v",
            "error",
            "-show_entries",
            "format=duration",
            "-of",
            "default=noprint_wrappers=1:nokey=1",
        ])
        .arg(path)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8(output.stdout).ok()?;
    let secs: f64 = text.trim().parse().ok()?;
    if !secs.is_finite() || secs < 0.0 {
        return None;
    }
    Some((secs * 1000.0).round() as u64)
}

fn probe_with_ffmpeg_stderr(ffmpeg_bin: &Path, path: &Path) -> Option<u64> {
    let output = Command::new(ffmpeg_bin)
        .args(["-hide_banner", "-i"])
        .arg(path)
        .output()
        .ok()?;
    let stderr = String::from_utf8_lossy(&output.stderr);
    parse_ffmpeg_duration_line(&stderr)
}

fn parse_ffmpeg_duration_line(stderr: &str) -> Option<u64> {
    let marker = stderr.find("Duration:")?;
    let rest = stderr.get(marker + "Duration:".len()..)?.trim_start();
    let token = rest.split(',').next()?.trim();
    if token.eq_ignore_ascii_case("N/A") {
        return None;
    }
    let mut parts = token.split(':');
    let hours: f64 = parts.next()?.parse().ok()?;
    let mins: f64 = parts.next()?.parse().ok()?;
    let secs: f64 = parts.next()?.parse().ok()?;
    if !hours.is_finite() || !mins.is_finite() || !secs.is_finite() {
        return None;
    }
    let total_ms = (hours * 3600.0 + mins * 60.0 + secs) * 1000.0;
    if total_ms < 0.0 {
        return None;
    }
    Some(total_ms.round() as u64)
}
