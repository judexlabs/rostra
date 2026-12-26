//! External `ffmpeg` probing (fail-closed when explicitly configured) and stdin RGBA pipe encoding.

use std::ffi::OsString;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::thread::{self, JoinHandle};

use serde::{Deserialize, Serialize};

use crate::error::{ENV_FFMPEG_ERROR_CODE, RenderError};

/// Explicit reason recorded when `ffmpeg` is missing or invalid in non-strict mode.
pub const FFMPEG_UNAVAILABLE_REASON: &str = "FFMPEG_UNAVAILABLE";

/// Result of resolving an external `ffmpeg` binary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FfmpegResolution {
    Available(PathBuf),
    Unavailable(String),
}

/// Structured video encoding outcome written into `render-manifest.json` and `RenderSummary`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoEncodingReport {
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub codec: Option<String>,
    pub audio_muxed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ffmpeg_path: Option<String>,
}

/// Probe `explicit` -> `ROSTRA_FFMPEG_PATH` -> `PATH`.
///
/// When `explicit` or `ROSTRA_FFMPEG_PATH` is explicitly configured to a nonexistent or invalid
/// binary, this NEVER silently falls back to `PATH`.
pub fn resolve_ffmpeg_binary(
    explicit: Option<&Path>,
    strict_env: bool,
) -> Result<FfmpegResolution, RenderError> {
    if let Some(path) = explicit.filter(|p| !p.as_os_str().is_empty()) {
        return validate_explicit_ffmpeg(path, "configured ffmpeg_path", strict_env);
    }
    if let Some(env_val) = std::env::var_os("ROSTRA_FFMPEG_PATH").filter(|v| !v.is_empty()) {
        let path = PathBuf::from(env_val);
        return validate_explicit_ffmpeg(&path, "ROSTRA_FFMPEG_PATH", strict_env);
    }

    let bin_name = if cfg!(windows) {
        "ffmpeg.exe"
    } else {
        "ffmpeg"
    };
    if probe_ffmpeg_version(Path::new(bin_name)) {
        return Ok(FfmpegResolution::Available(PathBuf::from(bin_name)));
    }
    let reason = "ffmpeg binary not found in PATH".to_owned();
    if strict_env {
        Err(RenderError::EnvFfmpeg {
            code: ENV_FFMPEG_ERROR_CODE,
            message: reason,
        })
    } else {
        Ok(FfmpegResolution::Unavailable(reason))
    }
}

fn validate_explicit_ffmpeg(
    path: &Path,
    source: &str,
    strict_env: bool,
) -> Result<FfmpegResolution, RenderError> {
    if !path.is_file() {
        let msg = format!(
            "{source} '{}' does not exist or is not a file",
            path.display()
        );
        return if strict_env {
            Err(RenderError::EnvFfmpeg {
                code: ENV_FFMPEG_ERROR_CODE,
                message: msg,
            })
        } else {
            Ok(FfmpegResolution::Unavailable(msg))
        };
    }
    if !probe_ffmpeg_version(path) {
        let msg = format!(
            "{source} '{}' is not a usable ffmpeg binary",
            path.display()
        );
        return if strict_env {
            Err(RenderError::EnvFfmpeg {
                code: ENV_FFMPEG_ERROR_CODE,
                message: msg,
            })
        } else {
            Ok(FfmpegResolution::Unavailable(msg))
        };
    }
    Ok(FfmpegResolution::Available(path.to_path_buf()))
}

fn probe_ffmpeg_version(bin: &Path) -> bool {
    Command::new(bin)
        .arg("-version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// Streaming `ffmpeg` subprocess consuming raw RGBA8 frames via stdin.
pub struct FfmpegPipe {
    child: Child,
    stdin: Option<ChildStdin>,
    stderr_thread: Option<JoinHandle<String>>,
    expected_frame_bytes: usize,
    output_path: PathBuf,
}

/// Video codec descriptor selected for a supported output container extension.
struct ContainerProfile {
    codec_name: &'static str,
    video_args: &'static [&'static str],
    audio_codec: &'static str,
}

fn container_profile(output_path: &Path) -> Result<ContainerProfile, RenderError> {
    let ext = output_path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    match ext.as_str() {
        "mp4" | "mov" => Ok(ContainerProfile {
            codec_name: "h264",
            video_args: &[
                "-c:v",
                "libx264",
                "-pix_fmt",
                "yuv420p",
                "-movflags",
                "+faststart",
            ],
            audio_codec: "aac",
        }),
        "mkv" => Ok(ContainerProfile {
            codec_name: "h264",
            video_args: &["-c:v", "libx264", "-pix_fmt", "yuv420p"],
            audio_codec: "aac",
        }),
        "webm" => Ok(ContainerProfile {
            codec_name: "vp9",
            video_args: &[
                "-c:v",
                "libvpx-vp9",
                "-b:v",
                "0",
                "-crf",
                "32",
                "-pix_fmt",
                "yuv420p",
            ],
            audio_codec: "libopus",
        }),
        other => Err(RenderError::InvalidInput(format!(
            "unsupported video container '.{other}'; expected mp4, mov, mkv, or webm"
        ))),
    }
}

/// Return the canonical codec label (`h264` or `vp9`) for a supported video output path.
pub fn video_codec_for_path(output_path: &Path) -> Result<&'static str, RenderError> {
    Ok(container_profile(output_path)?.codec_name)
}

