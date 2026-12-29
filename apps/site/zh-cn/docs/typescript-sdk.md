---
title: TypeScript SDK 与故障排查
description: 安装并使用不可变 Scene IR v1 构造器 @judexlabs/rostra，并排查常见退出码、沙箱、字体、GPU 与 ffmpeg 错误。
---

`@judexlabs/rostra`（`packages/rostra-sdk`，v<ProductVersion product="rostra" artifact="sdk" />）是一个极薄、不可变的 TypeScript 构造器 SDK，用于生成规范化的 `rostra.scene.json`（Scene IR v1）。

## 安装

```bash
pnpm add @judexlabs/rostra
# or
npm install @judexlabs/rostra
```

## 本地校验与测试

```bash
pnpm install --frozen-lockfile
cargo build --bin rostra
pnpm sdk:build
pnpm sdk:check
pnpm sdk:test
```

## 构造器 API 示例

所有构造器在调用 `.build()` 时都会深拷贝嵌套数组与对象，可安全复用镜头、相机与 CSG 子树：

```ts
import {
  createScene,
  parametric3d,
  puppet2d,
  serializeScene,
  shot,
  stylizedHumanoid,
  vector2d,
} from '@judexlabs/rostra';

const housing = parametric3d('gear_housing')
  .op('diff')
  .child(
    parametric3d('outer')
      .cylinder(0.12, 0.08, 24)
      .offset([0, 0.04, 0])
      .semanticSelector('outer_body'),
  )
  .child(parametric3d('bore').cylinder(0.04, 0.12, 24).offset([0, 0.04, 0]))
  .material({ color: '#64748b', metallic: 0.7, roughness: 0.35 });

const host = stylizedHumanoid('host_rig').height(1.65).hair('short').outfit('casual');

const badge = puppet2d('badge')
  .svgPath('assets/badge.svg')
  .size(180, 260)
  .cardMode(true)
  .variant('mouth', ['mouth_neutral', 'mouth_happy']);

const backdrop = vector2d('bg_diagram')
  .svgPath('assets/backdrop.svg')
  .size(1920, 1080);

const scene = createScene('sdk-demo')
  .profile('cinematic-16x9')
  .seed(42)
  .fps(24)
  .resolution(1920, 1080)
  .asset(housing)
  .asset(host)
  .asset(badge)
  .asset(backdrop)
  .cast({ actorId: 'host', assetId: 'host_rig', heightMeters: 1.65, maskColorHex: '#22c55e' })
  .constraint({ type: 'on_ground', entityId: 'host', mode: 'rest' })
  .shot(
    shot('shot_01')
      .durationFrames(24)
      .scale('ms')
      .primarySubject('host')
      .camera({ mode: 'static', position: [0.2, 1.35, 5.5], target: [0, 0.85, 0], fovDeg: 42 })
      .stage({ entityId: 'host', actorId: 'host', role: 'hero', position: [0, 0, 0] }),
  )
  .controlPack(true, 'out/control-pack');

const json = serializeScene(scene);
```

## 常见故障排查

| 现象 / 错误码 | 原因 | 解决方法 |
| --- | --- | --- |
| `rostra check` 返回退出码 `1` | 命中 `error` 规则或超出 `--max-warnings` | 查看诊断 JSON，运行 `rostra explain <rule-id>`，预览 `rostra fix` 或调整场景 |
| `rostra export-model` 返回退出码 `1` | 网格未通过水密二流形校验 | 在布尔运算之前施加 `bevel`/`chamfer`，消除零面积或开放面 |
| `RST-SEC-001`（退出码 `2`） | 路径、软链接、外部 glTF URI、字体/缓存目录或 MCP `ffmpeg_path` 越界 | 将全部输入/输出保持在工作区根目录内；MCP 模式请在宿主机设置 `ROSTRA_FFMPEG_PATH` |
| `RST-ENV-001`（退出码 `2`） | `--strict-env` 下缺少或找不到有效 `ffmpeg` | 安装 `ffmpeg` 或设置 `ROSTRA_FFMPEG_PATH`，或去掉 `--strict-env` 降级输出 PNG |
| `RST-ENV-002`（退出码 `2`） | `--strict-gpu` 下无可用硬件 GPU | 安装硬件 Vulkan 驱动，或去掉 `--strict-gpu` 自动回退软件渲染（`vello_cpu`） |
| `RST-ENV-003`（退出码 `2`） | `--strict-env` 下触发字体回退或缺少字形 | 通过 `fontPath` 或 `project.fontDirs` 提供覆盖目标字符集的 `.ttf`/`.otf` |
| `AUDIO_PROBE_UNAVAILABLE` | 无 `ffprobe`/`ffmpeg` 时探测压缩音频（`mp3`/`flac`/`ogg`/`m4a`） | 转为未压缩 RIFF/WAV 音轨做零依赖解析，或安装 `ffmpeg` |
