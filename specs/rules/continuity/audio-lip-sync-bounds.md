---
id: rostra/continuity/audio-lip-sync-bounds
category: continuity
layer: timeline
profiles: [short-vertical, cinematic-16x9, product-showcase, control-pack]
severity: warn
profileSeverities: { product-showcase: off }
autofixable: true
status: active
standards: []
---

## Summary

All viseme lip-sync cues and subtitle intervals must stay inside their owning shot's frame bounds without internal overlap, and total timeline duration must match any attached audio track within `200ms`.

## Why

Out-of-bounds or overlapping visemes freeze or flicker character mouths, while audio/timeline duration skew cuts off voiceover tails or introduces silent dead air at the end of rendered shorts.

## Implement & Fix

- Clamp out-of-range viseme and caption cue intervals to `[0, durationFrames]` and resolve overlaps deterministically (`rostra fix`).
- Keep WAV audio tracks accessible locally for zero-dependency RIFF/WAVE header duration checks; compressed formats (MP3/FLAC/OGG/M4A) probe via `ffprobe`/`ffmpeg` when installed (otherwise emit `AUDIO_PROBE_UNAVAILABLE`, fail-closed under `--strict-env`).
- Adjust the final shot's `durationFrames` (or derive durations from `audioCueStartMs..audioCueEndMs`) so total video duration matches audio within `200ms`.

## Do NOT

- Do not silently ignore `AUDIO_PROBE_UNAVAILABLE` during strict release verification.
- Do not overlap competing viseme phonemes inside the same frame range expecting undefined blending.
