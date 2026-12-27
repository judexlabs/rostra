import type { Buildable, ShotSpec } from './types.ts';

type CameraSpec = ShotSpec['camera'];
type StageEntry = ShotSpec['stage'][number];
type CaptionCue = NonNullable<ShotSpec['captions']>[number];
type ShotScale = NonNullable<ShotSpec['scale']>;
type BoneTrack = NonNullable<StageEntry['boneKeyframes']>[string];
type BoneKeyframe = Exclude<BoneTrack, unknown[]>;

function cloneBoneKeyframe(kf: BoneKeyframe): BoneKeyframe {
  return {
    ...kf,
    ...(kf.rotationDeg ? { rotationDeg: [...kf.rotationDeg] } : {}),
    ...(kf.rotationQuat ? { rotationQuat: [...kf.rotationQuat] } : {}),
  };
}

function cloneStageEntry(entry: StageEntry): StageEntry {
  const boneKeyframes = entry.boneKeyframes
    ? Object.fromEntries(
        Object.entries(entry.boneKeyframes).map(([bone, track]) => [
          bone,
          Array.isArray(track) ? track.map(cloneBoneKeyframe) : cloneBoneKeyframe(track),
        ]),
      )
    : undefined;
  return {
    ...entry,
    ...(entry.position ? { position: [...entry.position] } : {}),
    ...(entry.rotationDeg ? { rotationDeg: [...entry.rotationDeg] } : {}),
    ...(entry.rotationQuat ? { rotationQuat: [...entry.rotationQuat] } : {}),
    ...(entry.scale ? { scale: [...entry.scale] } : {}),
    ...(entry.keyframes
      ? {
          keyframes: entry.keyframes.map((k) => ({
            ...k,
            ...(k.position ? { position: [...k.position] } : {}),
            ...(k.rotationDeg ? { rotationDeg: [...k.rotationDeg] } : {}),
            ...(k.rotationQuat ? { rotationQuat: [...k.rotationQuat] } : {}),
            ...(k.scale ? { scale: [...k.scale] } : {}),
          })),
        }
      : {}),
    ...(entry.actions ? { actions: entry.actions.map((a) => ({ ...a })) } : {}),
    ...(boneKeyframes ? { boneKeyframes } : {}),
    ...(entry.expressions ? { expressions: { ...entry.expressions } } : {}),
    ...(entry.variants ? { variants: { ...entry.variants } } : {}),
    ...(entry.variantKeyframes
      ? { variantKeyframes: entry.variantKeyframes.map((vk) => ({ ...vk })) }
      : {}),
  };
}

function cloneCamera(spec: CameraSpec): CameraSpec {
  return {
    ...spec,
    ...(spec.position ? { position: [...spec.position] } : {}),
    ...(spec.target ? { target: [...spec.target] } : {}),
    ...(spec.up ? { up: [...spec.up] } : {}),
    ...(spec.depthRange ? { depthRange: [...spec.depthRange] } : {}),
    ...(spec.endPosition ? { endPosition: [...spec.endPosition] } : {}),
    ...(spec.endTarget ? { endTarget: [...spec.endTarget] } : {}),
    ...(spec.orbitCenter ? { orbitCenter: [...spec.orbitCenter] } : {}),
    ...(spec.ruleOfThirds ? { ruleOfThirds: [...spec.ruleOfThirds] } : {}),
    ...(spec.keyframes
      ? {
          keyframes: spec.keyframes.map((k) => ({
            ...k,
            ...(k.position ? { position: [...k.position] } : {}),
            ...(k.target ? { target: [...k.target] } : {}),
          })),
        }
      : {}),
  };
}

export function cloneShot(spec: ShotSpec): ShotSpec {
  return {
    ...spec,
    camera: cloneCamera(spec.camera),
    stage: spec.stage.map(cloneStageEntry),
    ...(spec.captions ? { captions: spec.captions.map((c) => ({ ...c })) } : {}),
    ...(spec.exemptPairs
      ? { exemptPairs: spec.exemptPairs.map(([a, b]) => [a, b] as [string, string]) }
      : {}),
  };
}

class ShotBuilder implements Buildable<ShotSpec> {
  readonly #spec: ShotSpec;

  constructor(spec: ShotSpec) {
    this.#spec = spec;
  }

  #with(patch: Partial<ShotSpec>): ShotBuilder {
    return new ShotBuilder({ ...this.#spec, ...patch });
  }

  durationFrames(frames: number): ShotBuilder {
    return this.#with({ durationFrames: frames });
  }

  audioCue(startMs: number, endMs: number): ShotBuilder {
    return this.#with({ audioCueStartMs: startMs, audioCueEndMs: endMs });
  }

  scale(shotScale: ShotScale): ShotBuilder {
    return this.#with({ scale: shotScale });
  }

  primarySubject(entityId: string): ShotBuilder {
    return this.#with({ primarySubject: entityId });
  }

  allowAxisCross(allowed: boolean): ShotBuilder {
    return this.#with({ allowAxisCross: allowed });
  }

  camera(spec: CameraSpec): ShotBuilder {
    return this.#with({ camera: cloneCamera(spec) });
  }

  stage(entry: StageEntry): ShotBuilder {
    return this.#with({ stage: [...this.#spec.stage, cloneStageEntry(entry)] });
  }

  caption(cue: CaptionCue): ShotBuilder {
    return this.#with({ captions: [...(this.#spec.captions ?? []), { ...cue }] });
  }

  exemptPair(entityA: string, entityB: string): ShotBuilder {
    return this.#with({ exemptPairs: [...(this.#spec.exemptPairs ?? []), [entityA, entityB]] });
  }

  build(): ShotSpec {
    return cloneShot(this.#spec);
  }
}

export function shot(id: string): ShotBuilder {
  return new ShotBuilder({
    id,
    camera: { mode: 'static', position: [0, 1.4, 5], target: [0, 0.85, 0], fovDeg: 42 },
    stage: [],
  });
}
