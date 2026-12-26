---
id: rostra/spatial/constraint-residual
category: spatial
layer: sim
profiles: [short-vertical, cinematic-16x9, product-showcase, control-pack]
severity: error
autofixable: false
status: active
standards: []
---

## Summary

After the single-pass kinematic constraint solver executes, residual error for spatial constraints such as `attach_to`, `on_top_of`, `face_target`, and `keep_clearance` must not exceed `0.005m` (`5mm`).

## Why

Large constraint residuals expose contradictory staging rules (such as an object forced to rest on a floor while attached to a raised hand) that otherwise cause silent snapping or drifting props across frames.

## Implement & Fix

- Inspect the conflicting constraint IDs and measured residual reported by `rostra check`, and keep the support chain acyclic and topologically ordered.
- Choose one authoritative parent for each entity per shot (either `attach_to` a hand bone or `on_top_of` a table, not both simultaneously).
- Treat `keep_clearance` as an assertion gate: adjust entity positions or distances explicitly until the clearance holds without violating other constraints.

## Do NOT

- Do not stack circular constraints between two entities or rely on solver iteration order to pick a winner.
- Do not raise the residual tolerance above `5mm` to hide conflicting spatial instructions.
