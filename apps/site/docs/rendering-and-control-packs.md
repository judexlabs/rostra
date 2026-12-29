---
title: Rendering & Control Packs
description: Headless wgpu beauty/G-Buffer shaders, vello 2D compositing, CPU fallback, BLAKE3 frame caching, ffmpeg video piping, and the 5-channel Control Pack contract.
---

`crates/rostra-render` renders Scene IR timelines completely headlessly using `wgpu` for 3D G-Buffer/beauty passes and `vello_hybrid` / `vello_cpu` for 2D vector, SVG card, and typography compositing.

## Look, Lighting & Tone Mapping

| Setting | Supported Values |
| --- | --- |
| `look.preset` | `toon-clean`, `toon-editorial` (adds screen-space Sobel outline), `minimal-pbr` (GGX + procedural studio IBL + 9-tap PCF shadows) |
| `look.lighting` | `studio-three-point`, `soft-daylight`, `rim-dramatic`, `flat` |
| `look.toneMapping` | `agx` (default), `linear`, `reinhard` |
| `look.outline` | `{ enabled, widthPx, color }` |

## Headless GPU & Automatic Software Fallback

- When a hardware GPU adapter is available, Rostra renders with hardware `wgpu` and `vello_hybrid`.
- On headless machines without a GPU (for example CI runners with Mesa Lavapipe), Rostra automatically falls back to a CPU software adapter and `vello_cpu` and records the active backend in `manifest.json`.
- Pass `--strict-gpu` (or `strictGpu: true` in MCP) to reject software adapters with `RST-ENV-002` (exit `2`).

## Incremental `BLAKE3` Frame Cache

Every frame computes a deterministic `BLAKE3` hash covering scene parameters, evaluated entity transforms, camera intrinsics/extrinsics, asset content hashes, and resolved font file bytes.

- Localized edits (such as tweaking one prop's color, one shot's camera angle, or one shot's gesture) only re-render invalidated frames—achieving `>= 80%` cache hits on Rostra's L3 benchmark tasks.
- Pass `--no-cache` to force a full clean render, or `--only-frames a..b` to render a targeted slice.

## 5-Channel Control Pack Contract

Enable via `--control-pack <dir>` or `outputs.controlPack.enabled: true`. `ControlPackWriter` streams 1-indexed, 6-digit filenames (`000001.png`, ...) and aligned JSONL records:

```text
<control-pack-dir>/
├── manifest.json     # schemaVersion, fps, resolution, shots, palettes, frameHashes, backend, resolvedFonts
├── beauty/           # RGBA beauty pass PNGs
├── depth/            # 16-bit grayscale depth PNGs
├── normal/           # RGB world/view normal PNGs
├── mask/             # RGB deterministic cast/prop mask PNGs
├── pose_img/         # RGB OpenPose BODY_18 skeleton PNGs
├── pose.jsonl        # per-frame BODY_18 2D/3D keypoint JSON records
└── camera.jsonl      # per-frame camera intrinsic/extrinsic JSON records
```

::: tip Deterministic actor masks & BODY_18
Each actor keeps a locked non-black mask color derived from `BLAKE3(actorId)` (or `cast[].maskColorHex`) across every cut. Synthetic head keypoints (`nose`, `r_eye`, `l_eye`, `r_ear`, `l_ear`) scale linearly with entity scale and flag `synthetic: true` in `pose.jsonl`.
:::

## Optional `ffmpeg` Stdin Pipe

When rendering to `.mp4`, `.mkv`, `.mov`, or `.webm`, Rostra streams raw RGBA frames directly into `ffmpeg` over `stdin` and optionally muxes `project.audioTrack`.

- If `ffmpeg` is unavailable in non-strict mode, video encoding is cleanly reported as `skipped` (`FFMPEG_UNAVAILABLE`) and lossless PNG frames are written instead.
- Pass `--strict-env` to fail closed with `RST-ENV-001` (exit `2`).
- Note: Rostra does not synthesize TTS audio or automatically align speech to visemes; supply external audio files and frame-bounded `visemes[]` cues.
