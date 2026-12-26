---
title: 构图与连续性规则（9 条）
description: Rostra 中全部 4 条相机/实渲构图规则与 5 条跨镜头时间轴连续性规则的详细说明与修复指导。
---

本页收录 <UpstreamCount source="rostra" metric="frameRules" /> 条构图规则（`frame`）与 <UpstreamCount source="rostra" metric="continuityRules" /> 条跨镜头连续性规则（`continuity`）。

## 构图规则（`frame`）

### `subject-in-safe-area`

- **规则 ID：** `rostra/frame/subject-in-safe-area` · **层级：** `camera` · **默认级别：** `ERROR` · **自动修复：** `否` · **标准：** `SMPTE-RP-2046-1`
- **摘要：** 主体锚点（头面部或产品主体包围盒）与屏幕字幕须位于当前 Profile 安全区内且不被画幅边缘裁切。
- **原因：** 竖屏平台会在右侧与底部覆盖交互按钮与字幕条（`short-vertical` 右 `12%`、底 `20%`），横屏播放器也会裁切外围边缘。
- **修复建议：** 遵守各 Profile 安全边距（`short-vertical`：顶 `8%`、左 `5%`、右 `12%`、底 `20%`；`cinematic-16x9` 与 `product-showcase`：四边 `5%`），调整机位距离、FOV 或 `auto_frame` 三分法偏移。
- **禁止做法：** 不要裁掉说话角色的眼睛或额头，也不要只为了绕过裁切告警就把成片切到 `control-pack` 配置。

### `subject-visibility`

- **规则 ID：** `rostra/frame/subject-visibility` · **层级：** `camera` · **默认级别：** `ERROR` · **自动修复：** `否`
- **摘要：** 声明了 `avoid_occlusion` 的主体在 `parry3d` 多射线采样或实渲 `instance_mask` 中至少须保持 `75%` 可见（默认），并报出遮挡体 ID。
- **原因：** 道具、立柱、字幕或前景人物挡住主角会破坏叙事清晰度并毁坏 `pose` 与 `mask` 条件通道。
- **修复建议：** 移开报告中指出的遮挡体、调整走位深度或抬高/环绕机位；运行 `rostra inspect` 查看精确可见占比与 `occluders` 列表；刻意过肩镜头可针对该约束调整 `minVisibility`。
- **禁止做法：** 不要把前景遮挡道具标成 `background` 来绕过遮挡统计。

### `shot-scale-consistency`

- **规则 ID：** `rostra/frame/shot-scale-consistency` · **层级：** `camera` · **默认级别：** `WARN` · **自动修复：** `否`
- **摘要：** 镜头声明景别（`ecu`、`cu`、`mcu`、`ms` 或 `ws`）时，主体实际纵向画幅占比须匹配对应景别区间。
- **原因：** 景别标签失真会干扰剪辑节奏、破坏 `jump-cut-guard` 计算并让 `auto_frame` 构图错位。
- **修复建议：** 对齐电影景别区间：`ecu`（`0.85+`）、`cu`（`0.55–0.85`）、`mcu`（`0.38–0.58`）、`ms`（`0.25–0.42`）、`ws`（`0.08–0.28`）；调整机位距离/FOV、修正声明景别或改用 `camera.mode: "auto_frame"`。
- **禁止做法：** 不要把全景建置镜头标成 `cu`，也不要用 `fovDeg > 90` 的畸变镜头硬凑比例。

### `readability-contrast`

- **规则 ID：** `rostra/frame/readability-contrast` · **层级：** `rendered` · **默认级别：** `WARN`（`control-pack`：`OFF`） · **自动修复：** `否` · **标准：** `WCAG-2.2-1.4.3`
- **摘要：** 采样渲染帧中，字幕/文字与底衬之间须保持可读对比度（参考 WCAG AA `>= 4.5:1`），主体剪影与相邻背景之间也须有清晰亮度分离。
- **原因：** 低对比度字幕在移动端难以阅读，主体亮度贴近背景会让渲染画面显得灰暗模糊。
- **修复建议：** 为 `typography` 添加底衬卡片、阴影板或高对比文字色；调整 `look` 下的轮廓光、描边粗细/颜色或背景亮度。仅在 `control-pack` 模式下允许关闭。
- **禁止做法：** 不要把字幕字色和背景设到相近亮度，也不要在 `short-vertical` / `product-showcase` 成片上忽略低对比告警。

## 连续性规则（`continuity`）

### `actor-identity-lock`

