---
name: rostra
description: Verify, inspect, conservatively auto-fix, preview, render, and export 2D/2.5D/3D Rostra scenes through the CLI or sandboxed stdio MCP server.
---

# Rostra Tool Workflow

Use this skill alongside `stage-craft` (which teaches scene authoring discipline). Run the deterministic closed loop instead of guessing layout, occlusion, or continuity from code alone.

## Closed-Loop Workflow

1. **Author (`stage-craft`):** Pick `project.profile`, declare `assets`, lock `cast` identities, stage topological constraints, and author `shots` in `rostra.scene.json`.
2. **Gate (`rostra_check`):** Validate geometry, spatial clearances, framing, and cross-shot continuity. Inspect every diagnostic's `evidence`, `why`, `fix`, and `doNot` fields. Pass `staticOnly: true` for fast structural iteration, then rerun with rendered metrics enabled.
3. **Repair & Diagnose (`rostra_fix` / `rostra_inspect`):**
   - Call `rostra_fix` first with default `write: false` to preview deterministic fixes for the 4 autofixable rules (`valid-normals`, `grounded-contact`, `pose-joint-limits`, `audio-lip-sync-bounds`). Pass `write: true` with `path` only after reviewing the diff.
   - Call `rostra_inspect` (`views: "4view"` or `"camera"`) to inspect world bounding boxes, fractional `visibilityRatio`, occluder IDs, camera matrices, OpenPose `BODY_18` keypoints, and rendered snapshots.
4. **Preview (`rostra_render_preview`):** Render a single low-resolution frame and verify all 4 PNG channels (`beauty`, `depth`, `mask`, `pose`) before committing to full sequence output.
5. **Render & Export (`rostra_render_video` / `rostra_export_model`):** Render the cached sequence (and optional 5-channel Control Pack) with `BLAKE3` incremental reuse, or export watertight `.glb`, `.stl`, or `.obj` meshes.

## MCP Tools (`rostra mcp`)

| Tool                    | Key Arguments                                                               | Purpose                                                                 |
| :---------------------- | :-------------------------------------------------------------------------- | :---------------------------------------------------------------------- |
| `rostra_check`          | `path` or `scene`, `profile`, `configPath`, `mode`, `staticOnly`, `sampleStep`, `strictGpu`, `strictEnv` | Run all 18 deterministic gates and return diagnostics JSON              |
| `rostra_fix`            | `path` or `scene`, `write` (default `false`), `profile`, `configPath`, `mode`, `staticOnly` | Preview or save conservative fixes for the 4 autofixable rules          |
| `rostra_inspect`        | `path` or `scene`, `frames`, `views` (`4view`\|`camera`), `outDir`, `strictGpu` | Render camera/4view snapshots plus bounds, visibility, and pose JSON    |
| `rostra_render_preview` | `path` or `scene`, `frame`, `width`, `height`, `outDir`, `strictGpu`, `strictEnv` | Single low-res frame returning `beauty`, `depth`, `mask`, `pose` PNGs   |
| `rostra_render_video`   | `path` or `scene`, `outPath`, `controlPackDir`, `cacheDir`, `onlyFrames`, `noCache`, `strictEnv`, `strictGpu` | Incrementally render video/frames and optional 5-channel Control Pack   |
| `rostra_export_model`   | `path` or `scene`, `assetId`, `outPath` (`.glb`\|`.stl`\|`.obj`)            | Validate watertightness and export a 3D asset mesh                      |
| `rostra_explain_rule`   | `ruleId`                                                                    | Return canonical `Why`, `Implement & Fix`, and `Do NOT` metadata        |
| `rostra_list_rules`     | `profile`, `category`, `layer`                                              | Filter the 18-rule catalog with profile-resolved effective severities   |

## Sandbox & Environment Codes

- **`RST-SEC-001`:** All tool path arguments, scene-referenced files (`audioTrack`, `fontPath`, `fontDirs`, `gltf_vrm.path` and external `.gltf` buffer/image URIs, `svgPath`, `configPath`, `outPath`, `outDir`, `controlPackDir`, `cacheDir`), and symlinked destinations are confined strictly inside the bound MCP workspace root. MCP mode also disallows workspace `rostra.toml` `ffmpeg_path` overrides and uses host `ROSTRA_FFMPEG_PATH` or `PATH` only. Never work around traversal or symlink rejections.
- **`RST-ENV-001`:** Missing `ffmpeg` under `strictEnv: true` (default mode falls back to lossless PNG frames with explicit report status).
- **`RST-ENV-002`:** Missing hardware GPU adapter under `strictGpu: true` (default mode falls back to software rendering with explicit backend status).
- **`RST-ENV-003`:** Strict font fallback or missing glyph under `strictEnv: true`.

## CLI Parity

Every MCP workflow maps directly to CLI subcommands: `rostra check`, `rostra fix [--write]`, `rostra inspect`, `rostra render`, `rostra export-model`, `rostra explain`, and `rostra mcp [--workspace <dir>]`. Exit codes are `0` (pass), `1` (gate or watertight rejection), and `2` (input, asset, governance, sandbox, or strict environment error).
