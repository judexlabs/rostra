---
title: Rostra 文档
description: 确定性 2D/2.5D/3D 视频编译器、18 条连续性门禁、无头 wgpu/Vello 渲染器与 5 通道 Control Pack 导出器。
---

Rostra 将声明式 Scene IR v1 JSON（`rostra.scene.json`）编译为帧级可复现的 2D、2.5D 与 3D 画面，执行 <UpstreamCount source="rostra" metric="rules" /> 条确定性质量门禁，使用 `BLAKE3` 增量缓存渲染帧，并流式导出 5 通道 Control Pack 与可选 `ffmpeg` 编码视频。它通过单一 Rust CLI 二进制（`rostra` v<ProductVersion product="rostra" artifact="cli" />）或工作区沙箱 <UpstreamCount source="rostra" metric="mcpTools" /> 工具 `stdio` MCP 服务（`rostra mcp`）无头运行，并提供已发布至 npm 的 `@judexlabs/rostra` v<ProductVersion product="rostra" artifact="sdk" /> TypeScript 构造器 SDK。

## 闭环编译工作流

Rostra 不让编码 Agent 靠猜代码判断空间对齐、遮挡或跨镜头连续性，而是把制片过程收敛为确定性闭环：

<DocsSteps>

1. **编写（Author）** 声明式 `rostra.scene.json`（手写、`rostra init` 生成或通过 TypeScript Builder SDK 构造），定义交付配置、资产、锁定身份的 `cast`、拓扑约束与镜头。
  2. **门禁（Gate）** 运行 `rostra check`（或 `rostra_check`），校验几何、空间、构图与跨镜头连续性规则。
  3. **检查与修复（Inspect & Fix）** 使用 `rostra inspect` 获取 4 视图或相机 PNG 快照及包围盒、可见占比和遮挡体列表，并用 `rostra fix`（默认 dry-run 预览）修复 <UpstreamCount source="rostra" metric="autofixRules" /> 条可自动修复规则。
  4. **预览（Preview）** 通过 `rostra_render_preview` 渲染单帧低分辨率检查图（`beauty`、`depth`、`mask`、`pose`），确认构图后再跑全序列。
  5. **渲染与导出（Render & Export）** 增量渲染视频或 PNG 序列帧、5 通道 Control Pack，或导出水密 `.glb` / `.stl` / `.obj` 模型。

</DocsSteps>

## 工作区架构

| 组件 | 路径 | 职责 |
| --- | --- | --- |
| Scene IR 与求解器 | `crates/rostra-ir` | Scene IR v1 Schema 校验、<UpstreamCount source="rostra" metric="profiles" /> 套交付配置、单遍运动学约束求解与 `BLAKE3` 帧哈希 |
| 几何与骨骼 | `crates/rostra-geom` | 参数化 3D CSG 建模（`manifold-rust`）、水密校验、内置风格化人形骨骼、glTF/VRM 1.0 与 SVG 木偶导入、字体解析及 `.glb`/`.stl`/`.obj` 导出 |
| 连续性门禁 | `crates/rostra-gate` | <UpstreamCount source="rostra" metric="rules" /> 条确定性规则、<UpstreamCount source="rostra" metric="autofixRules" /> 条保守自动修复器及 `compact`/`json`/`sarif` 输出 |
| 无头渲染器 | `crates/rostra-render` | 无头 `wgpu` G-Buffer/beauty 通道、`vello_hybrid`/`vello_cpu` 2D 合成、OpenPose `BODY_18`、`BLAKE3` 缓存、流式 Control Pack 写入与可选 `ffmpeg` 管道 |
| CLI 与 MCP 服务 | `crates/rostra-cli` | 单一 `rostra` 二进制（<UpstreamCount source="rostra" metric="cliSubcommands" /> 个子命令）与工作区沙箱 `stdio` MCP 服务（<UpstreamCount source="rostra" metric="mcpTools" /> 个工具） |
| TypeScript SDK | `packages/rostra-sdk` | 极薄不可变 Scene IR v1 构造器（`@judexlabs/rostra`） |
| 规则规范与技能 | `specs/`, `scripts/build-specs.mjs` | 单源 Markdown 规范，编译生成 `specs/dist/catalog.json` 与 `plugins/rostra/skills/stage-craft/` |
| 多宿主插件 | `plugins/rostra` | Claude Code、Codex 与 Antigravity 清单、MCP 配置、精简 `rules/AGENTS.md` 与技能 |
| 离线基准 | `benchmarks/` | <UpstreamCount source="rostra" metric="benchmarkTasks" /> 道 L1–L4 确定性离线基准题（`suite.json`）与 BYO-Agent 消融评分器 |

## 推荐阅读

<DocsCardGrid>
<DocsCard title="安装与环境配置" icon="rocket" href="/zh-cn/docs/installation">

通过 `install.sh`、`cargo install rostra-cli` 或源码安装，并配置无头 Linux Vulkan（Lavapipe）与 `ffmpeg`。

</DocsCard>
  <DocsCard title="快速开始" icon="open-book" href="/zh-cn/docs/quick-start">

初始化混合 2D/3D 示例工程并跑通 `check`、`inspect`、`fix` 与 `render`。

</DocsCard>
  <DocsCard title="Scene IR v1 与配置" icon="document" href="/zh-cn/docs/scene-ir">

了解右手米制坐标系、交付配置、整数帧时间轴与 `rostra.toml` 治理模式。

</DocsCard>
  <DocsCard title="质量门禁（18 条规则）" icon="approve-check" href="/zh-cn/docs/rules">

浏览完整规则索引、Profile 覆写、自动修复策略与修复指导。

</DocsCard>
</DocsCardGrid>
