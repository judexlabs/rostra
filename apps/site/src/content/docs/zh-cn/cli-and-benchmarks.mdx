---
title: CLI 与离线基准
description: 全部 10 个 rostra CLI 子命令参数、退出码与 12 道 L1–L4 离线基准及消融评测说明。
---

全部 <UpstreamCount source="rostra" metric="cliSubcommands" /> 个子命令均内置于单一 `rostra` 二进制（`crates/rostra-cli`）。

## 子命令参考

| 子命令 | 常用参数 | 作用 |
| --- | --- | --- |
| `rostra init` | `--profile <p>`, `--template 2d\|3d\|hybrid`, `--out <dir>` | 生成 `rostra.toml`、`rostra.scene.json` 与启动模板资产 |
| `rostra check <scene>` | `--profile <p>`, `--format compact\|json\|sarif`, `--static-only`, `--max-warnings <n>`, `--strict-env`, `--strict-gpu` | 运行全部 <UpstreamCount source="rostra" metric="rules" /> 条确定性质量门禁 |
| `rostra fix <scene>` | `--write \| --dry-run`, `--format compact\|json\|sarif` | 预览（默认）或写回 <UpstreamCount source="rostra" metric="autofixRules" /> 条可自动修复规则的修正结果 |
| `rostra inspect <scene>` | `--frames 0,10`, `--views 4view\|camera`, `--out-dir <dir>`, `--json`, `--strict-gpu` | 渲染多视图/相机 PNG 快照，并输出包围盒、可见占比、遮挡体与姿态 JSON |
| `rostra render <scene>` | `--out <file\|dir>`, `--control-pack <dir>`, `--only-frames a..b`, `--no-cache`, `--strict-env`, `--strict-gpu` | 增量渲染视频/PNG 序列帧及可选 5 通道 Control Pack |
| `rostra export-model <scene>` | `--asset <id>`, `--out <file.{glb,stl,obj}>` | 校验水密流形并导出单个 3D 资产网格 |
| `rostra export-scene <scene>` | `--out <file.glb>` | 将整段动画 3D 场景导出为 `.glb` |
| `rostra explain <rule-id>` | `--format compact\|json` | 打印单条规则的 `Why`、`Implement & Fix` 与 `Do NOT` 规范说明 |
| `rostra bench <suite.json>` | `--ablation <trace.jsonl>`, `--out <report.json>` | 运行 L1–L4 离线基准与可选 BYO-Agent 消融评分 |
| `rostra mcp` | `--workspace <dir>` | 启动工作区沙箱本地 `stdio` MCP 服务（<UpstreamCount source="rostra" metric="mcpTools" /> 个工具） |

## 退出码契约

- **`0`** — 门禁通过且命令成功完成。
- **`1`** — 命中 `error` 规则、超出 `--max-warnings` 或水密导出校验失败。
- **`2`** — 解析/输入错误、资产缺失、治理策略拦截、沙箱越界（`RST-SEC-001`）或严格环境/GPU 校验失败（`RST-ENV-001..003`）。

## 离线 L1–L4 基准套件

Rostra 在 `benchmarks/suite.json` 内置了 <UpstreamCount source="rostra" metric="benchmarkTasks" /> 道确定性离线评测题，涵盖四个层级：

| 层级 | 题目 ID | 评测目标 |
| --- | --- | --- |
| `L1` | `l1_gear_housing`、`l1_bracket_mount`、`l1_phone_stand` | 参数化 CSG 布尔建模与水密流形校验 |
| `L2` | `l2_duo_dialogue`、`l2_hybrid_explainer`、`l2_vertical_story` | 多镜头身份锁定、180° 轴线、3D + SVG 2.5D 混合编排与 9:16 安全区 |
| `L3` | `l3_edit_palette`、`l3_edit_gesture`、`l3_edit_camera` | 局部改色/改手势/改机位保持 `>= 80%` `BLAKE3` 帧缓存命中 |
| `L4` | `l4_control_walk`、`l4_control_duo`、`l4_control_product` | 5 通道 Control Pack 的帧、蒙版、姿态、相机与 manifest 一致性 |

零网络离线运行：

```bash
rostra bench benchmarks/suite.json --out ./bench-report.json
rostra bench benchmarks/suite.json \
  --ablation benchmarks/fixtures/ablation_trace.jsonl \
  --out ./ablation-report.json
```

`--ablation` 读取外部 BYO-Agent 记录的 JSONL 轨迹，对比关闭 vs 开启 `rostra-gate` 时的穿模事件数、迭代轮次与外部记录 Token 消耗。
