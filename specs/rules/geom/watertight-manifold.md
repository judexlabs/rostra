---
id: rostra/geom/watertight-manifold
category: geom
layer: static
profiles: [short-vertical, cinematic-16x9, product-showcase, control-pack]
severity: error
autofixable: false
status: active
standards: [glTF-2.0]
---

## Summary

Every `parametric_3d` mesh and exportable 3D solid must be closed, watertight, two-manifold, and free of zero-area degenerate triangles.

## Why

Open seams, non-manifold edges, and collapsed triangles break boolean CSG operations, leak light in shadow passes, corrupt 3D printing `.stl` slices, and produce unreliable penetration checks in `parry3d`.

## Implement & Fix

- Keep `bevel` and `chamfer` operations in the primitive or 2D extrusion stage before boolean CSG operations.
- Ensure every undirected mesh edge is shared by exactly two triangles with opposite half-edge winding.
- Reject or rebuild primitives with zero thickness, self-intersecting 2D extrusion profiles, or zero-area faces (`area <= 1e-10`).

## Do NOT

- Do not silence open shells by disabling back-face culling or duplicating vertices to mask non-manifold edges.
- Do not delete parts or collapse sub-assemblies automatically to bypass watertight validation.
