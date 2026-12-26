---
id: rostra/continuity/jump-cut-guard
category: continuity
layer: timeline
profiles: [short-vertical, cinematic-16x9, product-showcase, control-pack]
severity: warn
autofixable: false
status: active
standards: []
---

## Summary

Consecutive shots focusing on the same primary subject should vary camera viewing angle by at least `20°` or shot scale by at least `15%` to prevent jarring accidental jump cuts.

## Why

Cutting between two nearly identical camera positions causes the subject's pose, props, or background to twitch abruptly without communicating a clear editorial change.

## Implement & Fix

- Apply the classic 30-degree / scale-step guideline: shift camera azimuth/elevation by `>= 20°` or move cleanly between shot scales (for example `ms` -> `cu`, `>= 15%` vertical framing delta).
- Merge consecutive shots sharing identical framing into a single shot with animated stage beats or smooth `dolly`/`pan` motion when continuity is intended.
- Insert a cutaway or reaction shot of another subject or prop when breaking up long dialogue.

## Do NOT

- Do not jitter the camera by `2–5°` just to simulate editing dynamism without crossing the jump-cut threshold.
- Do not split a continuous static take into multiple shots unnecessarily.
