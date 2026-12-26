---
id: rostra/frame/subject-visibility
category: frame
layer: camera
profiles: [short-vertical, cinematic-16x9, product-showcase, control-pack]
severity: error
autofixable: false
status: active
standards: []
---

## Summary

Any subject declared with `avoid_occlusion` must remain at least `75%` visible (by default) via `parry3d` multi-ray sampling or rendered `instance_mask` ratio, naming any occluding entity IDs.

## Why

Props, pillars, subtitles, or foreground actors blocking the protagonist ruin storytelling clarity and destroy downstream video conditioning tracks (`pose` and `mask` lose the hero silhouette).

## Implement & Fix

- Move the named occluding entity aside, adjust blocking depth, or raise/orbit the camera so the subject clears the threshold throughout the shot.
- Use `rostra inspect` to read the exact visible ratio and `occluders` list returned for failing frames.
- For intentional over-the-shoulder reveals, adjust the explicit `minVisibility` threshold on that specific constraint rather than removing `avoid_occlusion` globally.

## Do NOT

- Do not tag foreground occluding props as `background` to bypass ray or mask occlusion accounting.
- Do not let an automated solver silently relocate actors behind a director's back to satisfy visibility.
