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
  vector2d,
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

function buildCsgPositionedScene() {
  const floor = parametric3d('floor_slab').box([4, 0.2, 4]);
  const stand = parametric3d('phone_stand')
    .op('union')
    .child(
      parametric3d('base')
        .box([0.28, 0.04, 0.34])
        .chamfer(0.008)
        .offset([0, 0.02, 0])
        .semanticSelector('base_plate'),
    )
    .child(
      parametric3d('back')
        .box([0.28, 0.42, 0.035])
        .chamfer(0.008)
        .offset([0, 0.2, -0.05])
        .rotationDeg([-20, 0, 0])
        .semanticSelector('backrest'),
    )
    .child(
      parametric3d('lip')
        .box([0.28, 0.07, 0.04])
        .chamfer(0.006)
        .offset([0, 0.06, 0.14])
        .semanticSelector('front_lip'),
    )
    .material({ color: '#475569', roughness: 0.42, metallic: 0.25 });

  return createScene('sdk-csg-positioned')
    .profile('product-showcase')
    .resolution(160, 120)
    .asset(floor)
    .asset(stand)
    .constraint({ type: 'on_ground', entityId: 'stand', mode: 'rest' })
    .shot(
      shot('shot_01')
        .durationFrames(4)
        .scale('ms')
        .primarySubject('stand')
        .camera({
          mode: 'static',
          position: [0.85, 0.62, 1.35],
          target: [0, 0.18, 0],
          fovDeg: 38,
          depthRange: [0.1, 10],
        })
        .stage({ entityId: 'floor', assetId: 'floor_slab', role: 'floor', position: [0, -0.1, 0] })
        .stage({ entityId: 'stand', assetId: 'phone_stand', role: 'hero', position: [0, 0, 0] }),
    );
}

function build2dKeyframeScene() {
  const bgSvg =
    '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 320 180" width="320" height="180"><rect width="320" height="180" fill="#181c24"/></svg>';
  const puppetSvg =
    '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 120 120" width="120" height="120"><g id="arm_l" data-part="arm_l"><rect x="20" y="20" width="20" height="60" fill="#2563eb"/></g><g id="m_a" data-layer="m_a"><circle cx="60" cy="60" r="10" fill="#fff"/></g><g id="m_b" data-layer="m_b"><rect x="50" y="55" width="20" height="10" fill="#fff"/></g></svg>';

  return createScene('sdk-2d-keyframes')
    .profile('cinematic-16x9')
    .fps(24)
    .resolution(320, 180)
    .asset(vector2d('bg_vec').inlineSvg(bgSvg).size(320, 180))
    .asset(
      puppet2d('actor_puppet')
        .inlineSvg(puppetSvg)
        .size(120, 120)
        .joint({ name: 'arm_l', pivot: [30, 20], minAngleDeg: -90, maxAngleDeg: 90 })
        .variant('mouth', ['m_a', 'm_b']),
    )
    .shot(
      shot('shot_01')
        .durationFrames(12)
        .camera({
          mode: 'orthographic',
          position: [0, 0, 5],
          target: [0, 0, 0],
          orthoHeight: 3.6,
          depthRange: [0.1, 20],
        })
        .stage({
          entityId: 'bg',
          assetId: 'bg_vec',
          role: 'background',
          position: [0, 0, -0.5],
        })
        .stage({
          entityId: 'actor',
          assetId: 'actor_puppet',
          role: 'hero',
          position: [0, 0, 0],
          keyframes: [{ frame: 0, position: [0, 0, 0], easing: 'ease_in_out' }],
          boneKeyframes: {
            arm_l: [
              { frame: 0, rotationDeg: [0, 0, 0] },
              { frame: 11, rotationDeg: [0, 0, 15], easing: 'ease_out' },
            ],
          },
          variants: { mouth: 'm_a' },
          variantKeyframes: [{ frame: 6, slot: 'mouth', value: 'm_b' }],
        }),
    );
}

