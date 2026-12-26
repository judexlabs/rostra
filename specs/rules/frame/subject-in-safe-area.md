---
id: rostra/frame/subject-in-safe-area
category: frame
layer: camera
profiles: [short-vertical, cinematic-16x9, product-showcase, control-pack]
severity: error
autofixable: false
status: active
standards: [SMPTE-RP-2046-1]
---

## Summary

Primary subject anchor points (head/face or hero product bounds) and on-screen captions must remain inside the active profile safe area and unclipped by the frame edge.

## Why

Short-form vertical platforms overlay buttons, avatars, and caption bars along the right and bottom edges (`12%` right, `20%` bottom in `short-vertical`), while broadcast players trim outer margins in `16:9` delivery.

## Implement & Fix

- Respect each profile's safe margins: `short-vertical` (`8%` top, `5%` left, `12%` right, `20%` bottom); `cinematic-16x9` (`5%` action / `10%` title); `product-showcase` (`5%` all sides).
- Reframe camera distance, FOV, or `auto_frame` rule-of-thirds offsets so faces and hero geometry clear the margin on every sampled frame.
- Place `typography` overlays and subtitles within the title-safe box rather than anchored flush to canvas edges.

## Do NOT

- Do not crop a speaking actor's eyes or forehead off-frame unless the shot explicitly omits the safe-area subject declaration.
- Do not switch profile from `short-vertical` to `control-pack` solely to hide cropped faces in a final delivery render.
