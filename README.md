<div align="center">
  <a href="https://github.com/judexlabs/rostra">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/judexlabs/.github/release/brand/judex-mark-dark.svg" />
      <source media="(prefers-color-scheme: light)" srcset="https://raw.githubusercontent.com/judexlabs/.github/release/brand/judex-mark-light.svg" />
      <img alt="Rostra" src="https://raw.githubusercontent.com/judexlabs/.github/release/brand/judex-mark-light.svg" width="48" height="48" />
    </picture>
  </a>
  <h1>Rostra</h1>
  <p><strong>Deterministic 2D/2.5D/3D video compiler, continuity gate, and Control Pack exporter.</strong></p>
  <p>
    <a href="https://rostra.judexlabs.com">Website</a> &#183;
    <a href="https://rostra.judexlabs.com/docs">Docs</a> &#183;
    <a href="INSTALL.md">Install</a> &#183;
    <a href="CHANGELOG.md">Changelog</a> &#183;
    <a href="specs/rules">Rule Specs</a> &#183;
    <a href="plugins/rostra/skills/stage-craft/SKILL.md">Stage-Craft Skill</a> &#183;
    <a href="benchmarks/suite.json">Benchmarks</a> &#183;
    <a href="https://github.com/judexlabs/rostra/releases">Releases</a> &#183;
    <a href="https://github.com/orgs/judexlabs/discussions">Discussions</a>
  </p>
</div>

Rostra compiles declarative Scene IR v1 JSON (`rostra.scene.json`) into frame-accurate 2D, 2.5D, and 3D renders, checks every scene against 18 deterministic geometry, spatial, framing, and continuity rules, caches frames with `BLAKE3`, and exports 5-channel Control Packs alongside optional `ffmpeg`-encoded video. It runs headless from a single Rust CLI binary (`rostra`) or a workspace-sandboxed 8-tool `stdio` MCP server (`rostra mcp`).

> **Status (`0.1.0`):** Pre-release Phase 1 build. Prebuilt GitHub Release binaries, crates.io packages, and npm packages are not yet published; build from source today using the instructions in [INSTALL.md](INSTALL.md).

---

## Why Deterministic Stage Compilation

Generative video workflows and ad-hoc render scripts struggle with the same failure modes—especially when driven by coding agents:

- Floating feet, interpenetrating props, non-manifold meshes, and clipped joints that go unnoticed until final playback.
- Characters shifting identity, scale, or camera side across cuts (breaking the 180-degree axis or jumping velocity).
- Captions colliding with safe areas, low readability contrast, or subjects occluded behind foreground cards.
- Full-sequence re-renders for localized single-shot tweaks to color, gestures, or camera framing.

Rostra turns stage authoring into a closed compiler loop: **author -> check -> inspect / fix -> preview -> render / export**. Agents and humans receive machine-readable diagnostics (`compact`, `json`, or `sarif`) with canonical `Why`, `Implement & Fix`, and `Do NOT` remediation metadata compiled from a single spec source (`specs/rules/`).

## Architecture

| Component | Path | Responsibility |
| :--- | :--- | :--- |
| Scene IR & solver | `crates/rostra-ir` | Scene IR v1 schema validation, profiles, kinematic constraint solving, and `BLAKE3` frame hashing |
| Geometry & rigs | `crates/rostra-geom` | Parametric 3D CSG modeling, watertight manifold validation, stylized humanoid rig, glTF/VRM & SVG puppet import, font resolution, and `.glb`/`.stl`/`.obj` export |
| Continuity gate | `crates/rostra-gate` | 4 profiles, 18 deterministic rules, conservative autofix (4 rules), and `compact`/`json`/`sarif` formatters |
| Headless renderer | `crates/rostra-render` | Headless `wgpu` 3D G-Buffer/beauty passes, `vello_hybrid`/`vello_cpu` 2D compositing, OpenPose `BODY_18`, `BLAKE3` cache, streaming Control Pack writer, and optional `ffmpeg` pipe |
| CLI & MCP server | `crates/rostra-cli` | `rostra` binary (10 subcommands) and workspace-sandboxed `stdio` MCP server (8 tools) |
| TypeScript SDK | `packages/rostra-sdk` | Thin builder SDK (`@judexlabs/rostra`): `createScene`, `serializeScene`, `parametric3d`, `puppet2d`, `stylizedHumanoid`, `shot` |
| Product & Docs Site | `apps/site` | Bilingual (`EN`/`ZH-CN`) docs site deployed to `rostra.judexlabs.com` (Worker `judexlabs-rostra`) with Pagefind and `/llms-full.txt` |
| Rules & Craft Skill | `specs/`, `scripts/build-specs.mjs` | Single-source Markdown specs compiled to `specs/dist/catalog.json` and `plugins/rostra/skills/stage-craft/` |
| Multi-harness plugin | `plugins/rostra` | Manifests for Claude Code, Codex, and Antigravity, MCP configs, concise `rules/AGENTS.md`, and `skills/rostra/SKILL.md` |
| Offline benchmark | `benchmarks/` | 12-task L1–L4 deterministic benchmark suite (`suite.json`) and optional BYO-Agent ablation scorer |

