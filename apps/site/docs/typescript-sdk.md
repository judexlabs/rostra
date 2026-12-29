---
title: TypeScript SDK & Troubleshooting
description: Install and use the @judexlabs/rostra immutable Scene IR v1 builder SDK and diagnose common exit, sandbox, font, GPU, and ffmpeg errors.
---

`@judexlabs/rostra` (`packages/rostra-sdk`, v<ProductVersion product="rostra" artifact="sdk" />) is a thin, immutable TypeScript builder SDK that emits canonical Scene IR v1 JSON (`rostra.scene.json`).

## Install

```bash
pnpm add @judexlabs/rostra
# or
npm install @judexlabs/rostra
```

## Verify & Test Locally

```bash
pnpm install --frozen-lockfile
cargo build --bin rostra
pnpm sdk:build
pnpm sdk:check
pnpm sdk:test
```

## Builder API Example

Every builder deep-clones nested arrays and objects on `.build()` so shots, cameras, and CSG subtrees can be reused safely without accidental mutation:

```ts
import {
  createScene,
  parametric3d,
  puppet2d,
  serializeScene,
  shot,
  stylizedHumanoid,
  vector2d,
} from '@judexlabs/rostra';

const housing = parametric3d('gear_housing')
  .op('diff')
  .child(
    parametric3d('outer')
      .cylinder(0.12, 0.08, 24)
      .offset([0, 0.04, 0])
      .semanticSelector('outer_body'),
  )
  .child(parametric3d('bore').cylinder(0.04, 0.12, 24).offset([0, 0.04, 0]))
  .material({ color: '#64748b', metallic: 0.7, roughness: 0.35 });

const host = stylizedHumanoid('host_rig').height(1.65).hair('short').outfit('casual');

const badge = puppet2d('badge')
  .svgPath('assets/badge.svg')
  .size(180, 260)
  .cardMode(true)
  .variant('mouth', ['mouth_neutral', 'mouth_happy']);

const backdrop = vector2d('bg_diagram')
  .svgPath('assets/backdrop.svg')
  .size(1920, 1080);

const scene = createScene('sdk-demo')
  .profile('cinematic-16x9')
  .seed(42)
  .fps(24)
  .resolution(1920, 1080)
  .asset(housing)
  .asset(host)
  .asset(badge)
  .asset(backdrop)
  .cast({ actorId: 'host', assetId: 'host_rig', heightMeters: 1.65, maskColorHex: '#22c55e' })
  .constraint({ type: 'on_ground', entityId: 'host', mode: 'rest' })
  .shot(
    shot('shot_01')
      .durationFrames(24)
      .scale('ms')
      .primarySubject('host')
      .camera({ mode: 'static', position: [0.2, 1.35, 5.5], target: [0, 0.85, 0], fovDeg: 42 })
      .stage({ entityId: 'host', actorId: 'host', role: 'hero', position: [0, 0, 0] }),
  )
  .controlPack(true, 'out/control-pack');

const json = serializeScene(scene);
```

## Troubleshooting

| Symptom / Code | Cause | Fix |
| --- | --- | --- |
| Exit `1` on `rostra check` | Error-level gate failure or `--max-warnings` exceeded | Inspect diagnostics JSON, run `rostra explain <rule-id>`, preview `rostra fix`, or adjust the scene |
| Exit `1` on `rostra export-model` | Mesh failed watertight two-manifold validation | Apply `bevel`/`chamfer` before CSG booleans and remove zero-area or open faces |
| `RST-SEC-001` (exit `2`) | Path, symlink, external glTF URI, font dir, cache dir, or MCP `ffmpeg_path` escaped workspace root | Keep all inputs/outputs inside the workspace root; set `ROSTRA_FFMPEG_PATH` on the host instead of `rostra.toml` in MCP mode |
| `RST-ENV-001` (exit `2`) | `ffmpeg` missing or invalid under `--strict-env` | Install `ffmpeg` or set `ROSTRA_FFMPEG_PATH`; or omit `--strict-env` for lossless PNG frames |
| `RST-ENV-002` (exit `2`) | No hardware GPU adapter under `--strict-gpu` | Install Vulkan hardware drivers or omit `--strict-gpu` to use automatic software fallback (`vello_cpu`) |
| `RST-ENV-003` (exit `2`) | Font fallback or missing glyph under `--strict-env` | Supply a `.ttf`/`.otf` covering all rendered characters via `fontPath` or `project.fontDirs` |
| `AUDIO_PROBE_UNAVAILABLE` | Compressed audio (`mp3`, `flac`, `ogg`, `m4a`) probed without `ffprobe`/`ffmpeg` | Convert audio to uncompressed RIFF/WAV for zero-dependency probing or install `ffmpeg` |
