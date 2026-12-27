import { createScene, puppet2d, serializeScene, shot, vector2d } from '@judexlabs/rostra';

export function buildScene() {
  return createScene('2d-puppet-explainer', 'cinematic-16x9')
    .seed(101)
    .fps(24)
    .resolution(960, 540)
    .look({
      preset: 'toon-clean',
      toneMapping: 'agx',
      lighting: 'flat',
      backgroundColor: '#101520',
      outline: { enabled: false, widthPx: 0, color: '#0b0d12' },
    })
    .asset(vector2d('stage_backdrop').svgPath('assets/backdrop.svg').size(960, 540).cardMode(false))
    .asset(
      puppet2d('presenter')
        .svgPath('assets/puppet.svg')
        .size(320, 400)
        .cardMode(false)
        .joint({ name: 'head', pivot: [160, 166], minAngleDeg: -18, maxAngleDeg: 18 })
        .joint({ name: 'arm_l', pivot: [86, 200], minAngleDeg: -35, maxAngleDeg: 45 })
        .joint({ name: 'arm_r', pivot: [234, 200], minAngleDeg: -85, maxAngleDeg: 25 })
        .variant('expression', ['expr_calm', 'expr_smile'])
        .variant('status', ['status_check', 'status_pass']),
    )
    .asset({
      id: 'caption_bar',
      type: 'typography',
      text: '01 / Declarative 2D Vector Puppet',
      fontSizePx: 22,
      color: '#ffffff',
      backingColor: '#0f172af0',
      cardMode: false,
    })
    .shot(
      shot('shot_01')
        .durationFrames(48)
        .scale('cu')
        .primarySubject('presenter')
        .camera({
          mode: 'orthographic',
          position: [0, 0, 5],
          target: [0, 0, 0],
          orthoHeight: 5.4,
          depthRange: [0.1, 20],
        })
        .stage({
          entityId: 'backdrop',
          assetId: 'stage_backdrop',
          role: 'background',
          position: [0, 0, -0.5],
        })
        .stage({
          entityId: 'presenter',
          assetId: 'presenter',
          role: 'hero',
          maskColorHex: '#22c55e',
          position: [-2.15, 0.2, 0],
          boneKeyframes: {
            head: [
              { frame: 0, rotationDeg: [0, 0, -4], easing: 'ease_in_out' },
              { frame: 24, rotationDeg: [0, 0, 6], easing: 'ease_in_out' },
              { frame: 47, rotationDeg: [0, 0, -2], easing: 'ease_in_out' },
            ],
            arm_l: [
              { frame: 0, rotationDeg: [0, 0, 8], easing: 'ease_in_out' },
              { frame: 24, rotationDeg: [0, 0, 22], easing: 'ease_in_out' },
              { frame: 47, rotationDeg: [0, 0, 10], easing: 'ease_in_out' },
            ],
            arm_r: [
              { frame: 0, rotationDeg: [0, 0, -18], easing: 'ease_in_out' },
              { frame: 18, rotationDeg: [0, 0, -56], easing: 'ease_out' },
              { frame: 36, rotationDeg: [0, 0, -34], easing: 'ease_in_out' },
              { frame: 47, rotationDeg: [0, 0, -48], easing: 'ease_in_out' },
            ],
          },
          variants: {
            expression: 'expr_calm',
            status: 'status_check',
          },
          variantKeyframes: [
            { frame: 24, slot: 'expression', value: 'expr_smile' },
            { frame: 24, slot: 'status', value: 'status_pass' },
          ],
        })
        .caption({
          text: '01 / Declarative 2D Vector Puppet',
          startFrame: 0,
          endFrame: 24,
          assetId: 'caption_bar',
        })
        .caption({
          text: '02 / Slot Variants & Joint Keyframes',
          startFrame: 24,
          endFrame: 48,
          assetId: 'caption_bar',
        }),
    );
}

if (import.meta.main) {
  process.stdout.write(serializeScene(buildScene()));
}
