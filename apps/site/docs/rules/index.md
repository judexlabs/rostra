---
title: Gate Profiles, Autofix & Rule Index
description: Complete matrix of all 18 deterministic Rostra quality rules across geom, spatial, frame, and continuity layers, plus profile overrides and autofix policy.
---

Rostra's continuity gate (`crates/rostra-gate`) enforces <UpstreamCount source="rostra" metric="rules" /> deterministic rules compiled from single-source Markdown specs under `specs/rules/`. Rules run across five layers: `static`, `sim`, `camera`, `rendered`, and `timeline`.

## Profile Severity Matrix

All rules run under all four profiles by default, with three targeted relaxations:

| Profile | Overrides |
| --- | --- |
| `short-vertical` | All 18 rules active at default severities |
| `cinematic-16x9` | All 18 rules active at default severities |
| `product-showcase` | `axis-180-rule` (`off`), `audio-lip-sync-bounds` (`off`) |
| `control-pack` | `readability-contrast` (`off`) |

## Conservative Autofix Policy

Only the <UpstreamCount source="rostra" metric="autofixRules" /> mathematically deterministic rules are autofixable via `rostra fix` (or `rostra_fix`):

1. `rostra/geom/valid-normals` — rewinds closed meshes with inward winding consistently outward and normalizes normals.
2. `rostra/spatial/grounded-contact` — shifts `on_ground` / `on_top_of` entities deterministically along `Y` to eliminate gaps or sinkage.
3. `rostra/spatial/pose-joint-limits` — clamps out-of-range joint angles to their nearest legal boundary.
4. `rostra/continuity/audio-lip-sync-bounds` — clamps viseme and caption cue intervals to `[0, durationFrames]` and resolves internal overlaps.

::: info Dry-run by default
Both `rostra fix` and `rostra_fix` default to dry-run preview. Pass `--write` (CLI) or `write: true` with `path` (MCP) only after reviewing the proposed mutations and re-check report.
:::

## Output Formats

Pass `--format compact | json | sarif` to `rostra check`, `rostra fix`, or `rostra explain`:

- **`compact`** — concise human-readable diagnostics for interactive loops.
- **`json`** — structured machine-readable verdict with `evidence`, `why`, `fix`, and `doNot` fields.
- **`sarif`** — SARIF `2.1.0` for CI code-scanning integration.

## All 18 Rules

<RuleIndexTable source="rostra" locale="en" />
