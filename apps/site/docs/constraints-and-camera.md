---
title: Constraints, Actions & Camera
description: Single-pass topological constraint solving, 10 procedural humanoid action primitives, 7 camera rig modes, easing curves, and lip-sync cues.
---

Rostra resolves authored keyframes and declarative constraints in a single deterministic topological pass per integer frame (`crates/rostra-ir`).

## 7 Spatial & Framing Constraints

| Constraint `type` | Purpose |
| --- | --- |
| `on_ground` | Grounds entity's lowest posed vertex on `Y = 0` (`mode: "per_frame"` or `"rest"`; set `airborne: true` for intentional jumps) |
| `on_top_of` | Stacks `entityId` flush atop `supportId` with optional `offset` |
| `attach_to` | Attaches `entityId` to `parentId` (optional `bone` socket or `semanticFace`, `offset`, `rotationDeg`); automatically exempts the pair from interpenetration |
| `face_target` | Orients `entityId` toward `targetId` |
| `frame_subject` | Frames `actorId` to a target `ShotScale` with optional `ruleOfThirds` and `padding` |
| `keep_clearance` | Assertion gate enforcing `minMeters` separation between `entityA` and `entityB` |
| `avoid_occlusion` | Enforces minimum fractional visibility (`minVisibility`, default `0.75`) for `subjectId` |

::: info Acyclic support chains
Give each entity one authoritative parent per shot (for example either `attach_to` a hand bone or `on_top_of` a table). Circular dependencies report a residual error under `rostra/spatial/constraint-residual` (tolerance `5mm`).
:::

Use `entity.role` (`hero`, `prop`, `floor`, `backdrop`, `background`) to prevent floors and backdrops from triggering camera clearance violations. Use `contactIntent: "sit"` (relaxes hip/leg compression tolerance to `15mm`) or `exemptPairs: [["a", "b"]]` for deliberate contact.

## 10 Procedural Humanoid Actions

Attach blendable `actions[]` clips (`primitive`, `startFrame`, `endFrame`, `weight`, `speed`, optional `targetId`) directly to any humanoid stage entry:

`idle_breath`, `walk_cycle`, `wave`, `point_at`, `nod`, `shake_head`, `sit`, `turn_to`, `hold_prop`, `present_gesture`.

Action clips blend deterministically with `project.seed` phase variation and can be overridden or refined with explicit `boneKeyframes` (`YXZ` degrees or unit quaternions).

## 7 Camera Modes & Shot Scales

Configure `shot.camera.mode`:

| Mode | Description |
| --- | --- |
| `static` | Fixed `position`, `target`, `up`, and `fovDeg` (default `45`) |
| `dolly` | Linear/eased interpolation from `position`/`target` to `endPosition`/`endTarget` |
| `pan` | Fixed camera sweeping toward `endTarget` |
| `orbit` | Circular sweep around `orbitCenter` at `orbitRadius` from `startAngleDeg` to `endAngleDeg` |
| `arc` | Curved trajectory between angles and framing points |
| `auto_frame` | Automatically frames `subjectId` to the declared `scale` and optional `ruleOfThirds` |
| `orthographic` | Parallel projection sized by `orthoHeight` |

Supported easing curves (`easing`): `linear`, `ease_in`, `ease_out`, `ease_in_out`, `step`.

### Standard Shot Scale Bands (`scale`)

| Scale | Vertical Screen-Height Ratio | Typical Use |
| --- | --- | --- |
| `ecu` | `0.85–1.15` | Extreme close-up detail |
| `cu` | `0.55–0.85` | Close-up emotion or product hero |
| `mcu` | `0.38–0.58` | Medium close-up dialogue |
| `ms` | `0.25–0.42` | Medium shot upper body |
| `ws` | `0.08–0.28` | Wide establishing shot |

## Visemes & Captions

- Attach phoneme lip-sync cues on a character's `visemes[]` (`phoneme`, `startFrame`, `endFrame`, `weight`).
- Attach subtitle cues on `shot.captions[]` (`text`, `startFrame`, `endFrame`, optional `assetId`).
- Keep all cues strictly inside `[0, durationFrames]` without overlap (`rostra/continuity/audio-lip-sync-bounds` is autofixable via `rostra fix`).
