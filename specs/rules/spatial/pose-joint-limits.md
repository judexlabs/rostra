---
id: rostra/spatial/pose-joint-limits
category: spatial
layer: sim
profiles: [short-vertical, cinematic-16x9, product-showcase, control-pack]
severity: warn
autofixable: true
status: active
standards: [VRM-1.0]
---

## Summary

Every 2D and 3D bone joint rotation must remain within anatomical limits or the explicit rotation bounds declared on its `puppet_2d` or rig definition.

## Why

Hyper-extended elbows, reversed knees, and over-twisted necks distort silhouettes, break OpenPose `BODY_18` skeleton extraction, and trigger anatomical artifacts in downstream video generation models.

## Implement & Fix

- Author rotations in degrees using explicit `YXZ` Euler order or unit quaternions, keeping hinge joints (`lower_arm`, `lower_leg`) and neck rotations inside natural ranges.
- Run `rostra fix` to clamp out-of-range joint angles deterministically to their nearest legal boundary.
- Prefer built-in procedural action primitives (`walk_cycle`, `wave`, `point_at`, `sit`) before adding manual overrides.

## Do NOT

- Do not widen anatomical hinge limits solely to reach an unreachable prop; reposition the actor or prop instead.
- Do not mix radians and degrees in keyframe rotation declarations.