describe('@judexlabs/rostra builder SDK', () => {
  let tempDir = '';
  let cliCheckOutput = '';
  let csgCheckOutput = '';
  let kfCheckOutput = '';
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
    const csgPath = path.join(tempDir, 'csg.scene.json');
    writeFileSync(csgPath, serializeScene(buildCsgPositionedScene()), 'utf8');
    csgCheckOutput = execFileSync(
      rostraBin,
      ['check', csgPath, '--static-only', '--format', 'json'],
      { encoding: 'utf8' },
    );
    const kfPath = path.join(tempDir, 'kf.scene.json');
    writeFileSync(kfPath, serializeScene(build2dKeyframeScene()), 'utf8');
    kfCheckOutput = execFileSync(
      rostraBin,
      ['check', kfPath, '--static-only', '--format', 'json'],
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

  it('supports fluent offset, rotationDeg, and semanticSelector on CSG children validated by rostra check', () => {
    expect(binaryExists).toBe(true);
    const built = buildCsgPositionedScene().build();
    const stand = built.assets[1];
    expect(stand?.type).toBe('parametric_3d');
    if (stand?.type !== 'parametric_3d') {
      throw new Error('expected parametric_3d');
    }
    expect(stand.children?.[1]?.offset).toEqual([0, 0.2, -0.05]);
    expect(stand.children?.[1]?.rotationDeg).toEqual([-20, 0, 0]);
    expect(stand.children?.[1]?.semanticSelector).toBe('backrest');

    const builtChild = parametric3d('part')
      .box([0.1, 0.1, 0.1])
      .offset([1, 2, 3])
      .rotationDeg([0, 45, 0])
      .semanticSelector('cap')
      .build();
    expect(builtChild.offset).toEqual([1, 2, 3]);
    expect(builtChild.rotationDeg).toEqual([0, 45, 0]);
    expect(builtChild.semanticSelector).toBe('cap');

    const report = JSON.parse(csgCheckOutput) as { errorCount: number };
    expect(report.errorCount).toBe(0);
  });

  it('deep-clones nested structures on .build() for SceneBuilder, ShotBuilder, and Parametric3dBuilder', () => {
    const shotBuilder = shot('shot_01')
      .durationFrames(6)
      .camera({
        mode: 'static',
        position: [0, 1, 5],
        target: [0, 0.5, 0],
        up: [0, 1, 0],
        depthRange: [0.2, 20],
        endPosition: [1, 1, 5],
        endTarget: [0.5, 0.5, 0],
        orbitCenter: [0, 0, 0],
        ruleOfThirds: [0.33, 0.33],
        keyframes: [{ frame: 0, position: [0, 1, 5], target: [0, 0.5, 0] }],
      });

    const s1 = shotBuilder.build();
    s1.camera.position?.splice(0, 1, 999);
    s1.camera.depthRange?.splice(0, 1, 999);
    s1.camera.keyframes?.[0]?.position?.splice(0, 1, 888);
    expect(shotBuilder.build().camera.position?.[0]).toBe(0);
    expect(shotBuilder.build().camera.depthRange?.[0]).toBe(0.2);
    expect(shotBuilder.build().camera.keyframes?.[0]?.position?.[0]).toBe(0);

    const paramBuilder = parametric3d('box_a').box([1, 1, 1]);
    const rawMissing = ['top'];
    const sceneBuilder = createScene('deep-clone-check')
      .look({ preset: 'toon-clean', outline: { enabled: true, widthPx: 1, color: '#000000' } })
      .asset({ ...paramBuilder.build(), missingFaces: rawMissing })
      .cast({ actorId: 'a', assetId: 'box_a', heightMeters: 1, allowedCostumes: ['alt'] })
      .constraint({ type: 'on_top_of', entityId: 'b', supportId: 'a', offset: [0, 1, 0] })
      .shot(shotBuilder)
      .controlPack(true, 'out/cp', ['depth', 'mask'])
      .exemptPair('a', 'b');

    rawMissing.push('bottom');
    const first = sceneBuilder.build();
    if (first.look?.outline) first.look.outline.widthPx = 99;
    first.cast[0]?.allowedCostumes?.push('mutated');
    if (first.constraints[0]?.type === 'on_top_of') first.constraints[0].offset?.splice(1, 1, 77);
    first.shots[0]?.camera.position?.splice(0, 1, 555);
    first.outputs?.controlPack?.channels?.push('mutated');
    first.exemptPairs?.[0]?.splice(0, 1, 'mutated');
    if (first.assets[0]?.type === 'parametric_3d') first.assets[0].missingFaces?.push('front');

    const second = sceneBuilder.build();
    expect(second.look?.outline?.widthPx).toBe(1);
    expect(second.cast[0]?.allowedCostumes).toEqual(['alt']);
    expect(
      second.constraints[0]?.type === 'on_top_of' ? second.constraints[0].offset : null,
    ).toEqual([0, 1, 0]);
    expect(second.shots[0]?.camera.position?.[0]).toBe(0);
    expect(second.outputs?.controlPack?.channels).toEqual(['depth', 'mask']);
    expect(second.exemptPairs).toEqual([['a', 'b']]);
    expect(
      second.assets[0]?.type === 'parametric_3d' ? second.assets[0].missingFaces : null,
    ).toEqual(['top']);
  });

  it('supports vector2d, stage keyframes, boneKeyframes, and variantKeyframes with deep cloning and rostra check', () => {
    expect(binaryExists).toBe(true);
    const bgSvg =
      '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 320 180" width="320" height="180"><rect width="320" height="180" fill="#181c24"/></svg>';
    const puppetSvg =
      '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 120 120" width="120" height="120"><g id="arm_l" data-part="arm_l"><rect x="20" y="20" width="20" height="60" fill="#2563eb"/></g><g id="m_a" data-layer="m_a"><circle cx="60" cy="60" r="10" fill="#fff"/></g><g id="m_b" data-layer="m_b"><rect x="50" y="55" width="20" height="10" fill="#fff"/></g></svg>';

    const rawPos: [number, number, number] = [0, 0, 0];
    const rawRot: [number, number, number] = [0, 0, 15];
    const rawShot = shot('shot_01')
      .durationFrames(12)
      .camera({
        mode: 'orthographic',
        position: [0, 0, 5],
        target: [0, 0, 0],
        orthoHeight: 3.6,
        depthRange: [0.1, 20],
      })
      .stage({
        entityId: 'bg',
        assetId: 'bg_vec',
        role: 'background',
        position: [0, 0, -0.5],
      })
      .stage({
        entityId: 'actor',
        assetId: 'actor_puppet',
        role: 'hero',
        position: [0, 0, 0],
        keyframes: [{ frame: 0, position: rawPos, easing: 'ease_in_out' }],
        boneKeyframes: {
          arm_l: [
            { frame: 0, rotationDeg: [0, 0, 0] },
            { frame: 11, rotationDeg: rawRot, easing: 'ease_out' },
          ],
        },
        variants: { mouth: 'm_a' },
        variantKeyframes: [{ frame: 6, slot: 'mouth', value: 'm_b' }],
      });

    rawPos[0] = 99;
    rawRot[2] = 99;

    const scene = createScene('sdk-2d-keyframes')
      .profile('cinematic-16x9')
      .fps(24)
      .resolution(320, 180)
      .asset(vector2d('bg_vec').inlineSvg(bgSvg).size(320, 180))
      .asset(
        puppet2d('actor_puppet')
          .inlineSvg(puppetSvg)
          .size(120, 120)
          .joint({ name: 'arm_l', pivot: [30, 20], minAngleDeg: -90, maxAngleDeg: 90 })
          .variant('mouth', ['m_a', 'm_b']),
      )
      .shot(rawShot);

    const built = scene.build();
    expect(built.assets[0]?.type).toBe('vector_2d');
    const actor = built.shots[0]?.stage[1];
    expect(actor?.keyframes?.[0]?.position?.[0]).toBe(0);
    const armTrack = actor?.boneKeyframes?.['arm_l'];
    expect(Array.isArray(armTrack) ? armTrack[1]?.rotationDeg?.[2] : null).toBe(15);
    expect(actor?.variantKeyframes).toEqual([{ frame: 6, slot: 'mouth', value: 'm_b' }]);

    const report = JSON.parse(kfCheckOutput) as { errorCount: number };
    expect(report.errorCount).toBe(0);
  });
});
