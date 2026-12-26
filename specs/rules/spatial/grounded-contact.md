---
id: rostra/spatial/grounded-contact
category: spatial
layer: sim
profiles: [short-vertical, cinematic-16x9, product-showcase, control-pack]
severity: error
autofixable: true
status: active
standards: []
---

## Summary

Entities constrained by `on_ground` or `on_top_of` must rest flush against their supporting surface within `0.005m` (`5mm`), with neither floating gaps nor floor sinking.

## Why

Floating feet or sunken product bases break contact shadows, ruin depth maps for video redrafting, and make characters appear unanchored in stylized scenes.

## Implement & Fix

- Apply `on_ground` (default `mode: "per_frame"`) or `on_top_of` constraints in topological support order so props follow table or floor surfaces automatically.
- Run `rostra fix` to shift constrained entities deterministically along `+Y`/`-Y` to eliminate measured support gaps or sinkage.
- Set `airborne: true` explicitly on frames where jumping or levitation is intentional.

## Do NOT

- Do not disable `grounded-contact` globally merely to support a single jump shot.
- Do not eyeball `Y` offsets in keyframes without verifying the actual posed lowest support vertex.
