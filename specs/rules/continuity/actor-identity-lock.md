---
id: rostra/continuity/actor-identity-lock
category: continuity
layer: timeline
profiles: [short-vertical, cinematic-16x9, product-showcase, control-pack]
severity: error
autofixable: false
status: active
standards: []
---

## Summary

A given `actorId` must keep the exact same asset content hash, baseline `heightMeters`, and locked instance `maskColorHex` across every shot in the project unless an explicit `cast.allowedCostumes` transition is declared.

## Why

Silent asset swaps, height drift, or changing mask ID colors across cuts destroy character continuity, break downstream Control Pack actor tracking, and reproduce the very identity drift that deterministic staging exists to prevent.

## Implement & Fix

- Bind every character once in the top-level `cast` table with a canonical `assetId`, `heightMeters`, and deterministic `maskColorHex` (derived from `BLAKE3(actorId)` when omitted).
- Register intentional wardrobe swaps explicitly under `cast.allowedCostumes[]` so identity lock remains auditable while switching outfits cleanly.
- Keep `gltf_vrm` content hashes pinned so external asset replacements fail fast until explicitly approved.

## Do NOT

- Do not duplicate the same character under multiple ad-hoc `actorId`s to dodge identity checks.
- Do not change a character's `heightMeters` per shot to fake perspective or fix framing.
