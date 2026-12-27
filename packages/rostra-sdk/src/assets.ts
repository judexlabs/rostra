import type { AssetSpec, Buildable } from './types.ts';

type Parametric3dAsset = Extract<AssetSpec, { type: 'parametric_3d' }>;
type StylizedHumanoidAsset = Extract<AssetSpec, { type: 'stylized_humanoid' }>;
type Puppet2dAsset = Extract<AssetSpec, { type: 'puppet_2d' }>;
type Vector2dAsset = Extract<AssetSpec, { type: 'vector_2d' }>;
type ParametricNode = NonNullable<Parametric3dAsset['children']>[number];
type Vec2 = [number, number];
type Vec3 = [number, number, number];

function stripAssetHeader(raw: ParametricNode | Parametric3dAsset): ParametricNode {
  const node: ParametricNode = {};
  if (raw.primitive !== undefined) node.primitive = raw.primitive;
  if (raw.size !== undefined) node.size = raw.size;
  if (raw.radius !== undefined) node.radius = raw.radius;
  if (raw.height !== undefined) node.height = raw.height;
  if (raw.segments !== undefined) node.segments = raw.segments;
  if (raw.profile2d !== undefined) node.profile2d = raw.profile2d;
  if (raw.extrudeDepth !== undefined) node.extrudeDepth = raw.extrudeDepth;
  if ('offset' in raw && raw.offset !== undefined) node.offset = raw.offset;
  if ('rotationDeg' in raw && raw.rotationDeg !== undefined) node.rotationDeg = raw.rotationDeg;
  if (raw.bevel !== undefined) node.bevel = raw.bevel;
  if (raw.chamfer !== undefined) node.chamfer = raw.chamfer;
  if (raw.op !== undefined) node.op = raw.op;
  if (raw.children !== undefined) node.children = raw.children;
  if ('semanticSelector' in raw && raw.semanticSelector !== undefined) {
    node.semanticSelector = raw.semanticSelector;
  }
  if (raw.material !== undefined) node.material = raw.material;
  if (raw.closed !== undefined) node.closed = raw.closed;
  if (raw.missingFaces !== undefined) node.missingFaces = raw.missingFaces;
  if (raw.outwardWinding !== undefined) node.outwardWinding = raw.outwardWinding;
  return cloneNode(node);
}

function cloneNode(node: ParametricNode): ParametricNode {
  return {
    ...node,
    ...(node.size ? { size: [...node.size] } : {}),
    ...(node.offset ? { offset: [...node.offset] } : {}),
    ...(node.rotationDeg ? { rotationDeg: [...node.rotationDeg] } : {}),
    ...(node.bevel ? { bevel: { ...node.bevel } } : {}),
    ...(node.material ? { material: { ...node.material } } : {}),
    ...(node.profile2d ? { profile2d: node.profile2d.map((p) => [...p]) } : {}),
    ...(node.children ? { children: node.children.map(cloneNode) } : {}),
    ...(node.missingFaces ? { missingFaces: [...node.missingFaces] } : {}),
  };
}

class Parametric3dBuilder implements Buildable<Parametric3dAsset> {
  readonly #spec: Parametric3dAsset;

  constructor(spec: Parametric3dAsset) {
    this.#spec = spec;
  }

