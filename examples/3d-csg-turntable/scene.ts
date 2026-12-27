import { createScene, parametric3d, serializeScene, shot } from '@judexlabs/rostra';

export function buildScene() {
  const floor = parametric3d('studio_floor')
    .box([12, 0.2, 12])
    .material({ color: '#1b212d', roughness: 0.92, metallic: 0.04 });

  const plinth = parametric3d('plinth_base')
    .box([0.92, 0.08, 0.92])
    .chamfer(0.015)
    .material({ color: '#27303f', roughness: 0.72, metallic: 0.18 });

  const housingBody = parametric3d('housing_body')
    .op('union')
    .child(parametric3d('flange').cylinder(0.34, 0.09, 32).offset([0, 0.045, 0]))
    .child(parametric3d('barrel').cylinder(0.21, 0.42, 32).offset([0, 0.25, 0]))
    .child(
      parametric3d('cross_boss')
        .cylinder(0.125, 0.56, 28)
        .rotationDeg([0, 0, 90])
        .offset([0, 0.29, 0]),
    );

  const housing = parametric3d('hero_housing')
    .op('diff')
    .child(housingBody)
    .child(parametric3d('shaft_bore').cylinder(0.09, 0.62, 28).offset([0, 0.25, 0]))
    .child(
      parametric3d('cross_bore')
        .cylinder(0.055, 0.68, 24)
        .rotationDeg([0, 0, 90])
        .offset([0, 0.29, 0]),
    )
    .material({ color: '#94a3b8', metallic: 0.8, roughness: 0.26 });

  const collar = parametric3d('accent_collar')
    .op('diff')
    .child(parametric3d('collar_outer').cylinder(0.235, 0.075, 32))
    .child(parametric3d('collar_bore').cylinder(0.095, 0.14, 28))
    .material({ color: '#e04f3e', metallic: 0.36, roughness: 0.3 });

  return createScene('3d-csg-turntable', 'product-showcase')
    .seed(301)
    .fps(30)
    .resolution(960, 540)
    .look({
      preset: 'minimal-pbr',
      toneMapping: 'agx',
      lighting: 'studio-three-point',
      backgroundColor: '#12161f',
      outline: { enabled: false, widthPx: 0, color: '#0b0d12' },
    })
    .asset(floor)
    .asset(plinth)
    .asset(housing)
    .asset(collar)
    .constraint({ type: 'on_ground', entityId: 'plinth', mode: 'rest' })
    .constraint({ type: 'on_top_of', entityId: 'housing', supportId: 'plinth' })
    .constraint({ type: 'on_top_of', entityId: 'collar', supportId: 'housing' })
    .shot(
      shot('shot_01')
        .durationFrames(60)
        .scale('ms')
        .primarySubject('housing')
        .camera({
          mode: 'orbit',
          position: [0, 0.82, 1.48],
          target: [0, 0.29, 0],
          orbitCenter: [0, 0.29, 0],
          orbitRadius: 1.48,
          startAngleDeg: 0,
          endAngleDeg: 360,
          fovDeg: 38,
          depthRange: [0.2, 12],
        })
        .stage({
          entityId: 'floor',
          assetId: 'studio_floor',
          role: 'floor',
          position: [0, -0.1, 0],
        })
        .stage({
          entityId: 'plinth',
          assetId: 'plinth_base',
          role: 'prop',
          maskColorHex: '#64748b',
          position: [0, 0.04, 0],
        })
        .stage({
          entityId: 'housing',
          assetId: 'hero_housing',
          role: 'hero',
          maskColorHex: '#38bdf8',
          position: [0, 0.08, 0],
        })
        .stage({
          entityId: 'collar',
          assetId: 'accent_collar',
          role: 'prop',
          maskColorHex: '#e04f3e',
          position: [0, 0.5775, 0],
        }),
    )
    .controlPack(true, 'out/control-pack', ['depth', 'normal', 'mask', 'camera']);
}

if (import.meta.main) {
  process.stdout.write(serializeScene(buildScene()));
}
