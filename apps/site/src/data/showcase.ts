import rawManifest from './showcase-manifest.json' with { type: 'json' };

export type ShowcaseCategory = '2d' | '3d' | 'hybrid';
export type ControlPackChannel = 'beauty' | 'depth' | 'normal' | 'mask' | 'pose';

export interface ShowcaseKeyframe {
  readonly frameIndex: number;
  readonly frameNumber: number;
  readonly shotId: string;
  readonly blake3Hash: string;
  readonly channels: Readonly<Partial<Record<ControlPackChannel, string>>>;
  readonly camera: {
    readonly mode: string;
    readonly position: readonly [number, number, number];
    readonly target: readonly [number, number, number];
    readonly fovDeg: number;
  };
  readonly pose: {
    readonly actorCount: number;
    readonly visibleKeypoints: number;
  };
}

export interface ShowcaseExample {
  readonly slug: string;
  readonly category: ShowcaseCategory;
  readonly profile: string;
  readonly aspectRatio: '16:9' | '9:16';
  readonly resolution: readonly [number, number];
  readonly fps: number;
  readonly totalFrames: number;
  readonly durationSec: number;
  readonly lookPreset: string;
  readonly sourceSha256: string;
  readonly backend: 'wgpu' | 'software';
  readonly channels: readonly ControlPackChannel[];
  readonly media: {
    readonly videoUrl: string;
    readonly posterUrl: string;
    readonly fourViewUrl?: string;
    readonly glbUrl?: string;
    readonly glbBytes?: number;
    readonly turntableUrls?: readonly string[];
  };
  readonly keyframes: readonly ShowcaseKeyframe[];
  readonly gateReport: {
    readonly status: 'pass';
    readonly profile: string;
    readonly errorCount: number;
    readonly warnCount: number;
    readonly rulesEvaluated: number;
    readonly skippedChecks: readonly { readonly ruleId: string; readonly reason: string }[];
  };
  readonly sources: {
    readonly sceneJson: string;
    readonly sdkTs: string;
    readonly cliCommands: {
      readonly check: string;
      readonly inspect?: string;
      readonly render: string;
      readonly exportScene?: string;
      readonly exportModel?: string;
    };
  };
}

function asCategory(value: string): ShowcaseCategory {
  if (value === '2d' || value === '3d' || value === 'hybrid') {
    return value;
  }
  throw new Error(`Unsupported showcase category "${value}"`);
}

function asChannel(value: string): ControlPackChannel {
  if (
    value === 'beauty' ||
    value === 'depth' ||
    value === 'normal' ||
    value === 'mask' ||
    value === 'pose'
  ) {
    return value;
  }
  throw new Error(`Unsupported Control Pack channel "${value}"`);
}

function asAspectRatio(value: string): '16:9' | '9:16' {
  if (value === '16:9' || value === '9:16') {
    return value;
  }
  throw new Error(`Unsupported aspect ratio "${value}"`);
}

function asBackend(value: string): 'wgpu' | 'software' {
  if (value === 'wgpu' || value === 'software') {
    return value;
  }
  throw new Error(`Unsupported backend "${value}"`);
}

function asTuple2(values: readonly number[]): readonly [number, number] {
  return [values[0] ?? 0, values[1] ?? 0];
}

function asTuple3(values: readonly number[]): readonly [number, number, number] {
  return [values[0] ?? 0, values[1] ?? 0, values[2] ?? 0];
}

function parseChannelsMap(
  raw: Readonly<Record<string, string | undefined>>,
): Readonly<Partial<Record<ControlPackChannel, string>>> {
  const out: Partial<Record<ControlPackChannel, string>> = {};
  for (const [key, val] of Object.entries(raw)) {
    if (typeof val === 'string') {
      out[asChannel(key)] = val;
    }
  }
  return out;
}

const parsedExamples: readonly ShowcaseExample[] = rawManifest.examples.map((entry) => ({
  slug: entry.slug,
  category: asCategory(entry.category),
  profile: entry.profile,
  aspectRatio: asAspectRatio(entry.aspectRatio),
  resolution: asTuple2(entry.resolution),
  fps: entry.fps,
  totalFrames: entry.totalFrames,
  durationSec: entry.durationSec,
  lookPreset: entry.lookPreset,
  sourceSha256: entry.sourceSha256,
  backend: asBackend(entry.backend),
  channels: entry.channels.map(asChannel),
  media: entry.media,
  keyframes: entry.keyframes.map((kf) => ({
    frameIndex: kf.frameIndex,
    frameNumber: kf.frameNumber,
    shotId: kf.shotId,
    blake3Hash: kf.blake3Hash,
    channels: parseChannelsMap(kf.channels),
    camera: {
      mode: kf.camera.mode,
      position: asTuple3(kf.camera.position),
      target: asTuple3(kf.camera.target),
      fovDeg: kf.camera.fovDeg,
    },
    pose: kf.pose,
  })),
  gateReport: {
    status: 'pass',
    profile: entry.gateReport.profile,
    errorCount: entry.gateReport.errorCount,
    warnCount: entry.gateReport.warnCount,
    rulesEvaluated: entry.gateReport.rulesEvaluated,
    skippedChecks: entry.gateReport.skippedChecks,
  },
  sources: entry.sources,
}));

export const SHOWCASE_MANIFEST = {
  schemaVersion: rawManifest.schemaVersion,
  generatedBy: rawManifest.generatedBy,
  totalAssetBytes: rawManifest.totalAssetBytes,
  examples: parsedExamples,
} as const;

export function getShowcaseExample(slug?: string | null): ShowcaseExample {
  const examples = SHOWCASE_MANIFEST.examples;
  if (slug) {
    const found = examples.find((item) => item.slug === slug);
    if (found) {
      return found;
    }
  }
  const first = examples[0];
  if (!first) {
    throw new Error('showcase-manifest.json contains zero examples.');
  }
  return first;
}
