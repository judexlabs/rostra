# Rostra Scene & Continuity Rules

- Load `stage-craft` before authoring scenes and `rostra` for tool execution (`rostra_check` -> `rostra_fix` / `rostra_inspect` -> `rostra_render_preview` -> `rostra_render_video`).
- Keep right-handed glTF/VRM coordinates (`+X` right, `+Y` up, `+Z` forward), meters for 3D, degrees in `YXZ` order, and explicit `cast` anchors across all shots.
- Stay in `--mode agent`; never downgrade `error` rules or add `exempt_pairs` to `rostra.toml` to silence gates.
- Treat `rostra_fix` conservatively (`write: false` by default); only the 4 mathematically deterministic rules are autofixable.
- Never escape the bound MCP workspace root (`RST-SEC-001`) or ignore `RST-ENV-001`/`RST-ENV-002`/`RST-ENV-003` strict-environment failures.
- Use `rostra_explain_rule` (or `rostra explain <rule-id>`) for canonical `Why`, `Implement & Fix`, and `Do NOT` guidance.
