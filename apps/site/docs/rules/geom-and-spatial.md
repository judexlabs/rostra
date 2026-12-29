---
title: Geometry & Spatial Rules (9)
description: Detailed reference for all 4 static geometry rules and 5 simulation spatial rules in Rostra.
---

This page covers the <UpstreamCount source="rostra" metric="geomRules" /> static geometry rules (`geom`) and <UpstreamCount source="rostra" metric="spatialRules" /> spatial simulation rules (`spatial`).

## Geometry Rules (`geom`)

### `watertight-manifold`

- **Rule ID:** `rostra/geom/watertight-manifold` · **Layer:** `static` · **Severity:** `ERROR` · **Autofix:** `no` · **Standards:** `glTF-2.0`
- **Summary:** Every `parametric_3d` mesh and exportable 3D solid must be closed, watertight, two-manifold, and free of zero-area degenerate triangles.
- **Why:** Open seams, non-manifold edges, and collapsed triangles break boolean CSG operations, leak light in shadow passes, corrupt 3D printing `.stl` slices, and produce unreliable penetration checks in `parry3d`.
- **Implement & Fix:** Keep `bevel` and `chamfer` operations in the primitive or 2D extrusion stage before boolean CSG operations. Ensure every undirected mesh edge is shared by exactly two triangles with opposite half-edge winding. Reject or rebuild primitives with zero thickness, self-intersecting 2D extrusion profiles, or zero-area faces (`area <= 1e-10`).
- **Do NOT:** Do not silence open shells by disabling back-face culling or duplicating vertices to mask non-manifold edges, and do not delete parts automatically to bypass validation.

### `valid-normals`

- **Rule ID:** `rostra/geom/valid-normals` · **Layer:** `static` · **Severity:** `ERROR` · **Autofix:** `yes` · **Standards:** `glTF-2.0`
- **Summary:** Vertex positions and normals must be finite numbers, and closed meshes must have consistent outward-pointing triangle winding and unit-length normals.
- **Why:** Inverted normals make faces disappear under back-face culling, break Cel shading bands and rim lights, invert Sobel silhouette outlines, and corrupt view-space `normal` Control Pack maps.
- **Implement & Fix:** Reject meshes containing `NaN` or infinite coordinates or normals. For closed solids, compute signed volume and deterministically re-wind inward triangle indices consistently outward (`rostra fix`). Normalize vertex normals to unit length (`| |n| - 1.0 | <= 1e-4`).
- **Do NOT:** Do not use double-sided shading as a substitute for valid outward winding on closed solids, and do not replace zero-length normals with arbitrary placeholders like `(0, 1, 0)`.

### `valid-rig-binding`

- **Rule ID:** `rostra/geom/valid-rig-binding` · **Layer:** `static` · **Severity:** `ERROR` · **Autofix:** `no` · **Standards:** `glTF-2.0`, `VRM-1.0`
- **Summary:** Every bone, expression morph target, viseme slot, and 2D puppet variant referenced in a scene must exist on its target asset, and vertex skinning weights must sum to `[0.99, 1.01]`.
- **Why:** Unresolved bone or variant references silently drop animation cues or fail during skinning, while unnormalized skin weights collapse or explode vertices during joint rotation.
- **Implement & Fix:** Reference only the 19 standard humanoid bones and 12 standard expression/viseme slots for `stylized_humanoid`, or verified names on imported `gltf_vrm` and `puppet_2d` assets. Verify each skinned vertex's four bone weights are non-negative, reference valid joint indices, and sum within `[0.99, 1.01]`.
- **Do NOT:** Do not invent unregistered bone names, ignore missing expression targets silently, or leave unskinned floating vertices on deformable limbs.

### `scale-sanity`

- **Rule ID:** `rostra/geom/scale-sanity` · **Layer:** `static` · **Severity:** `WARN` · **Autofix:** `no` · **Standards:** `glTF-2.0`
- **Summary:** Scene assets must use realistic right-handed metric scales (`m`): humanoid characters should stay within `[0.1m, 10m]` tall, and props or 2D layers must have non-degenerate bounding boxes.
- **Why:** Unit confusion (millimeters or centimeters entered as meters) destroys shadow-map texel precision, breaks fixed `5mm` penetration tolerances, produces clipping near planes, and distorts depth-map normalization ranges.
- **Implement & Fix:** Express all 3D dimensions in meters (`+Y` up, `+Z` forward); convert CAD millimeter dimensions by dividing by `1000`. Configure `pixelsPerUnit` explicitly for 2D/2.5D scenes (default `100.0`). Ensure every visible asset has positive bounding extents (`> 1e-4m`).
- **Do NOT:** Do not shrink `camera-clearance` or tolerance thresholds to compensate for centimeter-authored assets.

