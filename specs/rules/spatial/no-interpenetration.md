---
id: rostra/spatial/no-interpenetration
category: spatial
layer: sim
profiles: [short-vertical, cinematic-16x9, product-showcase, control-pack]
severity: error
autofixable: false
status: active
standards: []
---

## Summary

Non-exempt entities must not interpenetrate beyond `0.005m` (`5mm`) at any sampled frame according to `parry3d` or `parry2d` collision proxies.

## Why

Even small unintended overlaps—hands slicing through tables, characters intersecting walls, or props buried in pedestals—immediately break physical credibility in both direct stylized renders and Control Pack depth/normal conditioning.

## Implement & Fix

- Check penetration vector, depth in millimeters, and affected frame range emitted by `rostra check`, then adjust placement, pose, or prop dimensions explicitly.
- Declare intentional attachments via `attach_to` (automatically exempt) or deliberate overlaps via `exemptPairs: [[entityA, entityB]]`.
- Mark seated contact explicitly with `contactIntent: "sit"`, which relaxes hip/leg-to-seat compression tolerance to `15mm`.

## Do NOT

- Do not shrink actor or prop collision proxies arbitrarily to mask real mesh intersections.
- Do not rely on `--fix` to move colliding actors or delete props automatically.
