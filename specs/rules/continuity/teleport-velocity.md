---
id: rostra/continuity/teleport-velocity
category: continuity
layer: timeline
profiles: [short-vertical, cinematic-16x9, product-showcase, control-pack]
severity: error
autofixable: false
status: active
standards: []
---

## Summary

Within a single shot, adjacent-frame linear displacement and angular velocity of any entity must stay within physical continuity thresholds unless `teleport: true` is declared explicitly on that keyframe or beat.

## Why

Unmarked single-frame snaps create phantom motion blur, break Control Pack optical-flow priors for downstream video models, and expose authoring bugs such as mismatched frame units or overwritten keyframes.

## Implement & Fix

- Verify keyframe timestamps and interpolation easing across shot beats so entities travel smoothly between positions and orientations.
- Check whether `deg` vs quaternion ordering caused a 180-degree single-frame spin, and prefer shortest-arc quaternion slerp.
- Set `teleport: true` explicitly only on deliberate blink, cut-in-shot, or magical pop-in moments.

## Do NOT

- Do not stamp `teleport: true` across whole shots to conceal broken easing curves or constraint fights.
- Do not raise velocity thresholds globally to accommodate a single intentional instant pop-in.
