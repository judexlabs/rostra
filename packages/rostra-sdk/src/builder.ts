import { cloneAsset } from './assets.ts';
import { cloneShot } from './shots.ts';
import type { AssetSpec, Buildable, ConstraintSpec, SceneIr, ShotSpec } from './types.ts';

type ProfileId = SceneIr['project']['profile'];
type LookConfig = NonNullable<SceneIr['look']>;
type CastMember = SceneIr['cast'][number];
type OutputsSpec = NonNullable<SceneIr['outputs']>;

function cloneLook(look: LookConfig): LookConfig {
  return {
    ...look,
    ...(look.outline ? { outline: { ...look.outline } } : {}),
  };
}

function cloneCastMember(member: CastMember): CastMember {
  return {
    ...member,
    ...(member.allowedCostumes ? { allowedCostumes: [...member.allowedCostumes] } : {}),
  };
}

function cloneConstraint(item: ConstraintSpec): ConstraintSpec {
  switch (item.type) {
    case 'on_top_of':
      return { ...item, ...(item.offset ? { offset: [...item.offset] } : {}) };
    case 'attach_to':
      return {
        ...item,
        ...(item.offset ? { offset: [...item.offset] } : {}),
        ...(item.rotationDeg ? { rotationDeg: [...item.rotationDeg] } : {}),
      };
    case 'frame_subject':
      return {
        ...item,
        ...(item.ruleOfThirds ? { ruleOfThirds: [...item.ruleOfThirds] } : {}),
      };
    default:
      return { ...item };
  }
}

function cloneOutputs(outputs: OutputsSpec): OutputsSpec {
  return {
    ...(outputs.beauty ? { beauty: { ...outputs.beauty } } : {}),
    ...(outputs.controlPack
      ? {
          controlPack: {
            ...outputs.controlPack,
            ...(outputs.controlPack.channels
              ? { channels: [...outputs.controlPack.channels] }
              : {}),
          },
        }
      : {}),
  };
}

function defaultResolutionFor(profile: ProfileId): [number, number] {
  return profile === 'short-vertical' ? [1080, 1920] : [1920, 1080];
}

function defaultFpsFor(profile: ProfileId): number {
  return profile === 'cinematic-16x9' ? 24 : 30;
}

class SceneBuilder implements Buildable<SceneIr> {
  readonly #scene: SceneIr;

  constructor(scene: SceneIr) {
    this.#scene = scene;
  }

