---
title: CLI & Offline Benchmarks
description: Reference for all 10 rostra CLI subcommands, exit codes, and the 12-task L1–L4 offline benchmark and ablation scorer.
---

All <UpstreamCount source="rostra" metric="cliSubcommands" /> subcommands ship inside the single `rostra` binary (`crates/rostra-cli`).

## Subcommand Reference

| Subcommand | Key Flags | Purpose |
| --- | --- | --- |
| `rostra init` | `--profile <p>`, `--template 2d\|3d\|hybrid`, `--out <dir>` | Generate `rostra.toml`, `rostra.scene.json`, and starter template assets |
| `rostra check <scene>` | `--profile <p>`, `--format compact\|json\|sarif`, `--static-only`, `--max-warnings <n>`, `--strict-env`, `--strict-gpu` | Run all <UpstreamCount source="rostra" metric="rules" /> deterministic quality gates |
| `rostra fix <scene>` | `--write \| --dry-run`, `--format compact\|json\|sarif` | Preview (default) or apply conservative fixes for the <UpstreamCount source="rostra" metric="autofixRules" /> autofixable rules |
| `rostra inspect <scene>` | `--frames 0,10`, `--views 4view\|camera`, `--out-dir <dir>`, `--json`, `--strict-gpu` | Render multi-view or camera PNG snapshots plus bounds, visibility, occluders, and pose JSON |
| `rostra render <scene>` | `--out <file\|dir>`, `--control-pack <dir>`, `--only-frames a..b`, `--no-cache`, `--strict-env`, `--strict-gpu` | Incrementally render video/PNG frames and optional 5-channel Control Pack |
| `rostra export-model <scene>` | `--asset <id>`, `--out <file.{glb,stl,obj}>` | Validate watertightness and export a single 3D asset mesh |
| `rostra export-scene <scene>` | `--out <file.glb>` | Export the full animated 3D scene as `.glb` |
| `rostra explain <rule-id>` | `--format compact\|json` | Print canonical `Why`, `Implement & Fix`, and `Do NOT` metadata for one rule |
| `rostra bench <suite.json>` | `--ablation <trace.jsonl>`, `--out <report.json>` | Run the offline L1–L4 benchmark suite and optional BYO-Agent ablation scorer |
| `rostra mcp` | `--workspace <dir>` | Start the workspace-sandboxed local `stdio` MCP server (<UpstreamCount source="rostra" metric="mcpTools" /> tools) |

## Exit Codes

- **`0`** — Gate passed and command succeeded.
- **`1`** — Gate error, `--max-warnings` exceeded, or watertight manifold export rejection.
- **`2`** — Parse/input error, missing asset, governance lock violation, sandbox escape (`RST-SEC-001`), or strict environment/GPU failure (`RST-ENV-001..003`).

## Offline L1–L4 Benchmark Suite

Rostra ships <UpstreamCount source="rostra" metric="benchmarkTasks" /> deterministic offline tasks in `benchmarks/suite.json` covering four capability tiers:

| Tier | Tasks | Focus |
| --- | --- | --- |
| `L1` | `l1_gear_housing`, `l1_bracket_mount`, `l1_phone_stand` | Parametric CSG boolean solids and watertight manifoldness |
| `L2` | `l2_duo_dialogue`, `l2_hybrid_explainer`, `l2_vertical_story` | Multi-shot identity lock, 180-degree axis, hybrid 3D + SVG 2.5D, and 9:16 safe-area framing |
| `L3` | `l3_edit_palette`, `l3_edit_gesture`, `l3_edit_camera` | Localized edits preserving `>= 80%` `BLAKE3` frame cache hits |
| `L4` | `l4_control_walk`, `l4_control_duo`, `l4_control_product` | 5-channel Control Pack frame, mask, pose, camera, and manifest parity |

Run the suite offline with zero network calls:

```bash
rostra bench benchmarks/suite.json --out ./bench-report.json
rostra bench benchmarks/suite.json \
  --ablation benchmarks/fixtures/ablation_trace.jsonl \
  --out ./ablation-report.json
```

`--ablation` evaluates an external BYO-Agent JSONL trace comparing ungated vs gated runs (interpenetration events, iteration count, and externally recorded token usage).