## Quickstart (Build from Source)

Prerequisites: Rust (`>= 1.88`, edition 2024). Optional: `ffmpeg` (for `.mp4`/`.mkv`/`.mov`/`.webm` output; without it, non-strict renders emit lossless PNG frames), hardware GPU (`wgpu` falls back automatically to a software CPU adapter + `vello_cpu` unless `--strict-gpu` is passed), and Node.js `>= 24` with `pnpm@12.30.1` for specs verification and `packages/rostra-sdk`.

```bash
git clone https://github.com/judexlabs/rostra.git
cd rostra
cargo install --path crates/rostra-cli
```

Initialize, validate, and render a starter hybrid project:

```bash
rostra init --template hybrid --profile cinematic-16x9 --out ./demo
rostra check ./demo/rostra.scene.json
rostra inspect ./demo/rostra.scene.json --frames 0 --views 4view --out-dir ./demo/inspect
rostra render ./demo/rostra.scene.json --out ./demo/out.mp4 --control-pack ./demo/cp
```

Add `--strict-env` to fail with exit code `2` when `ffmpeg` (`RST-ENV-001`) or strict font checks (`RST-ENV-003`) fail, and `--strict-gpu` to reject software adapters (`RST-ENV-002`).

See [INSTALL.md](INSTALL.md) for tagged `rostra@<version>` installer usage (`scripts/install.sh`), Linux headless Vulkan setup, and MCP harness wiring.

## CLI Subcommands & Exit Codes

All 10 subcommands ship in the single `rostra` binary:

| Subcommand | Purpose |
| :--- | :--- |
| `rostra init [--profile <p>] [--template 2d\|3d\|hybrid] [--out <dir>]` | Generate `rostra.toml`, `rostra.scene.json`, and starter template assets |
| `rostra check <scene> [--profile <p>] [--format compact\|json\|sarif] [--static-only]` | Run the 18 deterministic geometry, spatial, framing, and continuity gates |
| `rostra fix <scene> [--write \| --dry-run] [--format compact\|json\|sarif]` | Preview (default) or apply conservative fixes for the 4 autofixable rules |
| `rostra inspect <scene> [--frames 0,10] [--views 4view\|camera] [--out-dir <dir>] [--json]` | Render multi-view or camera PNG snapshots plus bounds, visibility, and pose JSON |
| `rostra render <scene> [--out <file\|dir>] [--control-pack <dir>] [--only-frames a..b] [--no-cache]` | Incrementally render video/frames and optional 5-channel Control Pack |
| `rostra export-model <scene> --asset <id> --out <file.{glb,stl,obj}>` | Validate watertight manifold and export a 3D mesh asset |
| `rostra export-scene <scene> --out <file.glb>` | Export the full animated 3D scene as `.glb` |
| `rostra explain <rule-id> [--format compact\|json]` | Print canonical `Why`, `Implement & Fix`, and `Do NOT` metadata for one rule |
| `rostra bench <suite.json> [--ablation <trace.jsonl>] [--out <report.json>]` | Run the offline L1–L4 benchmark suite and optional ablation evaluation |
| `rostra mcp [--workspace <dir>]` | Start the workspace-sandboxed local `stdio` MCP server (8 tools) |

**Deterministic exit codes:** `0` (pass), `1` (gate error, `--max-warnings` exceeded, or watertight export rejection), `2` (parse/input error, missing asset, governance violation, sandbox escape, or strict environment/GPU failure).

## Gate Profiles & 18 Rules

