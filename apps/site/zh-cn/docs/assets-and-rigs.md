---
title: 资产、骨骼与 2D SVG
description: 参数化 3D CSG 建模、内置风格化人形、VRM 1.0 Phase 1 支持范围、可动 2D SVG 木偶与动态排版字体处理。
---

Scene IR v1 在 `assets[]` 下以 `"type"` 标签统一定义五类常用资产形态（含 `puppet_2d` 与 `vector_2d` 共 6 个枚举类型）。

## 1. 参数化 3D CSG（`parametric_3d`）

基于 `manifold-rust` 构建，规范组合基本体与倒角后可保证封闭水密二流形：

- **基本体（6 种）：** `box`、`cylinder`、`sphere`、`capsule`、`extrude_2d`、`revolve_2d`
- **布尔运算（3 种）：** `union`、`diff`、`intersect`
- **布尔前倒角：** `bevel: { radius, segments, selector }` 或 `chamfer`
- **变换与语义选择：** `offset`、`rotationDeg`、`semanticSelector`、`material: { color, metallic, roughness, emissive }`

```json
{
  "type": "parametric_3d",
  "id": "gear_housing",
  "op": "diff",
  "children": [
    { "primitive": "cylinder", "radius": 0.12, "height": 0.08, "segments": 24 },
    { "primitive": "cylinder", "radius": 0.04, "height": 0.12, "segments": 24 }
  ],
  "material": { "color": "#64748b", "metallic": 0.7, "roughness": 0.35 }
}
```

::: tip 在布尔运算之前施加倒角
请直接对基本体或 `extrude_2d` 节点配置 `bevel` / `chamfer`，再执行 `union`、`diff` 或 `intersect`，确保网格严格维持二流形拓扑。
:::

## 2. 内置风格化人形（`stylized_humanoid`）

零外部依赖的程序化角色骨骼，开箱即用于走位编排与 Control Pack 姿态提取：

- **19 根标准骨骼：** `hips`、`spine`、`chest`、`neck`、`head`、`shoulder_l/r`、`upper_arm_l/r`、`lower_arm_l/r`、`hand_l/r`、`upper_leg_l/r`、`lower_leg_l/r`、`foot_l/r`
- **12 个标准表情 / 口型槽位：** `neutral`、`happy`、`angry`、`sad`、`surprised`、`blink`、`aa`、`ih`、`ou`、`ee`、`oh`、`sil`
- **可调参数：** `heightMeters`（默认 `1.65`）、`headRatio`、`bodyType`、`hairPreset`、`outfitPreset`、`palette: { skin, hair, primary, secondary, accent }`、`accessories`、`faceStyle`。

## 3. 外部 glTF 2.0 与 VRM 1.0（`gltf_vrm`）

支持导入 `.glb` 或 `.gltf` 角色与道具（MCP 模式下会严格沙箱校验外部 buffer 与图片 URI）。

::: warning Phase 1 VRM 支持范围
Rostra 会映射 VRM 1.0 的 19 根标准人形骨骼、12 个标准表情 morph target 与基础 PBR 贴图，并统一走自研 `toon-clean` / `toon-editorial` / `minimal-pbr` 着色。**Phase 1 明确忽略 `VRMC_springBone`（发丝/衣摆物理）与 `VRMC_materials_mtoon`，且不支持 VRM 0.x。**
:::

建议在 `gltf_vrm` 上固定 `contentHash`，防止外部文件被无意替换而逃过 `rostra/continuity/actor-identity-lock`。

## 4. 可动 2D SVG 木偶（`puppet_2d`）与矢量层（`vector_2d`）

Rostra 通过 XML 预处理 + `usvg` 解析 SVG 并保留 `data-part`、`data-layer` 与 `id` 属性：

- 在 `joints[]` 中定义层级 2D 旋转关节（`name`、`parent`、`pivot`、`minAngleDeg`、`maxAngleDeg`）。
- 在 `variants` 中声明离散换装槽位（如 `{ "mouth": ["mouth_neutral", "mouth_happy"] }`），通过 `variantKeyframes` 逐帧切换。
- 设置 `cardMode: true` 可将木偶作为 2.5D 卡片置入 3D 空间（由 `vello_hybrid` / `vello_cpu` 光栅化），`false` 则走 2D 叠加层。
- 自动生成 `parry2d` 碰撞代理供穿模/重叠校验使用。

## 5. 动态排版与字幕（`typography`）

支持以 2D 叠加或 2.5D 卡片（`cardMode`）方式渲染标题与字幕：

- 内置静态 `Inter-Regular.ttf` 拉丁字集（`SIL OFL-1.1`），实现零网络确定性渲染。
- 可通过 `fontPath` 或 `project.fontDirs` 提供自定义字体（例如中文字体）。
- 字体文件字节会直接计入 `BLAKE3` 帧缓存哈希，替换 `.ttf` 会精准失效受影响帧。
- `--strict-env` 下若触发字体回退或缺少字形，将以 `RST-ENV-003`（退出码 `2`）直接失败。
