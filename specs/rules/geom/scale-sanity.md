---
id: rostra/geom/scale-sanity
category: geom
layer: static
profiles: [short-vertical, cinematic-16x9, product-showcase, control-pack]
severity: warn
autofixable: false
status: active
standards: [glTF-2.0]
---

## Summary

Scene assets must use realistic right-handed metric scales (`m`): humanoid characters should stay within `[0.1m, 10m]` tall, and props or 2D layers must have non-degenerate bounding boxes.

## Why

Unit confusion (millimeters or centimeters entered as meters) destroys shadow-map texel precision, breaks fixed `5mm` penetration tolerances, produces clipping camera near planes, and distorts depth-map normalization ranges.

## Implement & Fix

- Express all 3D dimensions in meters (`+Y` up, `+Z` forward); convert CAD millimeter dimensions by dividing by `1000`.
- For 2D and 2.5D scenes, configure `pixelsPerUnit` explicitly (default `100.0`, mapping `1080×1920` to `10.8m × 19.2m`).
- Ensure every visible mesh or 2D puppet has positive bounding extents above numerical epsilon (`> 1e-4m`).

## Do NOT

- Do not compensate for centimeter-authored assets by shrinking `camera-clearance` or tolerance thresholds.
- Do not hide zero-extent placeholder geometry in active shots instead of removing unused asset references.
