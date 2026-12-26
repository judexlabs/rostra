---
id: rostra/spatial/camera-clearance
category: spatial
layer: sim
profiles: [short-vertical, cinematic-16x9, product-showcase, control-pack]
severity: error
autofixable: false
status: active
standards: []
---

## Summary

The camera near-clearance sphere (default radius `0.08m`) must not intersect or enter any non-background scene geometry during a shot.

## Why

Cameras clipping inside walls, props, or actor heads yield broken near-plane cutouts, single-frame black flashes, inverted depth maps, and unusable Control Pack conditioning sequences.

## Implement & Fix

- Pull the camera trajectory clear of walls, pedestals, and character torsos, verifying the full `dolly`, `orbit`, or `arc` sweep across all frames.
- Assign `role: "floor" | "backdrop" | "background"` explicitly to ground planes, sky domes, and studio cyclorama backdrops so they are excluded from occlusion clearance.
- Use `auto_frame` carefully and confirm tight `ecu`/`cu` shots keep `>= 0.08m` clearance from facial meshes.

## Do NOT

- Do not shrink the camera clearance sphere radius to zero or tag foreground props as `backdrop`.
- Do not allow automated solvers to silently rewrite an explicitly authored director camera path.