/// Build container-aware `ffmpeg` CLI arguments for streaming raw RGBA8 video (and optional audio).
pub fn build_ffmpeg_args(
    width: u32,
    height: u32,
    fps: u32,
    audio_track: Option<&Path>,
    output_path: &Path,
) -> Result<Vec<OsString>, RenderError> {
    let profile = container_profile(output_path)?;
    let mut args: Vec<OsString> = [
        "-y",
        "-hide_banner",
        "-loglevel",
        "error",
        "-f",
        "rawvideo",
        "-pix_fmt",
        "rgba",
        "-s",
    ]
    .into_iter()
    .map(OsString::from)
    .collect();
    args.push(OsString::from(format!("{width}x{height}")));
    args.push(OsString::from("-r"));
    args.push(OsString::from(fps.max(1).to_string()));
    args.push(OsString::from("-i"));
    args.push(OsString::from("-"));

    if let Some(audio) = audio_track {
        args.push(OsString::from("-i"));
        args.push(audio.as_os_str().to_os_string());
        for flag in [
            "-map",
            "0:v:0",
            "-map",
            "1:a:0",
            "-c:a",
            profile.audio_codec,
            "-shortest",
        ] {
            args.push(OsString::from(flag));
        }
    }
    for flag in profile.video_args {
        args.push(OsString::from(flag));
    }
    args.push(output_path.as_os_str().to_os_string());
    Ok(args)
}

impl FfmpegPipe {
    /// Spawn `ffmpeg` encoding raw RGBA8 frames with codecs/flags matching `output_path`.
    pub fn spawn(
        ffmpeg_bin: &Path,
        width: u32,
        height: u32,
        fps: u32,
        audio_track: Option<&Path>,
        output_path: &Path,
    ) -> Result<Self, RenderError> {
        let args = build_ffmpeg_args(width, height, fps, audio_track, output_path)?;
        if let Some(parent) = output_path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)?;
        }

        let mut cmd = Command::new(ffmpeg_bin);
        cmd.args(&args);
        cmd.stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());

        let mut child = cmd
            .spawn()
            .map_err(|err| RenderError::Ffmpeg(format!("failed to spawn ffmpeg: {err}")))?;
        let stdin = child.stdin.take();
        let stderr_thread = child.stderr.take().map(|mut stderr| {
            thread::spawn(move || {
                let mut buf = String::new();
                let _ignored = stderr.read_to_string(&mut buf);
                buf
            })
        });

        Ok(Self {
            child,
            stdin,
            stderr_thread,
            expected_frame_bytes: (width as usize) * (height as usize) * 4,
            output_path: output_path.to_path_buf(),
        })
    }

    /// Write one tightly packed RGBA8 frame to `ffmpeg` stdin without swallowing errors.
    pub fn write_frame(&mut self, rgba: &[u8]) -> Result<(), RenderError> {
        if rgba.len() != self.expected_frame_bytes {
            return Err(RenderError::Ffmpeg(format!(
                "frame byte count {} != expected {}",
                rgba.len(),
                self.expected_frame_bytes
            )));
        }
        let Some(stdin) = self.stdin.as_mut() else {
            return Err(RenderError::Ffmpeg(
                "ffmpeg stdin already closed".to_owned(),
            ));
        };
        stdin.write_all(rgba).map_err(|err| {
            RenderError::Ffmpeg(format!("failed writing frame to ffmpeg stdin: {err}"))
        })
    }

    /// Flush stdin, wait for `ffmpeg` exit status, and fail if exit code is non-zero.
    pub fn finish(mut self) -> Result<(), RenderError> {
        if let Some(mut stdin) = self.stdin.take() {
            stdin.flush().map_err(|err| {
                RenderError::Ffmpeg(format!("failed flushing ffmpeg stdin: {err}"))
            })?;
        }
        let status = self
            .child
            .wait()
            .map_err(|err| RenderError::Ffmpeg(format!("failed waiting on ffmpeg: {err}")))?;
        let stderr_tail = self
            .stderr_thread
            .take()
            .and_then(|h| h.join().ok())
            .unwrap_or_default();
        if !status.success() {
            return Err(RenderError::Ffmpeg(format!(
                "ffmpeg exited with {status} while encoding '{}': {}",
                self.output_path.display(),
                stderr_tail.trim()
            )));
        }
        Ok(())
    }
}