  #with(patch: Partial<SceneIr>): SceneBuilder {
    return new SceneBuilder({ ...this.#scene, ...patch });
  }

  profile(profileId: ProfileId): SceneBuilder {
    return this.#with({
      project: {
        ...this.#scene.project,
        profile: profileId,
        resolution: defaultResolutionFor(profileId),
        fps: defaultFpsFor(profileId),
      },
    });
  }

  seed(value: number): SceneBuilder {
    return this.#with({ project: { ...this.#scene.project, seed: value } });
  }

  fps(value: number): SceneBuilder {
    return this.#with({ project: { ...this.#scene.project, fps: value } });
  }

  resolution(width: number, height: number): SceneBuilder {
    return this.#with({ project: { ...this.#scene.project, resolution: [width, height] } });
  }

  pixelsPerUnit(value: number): SceneBuilder {
    return this.#with({ project: { ...this.#scene.project, pixelsPerUnit: value } });
  }

  audioTrack(relativePath: string): SceneBuilder {
    return this.#with({ project: { ...this.#scene.project, audioTrack: relativePath } });
  }

  fontDirs(dirs: string[]): SceneBuilder {
    return this.#with({ project: { ...this.#scene.project, fontDirs: [...dirs] } });
  }

  look(config: LookConfig): SceneBuilder {
    return this.#with({ look: cloneLook(config) });
  }

  asset(item: AssetSpec | Buildable<AssetSpec>): SceneBuilder {
    const built = 'build' in item ? item.build() : cloneAsset(item);
    return this.#with({ assets: [...this.#scene.assets, built] });
  }

  cast(member: CastMember): SceneBuilder {
    return this.#with({ cast: [...this.#scene.cast, cloneCastMember(member)] });
  }

  constraint(item: ConstraintSpec): SceneBuilder {
    return this.#with({ constraints: [...this.#scene.constraints, cloneConstraint(item)] });
  }

  shot(item: ShotSpec | Buildable<ShotSpec>): SceneBuilder {
    const built = 'build' in item ? item.build() : cloneShot(item);
    return this.#with({ shots: [...this.#scene.shots, built] });
  }

  outputs(config: OutputsSpec): SceneBuilder {
    return this.#with({ outputs: cloneOutputs(config) });
  }

  controlPack(enabled: boolean, dir = 'out/control-pack', channels?: string[]): SceneBuilder {
    const resolvedChannels = channels ?? ['depth', 'normal', 'mask', 'pose', 'camera'];
    return this.#with({
      outputs: {
        ...this.#scene.outputs,
        controlPack: {
          enabled,
          dir,
          channels: [...resolvedChannels],
        },
      },
    });
  }

  exemptPair(entityA: string, entityB: string): SceneBuilder {
    return this.#with({
      exemptPairs: [...(this.#scene.exemptPairs ?? []), [entityA, entityB]],
    });
  }

  build(): SceneIr {
    return {
      schemaVersion: '1.0',
      project: {
        ...this.#scene.project,
        resolution: [...this.#scene.project.resolution],
        ...(this.#scene.project.fontDirs ? { fontDirs: [...this.#scene.project.fontDirs] } : {}),
      },
      ...(this.#scene.look ? { look: cloneLook(this.#scene.look) } : {}),
      assets: this.#scene.assets.map(cloneAsset),
      cast: this.#scene.cast.map(cloneCastMember),
      constraints: this.#scene.constraints.map(cloneConstraint),
      shots: this.#scene.shots.map(cloneShot),
      ...(this.#scene.outputs ? { outputs: cloneOutputs(this.#scene.outputs) } : {}),
      ...(this.#scene.exemptPairs
        ? { exemptPairs: this.#scene.exemptPairs.map(([a, b]) => [a, b] as [string, string]) }
        : {}),
    };
  }
}

function canonicalizeValue(value: unknown): unknown {
  if (Array.isArray(value)) {
    return value.map(canonicalizeValue);
  }
  if (value !== null && typeof value === 'object') {
    const record = value as Record<string, unknown>;
    const ordered: Record<string, unknown> = {};
    for (const key of Object.keys(record).sort()) {
      const entry = record[key];
      if (entry !== undefined) {
        ordered[key] = canonicalizeValue(entry);
      }
    }
    return ordered;
  }
  return value;
}

export function createScene(name: string, profile: ProfileId = 'short-vertical'): SceneBuilder {
  return new SceneBuilder({
    schemaVersion: '1.0',
    project: {
      name,
      profile,
      seed: 42,
      fps: defaultFpsFor(profile),
      resolution: defaultResolutionFor(profile),
      pixelsPerUnit: 100,
    },
    assets: [],
    cast: [],
    constraints: [],
    shots: [],
  });
}

export function serializeScene(sceneOrBuilder: SceneIr | Buildable<SceneIr>): string {
  const scene = 'build' in sceneOrBuilder ? sceneOrBuilder.build() : sceneOrBuilder;
  const canonical: Record<string, unknown> = {
    schemaVersion: scene.schemaVersion,
    project: canonicalizeValue(scene.project),
    ...(scene.look ? { look: canonicalizeValue(scene.look) } : {}),
    assets: canonicalizeValue(scene.assets),
    cast: canonicalizeValue(scene.cast),
    constraints: canonicalizeValue(scene.constraints),
    shots: canonicalizeValue(scene.shots),
    ...(scene.outputs ? { outputs: canonicalizeValue(scene.outputs) } : {}),
    ...(scene.exemptPairs ? { exemptPairs: canonicalizeValue(scene.exemptPairs) } : {}),
  };
  return `${JSON.stringify(canonical, null, 2)}\n`;
}
