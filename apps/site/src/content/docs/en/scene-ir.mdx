---
title: Scene IR v1 & Profiles
description: Top-level rostra.scene.json structure, delivery profiles, right-handed metric coordinates, integer-frame timelines, and rostra.toml governance.
---

Every Rostra project is defined by two separated files:

- **`rostra.scene.json`** — portable, declarative Scene IR v1 describing assets, cast identities, constraints, shots, look, and outputs.
- **`rostra.toml`** — local workspace configuration controlling `cache_dir`, `default_profile`, governance `mode` (`agent` vs `human`), and CLI-only `ffmpeg_path`.

## Top-Level Scene IR v1 Structure

```json
{
  "schemaVersion": "1.0",
  "project": {
    "name": "starter-hybrid",
    "profile": "cinematic-16x9",
    "seed": 42,
    "fps": 24,
    "resolution": [1920, 1080],
    "pixelsPerUnit": 100.0
  },
  "look": {
    "preset": "toon-editorial",
    "toneMapping": "agx",
    "lighting": "studio-three-point",
    "backgroundColor": "#181c24",
    "outline": { "enabled": true, "widthPx": 1.5, "color": "#0b0d12" }
  },
  "assets": [],
  "cast": [],
  "constraints": [],
  "shots": [],
  "outputs": {
    "beauty": { "format": "mp4", "path": "out/final.mp4" },
    "controlPack": { "enabled": false, "dir": "out/control-pack" }
  },
  "exemptPairs": []
}
```

## Delivery & Gate Profiles

Select `project.profile` explicitly to tune default dimensions, frame rate, safe-area margins, and rule severities:

| Profile | Default Resolution | Default FPS | Safe Margins | Rule Overrides |
| --- | --- | --- | --- | --- |
| `short-vertical` | `1080×1920` | `30` | top `8%`, left `5%`, right `12%`, bottom `20%` | All 18 active |
| `cinematic-16x9` | `1920×1080` | `24` | `5%` all edges | All 18 active |
| `product-showcase` | `1920×1080` | `30` | `5%` all edges | `axis-180-rule` and `audio-lip-sync-bounds` default `off` |
| `control-pack` | Project-defined | `30` | `0%` (unclipped) | `readability-contrast` defaults `off` |

## Coordinate System & Units

- **3D handedness:** Right-handed glTF/VRM coordinates (`+X` right, `+Y` up, `+Z` forward).
- **Units:** Meters (`m`). Convert millimeter CAD dimensions by dividing by `1000`.
- **Rotations:** Degree-based Euler angles (`rotationDeg: [x, y, z]`) applied in `YXZ` order, or explicit unit quaternions (`rotationQuat: [x, y, z, w]`).
- **2D / 2.5D mapping:** Explicit `pixelsPerUnit` (default `100.0`, mapping `1080×1920` pixels to `10.8m × 19.2m` centered with `+Y` up).

## Identity-Locked `cast` Table

Declare each recurring character once in top-level `cast` so `rostra/continuity/actor-identity-lock` enforces consistent asset hash, baseline height, and instance mask color across every shot:

```json
{
  "actorId": "lead",
  "assetId": "hero_rig",
  "heightMeters": 1.65,
  "maskColorHex": "#22c55e",
  "allowedCostumes": ["casual", "formal"]
}
```

When `maskColorHex` is omitted, Rostra derives a deterministic non-black hex color from `BLAKE3(actorId)`.

## Integer-Frame Timeline

Shots execute contiguously using exact integer frames (`durationFrames`). Alternatively, you can derive integer duration from audio cue boundaries (`audioCueStartMs` and `audioCueEndMs`), rounded cleanly against `project.fps`. Deterministic per-frame noise seeds are drawn sequentially from `ChaCha8Rng` initialized with `project.seed`.

## Governance Modes (`rostra.toml`)

```toml
cache_dir = ".rostra/cache"
default_profile = "cinematic-16x9"
mode = "agent"
```

- **`agent` mode (default):** Prevents downgrading or disabling `error`-level gate rules via local config overrides.
- **`human` mode:** Allows explicit rule overrides when intentionally configuring a project template or testing edge cases.
