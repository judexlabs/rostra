---
id: rostra/geom/valid-normals
category: geom
layer: static
profiles: [short-vertical, cinematic-16x9, product-showcase, control-pack]
severity: error
autofixable: true
status: active
standards: [glTF-2.0]
---

## Summary

Vertex positions and normals must be finite numbers, and closed meshes must have consistent outward-pointing triangle winding and unit-length normals.

## Why

Inverted normals make faces disappear under back-face culling, break Cel shading bands and rim lights, invert Sobel silhouette outlines, and corrupt view-space `normal` Control Pack maps consumed by downstream video models.

## Implement & Fix

- Reject meshes containing `NaN` or infinite vertex coordinates or normal components.
- For closed solids, compute signed volume; when negative or when majority face normals point inward, deterministically re-wind triangle indices consistently outward and recompute normals (`rostra fix`).
- Normalize vertex normals to unit length (`| |n| - 1.0 | <= 1e-4`).

## Do NOT

- Do not use double-sided shading as a substitute for valid outward winding on closed solids.
- Do not substitute arbitrary placeholder normals such as `(0, 1, 0)` for zero-length normals on curved surfaces.
