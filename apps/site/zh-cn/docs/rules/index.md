---
title: 门禁配置、自动修复与规则索引
description: 18 条 Rostra 确定性质量规则总览、4 套交付配置覆写矩阵、保守自动修复策略与输出格式。
---

Rostra 连续性门禁（`crates/rostra-gate`）执行从 `specs/rules/` 单源 Markdown 编译生成的 <UpstreamCount source="rostra" metric="rules" /> 条确定性规则，覆盖 `static`、`sim`、`camera`、`rendered` 与 `timeline` 五个执行层级。

## Profile 级别覆写矩阵

| Profile | 默认级别覆写 |
| --- | --- |
| `short-vertical` | 全部 18 条规则按默认级别启用 |
| `cinematic-16x9` | 全部 18 条规则按默认级别启用 |
| `product-showcase` | `axis-180-rule`（`off`）、`audio-lip-sync-bounds`（`off`） |
| `control-pack` | `readability-contrast`（`off`） |

## 保守自动修复策略

`rostra fix`（及 `rostra_fix`）仅自动修复以下 <UpstreamCount source="rostra" metric="autofixRules" /> 条数学上唯一确定的规则：

1. `rostra/geom/valid-normals` — 将封闭网格中向内翻转的三角形绕序一致翻转朝外并归一化法线。
2. `rostra/spatial/grounded-contact` — 沿 `Y` 轴确定性平移受 `on_ground` / `on_top_of` 约束的实体以消除浮空或穿地。
3. `rostra/spatial/pose-joint-limits` — 将越界关节角度钳制到最近的合法边界。
4. `rostra/continuity/audio-lip-sync-bounds` — 将口型与字幕区间钳制到 `[0, durationFrames]` 并消除内部重叠。

::: info 默认 dry-run 预览
`rostra fix` 与 `rostra_fix` 默认均为 dry-run 预览模式；请先审阅修改清单与复检报告，再显式传递 `--write`（CLI）或 `write: true` 与 `path`（MCP）。
:::

## 诊断输出格式

向 `rostra check`、`rostra fix` 或 `rostra explain` 传入 `--format compact | json | sarif`：

- **`compact`** — 适合本地交互排查的简洁文本输出。
- **`json`** — 包含 `evidence`、`why`、`fix` 与 `doNot` 字段的结构化报告。
- **`sarif`** — 兼容 CI 代码扫描平台的 SARIF `2.1.0`。

## 全部 18 条规则索引

<RuleIndexTable source="rostra" locale="zh-cn" />
