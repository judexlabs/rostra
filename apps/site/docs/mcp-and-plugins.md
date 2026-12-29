---
title: MCP Server & Agent Plugins
description: Workspace-sandboxed 8-tool stdio MCP server, RST-SEC-001 confinement guarantees, and multi-harness plugin manifests for Claude Code, Codex, and Antigravity.
---

`rostra mcp` exposes a workspace-sandboxed local `stdio` MCP server with <UpstreamCount source="rostra" metric="mcpTools" /> tools matching the CLI closed loop.

## Launching Manually

```bash
rostra mcp --workspace /path/to/your/project
```

Harness configuration (`plugins/rostra/.mcp.json` and `mcp_config.json`):

```json
{
  "mcpServers": {
    "rostra": {
      "command": "rostra",
      "args": ["mcp"]
    }
  }
}
```

## 8 Sandboxed MCP Tools

| Tool | Key Arguments | Purpose |
| --- | --- | --- |
| `rostra_check` | `path` or `scene`, `profile`, `configPath`, `mode`, `staticOnly`, `sampleStep`, `strictGpu`, `strictEnv` | Run all 18 deterministic gates and return diagnostics JSON |
| `rostra_fix` | `path` or `scene`, `write` (default `false`), `profile`, `configPath`, `mode`, `staticOnly` | Preview or save conservative fixes for the 4 autofixable rules |
| `rostra_inspect` | `path` or `scene`, `frames`, `views` (`4view`\|`camera`), `outDir`, `strictGpu` | Render snapshots plus bounds, visibility ratios, occluders, and pose JSON |
| `rostra_render_preview` | `path` or `scene`, `frame`, `width`, `height`, `outDir`, `strictGpu`, `strictEnv` | Single low-res frame returning `beauty`, `depth`, `mask`, and `pose` PNGs |
| `rostra_render_video` | `path` or `scene`, `outPath`, `controlPackDir`, `cacheDir`, `onlyFrames`, `noCache`, `strictEnv`, `strictGpu` | Incrementally render video/PNG frames and optional 5-channel Control Pack |
| `rostra_export_model` | `path` or `scene`, `assetId`, `outPath` (`.glb`\|`.stl`\|`.obj`) | Validate watertightness and export a 3D asset mesh |
| `rostra_explain_rule` | `ruleId` | Return canonical `Why`, `Implement & Fix`, and `Do NOT` metadata |
| `rostra_list_rules` | `profile`, `category`, `layer` | Filter the 18-rule catalog with profile-resolved effective severities |

## Security & Workspace Sandbox (`RST-SEC-001`)

::: warning Strict workspace confinement
In MCP mode, every file argument (`path`, `configPath`, `outPath`, `outDir`, `controlPackDir`, `cacheDir`), scene-referenced asset (`audioTrack`, `fontPath`, `fontDirs`, `svgPath`, `gltf_vrm.path`, and external `.gltf` buffer/image URIs), and symlinked destination is confined strictly inside the bound workspace root. Traversal attempts and symlink escapes fail with `RST-SEC-001`.
:::

Additionally, `rostra mcp` rejects any workspace `rostra.toml` / `configPath` `ffmpeg_path` override with `RST-SEC-001` so only host `ROSTRA_FFMPEG_PATH` or `PATH` is accepted.

## Multi-Harness Plugin (`plugins/rostra`)

`plugins/rostra/` ships ready-to-use manifests and concise end-user rules:

- `.claude-plugin/plugin.json` (Claude Code)
- `.codex-plugin/plugin.json` (Codex)
- `.antigravity-plugin/plugin.json` (Antigravity)
- `.mcp.json` and `mcp_config.json`
- `rules/AGENTS.md` (concise `<= 12`-line rule)
- `skills/rostra/SKILL.md` (CLI/MCP tool workflow)
- `skills/stage-craft/` (compiled directly from `specs/rules/` via `node scripts/build-specs.mjs`)