Four built-in profiles tune severities across the 18 rules in `specs/rules/`: `short-vertical`, `cinematic-16x9`, `product-showcase`, and `control-pack`.

| Category | Count | Layer(s) | Rules |
| :--- | :---: | :--- | :--- |
| `geom` | 4 | `static` | `watertight-manifold`, `valid-normals` (autofix), `valid-rig-binding`, `scale-sanity` |
| `spatial` | 5 | `sim` | `grounded-contact` (autofix), `no-interpenetration`, `constraint-residual`, `pose-joint-limits` (autofix), `camera-clearance` |
| `frame` | 4 | `camera`, `rendered` | `subject-in-safe-area`, `subject-visibility`, `shot-scale-consistency`, `readability-contrast` |
| `continuity` | 5 | `timeline` | `actor-identity-lock`, `axis-180-rule`, `jump-cut-guard`, `teleport-velocity`, `audio-lip-sync-bounds` (autofix) |

## Control Pack Output Contract

When `--control-pack <dir>` is passed (or `outputs.controlPack.enabled` is `true`), `ControlPackWriter` streams 1-indexed, 6-digit frame files (`000001.png`, ...) and JSONL rows:

```text
<control-pack-dir>/
├── manifest.json     # schemaVersion, fps, resolution, shots, palettes, frameHashes, backend, resolvedFonts
├── beauty/           # RGBA beauty pass PNGs
├── depth/            # 16-bit grayscale depth PNGs
├── normal/           # RGB world/view normal PNGs
├── mask/             # RGB deterministic cast/prop mask PNGs
├── pose_img/         # RGB OpenPose BODY_18 skeleton PNGs
├── pose.jsonl        # per-frame BODY_18 keypoint JSON records
└── camera.jsonl      # per-frame camera intrinsic/extrinsic JSON records
```

## MCP Server & Multi-Harness Plugin

`plugins/rostra` packages manifests for Claude Code (`.claude-plugin/plugin.json`), Codex (`.codex-plugin/plugin.json`), and Antigravity (`.antigravity-plugin/plugin.json`), MCP configs (`.mcp.json`, `mcp_config.json`), concise end-user rules (`rules/AGENTS.md`), and two skills (`skills/rostra/SKILL.md` and generated `skills/stage-craft/`).

The `rostra mcp` stdio server exposes 8 workspace-sandboxed tools:

- **Verification & discovery:** `rostra_check`, `rostra_list_rules`, `rostra_explain_rule`
- **Repair & inspection:** `rostra_fix`, `rostra_inspect`
- **Rendering & export:** `rostra_render_preview`, `rostra_render_video`, `rostra_export_model`

All path arguments, referenced assets (including external `.gltf` buffer/image URIs and fonts), and symlinked destinations are confined inside the bound workspace root (`RST-SEC-001`), and MCP mode rejects workspace `rostra.toml` / `configPath` `ffmpeg_path` overrides with `RST-SEC-001` (only host `ROSTRA_FFMPEG_PATH` or `PATH` is accepted).

## Verification

```bash
node scripts/build-specs.mjs --check
node --test scripts/build-specs.test.mjs
node tools/release/verify.mjs
node --test tools/release/verify.test.mjs
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
pnpm install --frozen-lockfile
pnpm sdk:check
pnpm sdk:test
pnpm site:build
pnpm site:check
pnpm site:test
```

## Licensing

- **Source code, WGSL shaders, schemas, build scripts, and tooling:** MIT License ([LICENSE](LICENSE)).
- **Specification documents, generated guides, and public benchmark tasks:** Creative Commons Attribution 4.0 International ([LICENSE-DOCS](LICENSE-DOCS)).
- **Trademarks & brand assets:** All Rights Reserved ([NOTICE](NOTICE)).
- **Bundled font subset:** `crates/rostra-geom/assets/Inter-Regular.ttf` under `SIL OFL-1.1` (`crates/rostra-geom/assets/OFL-Inter.txt`).

---

<p align="center">
  Part of <a href="https://judexlabs.com"><strong>Judex Labs</strong></a> &#183;
  <a href="https://github.com/judexlabs">All Projects</a> &#183;
  <a href="https://judexlabs.com/docs">Docs</a> &#183;
  <a href="https://github.com/orgs/judexlabs/discussions">Discussions</a>
</p>
