---
title: Scene IR v1 与交付配置
description: rostra.scene.json 顶层结构、4 套交付配置、右手米制坐标系、整数帧时间轴与 rostra.toml 治理模式。
---

每个 Rostra 工程由两份职责分离的文件组成：

- **`rostra.scene.json`** — 可移植的声明式 Scene IR v1，描述资产、锁定身份的演员表、约束、镜头、风格与输出。
- **`rostra.toml`** — 本地工作区配置，管理 `cache_dir`、`default_profile`、治理模式 `mode`（`agent` / `human`）与仅限 CLI 生效的 `ffmpeg_path`。

## Scene IR v1 顶层结构

```json
{
  "schemaVersion": "1.0",
  "project": {
    "name": "starter-hybrid",
    "profile": "cinematic-16x9",
    "seed": 42,
    "fps": 24,
    "resolution": [1920, 1080],
    "pixelsPerUnit": 100.0
  },
  "look": {
    "preset": "toon-editorial",
    "toneMapping": "agx",
    "lighting": "studio-three-point",
    "backgroundColor": "#181c24",
    "outline": { "enabled": true, "widthPx": 1.5, "color": "#0b0d12" }
  },
  "assets": [],
  "cast": [],
  "constraints": [],
  "shots": [],
  "outputs": {
    "beauty": { "format": "mp4", "path": "out/final.mp4" },
    "controlPack": { "enabled": false, "dir": "out/control-pack" }
  },
  "exemptPairs": []
}
```

## 4 套交付与门禁配置

显式设置 `project.profile` 可同步确定默认分辨率、帧率、安全边距与规则级别覆写：

| Profile | 默认分辨率 | 默认帧率 | 安全边距 | 规则覆写 |
| --- | --- | --- | --- | --- |
| `short-vertical` | `1080×1920` | `30` | 顶 `8%`、左 `5%`、右 `12%`、底 `20%` | 全部 18 条启用 |
| `cinematic-16x9` | `1920×1080` | `24` | 四边各 `5%` | 全部 18 条启用 |
| `product-showcase` | `1920×1080` | `30` | 四边各 `5%` | `axis-180-rule`、`audio-lip-sync-bounds` 默认 `off` |
| `control-pack` | 项目自定义 | `30` | `0%`（不裁切） | `readability-contrast` 默认 `off` |

## 坐标系与单位

- **3D 手性：** 右手 glTF/VRM 坐标系（`+X` 向右、`+Y` 向上、`+Z` 向前）。
- **长度单位：** 米（`m`）。CAD 毫米尺寸需除以 `1000`。
- **旋转表示：** 角度制欧拉角（`rotationDeg: [x, y, z]`，按 `YXZ` 顺序）或显式单位四元数（`rotationQuat: [x, y, z, w]`）。
- **2D / 2.5D 映射：** 显式配置 `pixelsPerUnit`（默认 `100.0`，将 `1080×1920` 像素居中映射为 `10.8m × 19.2m`、`+Y` 向上）。

## 锁定身份的 `cast` 演员表

在顶层 `cast` 中集中登记每个常驻角色，让 `rostra/continuity/actor-identity-lock` 跨镜头锁定资产哈希、基准身高与实例 Mask 色：

```json
{
  "actorId": "lead",
  "assetId": "hero_rig",
  "heightMeters": 1.65,
  "maskColorHex": "#22c55e",
  "allowedCostumes": ["casual", "formal"]
}
```

省略 `maskColorHex` 时，Rostra 会基于 `BLAKE3(actorId)` 自动生成确定的非黑十六进制颜色。

## 整数帧时间轴

镜头按整数帧（`durationFrames`）连续排列，也可通过 `audioCueStartMs` 与 `audioCueEndMs` 按 `project.fps` 四舍五入推算整数帧长。每帧随机噪声种子由以 `project.seed` 初始化的 `ChaCha8Rng` 顺序生成。

## 治理模式（`rostra.toml`）

```toml
cache_dir = ".rostra/cache"
default_profile = "cinematic-16x9"
mode = "agent"
```

- **`agent` 模式（默认）：** 禁止通过本地配置降级或关闭 `error` 级别规则。
- **`human` 模式：** 允许在配置模板或边界调试时显式覆写规则级别。
