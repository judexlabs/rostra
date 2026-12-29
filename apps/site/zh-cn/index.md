---
layout: home
title: Rostra — 确定性 2D/2.5D/3D 视频编译器与连续性门禁
description: 将声明式 Scene IR v1 JSON 编译为帧级可复现的 2D/2.5D/3D 画面，执行 18 条确定性连续性门禁，基于 BLAKE3 增量缓存并流式导出 5 通道 Control Pack。

hero:
  name: Rostra
  text: 面向编码 Agent 的确定性制片与渲染内核。
  tagline: 将声明式 Scene IR v1 JSON 编译为帧级可复现的 2D、2.5D 与 3D 画面，内置 18 条确定性规则、BLAKE3 帧级增量缓存与 5 通道 Control Pack 流式导出，通过单一 Rust CLI 或工作区沙箱 stdio MCP 服务运行。
  actions:
    - theme: brand
      text: 查看成品展示
      link: /zh-cn/showcase
    - theme: alt
      text: 阅读文档
      link: /zh-cn/docs
    - theme: alt
      text: 安装 Rostra
      link: '#install'

features:
  - title: Scene IR v1 与运动学
    details: JSON Schema 校验、4 套交付配置、单遍拓扑约束求解（on_ground、on_top_of、attach_to、face_target、frame_subject）、整数帧时间轴与锁定角色 Mask 色板。
  - title: 18 条连续性门禁
    details: 覆盖水密流形、法线朝向、骨骼绑定、穿模净空、安全区、像素级遮挡可见度、WCAG 字幕对比度、180° 轴线、跳切与口型边界，支持 4 条保守自动修复规则。
  - title: 无头 wgpu / Vello 与缓存
    details: 支持 Toon Clean、Sobel 描边 Editorial 与 Minimal PBR 三种着色预设，无硬件 GPU 时自动回退软件适配器（vello_cpu）；BLAKE3 缓存涵盖字体字节变更失效，并支持 ffmpeg 管道直出视频。
  - title: Control Pack 与沙箱 MCP
    details: 流式输出 1 起始 6 位帧编号的 5 通道 Control Pack（beauty、depth、normal、mask、OpenPose BODY_18）与 pose/camera JSONL，提供 10 个 CLI 子命令与 8 个沙箱 MCP 工具。
---

## 安装 Rostra {#install}

Rostra 以原生 `rostra` CLI（<ProductVersion product="rostra" artifact="cli" />，<UpstreamCount source="rostra" metric="cliSubcommands" /> 个子命令 + <UpstreamCount source="rostra" metric="mcpTools" /> 个 stdio MCP 工具）与 `@judexlabs/rostra` TypeScript SDK（<ProductVersion product="rostra" artifact="sdk" />）发布，覆盖 <UpstreamCount source="rostra" metric="profiles" /> 套交付配置下的 <UpstreamCount source="rostra" metric="rules" /> 条确定性质量门禁。

::: code-group

```sh [install.sh]
curl -fsSL https://github.com/judexlabs/rostra/releases/latest/download/install.sh | sh
rostra init --template hybrid --profile cinematic-16x9 --out ./demo
rostra check ./demo/rostra.scene.json
rostra inspect ./demo/rostra.scene.json --frames 0 --views 4view --out-dir ./demo/inspect
rostra render ./demo/rostra.scene.json --out ./demo/out.mp4 --control-pack ./demo/cp
```

```sh [Cargo]
cargo install rostra-cli
rostra --version
```

```sh [TS SDK]
pnpm add @judexlabs/rostra
```

```json [MCP]
{
  "mcpServers": {
    "rostra": {
      "command": "rostra",
      "args": ["mcp"]
    }
  }
}
```

:::

::: tip 校验下载与自动回退
`install.sh` 在解包前强制校验 SHA-256 并检查 tar 条目类型（Windows `x86_64` `.zip` 归档可从 GitHub Releases 下载）。`ffmpeg` 与硬件 GPU 均为可选：非严格模式下自动输出无损 PNG 序列帧并回退至 CPU 软件渲染。Lavapipe 与严格模式说明见[安装与环境配置](/zh-cn/docs/installation)。
:::

## 5 通道 Control Pack 契约

`ControlPackWriter` 按 1 起始 6 位帧编号（`000001.png`, ...）流式写入与 JSONL 日志对齐的 5 通道画面，供下游 ControlNet 工作流使用；也可在[交互成品展示](/zh-cn/showcase)中逐帧检视已渲染的 2D、3D 与混合样例。

| 条目 | 内容 |
| --- | --- |
| `manifest.json` | `schemaVersion`、`fps`、分辨率、`frameHashes`、渲染后端与 `resolvedFonts` |
| `beauty/` | RGBA 最终画面 PNG 序列帧 |
| `depth/` | 16-bit 灰度深度图 PNG 序列帧 |
| `normal/` | 世界/视图法线 RGB 序列帧 |
| `mask/` | 确定性 ID 蒙版 RGB 序列帧 |
| `pose_img/` | OpenPose `BODY_18` 骨架 RGB 序列帧 |
| `pose.jsonl` | 逐帧 `BODY_18` 关键点记录 |
| `camera.jsonl` | 逐帧相机内外参记录 |

## 退出码与环境错误码

| 代码 | 状态 | 触发条件 |
| --- | --- | --- |
| `0` | 通过 | 门禁校验通过且命令执行成功。 |
| `1` | 门禁失败 | 命中 `error` 级别规则、超出 `--max-warnings` 阈值或导出水密校验失败。 |
| `2` | 输入 / 环境错误 | 解析错误、资源缺失、治理策略拦截、沙箱越界或严格模式环境/GPU 检查失败。 |
| `RST-SEC-001` | 沙箱越界拒绝 | 路径、软链接、glTF 外部 URI、字体/缓存目录或 MCP `ffmpeg_path` 覆盖逃逸出工作区根目录。 |
| `RST-ENV-001` | `ffmpeg` 不可用 | 在 `--strict-env` 下找不到有效 `ffmpeg`。 |
| `RST-ENV-002` | 拒绝软件渲染 | 在 `--strict-gpu` 下无可用硬件 GPU。 |
| `RST-ENV-003` | 严格字体校验失败 | 在 `--strict-env` 下触发字体回退或缺少字形。 |

## 文档与展示

<DocsCardGrid>
<DocsCard title="交互成品展示" description="逐帧检视 Control Pack 通道、拖拽 360° PBR 转盘并复制 Scene IR / TS SDK 源码。" href="/zh-cn/showcase" icon="laptop" />
<DocsCard title="Rostra 文档概览" description="架构总览、闭环编译流程与工作区 Crate 职责。" href="/zh-cn/docs" icon="open-book" />
<DocsCard title="18 条质量门禁" description="完整规则矩阵、配置覆盖与保守自动修复策略。" href="/zh-cn/docs/rules" icon="approve-check" />
<DocsCard title="MCP 与多宿主插件" description="将 8 个工作区沙箱 stdio MCP 工具接入编码 Agent 宿主。" href="/zh-cn/docs/mcp-and-plugins" icon="puzzle" />
</DocsCardGrid>
