import { execFileSync } from 'node:child_process';
import { existsSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vite-plus/test';
import {
  createScene,
  parametric3d,
  puppet2d,
  serializeScene,
  shot,
  stylizedHumanoid,
} from '../src/index.ts';

const repoRoot = path.resolve(import.meta.dirname, '../../..');
const rostraBin = path.join(
  repoRoot,
  'target',
  'debug',
  process.platform === 'win32' ? 'rostra.exe' : 'rostra',
);

const sampleSvg = [
  '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 120 180" width="120" height="180">',
  '  <g data-part="body" id="body"><rect x="30" y="70" width="60" height="80" rx="16" fill="#e5e7eb"/></g>',
  '  <g data-part="head" id="head"><circle cx="60" cy="42" r="26" fill="#f3e5d8"/></g>',
  '  <g data-layer="mouth_neutral" id="mouth_neutral"><rect x="52" y="48" width="16" height="4" rx="2" fill="#181c24"/></g>',
  '  <g data-layer="mouth_happy" id="mouth_happy"><path d="M50 48 Q60 58 70 48" fill="none" stroke="#181c24" stroke-width="3"/></g>',
  '</svg>',
].join('\n');

function buildHybridScene() {
  const floor = parametric3d('floor_slab')
    .box([10, 0.2, 10])
    .material({ color: '#262c38', roughness: 0.9, metallic: 0.0 });

  const pedestal = parametric3d('pedestal')
    .box([0.46, 0.62, 0.46])
    .chamfer(0.02)
    .material({ color: '#e04f3e', roughness: 0.4, metallic: 0.1 });

  const hero = stylizedHumanoid('hero_rig')
    .height(1.65)
    .headRatio(0.26)
    .hair('short')
    .outfit('casual')
    .faceStyle('minimal');

  const badge = puppet2d('sidekick_puppet')
    .inlineSvg(sampleSvg)
    .size(120, 180)
    .cardMode(true)
    .variant('mouth', ['mouth_neutral', 'mouth_happy']);

  const openShot = shot('shot_01')
    .durationFrames(12)
    .scale('ms')
    .primarySubject('lead')
    .camera({
      mode: 'static',
      position: [0.2, 1.35, 6.0],
      target: [0.2, 0.85, -0.1],
      fovDeg: 42,
      depthRange: [0.5, 16],
    })
    .stage({
      entityId: 'floor',
      assetId: 'floor_slab',
      role: 'floor',
      position: [0, -0.1, 0],
    })
    .stage({
      entityId: 'lead',
      actorId: 'lead',
      role: 'hero',
      position: [-0.85, 0, 0],
      actions: [{ primitive: 'idle_breath', startFrame: 0, endFrame: 12 }],
    })
    .stage({
      entityId: 'pedestal',
      assetId: 'pedestal',
      role: 'prop',
      position: [0.55, 0.31, 0],
    })
    .stage({
      entityId: 'sidekick',
      assetId: 'sidekick_puppet',
      role: 'prop',
      position: [1.85, 0.9, -0.5],
      variants: { mouth: 'mouth_happy' },
    });

  return createScene('sdk-hybrid-check')
    .profile('cinematic-16x9')
    .seed(42)
    .fps(24)
    .resolution(320, 180)
    .look({
      preset: 'toon-editorial',
      toneMapping: 'agx',
      lighting: 'studio-three-point',
      backgroundColor: '#181c24',
      outline: { enabled: true, widthPx: 1.5, color: '#0b0d12' },
    })
    .asset(floor)
    .asset(pedestal)
    .asset(hero)
    .asset(badge)
    .cast({
      actorId: 'lead',
      assetId: 'hero_rig',
      heightMeters: 1.65,
      maskColorHex: '#22c55e',
    })
    .constraint({ type: 'on_ground', entityId: 'lead', mode: 'rest' })
    .constraint({ type: 'on_ground', entityId: 'pedestal', mode: 'rest' })
    .shot(openShot)
    .controlPack(true, 'out/control-pack');
}

describe('@judexlabs/rostra builder SDK', () => {
  let tempDir = '';
  let cliCheckOutput = '';
  let binaryExists = false;

  beforeAll(() => {
    binaryExists = existsSync(rostraBin);
    if (!binaryExists) {
      return;
    }
    tempDir = mkdtempSync(path.join(tmpdir(), 'rostra-sdk-test-'));
    const scenePath = path.join(tempDir, 'rostra.scene.json');
    writeFileSync(scenePath, serializeScene(buildHybridScene()), 'utf8');
    cliCheckOutput = execFileSync(
      rostraBin,
      ['check', scenePath, '--static-only', '--format', 'json'],
      { encoding: 'utf8' },
    );
  });

  afterAll(() => {
    if (tempDir) {
      rmSync(tempDir, { recursive: true, force: true });
    }
  });

  it('serializes a valid hybrid Scene IR accepted by rostra check with exit 0', () => {
    expect(binaryExists).toBe(true);

    const scene = buildHybridScene();
    const jsonA = serializeScene(scene);
    const jsonB = serializeScene(scene.build());
    expect(jsonA).toBe(jsonB);
    expect(jsonA.endsWith('\n')).toBe(true);

    const parsed = JSON.parse(jsonA) as Record<string, unknown>;
    expect(parsed['schemaVersion']).toBe('1.0');

    const report = JSON.parse(cliCheckOutput) as { errorCount: number; warnCount: number };
    expect(report.errorCount).toBe(0);
  });

  it('builds parametric CSG boolean trees with canonical camelCase keys', () => {
    const housing = parametric3d('gear_housing')
      .op('diff')
      .child(parametric3d('outer').cylinder(0.12, 0.08, 24).build())
      .child(parametric3d('bore').cylinder(0.04, 0.12, 24).build())
      .material({ color: '#64748b', metallic: 0.7, roughness: 0.35 });

    const asset = housing.build();
    expect(asset.type).toBe('parametric_3d');
    expect(asset.op).toBe('diff');
    expect(asset.children).toHaveLength(2);
    expect(asset.material?.color).toBe('#64748b');
  });

  it('enforces immutable shot building and supports multi-shot scenes', () => {
    const s1 = shot('shot_01')
      .durationFrames(10)
      .camera({ mode: 'static', position: [0, 1.2, 4.5], target: [0, 0.8, 0], fovDeg: 45 })
      .stage({ entityId: 'hero', actorId: 'maya', role: 'hero', position: [0, 0, 0] });

    const s2 = shot('shot_02')
      .durationFrames(10)
      .allowAxisCross(false)
      .camera({ mode: 'static', position: [2.2, 1.3, 3.8], target: [0, 0.8, 0], fovDeg: 40 })
      .stage({ entityId: 'hero', actorId: 'maya', role: 'hero', position: [0, 0, 0] });

    const scene = createScene('sdk-multi-shot')
      .asset(stylizedHumanoid('maya_rig').height(1.65))
      .cast({ actorId: 'maya', assetId: 'maya_rig', heightMeters: 1.65 })
      .shot(s1)
      .shot(s2)
      .build();

    expect(scene.shots).toHaveLength(2);
    expect(scene.shots[0]?.id).toBe('shot_01');
    expect(scene.shots[1]?.id).toBe('shot_02');
    expect(scene.project.resolution).toEqual([1080, 1920]);
  });
});
