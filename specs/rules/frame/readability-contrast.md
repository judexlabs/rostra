---
id: rostra/frame/readability-contrast
category: frame
layer: rendered
profiles: [short-vertical, cinematic-16x9, product-showcase, control-pack]
severity: warn
profileSeverities: { control-pack: off }
autofixable: false
status: active
standards: [WCAG-2.2-1.4.3]
---

## Summary

Sampled rendered frames must maintain readable contrast between subtitle/typography overlays and their backing regions (`>= 4.5:1` WCAG AA reference) as well as clear luminance separation between the hero silhouette and adjacent background.

## Why

Low-contrast captions vanish on mobile displays and washed-out hero silhouettes dissolve into studio backdrops, giving stylized renders a muddy, amateur appearance.

## Implement & Fix

- Add a subtle backing card, shadow plate, or higher-contrast ink color when placing `typography` over bright or busy 3D regions.
- Adjust rim lighting, outline width/color, or backdrop luminance value under `look` so the subject edge pops cleanly (`toon-clean` / `minimal-pbr`).
- Leave this rule `off` only under the `control-pack` profile, where downstream video models perform final colorization.

## Do NOT

- Do not set caption ink and backdrop colors near equal luminance relying on thin fonts for legibility.
- Do not suppress low-contrast warnings on `short-vertical` or `product-showcase` delivery renders.
