---
title: Assets, Rigs & 2D SVG
description: Parametric 3D CSG modeling, built-in stylized humanoids, VRM 1.0 Phase 1 scope, articulated 2D SVG puppets, and typography font handling.
---

Scene IR v1 defines six asset types under `assets[]`, tagged by `"type"`.

## 1. Parametric 3D CSG (`parametric_3d`)

Built on `manifold-rust`, `parametric_3d` assets guarantee closed, watertight two-manifold solids when primitives and bevels are combined cleanly:

- **Primitives (6):** `box`, `cylinder`, `sphere`, `capsule`, `extrude_2d`, `revolve_2d`
- **Boolean CSG operations (3):** `union`, `diff`, `intersect`
- **Pre-boolean shaping:** `bevel: { radius, segments, selector }` or `chamfer`
- **Transforms & naming:** `offset`, `rotationDeg`, `semanticSelector`, `material: { color, metallic, roughness, emissive }`

```json
{
  "type": "parametric_3d",
  "id": "gear_housing",
  "op": "diff",
  "children": [
    { "primitive": "cylinder", "radius": 0.12, "height": 0.08, "segments": 24 },
    { "primitive": "cylinder", "radius": 0.04, "height": 0.12, "segments": 24 }
  ],
  "material": { "color": "#64748b", "metallic": 0.7, "roughness": 0.35 }
}
```

::: tip Keep bevels before booleans
Apply `bevel` or `chamfer` directly on primitive or `extrude_2d` nodes before running `union`, `diff`, or `intersect` so edges remain strictly two-manifold.
:::

## 2. Stylized Humanoid (`stylized_humanoid`)

Zero-dependency procedural character rig ready for immediate blocking and Control Pack pose extraction:

- **19 standard bones:** `hips`, `spine`, `chest`, `neck`, `head`, `shoulder_l/r`, `upper_arm_l/r`, `lower_arm_l/r`, `hand_l/r`, `upper_leg_l/r`, `lower_leg_l/r`, `foot_l/r`
- **12 standard expression / viseme slots:** `neutral`, `happy`, `angry`, `sad`, `surprised`, `blink`, `aa`, `ih`, `ou`, `ee`, `oh`, `sil`
- **Customization:** `heightMeters` (default `1.65`), `headRatio`, `bodyType`, `hairPreset`, `outfitPreset`, `palette: { skin, hair, primary, secondary, accent }`, `accessories`, `faceStyle`.

## 3. External glTF 2.0 & VRM 1.0 (`gltf_vrm`)

Import rigged characters and props from `.glb` or `.gltf` (including external buffer and image URIs sandboxed within the workspace in MCP mode).

::: warning Phase 1 VRM support scope
Rostra maps VRM 1.0 humanoid bones (19 standard bones), expression morph target binds (12 standard slots), and base PBR textures, then shades them with Rostra's deterministic `toon-clean` / `toon-editorial` / `minimal-pbr` pipelines. **`VRMC_springBone` (hair/cloth physics) and `VRMC_materials_mtoon` are intentionally ignored in Phase 1, and VRM 0.x assets are not supported.**
:::

Keep `contentHash` pinned on `gltf_vrm` assets so silent file swaps are caught immediately by `rostra/continuity/actor-identity-lock`.

## 4. Articulated 2D SVG Puppets (`puppet_2d`) & Vectors (`vector_2d`)

Rostra parses SVG markup via XML preprocessing + `usvg` while preserving `data-part`, `data-layer`, and `id` metadata:

- Bind hierarchical 2D rotation joints in `joints[]` (`name`, `parent`, `pivot`, `minAngleDeg`, `maxAngleDeg`).
- Declare discrete layer swap slots in `variants` (e.g. `{ "mouth": ["mouth_neutral", "mouth_happy"] }`) and switch them per frame via `variantKeyframes`.
- Set `cardMode: true` to place the puppet as a 2.5D card inside 3D space (rasterized via `vello_hybrid` or `vello_cpu`), or `false` to composite in the 2D overlay pass.
- Generates `parry2d` collision proxies for overlap gating.

## 5. Typography & Subtitles (`typography`)

Render crisp dynamic titles and captions in either 2D overlay or 2.5D card mode (`cardMode`):

- Bundles a static `Inter-Regular.ttf` Latin subset (`SIL OFL-1.1`) for zero-network determinism.
- Supply custom fonts (for example CJK typefaces) through `fontPath` or `project.fontDirs`.
- Font file bytes are folded into the `BLAKE3` frame cache key so replacing a `.ttf` invalidates only affected frames.
- Under `--strict-env`, font fallback or missing glyphs fail closed with `RST-ENV-003` (exit `2`).
