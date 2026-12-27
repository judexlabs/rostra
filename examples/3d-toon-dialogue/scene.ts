import {
  createScene,
  parametric3d,
  serializeScene,
  shot,
  stylizedHumanoid,
} from '@judexlabs/rostra';

export function buildScene() {
  const floor = parametric3d('floor_slab')
    .box([12, 0.2, 12])
    .material({ color: '#242b38', roughness: 0.9, metallic: 0.0 });

  const podium = parametric3d('stage_podium')
    .box([0.42, 0.68, 0.42])
    .chamfer(0.025)
    .material({ color: '#475569', roughness: 0.55, metallic: 0.15 });

  const beacon = parametric3d('stage_beacon')
    .op('union')
    .child(parametric3d('base').cylinder(0.11, 0.06, 20).offset([0, 0.03, 0]))
    .child(parametric3d('orb').sphere(0.095, 20).offset([0, 0.15, 0]))
    .material({ color: '#f59e0b', roughness: 0.3, metallic: 0.4 });

  const leadRig = stylizedHumanoid('lead_rig')
    .height(1.68)
    .headRatio(0.25)
    .hair('short')
    .outfit('jacket')
    .faceStyle('sharp')
    .palette({
      skin: '#f0c8a8',
      hair: '#1e293b',
      primary: '#2563eb',
      secondary: '#1e293b',
      accent: '#f59e0b',
    });

  const cohostRig = stylizedHumanoid('cohost_rig')
    .height(1.62)
    .headRatio(0.26)
    .hair('bob')
    .outfit('casual')
    .faceStyle('cute')
    .accessories(['glasses'])
    .palette({
      skin: '#e5b48e',
      hair: '#4a2c2a',
      primary: '#e04f3e',
      secondary: '#334155',
      accent: '#e2e8f0',
    });

  return createScene('3d-toon-dialogue', 'cinematic-16x9')
    .seed(302)
    .fps(24)
    .resolution(960, 540)
    .look({
      preset: 'toon-editorial',
      toneMapping: 'agx',
      lighting: 'studio-three-point',
      backgroundColor: '#181d29',
      outline: { enabled: true, widthPx: 1.5, color: '#0b0d12' },
    })
    .asset(floor)
    .asset(podium)
    .asset(beacon)
    .asset(leadRig)
    .asset(cohostRig)
    .cast({
      actorId: 'lead',
      assetId: 'lead_rig',
      heightMeters: 1.68,
      maskColorHex: '#22c55e',
    })
    .cast({
      actorId: 'cohost',
      assetId: 'cohost_rig',
      heightMeters: 1.62,
      maskColorHex: '#38bdf8',
    })
    .constraint({ type: 'on_ground', entityId: 'lead', mode: 'rest' })
    .constraint({ type: 'on_ground', entityId: 'cohost', mode: 'rest' })
    .constraint({ type: 'on_ground', entityId: 'podium', mode: 'rest' })
    .constraint({ type: 'on_top_of', entityId: 'beacon', supportId: 'podium' })
    .shot(
      shot('shot_01')
        .durationFrames(36)
        .scale('mcu')
        .primarySubject('lead')
        .camera({
          mode: 'static',
          position: [0.0, 1.38, 4.35],
          target: [0.0, 0.86, -0.1],
          fovDeg: 40,
          depthRange: [0.5, 18],
        })
        .stage({
          entityId: 'floor',
          assetId: 'floor_slab',
          role: 'floor',
          position: [0, -0.1, 0],
        })
        .stage({
          entityId: 'podium',
          assetId: 'stage_podium',
          role: 'prop',
          maskColorHex: '#94a3b8',
          position: [0.0, 0.34, -0.62],
        })
        .stage({
          entityId: 'beacon',
          assetId: 'stage_beacon',
          role: 'prop',
          maskColorHex: '#f59e0b',
          position: [0.0, 0.68, -0.62],
        })
        .stage({
          entityId: 'lead',
          actorId: 'lead',
          role: 'hero',
          position: [-0.66, 0, 0],
          rotationDeg: [0, 18, 0],
          actions: [
            { primitive: 'present_gesture', startFrame: 0, endFrame: 36, weight: 0.9 },
            { primitive: 'wave', startFrame: 8, endFrame: 32, weight: 0.6 },
          ],
        })
        .stage({
          entityId: 'cohost',
          actorId: 'cohost',
          role: 'hero',
          position: [0.66, 0, 0],
          rotationDeg: [0, -18, 0],
          actions: [
            { primitive: 'idle_breath', startFrame: 0, endFrame: 36, weight: 0.8 },
            { primitive: 'nod', startFrame: 12, endFrame: 34, weight: 0.9 },
          ],
        }),
    )
    .shot(
      shot('shot_02')
        .durationFrames(36)
        .scale('mcu')
        .primarySubject('cohost')
        .allowAxisCross(false)
        .camera({
          mode: 'static',
          position: [-1.45, 1.32, 3.85],
          target: [0.1, 0.88, -0.05],
          fovDeg: 38,
          depthRange: [0.5, 18],
        })
        .stage({
          entityId: 'floor',
          assetId: 'floor_slab',
          role: 'floor',
          position: [0, -0.1, 0],
        })
        .stage({
          entityId: 'podium',
          assetId: 'stage_podium',
          role: 'prop',
          maskColorHex: '#94a3b8',
          position: [0.0, 0.34, -0.62],
        })
        .stage({
          entityId: 'beacon',
          assetId: 'stage_beacon',
          role: 'prop',
          maskColorHex: '#f59e0b',
          position: [0.0, 0.68, -0.62],
        })
        .stage({
          entityId: 'lead',
          actorId: 'lead',
          role: 'hero',
          position: [-0.66, 0, 0],
          rotationDeg: [0, 26, 0],
          actions: [
            { primitive: 'idle_breath', startFrame: 0, endFrame: 36, weight: 0.8 },
            { primitive: 'nod', startFrame: 6, endFrame: 30, weight: 0.8 },
          ],
        })
        .stage({
          entityId: 'cohost',
          actorId: 'cohost',
          role: 'hero',
          position: [0.66, 0, 0],
          rotationDeg: [0, -24, 0],
          actions: [
            { primitive: 'point_at', startFrame: 0, endFrame: 36, weight: 1.0 },
            { primitive: 'idle_breath', startFrame: 0, endFrame: 36, weight: 0.5 },
          ],
        }),
    )
    .controlPack(true, 'out/control-pack');
}

if (import.meta.main) {
  process.stdout.write(serializeScene(buildScene()));
}
