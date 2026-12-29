---
title: 快速开始
description: 初始化混合 2D/3D Rostra 示例工程，运行连续性门禁、检查 4 视图快照、预览自动修复并渲染 Control Pack。
---

本指南带你使用内置的 `hybrid` 启动模板（包含风格化 3D 人形、参数化道具与 2.5D SVG 木偶）完整跑通一次编译器闭环。

<DocsSteps>

1. **初始化示例工程**

     选择 `2d`、`3d` 或 `hybrid` 模板以及交付配置（`short-vertical`、`cinematic-16x9`、`product-showcase` 或 `control-pack`）：

     ```bash
     rostra init --template hybrid --profile cinematic-16x9 --out ./demo
     ```

     命令会生成 `demo/rostra.toml`、`demo/rostra.scene.json` 和 `demo/assets/puppet.svg`。

  2. **运行 18 条确定性门禁**

     ```bash
     rostra check ./demo/rostra.scene.json
     ```

     传入 `--static-only` 可跳过渲染做极速结构迭代，传入 `--format json` 或 `--format sarif` 便于 CI 与 Agent 消费。退出码 `0` 表示无错误。

  3. **检查多视图快照与可见度指标**

     ```bash
     rostra inspect ./demo/rostra.scene.json \
       --frames 0 \
       --views 4view \
       --out-dir ./demo/inspect \
       --json
     ```

     `rostra inspect` 会导出 PNG 快照，并返回世界包围盒、分数形式 `visibilityRatio`、遮挡体 ID 列表、相机矩阵与 OpenPose `BODY_18` 关键点。

  4. **预览保守自动修复**

     `rostra fix` 默认仅做 dry-run 预览。审阅针对 <UpstreamCount source="rostra" metric="autofixRules" /> 条可自动修复规则的修改建议后，再显式传 `--write`：

     ```bash
     rostra fix ./demo/rostra.scene.json
     rostra fix ./demo/rostra.scene.json --write
     ```

  5. **渲染视频与 5 通道 Control Pack**

     ```bash
     rostra render ./demo/rostra.scene.json \
       --out ./demo/out.mp4 \
       --control-pack ./demo/cp
     ```

     未安装 `ffmpeg` 时，非严格模式会跳过视频编码并改为输出无损 PNG 序列帧，同时完整生成 `demo/cp/` 目录（`manifest.json`、`beauty/`、`depth/`、`normal/`、`mask/`、`pose_img/`、`pose.jsonl`、`camera.jsonl`）。加 `--strict-env` 可在缺少 `ffmpeg` 或所需字体时直接失败退出。

</DocsSteps>

## 查询规则说明

每条诊断都附带从 `specs/rules/` 单源编译的 `Why`、`Implement & Fix` 与 `Do NOT` 指导：

```bash
rostra explain rostra/spatial/no-interpenetration
rostra explain rostra/frame/subject-visibility --format json
```

## 导出水密 3D 资产

在确认水密二流形后导出单个资产或整段动画场景：

```bash
rostra export-model ./demo/rostra.scene.json --asset pedestal --out ./demo/pedestal.glb
rostra export-scene ./demo/rostra.scene.json --out ./demo/scene.glb
```

单模型导出支持 `.glb`、`.stl` 与 `.obj`；非流形网格会被拒绝并返回退出码 `1`。

## 下一步

- 阅读 [Scene IR v1 与配置](/zh-cn/docs/scene-ir) 掌握自定义镜头与约束语法。
- 阅读 [资产、骨骼与 2D SVG](/zh-cn/docs/assets-and-rigs) 了解 CSG 布尔树、VRM 1.0 支持范围与木偶变体。
- 接入 [MCP 与多宿主插件](/zh-cn/docs/mcp-and-plugins)，让 Claude Code、Codex 或 Antigravity 直接调用 Rostra。
