---
id: rostra/geom/valid-rig-binding
category: geom
layer: static
profiles: [short-vertical, cinematic-16x9, product-showcase, control-pack]
severity: error
autofixable: false
status: active
standards: [glTF-2.0, VRM-1.0]
---

## Summary

Every bone, expression morph target, viseme slot, and 2D puppet variant referenced in a scene must exist on its target asset, and vertex skinning weights must sum to `[0.99, 1.01]`.

## Why

Unresolved bone or variant references silently drop animation cues or cause runtime panics during skinning, while unnormalized skin weights collapse or explode vertices during joint rotation.

## Implement & Fix

- Reference only the 19 standard humanoid bones and 12 standard expression/viseme slots for `stylized_humanoid`, or verified names declared on imported `gltf_vrm` and `puppet_2d` assets.
- Verify each skinned vertex's four bone weights are non-negative, reference valid joint indices, and sum within `[0.99, 1.01]`.
- Keep SVG `puppet_2d` `data-part` and `data-layer` variant names synchronized between the SVG asset and shot stage keyframes.

## Do NOT

- Do not invent unregistered bone names or ignore missing expression targets with silent no-ops.
- Do not bind vertices to out-of-range joint indices or leave unskinned floating vertices on deformable limbs.
