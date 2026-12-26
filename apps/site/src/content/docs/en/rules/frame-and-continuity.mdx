---
title: Framing & Continuity Rules (9)
description: Detailed reference for all 4 camera/rendered framing rules and 5 cross-shot timeline continuity rules in Rostra.
---

This page covers the <UpstreamCount source="rostra" metric="frameRules" /> framing rules (`frame`) and <UpstreamCount source="rostra" metric="continuityRules" /> cross-shot continuity rules (`continuity`).

## Framing Rules (`frame`)

### `subject-in-safe-area`

- **Rule ID:** `rostra/frame/subject-in-safe-area` · **Layer:** `camera` · **Severity:** `ERROR` · **Autofix:** `no` · **Standards:** `SMPTE-RP-2046-1`
- **Summary:** Primary subject anchor points (head/face or hero product bounds) and on-screen captions must remain inside the active profile safe area and unclipped by the frame edge.
- **Why:** Short-form vertical platforms overlay buttons, avatars, and caption bars along the right and bottom edges (`12%` right, `20%` bottom in `short-vertical`), while broadcast players trim outer margins in `16:9` delivery.
- **Implement & Fix:** Respect profile safe margins (`short-vertical`: `8%` top, `5%` left, `12%` right, `20%` bottom; `cinematic-16x9` and `product-showcase`: `5%` all sides). Reframe camera distance, FOV, or `auto_frame` rule-of-thirds offsets so faces, hero bounds, and captions clear every margin.
- **Do NOT:** Do not crop a speaking actor's eyes or forehead off-frame or switch to `control-pack` solely to hide cropped faces in a final render.

### `subject-visibility`

- **Rule ID:** `rostra/frame/subject-visibility` · **Layer:** `camera` · **Severity:** `ERROR` · **Autofix:** `no`
- **Summary:** Any subject declared with `avoid_occlusion` must remain at least `75%` visible (by default) via `parry3d` multi-ray sampling or rendered `instance_mask` ratio, naming any occluding entity IDs.
- **Why:** Props, pillars, subtitles, or foreground actors blocking the protagonist ruin storytelling clarity and destroy downstream video conditioning tracks (`pose` and `mask`).
- **Implement & Fix:** Move the named occluder aside, adjust blocking depth, or raise/orbit the camera. Run `rostra inspect` to read exact visible ratios and `occluders` lists per frame. For intentional over-the-shoulder reveals, tune `minVisibility` on that constraint.
- **Do NOT:** Do not tag foreground occluding props as `background` to bypass occlusion accounting.

### `shot-scale-consistency`

- **Rule ID:** `rostra/frame/shot-scale-consistency` · **Layer:** `camera` · **Severity:** `WARN` · **Autofix:** `no`
- **Summary:** When a shot declares a framing scale (`ecu`, `cu`, `mcu`, `ms`, or `ws`), the primary subject's actual vertical screen-height ratio must match that declared shot scale band.
- **Why:** Misaligned shot labels confuse editorial pacing, trigger broken `jump-cut-guard` calculations across cuts, and cause mismatched framing under `auto_frame`.
- **Implement & Fix:** Match cinema bands: `ecu` (`0.85+`), `cu` (`0.55–0.85`), `mcu` (`0.38–0.58`), `ms` (`0.25–0.42`), and `ws` (`0.08–0.28`). Adjust camera distance/`fovDeg`, update the declared scale, or use `camera.mode: "auto_frame"`.
- **Do NOT:** Do not label a wide establishing shot as `cu` or distort perspective with extreme `fovDeg > 90` lenses.

### `readability-contrast`

- **Rule ID:** `rostra/frame/readability-contrast` · **Layer:** `rendered` · **Severity:** `WARN` (`control-pack`: `OFF`) · **Autofix:** `no` · **Standards:** `WCAG-2.2-1.4.3`
- **Summary:** Sampled rendered frames must maintain readable contrast between subtitle/typography overlays and their backing regions (`>= 4.5:1` WCAG AA reference) plus clear luminance separation between the hero silhouette and adjacent background.
- **Why:** Low-contrast captions vanish on mobile displays and washed-out hero silhouettes dissolve into studio backdrops.
- **Implement & Fix:** Add a backing card, shadow plate, or higher-contrast ink color on `typography` overlays. Adjust rim lighting, outline width/color, or backdrop luminance under `look`. Leave `off` only under `control-pack`.
- **Do NOT:** Do not set caption ink and backdrop near equal luminance or suppress warnings on `short-vertical` / `product-showcase` delivery renders.

## Continuity Rules (`continuity`)

### `actor-identity-lock`

