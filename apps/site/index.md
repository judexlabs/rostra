---
layout: home
title: Rostra — Deterministic 2D/2.5D/3D Video Compiler & Continuity Gate
description: Compile declarative Scene IR v1 JSON into frame-accurate 2D/2.5D/3D renders, enforce 18 deterministic continuity gates, cache frames with BLAKE3, and export 5-channel Control Packs.

hero:
  name: Rostra
  text: Deterministic staging &amp; rendering for coding agents.
  tagline: Compile declarative Scene IR v1 JSON into frame-accurate 2D, 2.5D, and 3D renders, enforce 18 deterministic continuity rules, cache frames with BLAKE3, and stream 5-channel Control Packs from a single Rust CLI or sandboxed stdio MCP server.
  actions:
    - theme: brand
      text: Explore Showcase
      link: /showcase
    - theme: alt
      text: Read Docs
      link: /docs
    - theme: alt
      text: Install Rostra
      link: '#install'

features:
  - title: Scene IR v1 &amp; Kinematics
    details: JSON Schema validation, 4 delivery profiles, single-pass topological constraints (on_ground, on_top_of, attach_to, face_target, frame_subject), integer-frame timelines, and locked actor mask palettes.
  - title: 18-Rule Continuity Gate
    details: Static watertightness, outward normals, rig bindings, collision clearances, safe areas, pixel-level occlusion visibility, WCAG caption contrast, 180-degree axis, jump cuts, and audio/viseme bounds with 4 conservative autofixers.
  - title: Headless wgpu / Vello &amp; Cache
    details: Toon clean, Sobel-outlined editorial, and minimal-PBR beauty passes with automatic CPU software fallback (vello_cpu), BLAKE3 incremental frame caching including font-byte invalidation, and optional ffmpeg stdin piping.
  - title: Control Packs &amp; Sandboxed MCP
    details: Stream 1-indexed 5-channel Control Packs (beauty, depth, normal, mask, OpenPose BODY_18) alongside JSONL pose/camera logs, driven by 10 CLI subcommands or 8 workspace-sandboxed stdio MCP tools.
---

## Install Rostra {#install}

Rostra ships as the native `rostra` CLI (<ProductVersion product="rostra" artifact="cli" />, <UpstreamCount source="rostra" metric="cliSubcommands" /> subcommands + <UpstreamCount source="rostra" metric="mcpTools" /> stdio MCP tools) and the `@judexlabs/rostra` TypeScript SDK (<ProductVersion product="rostra" artifact="sdk" />), enforcing <UpstreamCount source="rostra" metric="rules" /> deterministic quality gates across <UpstreamCount source="rostra" metric="profiles" /> delivery profiles.

::: code-group

```sh [install.sh]
curl -fsSL https://github.com/judexlabs/rostra/releases/latest/download/install.sh | sh
rostra init --template hybrid --profile cinematic-16x9 --out ./demo
rostra check ./demo/rostra.scene.json
rostra inspect ./demo/rostra.scene.json --frames 0 --views 4view --out-dir ./demo/inspect
rostra render ./demo/rostra.scene.json --out ./demo/out.mp4 --control-pack ./demo/cp
```

```sh [Cargo]
cargo install rostra-cli
rostra --version
```

```sh [TS SDK]
pnpm add @judexlabs/rostra
```

```json [MCP]
{
  "mcpServers": {
    "rostra": {
      "command": "rostra",
      "args": ["mcp"]
    }
  }
}
```

:::

::: tip Verified downloads &amp; automatic fallback
`install.sh` verifies mandatory SHA-256 checksums and inspects tar entry types before extraction (Windows `x86_64` `.zip` archives ship on GitHub Releases). `ffmpeg` and a hardware GPU are optional: non-strict renders emit lossless PNG frames and fall back to CPU software rendering automatically. See [Installation](/docs/installation) for Lavapipe and strict-env flags.
:::

## 5-Channel Control Pack Contract

`ControlPackWriter` emits 6-digit 1-indexed frames (`000001.png`, ...) with aligned pose and camera logs for downstream ControlNet pipelines, alongside a deterministic [interactive showcase](/showcase) of rendered 2D, 3D, and Hybrid scenes.

| Entry | Contents |
| --- | --- |
| `manifest.json` | `schemaVersion`, `fps`, resolution, `frameHashes`, backend, `resolvedFonts` |
| `beauty/` | RGBA beauty pass PNG frames |
| `depth/` | 16-bit grayscale depth PNG frames |
| `normal/` | World/view normal RGB PNG frames |
| `mask/` | Deterministic ID mask RGB PNG frames |
| `pose_img/` | OpenPose `BODY_18` RGB PNG frames |
| `pose.jsonl` | Per-frame `BODY_18` keypoints |
| `camera.jsonl` | Per-frame camera intrinsics and extrinsics |

## Exit &amp; Environment Codes

| Code | Status | Trigger Condition |
| --- | --- | --- |
| `0` | Pass | Gate passed and command completed cleanly. |
| `1` | Gate failure | Deterministic rule error, `--max-warnings` exceeded, or watertight export rejection. |
| `2` | Input / Env error | Parse failure, missing asset, governance lock, sandbox escape, or strict env/GPU failure. |
| `RST-SEC-001` | Sandbox violation | Path, symlink, glTF external URI, font/cache dir, or MCP `ffmpeg_path` override escaped workspace root. |
| `RST-ENV-001` | `ffmpeg` unavailable | Missing or invalid `ffmpeg` under `--strict-env`. |
| `RST-ENV-002` | Software GPU rejected | No hardware adapter found under `--strict-gpu`. |
| `RST-ENV-003` | Strict font failure | Font fallback or missing glyph triggered under `--strict-env`. |

## Documentation &amp; Showcase

<DocsCardGrid>
<DocsCard title="Interactive Showcase" description="Inspect Control Pack passes, 360° PBR turntables, and Scene IR / TS SDK source." href="/showcase" icon="laptop" />
<DocsCard title="Rostra Overview" description="Architecture, closed-loop workflow, and workspace crates." href="/docs" icon="open-book" />
<DocsCard title="18 Gate Rules" description="Complete rule matrix, profile overrides, and conservative autofix policy." href="/docs/rules" icon="approve-check" />
<DocsCard title="MCP &amp; Agent Plugins" description="Wire the 8 sandboxed stdio MCP tools into coding agent harnesses." href="/docs/mcp-and-plugins" icon="puzzle" />
</DocsCardGrid>
