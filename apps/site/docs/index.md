---
title: Rostra Documentation
description: Deterministic 2D/2.5D/3D video compiler, 18-rule continuity gate, headless wgpu/Vello renderer, and 5-channel Control Pack exporter.
---

Rostra compiles declarative Scene IR v1 JSON (`rostra.scene.json`) into frame-accurate 2D, 2.5D, and 3D renders, checks every scene against <UpstreamCount source="rostra" metric="rules" /> deterministic quality gates, caches frames with `BLAKE3`, and exports 5-channel Control Packs alongside optional `ffmpeg`-encoded video. It runs headless from a single Rust CLI binary (`rostra` v<ProductVersion product="rostra" artifact="cli" />) or a workspace-sandboxed <UpstreamCount source="rostra" metric="mcpTools" />-tool `stdio` MCP server (`rostra mcp`), with the `@judexlabs/rostra` v<ProductVersion product="rostra" artifact="sdk" /> TypeScript builder SDK available on npm.

## Closed-Loop Workflow

Instead of asking coding agents to guess spatial alignment, occlusion, or continuity from code, Rostra turns stage authoring into a deterministic compiler loop:

<DocsSteps>

1. **Author** a declarative `rostra.scene.json` (by hand, via `rostra init`, or with the TypeScript Builder SDK) declaring profiles, assets, identity-locked `cast`, topological constraints, and shots.
  2. **Gate** with `rostra check` (or `rostra_check`) across geometry, spatial, framing, and cross-shot continuity rules.
  3. **Inspect & Fix** with `rostra inspect` (4-view or camera PNG snapshots plus bounds, visibility ratios, and occluders) and `rostra fix` (dry-run preview by default for the <UpstreamCount source="rostra" metric="autofixRules" /> autofixable rules).
  4. **Preview** a single low-resolution frame (`beauty`, `depth`, `mask`, `pose`) via `rostra_render_preview` before committing to full sequences.
  5. **Render & Export** cached video or PNG sequences, 5-channel Control Packs, or watertight `.glb` / `.stl` / `.obj` meshes.

</DocsSteps>

## Workspace Architecture

| Component | Path | Responsibility |
| --- | --- | --- |
| Scene IR & solver | `crates/rostra-ir` | Scene IR v1 schema validation, <UpstreamCount source="rostra" metric="profiles" /> profiles, single-pass kinematic constraint solving, and `BLAKE3` frame hashing |
| Geometry & rigs | `crates/rostra-geom` | Parametric 3D CSG modeling (`manifold-rust`), watertight checks, stylized humanoid rig, glTF/VRM 1.0 & SVG puppet import, font resolution, and `.glb`/`.stl`/`.obj` export |
| Continuity gate | `crates/rostra-gate` | <UpstreamCount source="rostra" metric="rules" /> deterministic rules, <UpstreamCount source="rostra" metric="autofixRules" /> conservative autofixers, and `compact`/`json`/`sarif` formatters |
| Headless renderer | `crates/rostra-render` | Headless `wgpu` G-Buffer and beauty passes, `vello_hybrid`/`vello_cpu` 2D compositing, OpenPose `BODY_18`, `BLAKE3` cache, streaming Control Pack writer, and optional `ffmpeg` pipe |
| CLI & MCP server | `crates/rostra-cli` | Single `rostra` binary (<UpstreamCount source="rostra" metric="cliSubcommands" /> subcommands) and workspace-sandboxed `stdio` MCP server (<UpstreamCount source="rostra" metric="mcpTools" /> tools) |
| TypeScript SDK | `packages/rostra-sdk` | Thin immutable Scene IR v1 builder (`@judexlabs/rostra`) |
| Rules & Craft Skill | `specs/`, `scripts/build-specs.mjs` | Single-source Markdown rule specs compiled to `specs/dist/catalog.json` and `plugins/rostra/skills/stage-craft/` |
| Multi-harness plugin | `plugins/rostra` | Manifests for Claude Code, Codex, and Antigravity, MCP configs, concise `rules/AGENTS.md`, and skills |
| Offline benchmark | `benchmarks/` | <UpstreamCount source="rostra" metric="benchmarkTasks" />-task L1–L4 deterministic benchmark suite (`suite.json`) and offline BYO-Agent ablation scorer |

## Where to Go Next

<DocsCardGrid>
<DocsCard title="Installation" icon="rocket" href="/docs/installation">

Install via `install.sh`, `cargo install rostra-cli`, or source, and configure headless Linux Vulkan (Lavapipe) and `ffmpeg`.

</DocsCard>
  <DocsCard title="Quick Start" icon="open-book" href="/docs/quick-start">

Scaffold a starter hybrid project and run `check`, `inspect`, `fix`, and `render`.

</DocsCard>
  <DocsCard title="Scene IR v1 & Profiles" icon="document" href="/docs/scene-ir">

Learn the coordinate system, delivery profiles, integer-frame timeline, and `rostra.toml` governance.

</DocsCard>
  <DocsCard title="Quality Gate (18 Rules)" icon="approve-check" href="/docs/rules">

Browse the full rule matrix, profile overrides, autofix rules, and remediation guidance.

</DocsCard>
</DocsCardGrid>
