# `@judexlabs/rostra`

Thin, immutable TypeScript builder SDK for **Rostra Scene IR v1** (`rostra.scene.json`).

## Install

```bash
pnpm add @judexlabs/rostra
# or
npm install @judexlabs/rostra
```

## Quick Example

```ts
import { createScene, parametric3d, serializeScene, shot } from '@judexlabs/rostra';

const pedestal = parametric3d('pedestal').box([0.5, 0.6, 0.5]).chamfer(0.02);

const scene = createScene('demo')
  .profile('product-showcase')
  .asset(pedestal)
  .shot(
    shot('s1')
      .durationFrames(12)
      .stage({ entityId: 'pedestal', assetId: 'pedestal', position: [0, 0.3, 0] }),
  );

const json = serializeScene(scene);
```

Every builder deep-clones nested arrays and objects on `.build()` so shots, cameras, and CSG subtrees can be reused safely without accidental mutation.

## Documentation & Source

- SDK guide & troubleshooting: https://rostra.judexlabs.com/docs/typescript-sdk
- Source repository: https://github.com/judexlabs/rostra

## License

MIT — see [LICENSE](./LICENSE) and [NOTICE](./NOTICE).
