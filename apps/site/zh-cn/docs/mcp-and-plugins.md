---
title: MCP 服务与多宿主插件
description: 工作区沙箱 8 工具 stdio MCP 服务、RST-SEC-001 隔离保证与 Claude Code / Codex / Antigravity 插件清单。
---

`rostra mcp` 提供一个工作区沙箱隔离的本地 `stdio` MCP 服务，暴露与 CLI 闭环一一对应的 <UpstreamCount source="rostra" metric="mcpTools" /> 个工具。

## 手动启动与宿主配置

```bash
rostra mcp --workspace /path/to/your/project
```

宿主配置示例（`plugins/rostra/.mcp.json` 与 `mcp_config.json`）：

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

## 8 个沙箱 MCP 工具

| 工具 | 关键参数 | 作用 |
| --- | --- | --- |
| `rostra_check` | `path` 或 `scene`, `profile`, `configPath`, `mode`, `staticOnly`, `sampleStep`, `strictGpu`, `strictEnv` | 运行全部 18 条确定性门禁并返回诊断 JSON |
| `rostra_fix` | `path` 或 `scene`, `write`（默认 `false`）, `profile`, `configPath`, `mode`, `staticOnly` | 预览或写回 4 条可自动修复规则的修正结果 |
| `rostra_inspect` | `path` 或 `scene`, `frames`, `views`（`4view`\|`camera`）, `outDir`, `strictGpu` | 渲染快照并返回包围盒、可见占比、遮挡体与姿态 JSON |
| `rostra_render_preview` | `path` 或 `scene`, `frame`, `width`, `height`, `outDir`, `strictGpu`, `strictEnv` | 渲染单帧低分辨率检查图（`beauty`、`depth`、`mask`、`pose`） |
| `rostra_render_video` | `path` 或 `scene`, `outPath`, `controlPackDir`, `cacheDir`, `onlyFrames`, `noCache`, `strictEnv`, `strictGpu` | 增量渲染视频/PNG 序列帧及可选 5 通道 Control Pack |
| `rostra_export_model` | `path` 或 `scene`, `assetId`, `outPath`（`.glb`\|`.stl`\|`.obj`） | 校验水密流形并导出 3D 资产网格 |
| `rostra_explain_rule` | `ruleId` | 返回单条规则的 `Why`、`Implement & Fix` 与 `Do NOT` 元数据 |
| `rostra_list_rules` | `profile`, `category`, `layer` | 按配置、分类与层级过滤 18 条规则及生效级别 |

## 安全与工作区沙箱（`RST-SEC-001`）

::: warning 严格路径与软链接隔离
在 MCP 模式下，所有路径参数（`path`、`configPath`、`outPath`、`outDir`、`controlPackDir`、`cacheDir`）、场景引用资产（`audioTrack`、`fontPath`、`fontDirs`、`svgPath`、`gltf_vrm.path` 与外部 `.gltf` buffer/图片 URI）以及软链接目标都必须严格落在绑定的工作区根目录内。任何穿越或越界都会以 `RST-SEC-001` 拒绝。
:::

此外，`rostra mcp` 会拒绝工作区 `rostra.toml` / `configPath` 中的 `ffmpeg_path` 覆盖（`RST-SEC-001`），仅信任宿主机 `ROSTRA_FFMPEG_PATH` 或 `PATH`。

## 多宿主插件（`plugins/rostra`）

`plugins/rostra/` 已内置以下清单、精简规则与技能：

- `.claude-plugin/plugin.json`（Claude Code）
- `.codex-plugin/plugin.json`（Codex）
- `.antigravity-plugin/plugin.json`（Antigravity）
- `.mcp.json` 与 `mcp_config.json`
- `rules/AGENTS.md`（精简 `<= 12` 行终端用户规则）
- `skills/rostra/SKILL.md`（CLI/MCP 工具工作流）
- `skills/stage-craft/`（由 `node scripts/build-specs.mjs` 从 `specs/rules/` 自动编译生成）
