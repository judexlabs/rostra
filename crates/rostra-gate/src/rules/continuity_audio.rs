//! Viseme, caption, and audio-track duration bounds check (`rostra/continuity/audio-lip-sync-bounds`).

use std::path::Path;

use rostra_ir::resolve_shot_duration_frames;
use serde_json::json;

use crate::audio_probe::{AudioProbeResult, probe_audio_duration_ms};
use crate::diagnostic::{Diagnostic, SkippedCheck, build_diagnostic};
use crate::rules::{GateInput, rule_sev};

const RULE_AUDIO_SYNC: &str = "rostra/continuity/audio-lip-sync-bounds";
const AUDIO_DURATION_TOL_MS: u64 = 200;

pub(super) fn check_audio_lip_sync_bounds(
    input: &GateInput<'_>,
    out: &mut Vec<Diagnostic>,
    skipped: &mut Vec<SkippedCheck>,
) {
    let Some(severity) = rule_sev(RULE_AUDIO_SYNC, input) else {
        return;
    };

    for shot in &input.scene.shots {
        let Ok(dur) = resolve_shot_duration_frames(shot, input.scene.project.fps) else {
            continue;
        };
        for entry in &shot.stage {
            let mut sorted: Vec<_> = entry.visemes.iter().collect();
            sorted.sort_by_key(|v| (v.start_frame, v.end_frame));
            let mut prev_end: Option<u32> = None;
            for cue in sorted {
                if cue.start_frame >= cue.end_frame || cue.end_frame > dur {
                    out.push(build_diagnostic(
                        RULE_AUDIO_SYNC,
                        severity,
                        Some(shot.id.clone()),
                        Some([cue.start_frame, cue.end_frame]),
                        vec![entry.entity_id.clone()],
                        format!(
                            "viseme '{}' [{}, {}) exceeds shot '{}' bounds [0, {dur})",
                            cue.phoneme, cue.start_frame, cue.end_frame, shot.id
                        ),
                        json!({
                            "kind": "viseme_bounds",
                            "phoneme": cue.phoneme,
                            "cueRange": [cue.start_frame, cue.end_frame],
                            "shotDurationFrames": dur,
                        }),
                    ));
                }
                if let Some(pe) = prev_end
                    && cue.start_frame < pe
                {
                    out.push(build_diagnostic(
                        RULE_AUDIO_SYNC,
                        severity,
                        Some(shot.id.clone()),
                        Some([cue.start_frame, pe.min(cue.end_frame)]),
                        vec![entry.entity_id.clone()],
                        format!(
                            "viseme '{}' [{}, {}) overlaps previous cue ending at frame {pe}",
                            cue.phoneme, cue.start_frame, cue.end_frame
                        ),
                        json!({
                            "kind": "viseme_overlap",
                            "phoneme": cue.phoneme,
                            "overlapStart": cue.start_frame,
                            "overlapEnd": pe.min(cue.end_frame),
                        }),
                    ));
                }
                prev_end = Some(prev_end.map_or(cue.end_frame, |pe| pe.max(cue.end_frame)));
            }
        }

        let mut captions: Vec<_> = shot.captions.iter().collect();
        captions.sort_by_key(|c| (c.start_frame, c.end_frame));
        let mut prev_cap_end: Option<u32> = None;
        for cap in captions {
            if cap.start_frame >= cap.end_frame || cap.end_frame > dur {
                out.push(build_diagnostic(
                    RULE_AUDIO_SYNC,
                    severity,
                    Some(shot.id.clone()),
                    Some([cap.start_frame, cap.end_frame]),
                    vec!["captions".to_owned()],
                    format!(
                        "caption [{}, {}) exceeds shot '{}' bounds [0, {dur})",
                        cap.start_frame, cap.end_frame, shot.id
                    ),
                    json!({
                        "kind": "caption_bounds",
                        "cueRange": [cap.start_frame, cap.end_frame],
                        "shotDurationFrames": dur,
                    }),
                ));
            }
            if let Some(pe) = prev_cap_end
                && cap.start_frame < pe
            {
                out.push(build_diagnostic(
                    RULE_AUDIO_SYNC,
                    severity,
                    Some(shot.id.clone()),
                    Some([cap.start_frame, pe.min(cap.end_frame)]),
                    vec!["captions".to_owned()],
                    format!(
                        "caption [{}, {}) overlaps previous caption ending at frame {pe}",
                        cap.start_frame, cap.end_frame
                    ),
                    json!({
                        "kind": "caption_overlap",
                        "overlapStart": cap.start_frame,
                        "overlapEnd": pe.min(cap.end_frame),
                    }),
                ));
            }
            prev_cap_end = Some(prev_cap_end.map_or(cap.end_frame, |pe| pe.max(cap.end_frame)));
        }
    }

    if let Some(audio_rel) = input.scene.project.audio_track.as_deref() {
        let p = Path::new(audio_rel);
        let audio_path = if p.is_absolute() {
            p.to_path_buf()
        } else {
            input
                .base_dir
                .map_or_else(|| p.to_path_buf(), |base| base.join(p))
        };
        match probe_audio_duration_ms(&audio_path, input.config.ffmpeg_path.as_deref()) {
            AudioProbeResult::DurationMs {
                duration_ms,
                method,
            } => {
                let video_ms = (f64::from(input.timeline.total_frames) * 1000.0
                    / f64::from(input.timeline.fps.max(1)))
                .round() as u64;
                let delta_ms = video_ms.abs_diff(duration_ms);
                if delta_ms > AUDIO_DURATION_TOL_MS {
                    out.push(build_diagnostic(
                        RULE_AUDIO_SYNC,
                        severity,
                        None,
                        Some([0, input.timeline.total_frames.saturating_sub(1)]),
                        vec![audio_rel.to_owned()],
                        format!(
                            "audio track duration ({duration_ms}ms) differs from timeline ({video_ms}ms) by {delta_ms}ms (> {AUDIO_DURATION_TOL_MS}ms)"
                        ),
                        json!({
                            "audioDurationMs": duration_ms,
                            "videoDurationMs": video_ms,
                            "deltaMs": delta_ms,
                            "toleranceMs": AUDIO_DURATION_TOL_MS,
                            "probeMethod": method,
                        }),
                    ));
                }
            }
            AudioProbeResult::Unavailable { reason } => {
                skipped.push(SkippedCheck {
                    rule_id: RULE_AUDIO_SYNC.to_owned(),
                    reason,
                    detail: format!(
                        "could not probe audio duration for '{audio_rel}'; install ffmpeg/ffprobe or use WAV"
                    ),
                });
            }
        }
    }
}