- **Rule ID:** `rostra/continuity/actor-identity-lock` · **Layer:** `timeline` · **Severity:** `ERROR` · **Autofix:** `no`
- **Summary:** A given `actorId` must keep the exact same asset content hash, baseline `heightMeters`, and locked instance `maskColorHex` across every shot unless an explicit `cast.allowedCostumes` transition is declared.
- **Why:** Silent asset swaps, height drift, or changing mask ID colors across cuts destroy character continuity and break downstream Control Pack actor tracking.
- **Implement & Fix:** Bind every character once in top-level `cast` with canonical `assetId`, `heightMeters`, and deterministic `maskColorHex` (derived from `BLAKE3(actorId)` when omitted). Register intentional wardrobe swaps in `cast.allowedCostumes[]` and pin `gltf_vrm` content hashes.
- **Do NOT:** Do not duplicate the same character under multiple ad-hoc `actorId`s or change `heightMeters` per shot to fake perspective.

### `axis-180-rule`

- **Rule ID:** `rostra/continuity/axis-180-rule` · **Layer:** `timeline` · **Severity:** `WARN` (`product-showcase`: `OFF`) · **Autofix:** `no`
- **Summary:** Across consecutive shots sharing a pair of interacting subjects without a transitional camera move, the camera must remain on the same side of the 180-degree line connecting them unless `allowAxisCross: true` is declared.
- **Why:** Crossing the 180-degree axis flips screen-left and screen-right positions between reverse shots, making two speakers appear to look away from each other.
- **Implement & Fix:** Keep shot/reverse-shot cameras on the same half-plane relative to `A -> B`, insert a neutral establishing shot or continuous `arc`/`orbit` move, or mark deliberate disorientation cuts with `allowAxisCross: true`.
- **Do NOT:** Do not invert character facing directions blindly to compensate for a reversed camera placement.

### `jump-cut-guard`

- **Rule ID:** `rostra/continuity/jump-cut-guard` · **Layer:** `timeline` · **Severity:** `WARN` · **Autofix:** `no`
- **Summary:** Consecutive shots focusing on the same primary subject should vary camera viewing angle by at least `20°` or shot scale by at least `15%` to prevent jarring accidental jump cuts.
- **Why:** Cutting between nearly identical camera positions causes the subject's pose, props, or background to twitch abruptly without communicating an editorial change.
- **Implement & Fix:** Shift camera azimuth/elevation by `>= 20°` or step cleanly between shot scales (`>= 15%` vertical framing delta). Merge identical consecutive takes or insert a cutaway/reaction shot.
- **Do NOT:** Do not jitter the camera by `2–5°` without crossing the jump-cut threshold.

### `teleport-velocity`

- **Rule ID:** `rostra/continuity/teleport-velocity` · **Layer:** `timeline` · **Severity:** `ERROR` · **Autofix:** `no`
- **Summary:** Within a single shot, adjacent-frame linear displacement and angular velocity of any entity must stay within physical continuity thresholds unless `teleport: true` is declared explicitly on that keyframe or beat.
- **Why:** Unmarked single-frame snaps create phantom motion blur, break optical-flow priors for downstream video models, and expose mismatched frame units or overwritten keyframes.
- **Implement & Fix:** Check keyframe timestamps and easing curves, verify `deg` vs quaternion ordering, prefer shortest-arc quaternion slerp, and set `teleport: true` only on deliberate blink or pop-in beats.
- **Do NOT:** Do not stamp `teleport: true` across whole shots to conceal broken easing curves or raise velocity thresholds globally.

### `audio-lip-sync-bounds`

- **Rule ID:** `rostra/continuity/audio-lip-sync-bounds` · **Layer:** `timeline` · **Severity:** `WARN` (`product-showcase`: `OFF`) · **Autofix:** `yes`
- **Summary:** All viseme lip-sync cues and subtitle intervals must stay inside their owning shot's frame bounds without internal overlap, and total timeline duration must match any attached audio track within `200ms`.
- **Why:** Out-of-bounds or overlapping visemes freeze or flicker character mouths, while audio/timeline skew cuts off voiceover tails or introduces silent dead air.
- **Implement & Fix:** Run `rostra fix` to clamp out-of-range viseme and caption cues to `[0, durationFrames]` and resolve overlaps deterministically. Keep WAV audio tracks locally accessible for zero-dependency RIFF/WAVE header duration checks; compressed formats (MP3/FLAC/OGG/M4A) probe via `ffprobe`/`ffmpeg` when installed (otherwise emitting `AUDIO_PROBE_UNAVAILABLE`, fail-closed under `--strict-env`).
- **Do NOT:** Do not ignore `AUDIO_PROBE_UNAVAILABLE` during strict release verification or overlap competing viseme phonemes inside the same frame range.
