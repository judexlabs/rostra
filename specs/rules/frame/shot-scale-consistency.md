---
id: rostra/frame/shot-scale-consistency
category: frame
layer: camera
profiles: [short-vertical, cinematic-16x9, product-showcase, control-pack]
severity: warn
autofixable: false
status: active
standards: []
---

## Summary

When a shot declares a framing scale (`ecu`, `cu`, `mcu`, `ms`, or `ws`), the primary subject's actual vertical screen-height ratio must match that declared shot scale band.

## Why

Misaligned shot labels confuse editorial pacing, trigger broken `jump-cut-guard` calculations across cuts, and cause mismatched camera framing when iterating on a single shot via `auto_frame`.

## Implement & Fix

- Keep framing ratios aligned with standard cinema bands: `ecu` (`0.85+`), `cu` (`0.55–0.85`), `mcu` (`0.38–0.58`), `ms` (`0.25–0.42`), and `ws` (`0.08–0.28`).
- Either adjust camera distance/`fovDeg` to deliver the intended shot size, or update the shot scale declaration to reflect the authored composition accurately.
- Prefer `camera.mode: "auto_frame"` when precise shot-scale compliance matters more than a bespoke manual orbit path.

## Do NOT

- Do not label a wide establishing shot as `cu` merely to silence a downstream prompt or checklist.
- Do not distort perspective with extreme focal lengths (`fovDeg > 90`) to force a subject into an uncalibrated band.