  #with(patch: Partial<Parametric3dAsset>): Parametric3dBuilder {
    return new Parametric3dBuilder({ ...this.#spec, ...patch });
  }

  box(size: Vec3): Parametric3dBuilder {
    return this.#with({ primitive: 'box', size: [...size] });
  }

  cylinder(radius: number, height: number, segments = 24): Parametric3dBuilder {
    return this.#with({ primitive: 'cylinder', radius, height, segments });
  }

  sphere(radius: number, segments = 24): Parametric3dBuilder {
    return this.#with({ primitive: 'sphere', radius, segments });
  }

  capsule(radius: number, height: number, segments = 24): Parametric3dBuilder {
    return this.#with({ primitive: 'capsule', radius, height, segments });
  }

  extrude2d(profile2d: Vec2[], extrudeDepth: number): Parametric3dBuilder {
    return this.#with({
      primitive: 'extrude_2d',
      profile2d: profile2d.map((p) => [...p]),
      extrudeDepth,
    });
  }

  revolve2d(profile2d: Vec2[], segments = 24): Parametric3dBuilder {
    return this.#with({
      primitive: 'revolve_2d',
      profile2d: profile2d.map((p) => [...p]),
      segments,
    });
  }

  chamfer(distance: number): Parametric3dBuilder {
    return this.#with({ chamfer: distance });
  }

  bevel(spec: NonNullable<Parametric3dAsset['bevel']>): Parametric3dBuilder {
    return this.#with({ bevel: { ...spec } });
  }

  offset(translation: Vec3): Parametric3dBuilder {
    return this.#with({ offset: [...translation] });
  }

  rotationDeg(angles: Vec3): Parametric3dBuilder {
    return this.#with({ rotationDeg: [...angles] });
  }

  semanticSelector(selector: string): Parametric3dBuilder {
    return this.#with({ semanticSelector: selector });
  }

  op(operation: NonNullable<Parametric3dAsset['op']>): Parametric3dBuilder {
    return this.#with({ op: operation });
  }

  child(node: ParametricNode | Buildable<Parametric3dAsset>): Parametric3dBuilder {
    const raw = 'build' in node ? node.build() : node;
    const next = [...(this.#spec.children ?? []), stripAssetHeader(raw)];
    return this.#with({ children: next });
  }

  material(spec: NonNullable<Parametric3dAsset['material']>): Parametric3dBuilder {
    return this.#with({ material: { ...spec } });
  }

  contentHash(hash: string): Parametric3dBuilder {
    return this.#with({ contentHash: hash });
  }

  build(): Parametric3dAsset {
    return {
      ...this.#spec,
      ...(this.#spec.size ? { size: [...this.#spec.size] } : {}),
      ...(this.#spec.offset ? { offset: [...this.#spec.offset] } : {}),
      ...(this.#spec.rotationDeg ? { rotationDeg: [...this.#spec.rotationDeg] } : {}),
      ...(this.#spec.bevel ? { bevel: { ...this.#spec.bevel } } : {}),
      ...(this.#spec.material ? { material: { ...this.#spec.material } } : {}),
      ...(this.#spec.profile2d ? { profile2d: this.#spec.profile2d.map((p) => [...p]) } : {}),
      ...(this.#spec.children ? { children: this.#spec.children.map(cloneNode) } : {}),
      ...(this.#spec.missingFaces ? { missingFaces: [...this.#spec.missingFaces] } : {}),
    };
  }
}

class StylizedHumanoidBuilder implements Buildable<StylizedHumanoidAsset> {
  readonly #spec: StylizedHumanoidAsset;

  constructor(spec: StylizedHumanoidAsset) {
    this.#spec = spec;
  }

  #with(patch: Partial<StylizedHumanoidAsset>): StylizedHumanoidBuilder {
    return new StylizedHumanoidBuilder({ ...this.#spec, ...patch });
  }

  height(heightMeters: number): StylizedHumanoidBuilder {
    return this.#with({ heightMeters });
  }

  headRatio(ratio: number): StylizedHumanoidBuilder {
    return this.#with({ headRatio: ratio });
  }

  hair(preset: string): StylizedHumanoidBuilder {
    return this.#with({ hairPreset: preset });
  }

  outfit(preset: string): StylizedHumanoidBuilder {
    return this.#with({ outfitPreset: preset });
  }

  palette(colors: NonNullable<StylizedHumanoidAsset['palette']>): StylizedHumanoidBuilder {
    return this.#with({ palette: { ...colors } });
  }

  faceStyle(style: string): StylizedHumanoidBuilder {
    return this.#with({ faceStyle: style });
  }

  accessories(items: string[]): StylizedHumanoidBuilder {
    return this.#with({ accessories: [...items] });
  }

  build(): StylizedHumanoidAsset {
    return {
      ...this.#spec,
      ...(this.#spec.palette ? { palette: { ...this.#spec.palette } } : {}),
      ...(this.#spec.accessories ? { accessories: [...this.#spec.accessories] } : {}),
    };
  }
}

class Puppet2dBuilder implements Buildable<Puppet2dAsset> {
  readonly #spec: Puppet2dAsset;

  constructor(spec: Puppet2dAsset) {
    this.#spec = spec;
  }

  #with(patch: Partial<Puppet2dAsset>): Puppet2dBuilder {
    return new Puppet2dBuilder({ ...this.#spec, ...patch });
  }

  svgPath(relativePath: string): Puppet2dBuilder {
    return this.#with({ svgPath: relativePath });
  }

  inlineSvg(markup: string): Puppet2dBuilder {
    return this.#with({ inlineSvg: markup });
  }

  size(widthPx: number, heightPx: number): Puppet2dBuilder {
    return this.#with({ widthPx, heightPx });
  }

  cardMode(enabled: boolean): Puppet2dBuilder {
    return this.#with({ cardMode: enabled });
  }

  joint(jointSpec: NonNullable<Puppet2dAsset['joints']>[number]): Puppet2dBuilder {
    const next = [...(this.#spec.joints ?? []), { ...jointSpec }];
    return this.#with({ joints: next });
  }

  variant(slot: string, layers: string[]): Puppet2dBuilder {
    return this.#with({
      variants: { ...this.#spec.variants, [slot]: [...layers] },
    });
  }

  build(): Puppet2dAsset {
    const variants = this.#spec.variants
      ? Object.fromEntries(Object.entries(this.#spec.variants).map(([k, v]) => [k, [...v]]))
      : undefined;
    return {
      ...this.#spec,
      ...(this.#spec.joints ? { joints: this.#spec.joints.map((j) => ({ ...j })) } : {}),
      ...(variants ? { variants } : {}),
    };
  }
}

class Vector2dBuilder implements Buildable<Vector2dAsset> {
  readonly #spec: Vector2dAsset;

  constructor(spec: Vector2dAsset) {
    this.#spec = spec;
  }

  #with(patch: Partial<Vector2dAsset>): Vector2dBuilder {
    return new Vector2dBuilder({ ...this.#spec, ...patch });
  }

  svgPath(relativePath: string): Vector2dBuilder {
    return this.#with({ svgPath: relativePath });
  }

  inlineSvg(markup: string): Vector2dBuilder {
    return this.#with({ inlineSvg: markup });
  }

  contentHash(hash: string): Vector2dBuilder {
    return this.#with({ contentHash: hash });
  }

  size(widthPx: number, heightPx: number): Vector2dBuilder {
    return this.#with({ widthPx, heightPx });
  }

  cardMode(enabled: boolean): Vector2dBuilder {
    return this.#with({ cardMode: enabled });
  }

  build(): Vector2dAsset {
    return { ...this.#spec };
  }
}

export function cloneAsset(asset: AssetSpec): AssetSpec {
  switch (asset.type) {
    case 'parametric_3d':
      return {
        ...asset,
        ...(asset.size ? { size: [...asset.size] } : {}),
        ...(asset.offset ? { offset: [...asset.offset] } : {}),
        ...(asset.rotationDeg ? { rotationDeg: [...asset.rotationDeg] } : {}),
        ...(asset.bevel ? { bevel: { ...asset.bevel } } : {}),
        ...(asset.material ? { material: { ...asset.material } } : {}),
        ...(asset.profile2d ? { profile2d: asset.profile2d.map((p) => [...p]) } : {}),
        ...(asset.children ? { children: asset.children.map(cloneNode) } : {}),
        ...(asset.missingFaces ? { missingFaces: [...asset.missingFaces] } : {}),
      };
    case 'stylized_humanoid':
      return {
        ...asset,
        ...(asset.palette ? { palette: { ...asset.palette } } : {}),
        ...(asset.accessories ? { accessories: [...asset.accessories] } : {}),
      };
    case 'puppet_2d': {
      const variants = asset.variants
        ? Object.fromEntries(Object.entries(asset.variants).map(([k, v]) => [k, [...v]]))
        : undefined;
      return {
        ...asset,
        ...(asset.joints
          ? {
              joints: asset.joints.map((j) => ({
                ...j,
                ...(j.pivot ? { pivot: [...j.pivot] } : {}),
              })),
            }
          : {}),
        ...(variants ? { variants } : {}),
      };
    }
    case 'vector_2d':
      return { ...asset };
    case 'typography':
      return { ...asset };
  }
}

export function parametric3d(id: string): Parametric3dBuilder {
  return new Parametric3dBuilder({ id, type: 'parametric_3d' });
}

export function stylizedHumanoid(id: string): StylizedHumanoidBuilder {
  return new StylizedHumanoidBuilder({
    id,
    type: 'stylized_humanoid',
    heightMeters: 1.65,
  });
}

export function puppet2d(id: string): Puppet2dBuilder {
  return new Puppet2dBuilder({ id, type: 'puppet_2d' });
}

export function vector2d(id: string): Vector2dBuilder {
  return new Vector2dBuilder({ id, type: 'vector_2d' });
}