## Spatial Rules (`spatial`)

### `grounded-contact`

- **Rule ID:** `rostra/spatial/grounded-contact` · **Layer:** `sim` · **Severity:** `ERROR` · **Autofix:** `yes`
- **Summary:** Entities constrained by `on_ground` or `on_top_of` must rest flush against their supporting surface within `0.005m` (`5mm`), with neither floating gaps nor floor sinking.
- **Why:** Floating feet or sunken product bases break contact shadows, ruin depth maps for video redrafting, and make characters appear unanchored.
- **Implement & Fix:** Apply `on_ground` (default `mode: "per_frame"`) or `on_top_of` constraints in topological support order. Run `rostra fix` to shift constrained entities deterministically along `Y` to eliminate measured gaps or sinkage. Set `airborne: true` explicitly for intentional jumps or levitation.
- **Do NOT:** Do not disable `grounded-contact` globally merely to support a single jump shot, and do not eyeball `Y` offsets without checking the posed lowest vertex.

### `no-interpenetration`

- **Rule ID:** `rostra/spatial/no-interpenetration` · **Layer:** `sim` · **Severity:** `ERROR` · **Autofix:** `no`
- **Summary:** Non-exempt entities must not interpenetrate beyond `0.005m` (`5mm`) at any sampled frame according to `parry3d` or `parry2d` collision proxies.
- **Why:** Even small unintended overlaps—hands slicing through tables, characters intersecting walls, or props buried in pedestals—immediately break credibility in both direct renders and Control Pack depth/normal conditioning.
- **Implement & Fix:** Inspect the penetration vector, millimeter depth, and frame range emitted by `rostra check`, then adjust placement, pose, or prop dimensions explicitly. Use `attach_to` (automatically exempt), `exemptPairs: [[entityA, entityB]]`, or `contactIntent: "sit"` (relaxes hip/leg-to-seat tolerance to `15mm`).
- **Do NOT:** Do not shrink collision proxies arbitrarily to mask real mesh intersections or expect `--fix` to delete or move colliding actors.

### `constraint-residual`

- **Rule ID:** `rostra/spatial/constraint-residual` · **Layer:** `sim` · **Severity:** `ERROR` · **Autofix:** `no`
- **Summary:** After the single-pass kinematic constraint solver executes, residual error for spatial constraints such as `attach_to`, `on_top_of`, `face_target`, and `keep_clearance` must not exceed `0.005m` (`5mm`).
- **Why:** Large constraint residuals expose contradictory staging rules (such as forcing an object onto the floor while attached to a raised hand) that otherwise cause silent snapping or drifting props.
- **Implement & Fix:** Keep support chains acyclic and topologically ordered with one authoritative parent per entity per shot. Treat `keep_clearance` as an assertion gate and adjust entity positions explicitly until clearance holds.
- **Do NOT:** Do not stack circular constraints or raise residual tolerances above `5mm`.

### `pose-joint-limits`

- **Rule ID:** `rostra/spatial/pose-joint-limits` · **Layer:** `sim` · **Severity:** `WARN` · **Autofix:** `yes` · **Standards:** `VRM-1.0`
- **Summary:** Every 2D and 3D bone joint rotation must remain within anatomical limits or the explicit rotation bounds declared on its `puppet_2d` or rig definition.
- **Why:** Hyper-extended elbows, reversed knees, and over-twisted necks distort silhouettes, break OpenPose `BODY_18` extraction, and trigger anatomical artifacts in downstream video models.
- **Implement & Fix:** Author rotations in degrees using explicit `YXZ` Euler order or unit quaternions. Run `rostra fix` to clamp out-of-range joint angles deterministically to their nearest legal boundary. Prefer built-in procedural action primitives before manual overrides.
- **Do NOT:** Do not widen anatomical hinge limits solely to reach an unreachable prop or mix radians with degrees.

### `camera-clearance`

- **Rule ID:** `rostra/spatial/camera-clearance` · **Layer:** `sim` · **Severity:** `ERROR` · **Autofix:** `no`
- **Summary:** The camera near-clearance sphere (default radius `0.08m`) must not intersect or enter any non-background scene geometry during a shot.
- **Why:** Cameras clipping inside walls, props, or actor heads yield broken near-plane cutouts, single-frame black flashes, inverted depth maps, and unusable Control Pack sequences.
- **Implement & Fix:** Pull the camera trajectory clear of walls, pedestals, and character torsos across the full `dolly`, `orbit`, or `arc` sweep. Assign `role: "floor" | "backdrop" | "background"` explicitly to floors, sky domes, and studio cycloramas.
- **Do NOT:** Do not shrink the clearance sphere radius to zero or tag foreground props as `backdrop`.
