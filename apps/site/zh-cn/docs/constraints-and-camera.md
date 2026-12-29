---
title: 约束求解、动作与镜头
description: 单遍拓扑约束求解器、10 个程序化人形动作原语、7 种相机模式、缓动曲线与口型字幕时间轴。
---

Rostra 在每个整数帧上执行一次确定性的单遍拓扑求解，解析关键帧动画与声明式约束（`crates/rostra-ir`）。

## 7 种空间与构图约束

| 约束 `type` | 作用 |
| --- | --- |
| `on_ground` | 将实体在当前姿态下的最低顶点贴合至 `Y = 0`（`mode: "per_frame"` 或 `"rest"`；跳跃可设 `airborne: true`） |
| `on_top_of` | 将 `entityId` 精准叠放到 `supportId` 顶面并支持 `offset` |
| `attach_to` | 将 `entityId` 绑定到 `parentId`（可选 `bone` 插槽或 `semanticFace`、`offset`、`rotationDeg`），并自动豁免父子穿模 |
| `face_target` | 使 `entityId` 朝向 `targetId` |
| `frame_subject` | 按目标景别 `ShotScale` 自动构图 `actorId`，可选 `ruleOfThirds` 与 `padding` |
| `keep_clearance` | 断言约束，要求 `entityA` 与 `entityB` 保持 `minMeters` 净空 |
| `avoid_occlusion` | 要求 `subjectId` 维持最低可见比例（`minVisibility`，默认 `0.75`） |

::: info 保持无环支撑链
每个实体在单个镜头内应只有一个权威父节点（例如要么 `attach_to` 手部骨骼，要么 `on_top_of` 桌面）。循环依赖会在 `rostra/spatial/constraint-residual`（容差 `5mm`）下报错。
:::

为地面与背景显式设置 `entity.role`（`hero`、`prop`、`floor`、`backdrop`、`background`）可避免误触发相机净空报错；坐姿接触可设 `contactIntent: "sit"`（将臀腿压缩容差放宽至 `15mm`），故意重叠可写入 `exemptPairs: [["a", "b"]]`。

## 10 个程序化人形动作原语

在任意人形角色的 `actions[]` 中挂载可混合动作片段（`primitive`、`startFrame`、`endFrame`、`weight`、`speed`、可选 `targetId`）：

`idle_breath`、`walk_cycle`、`wave`、`point_at`、`nod`、`shake_head`、`sit`、`turn_to`、`hold_prop`、`present_gesture`。

动作片段会结合 `project.seed` 生成确定的相位偏移，也可由显式 `boneKeyframes`（`YXZ` 角度或单位四元数）覆盖微调。

## 7 种相机模式与景别规范

通过 `shot.camera.mode` 选择镜头运动方式：

| 模式 | 说明 |
| --- | --- |
| `static` | 固定 `position`、`target`、`up` 与 `fovDeg`（默认 `45`） |
| `dolly` | 从 `position`/`target` 线性或缓动插值到 `endPosition`/`endTarget` |
| `pan` | 机位固定，朝向从 `target` 摇移至 `endTarget` |
| `orbit` | 围绕 `orbitCenter` 以 `orbitRadius` 从 `startAngleDeg` 环绕至 `endAngleDeg` |
| `arc` | 沿弧形轨迹在起止构图之间过渡 |
| `auto_frame` | 根据声明的景别 `scale` 与三分法自动计算机位 |
| `orthographic` | 由 `orthoHeight` 控制尺寸的正交投影 |

支持 5 种缓动曲线（`easing`）：`linear`、`ease_in`、`ease_out`、`ease_in_out`、`step`。

### 标准景别比例区间（`scale`）

| 景别 | 纵向画幅占比 | 常见用途 |
| --- | --- | --- |
| `ecu` | `0.85–1.15` | 大特写细节 |
| `cu` | `0.55–0.85` | 特写情绪或产品主体 |
| `mcu` | `0.38–0.58` | 中近景对话 |
| `ms` | `0.25–0.42` | 中景上半身 |
| `ws` | `0.08–0.28` | 远景/全景建置镜头 |

## 口型（Visemes）与字幕

- 在角色条目的 `visemes[]` 中声明音素口型区间（`phoneme`、`startFrame`、`endFrame`、`weight`）。
- 在 `shot.captions[]` 中声明字幕区间（`text`、`startFrame`、`endFrame`、可选 `assetId`）。
- 所有区间必须落在 `[0, durationFrames]` 内且不重叠（`rostra/continuity/audio-lip-sync-bounds` 可由 `rostra fix` 自动收敛）。
