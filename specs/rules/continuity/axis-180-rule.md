---
id: rostra/continuity/axis-180-rule
category: continuity
layer: timeline
profiles: [short-vertical, cinematic-16x9, product-showcase, control-pack]
severity: warn
profileSeverities: { product-showcase: off }
autofixable: false
status: active
standards: []
---

## Summary

Across consecutive shots sharing a pair of interacting subjects without a transitional camera move, the camera must remain on the same side of the 180-degree line connecting them unless `allowAxisCross: true` is declared.

## Why

Crossing the 180-degree axis flips screen-left and screen-right positions between reverse shots, making two speakers appear to look away from each other or instantaneously trade places.

## Implement & Fix

- Keep shot and reverse-shot cameras on the same half-plane relative to the `A -> B` vector connecting the two subjects.
- Insert a neutral establishing shot or continuous `arc`/`orbit` camera move when intentionally moving to the opposite side of the scene.
- Mark deliberate dramatic disorientation cuts with `allowAxisCross: true` on the target shot.

## Do NOT

- Do not invert character facing directions blindly to compensate for a reversed camera placement.
- Do not leave accidental axis crossings unmarked in multi-speaker dialogue sequences.
