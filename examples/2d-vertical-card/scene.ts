import { createScene, puppet2d, serializeScene, shot } from '@judexlabs/rostra';

export function buildScene() {
  return createScene('2d-vertical-card', 'short-vertical')
    .seed(102)
    .fps(30)
    .resolution(540, 960)
    .look({
      preset: 'toon-clean',
      toneMapping: 'agx',
      lighting: 'flat',
      backgroundColor: '#0e131d',
      outline: { enabled: false, widthPx: 0, color: '#0b0d12' },
    })
    .asset(
      puppet2d('motion_card')
        .svgPath('assets/card_graphic.svg')
        .size(380, 480)
        .cardMode(false)
        .joint({ name: 'dial_arm', pivot: [190, 212], minAngleDeg: 0, maxAngleDeg: 360 })
        .variant('phase', ['phase_01', 'phase_02', 'phase_03']),
    )
    .asset({
      id: 'vertical_caption',
      type: 'typography',
      text: 'Safe Margins: 8% / 5% / 12% / 20%',
      fontSizePx: 22,
      color: '#ffffff',
      backingColor: '#0f172af0',
      cardMode: false,
    })
    .shot(
      shot('shot_01')
        .durationFrames(60)
        .scale('mcu')
        .primarySubject('card')
        .camera({
          mode: 'orthographic',
          position: [0, 0, 5],
          target: [0, 0, 0],
          orthoHeight: 9.6,
          depthRange: [0.1, 20],
        })
        .stage({
          entityId: 'card',
          assetId: 'motion_card',
          role: 'hero',
          maskColorHex: '#38bdf8',
          position: [-0.15, 0.72, 0],
          keyframes: [
            { frame: 0, position: [-0.15, 0.62, 0], easing: 'ease_in_out' },
            { frame: 30, position: [-0.15, 0.88, 0], easing: 'ease_in_out' },
            { frame: 59, position: [-0.15, 0.64, 0], easing: 'ease_in_out' },
          ],
          boneKeyframes: {
            dial_arm: [
              { frame: 0, rotationDeg: [0, 0, 0], easing: 'linear' },
              { frame: 30, rotationDeg: [0, 0, 145], easing: 'ease_in_out' },
              { frame: 59, rotationDeg: [0, 0, 300], easing: 'ease_in_out' },
            ],
          },
          variants: { phase: 'phase_01' },
          variantKeyframes: [
            { frame: 20, slot: 'phase', value: 'phase_02' },
            { frame: 40, slot: 'phase', value: 'phase_03' },
          ],
        })
        .caption({
          text: '9:16 Vertical Gate / WCAG >= 4.5',
          startFrame: 0,
          endFrame: 30,
          assetId: 'vertical_caption',
        })
        .caption({
          text: 'Bottom 20% Reserved & Cleared',
          startFrame: 30,
          endFrame: 60,
          assetId: 'vertical_caption',
        }),
    );
}

if (import.meta.main) {
  process.stdout.write(serializeScene(buildScene()));
}
