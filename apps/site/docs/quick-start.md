---
title: Quick Start
description: Initialize a hybrid 2D/3D Rostra project, run continuity gates, inspect 4-view snapshots, preview fixes, and render a Control Pack.
---

This walkthrough takes you through the complete closed compiler loop using the built-in `hybrid` starter template (combining a stylized 3D humanoid, a parametric prop, and a 2.5D SVG puppet).

<DocsSteps>

1. **Initialize a starter project**

     Choose `2d`, `3d`, or `hybrid` and a delivery profile (`short-vertical`, `cinematic-16x9`, `product-showcase`, or `control-pack`):

     ```bash
     rostra init --template hybrid --profile cinematic-16x9 --out ./demo
     ```

     This generates `demo/rostra.toml`, `demo/rostra.scene.json`, and `demo/assets/puppet.svg`.

  2. **Run all 18 deterministic gates**

     ```bash
     rostra check ./demo/rostra.scene.json
     ```

     Use `--static-only` for instant structural iteration without rendering, or `--format json` / `--format sarif` for CI and agent consumption. Exit code `0` means zero errors.

  3. **Inspect multi-view snapshots and visibility metrics**

     ```bash
     rostra inspect ./demo/rostra.scene.json \
       --frames 0 \
       --views 4view \
       --out-dir ./demo/inspect \
       --json
     ```

     `rostra inspect` emits PNG snapshots alongside world bounding boxes, fractional `visibilityRatio`, occluder entity IDs, camera matrices, and OpenPose `BODY_18` keypoints.

  4. **Preview conservative autofixes**

     `rostra fix` defaults to dry-run preview. Review the proposed changes for the <UpstreamCount source="rostra" metric="autofixRules" /> autofixable rules before passing `--write`:

     ```bash
     rostra fix ./demo/rostra.scene.json
     rostra fix ./demo/rostra.scene.json --write
     ```

  5. **Render video and a 5-channel Control Pack**

     ```bash
     rostra render ./demo/rostra.scene.json \
       --out ./demo/out.mp4 \
       --control-pack ./demo/cp
     ```

     If `ffmpeg` is not installed, non-strict mode skips encoding and emits lossless PNG frames alongside the complete `demo/cp/` directory (`manifest.json`, `beauty/`, `depth/`, `normal/`, `mask/`, `pose_img/`, `pose.jsonl`, `camera.jsonl`). Add `--strict-env` to fail closed if `ffmpeg` or required fonts are missing.

</DocsSteps>

## Explain Any Rule

Every diagnostic carries canonical `Why`, `Implement & Fix`, and `Do NOT` metadata compiled from `specs/rules/`:

```bash
rostra explain rostra/spatial/no-interpenetration
rostra explain rostra/frame/subject-visibility --format json
```

## Export Watertight 3D Assets

Validate watertight two-manifoldness and export parametric solids or the full animated scene:

```bash
rostra export-model ./demo/rostra.scene.json --asset pedestal --out ./demo/pedestal.glb
rostra export-scene ./demo/rostra.scene.json --out ./demo/scene.glb
```

Supported single-asset export formats are `.glb`, `.stl`, and `.obj`. Non-manifold meshes are rejected with exit code `1`.

## Next Steps

- Explore [Scene IR v1 & Profiles](/docs/scene-ir) to author custom shots and constraints.
- Review [Assets, Rigs & 2D SVG](/docs/assets-and-rigs) for CSG trees, VRM 1.0 scope, and puppet variants.
- Connect [MCP & Agent Plugins](/docs/mcp-and-plugins) to drive Rostra directly from Claude Code, Codex, or Antigravity.
