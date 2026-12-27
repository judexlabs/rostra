import {
  createScene,
  parametric3d,
  puppet2d,
  serializeScene,
  shot,
  stylizedHumanoid,
} from '@judexlabs/rostra';

export function buildScene() {
  const floor = parametric3d('floor_slab')
    .box([12, 0.2, 12])
    .material({ color: '#222836', roughness: 0.9, metallic: 0.0 });

  const pedestal = parametric3d('pedestal')
    .box([0.52, 0.62, 0.52])
    .chamfer(0.025)
    .material({ color: '#334155', roughness: 0.52, metallic: 0.2 });

  const artifact = parametric3d('csg_artifact')
    .op('diff')
    .child(
      parametric3d('body')
        .op('union')
        .child(parametric3d('base').cylinder(0.18, 0.08, 24).offset([0, 0.04, 0]))
        .child(parametric3d('hub').cylinder(0.12, 0.28, 24).offset([0, 0.18, 0])),
    )
    .child(parametric3d('bore').cylinder(0.055, 0.4, 20).offset([0, 0.18, 0]))
    .material({ color: '#e04f3e', roughness: 0.3, metallic: 0.38 });

  const hostRig = stylizedHumanoid('host_rig')
    .height(1.65)
    .headRatio(0.26)
    .hair('short')
    .outfit('jacket')
    .faceStyle('minimal')
    .palette({
      skin: '#f0c8a8',
      hair: '#1e293b',
      primary: '#0f766e',
      secondary: '#1e293b',
      accent: '#e04f3e',
    });

  const hudCard = puppet2d('hud_card')
    .svgPath('assets/hud_card.svg')
    .size(180, 220)
    .cardMode(true)
    .variant('state', ['state_gbuffer', 'state_verified']);

  return createScene('hybrid-control-stage', 'control-pack')
    .seed(401)
    .fps(30)
    .resolution(960, 540)
    .look({
      preset: 'toon-clean',
      toneMapping: 'agx',
      lighting: 'studio-three-point',
      backgroundColor: '#151923',
      outline: { enabled: true, widthPx: 1.2, color: '#0b0d12' },
    })
    .asset(floor)
    .asset(pedestal)
    .asset(artifact)
    .asset(hostRig)
    .asset(hudCard)
    .cast({
      actorId: 'host',
      assetId: 'host_rig',
      heightMeters: 1.65,
      maskColorHex: '#22c55e',
    })
    .constraint({ type: 'on_ground', entityId: 'host', mode: 'rest' })
    .constraint({ type: 'on_ground', entityId: 'pedestal', mode: 'rest' })
    .constraint({ type: 'on_top_of', entityId: 'artifact', supportId: 'pedestal' })
    .shot(
      shot('shot_01')
        .durationFrames(30)
        .scale('mcu')
        .primarySubject('host')
        .camera({
          mode: 'static',
          position: [0.35, 1.38, 4.95],
          target: [0.25, 0.9, -0.15],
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
          entityId: 'host',
          actorId: 'host',
          role: 'hero',
          position: [-0.85, 0, 0],
          rotationDeg: [0, 14, 0],
          actions: [{ primitive: 'idle_breath', startFrame: 0, endFrame: 30, weight: 0.9 }],
        })
        .stage({
          entityId: 'pedestal',
          assetId: 'pedestal',
          role: 'prop',
          maskColorHex: '#64748b',
          position: [0.25, 0.31, -0.15],
        })
        .stage({
          entityId: 'artifact',
          assetId: 'csg_artifact',
          role: 'prop',
          maskColorHex: '#e04f3e',
          position: [0.25, 0.62, -0.15],
        })
        .stage({
          entityId: 'hud',
          assetId: 'hud_card',
          role: 'prop',
          maskColorHex: '#f59e0b',
          position: [1.55, 1.15, -0.35],
          rotationDeg: [0, -14, 0],
          variants: { state: 'state_gbuffer' },
        }),
    )
    .shot(
      shot('shot_02')
        .durationFrames(30)
        .scale('cu')
        .primarySubject('host')
        .allowAxisCross(false)
        .camera({
          mode: 'static',
          position: [-1.85, 1.48, 3.85],
          target: [0.35, 0.92, -0.2],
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
          entityId: 'host',
          actorId: 'host',
          role: 'hero',
          position: [-0.85, 0, 0],
          rotationDeg: [0, 22, 0],
          actions: [{ primitive: 'point_at', startFrame: 0, endFrame: 30, weight: 1.0 }],
        })
        .stage({
          entityId: 'pedestal',
          assetId: 'pedestal',
          role: 'prop',
          maskColorHex: '#64748b',
          position: [0.25, 0.31, -0.15],
        })
        .stage({
          entityId: 'artifact',
          assetId: 'csg_artifact',
          role: 'prop',
          maskColorHex: '#e04f3e',
          position: [0.25, 0.62, -0.15],
        })
        .stage({
          entityId: 'hud',
          assetId: 'hud_card',
          role: 'prop',
          maskColorHex: '#f59e0b',
          position: [1.55, 1.15, -0.35],
          rotationDeg: [0, -18, 0],
          variants: { state: 'state_verified' },
        }),
    )
    .controlPack(true, 'out/control-pack');
}

if (import.meta.main) {
  process.stdout.write(serializeScene(buildScene()));
}