- **规则 ID：** `rostra/continuity/actor-identity-lock` · **层级：** `timeline` · **默认级别：** `ERROR` · **自动修复：** `否`
- **摘要：** 同一个 `actorId` 在所有镜头中必须保持相同的资产内容哈希、基准身高 `heightMeters` 与锁定 `maskColorHex`，除非在 `cast.allowedCostumes` 中显式声明换装。
- **原因：** 切镜时静默换模型、身高漂移或 Mask 颜色变化会破坏角色一致性并导致下游 Control Pack 追踪失败。
- **修复建议：** 在顶层 `cast` 表集中登记角色（省略 `maskColorHex` 时按 `BLAKE3(actorId)` 生成），将合法换装登记在 `cast.allowedCostumes[]`，并固定 `gltf_vrm` 的 `contentHash`。
- **禁止做法：** 不要用多个临时 `actorId` 复制同一角色绕过校验，也不要在单个镜头里篡改 `heightMeters` 伪造透视。

### `axis-180-rule`

- **规则 ID：** `rostra/continuity/axis-180-rule` · **层级：** `timeline` · **默认级别：** `WARN`（`product-showcase`：`OFF`） · **自动修复：** `否`
- **摘要：** 共享同一对交互主体的连续镜头在没有过渡运镜时，机位应保持在二人连线的同一侧，除非显式声明 `allowAxisCross: true`。
- **原因：** 越轴会导致正反打镜头中的左右方向瞬间反转，让两位对话者看起来背向而坐或互换位置。
- **修复建议：** 将正反打机位保持在 `A -> B` 向量的同一半平面；如需换边，插入中性交代镜头或连续 `arc`/`orbit` 运镜；刻意制造迷失感时标记 `allowAxisCross: true`。
- **禁止做法：** 不要为了迁就越轴机位而盲目反转角色朝向。

### `jump-cut-guard`

- **规则 ID：** `rostra/continuity/jump-cut-guard` · **层级：** `timeline` · **默认级别：** `WARN` · **自动修复：** `否`
- **摘要：** 聚焦同一主体的连续镜头，相机视角变化应 `>= 20°` 或景别纵向占比变化 `>= 15%`，以防刺眼的意外跳切。
- **原因：** 在几乎相同的机位之间切换会让主体姿态或背景显得生硬抽动。
- **修复建议：** 遵循 30 度/景别递进准则，改变 `>= 20°` 方位/仰角或跨景别切换；需要连续感时合并为带 `dolly`/`pan` 运动的单镜头，或插入切出镜头。
- **禁止做法：** 不要只微调 `2–5°` 来模拟剪辑节奏。

### `teleport-velocity`

- **规则 ID：** `rostra/continuity/teleport-velocity` · **层级：** `timeline` · **默认级别：** `ERROR` · **自动修复：** `否`
- **摘要：** 同一镜头内任意实体在相邻帧间的线位移与角速度须在物理连续阈值内，除非关键帧或节拍显式标记 `teleport: true`。
- **原因：** 未标记的单帧瞬移会产生伪运动模糊、破坏下游视频模型光流先验，并暴露帧单位错配或关键帧覆盖错误。
- **修复建议：** 核对关键帧时间戳与缓动曲线、检查欧拉角顺序并优先使用最短弧四元数 slerp；仅在刻意瞬移或闪烁出现时标记 `teleport: true`。
- **禁止做法：** 不要在整段镜头上滥用 `teleport: true` 掩盖坏曲线或放宽全局速度阈值。

### `audio-lip-sync-bounds`

- **规则 ID：** `rostra/continuity/audio-lip-sync-bounds` · **层级：** `timeline` · **默认级别：** `WARN`（`product-showcase`：`OFF`） · **自动修复：** `是`
- **摘要：** 所有口型 viseme 与字幕区间必须落在所属镜头帧范围内且互不重叠，总时间轴时长须与挂载音轨误差在 `200ms` 内。
- **原因：** 越界或重叠的口型会让角色嘴部卡死或闪烁，音画时长偏差则会截断尾音或造成尾部静音。
- **修复建议：** 使用 `rostra fix` 将区间确定性钳制至 `[0, durationFrames]` 并消除重叠。WAV 音轨支持零依赖纯 Rust 解析时长；MP3/FLAC/OGG/M4A 等压缩格式需依赖 `ffprobe`/`ffmpeg`（缺失时输出 `AUDIO_PROBE_UNAVAILABLE`，在 `--strict-env` 下直接失败）。
- **禁止做法：** 不要在严格发布校验中忽略 `AUDIO_PROBE_UNAVAILABLE`，也不要把互斥音素叠在同一帧区间。
