---
title: 无头渲染与 Control Pack
description: 无头 wgpu 着色与 G-Buffer 通道、Vello 2D 合成、CPU 自动回退、BLAKE3 增量缓存、ffmpeg 管道与 5 通道 Control Pack 契约。
---

`crates/rostra-render` 完全无头运行，使用 `wgpu` 处理 3D G-Buffer/beauty 通道，并用 `vello_hybrid` / `vello_cpu` 光栅化 2D 矢量、2.5D SVG 卡片与排版层。

## 渲染风格、布光与色调映射

| 配置项 | 支持取值 |
| --- | --- |
| `look.preset` | `toon-clean`、`toon-editorial`（带屏幕空间 Sobel 描边）、`minimal-pbr`（GGX + 程序化棚拍 IBL + 9 采样 PCF 阴影） |
| `look.lighting` | `studio-three-point`、`soft-daylight`、`rim-dramatic`、`flat` |
| `look.toneMapping` | `agx`（默认）、`linear`、`reinhard` |
| `look.outline` | `{ enabled, widthPx, color }` |

## 无头 GPU 与软件自动回退

- 检测到硬件 GPU 适配器时，优先走硬件 `wgpu` 与 `vello_hybrid`。
- 在无 GPU 的服务器或 CI（例如安装 Mesa Lavapipe 的 Linux Runner）上，自动回退至 CPU 软件适配器与 `vello_cpu`，并在 `manifest.json` 中记录实际渲染后端。
- 传入 `--strict-gpu`（或 MCP `strictGpu: true`）可拒绝软件适配器并报 `RST-ENV-002`（退出码 `2`）。

## `BLAKE3` 帧级增量缓存

每一帧都会计算包含场景参数、实体世界变换、相机内外参、资产内容哈希与字体文件字节的 `BLAKE3` 哈希。

- 局部微调（例如修改某个道具颜色、单个镜头机位或手势）只重绘失效帧——在 Rostra 的 L3 基准测试中缓存命中率可保持 `>= 80%`。
- 传 `--no-cache` 强制全量重绘，传 `--only-frames a..b` 仅渲染指定帧区间。

## 5 通道 Control Pack 目录契约

通过 `--control-pack <dir>` 或 `outputs.controlPack.enabled: true` 启用。`ControlPackWriter` 按 1 起始 6 位数字（`000001.png`, ...）流式输出：

```text
<control-pack-dir>/
├── manifest.json     # schemaVersion、fps、分辨率、shots、palettes、frameHashes、backend、resolvedFonts
├── beauty/           # RGBA 最终画面 PNG 序列帧
├── depth/            # 16-bit 灰度深度图 PNG 序列帧
├── normal/           # RGB 世界/视图法线 PNG 序列帧
├── mask/             # RGB 锁定角色/道具 ID 蒙版 PNG 序列帧
├── pose_img/         # RGB OpenPose BODY_18 骨架 PNG 序列帧
├── pose.jsonl        # 逐帧 BODY_18 2D/3D 关键点 JSONL 记录
└── camera.jsonl      # 逐帧相机内外参 JSONL 记录
```

::: tip 确定性角色蒙版与 BODY_18
每个演员跨镜头保持基于 `BLAKE3(actorId)`（或 `cast[].maskColorHex`）锁定的非黑蒙版颜色。合成头部关键点（`nose`、`r_eye`、`l_eye`、`r_ear`、`l_ear`）随实体缩放线性伸缩，并在 `pose.jsonl` 中标记 `synthetic: true`。
:::

## 可选 `ffmpeg` 管道封装

渲染目标为 `.mp4`、`.mkv`、`.mov` 或 `.webm` 时，Rostra 直接经 `stdin` 向 `ffmpeg` 输送原始 RGBA 帧并可选混入 `project.audioTrack`。

- 非严格模式下找不到 `ffmpeg` 时，会在报告中显式标记 `skipped`（`FFMPEG_UNAVAILABLE`）并改为输出无损 PNG 序列帧。
- 传入 `--strict-env` 则直接报 `RST-ENV-001`（退出码 `2`）。
- 注意：Rostra 不负责 TTS 语音合成或语音自动对齐口型，请从外部提供音轨文件与帧边界明确的 `visemes[]`。
