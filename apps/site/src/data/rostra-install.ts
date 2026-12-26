export type InstallTabId = 'source' | 'mcp' | 'sdk' | 'release';

export interface RostraInstallTab {
  readonly id: InstallTabId;
  readonly command: string;
  readonly secondaryCommand?: string;
}

export const ROSTRA_INSTALL_TABS: readonly RostraInstallTab[] = [
  {
    id: 'source',
    command: [
      'git clone https://github.com/judexlabs/rostra.git',
      'cd rostra',
      'cargo install --path crates/rostra-cli',
      'rostra --version',
    ].join('\n'),
    secondaryCommand: [
      'rostra init --template hybrid --profile cinematic-16x9 --out ./demo',
      'rostra check ./demo/rostra.scene.json',
      'rostra inspect ./demo/rostra.scene.json --frames 0 --views 4view --out-dir ./demo/inspect',
      'rostra render ./demo/rostra.scene.json --out ./demo/out.mp4 --control-pack ./demo/cp',
    ].join('\n'),
  },
  {
    id: 'mcp',
    command: 'rostra mcp --workspace /path/to/your/project',
    secondaryCommand: JSON.stringify(
      {
        mcpServers: {
          rostra: {
            command: 'rostra',
            args: ['mcp'],
          },
        },
      },
      null,
      2,
    ),
  },
  {
    id: 'sdk',
    command: [
      'pnpm install --frozen-lockfile',
      'cargo build --bin rostra',
      'pnpm sdk:check',
      'pnpm sdk:test',
    ].join('\n'),
    secondaryCommand: [
      "import { createScene, parametric3d, serializeScene, shot } from '@judexlabs/rostra';",
      '',
      "const pedestal = parametric3d('pedestal').box([0.5, 0.6, 0.5]).chamfer(0.02);",
      "const scene = createScene('demo')",
      "  .profile('product-showcase')",
      '  .asset(pedestal)',
      "  .shot(shot('s1').durationFrames(12).stage({ entityId: 'pedestal', assetId: 'pedestal', position: [0, 0.3, 0] }));",
      'console.log(serializeScene(scene));',
    ].join('\n'),
  },
  {
    id: 'release',
    command: 'ROSTRA_VERSION=0.1.0 ./scripts/install.sh --dry-run',
    secondaryCommand:
      'ROSTRA_INSTALL_DIR="$HOME/.local/bin" ROSTRA_VERSION=0.1.0 ./scripts/install.sh',
  },
] as const;

export const ROSTRA_PILLARS = [
  { id: 'ir', index: '01' },
  { id: 'gate', index: '02' },
  { id: 'render', index: '03' },
  { id: 'mcp', index: '04' },
] as const;

export const ROSTRA_CONTROL_PACK_ENTRIES = [
  { path: 'manifest.json', kind: 'metadata' },
  { path: 'beauty/', kind: 'rgba' },
  { path: 'depth/', kind: 'l16' },
  { path: 'normal/', kind: 'rgb' },
  { path: 'mask/', kind: 'rgb' },
  { path: 'pose_img/', kind: 'rgb' },
  { path: 'pose.jsonl', kind: 'jsonl' },
  { path: 'camera.jsonl', kind: 'jsonl' },
] as const;

export const ROSTRA_EXIT_CODES = [
  { code: '0', key: 'pass', tone: 'pass' },
  { code: '1', key: 'gate', tone: 'warn' },
  { code: '2', key: 'env', tone: 'accent' },
  { code: 'RST-SEC-001', key: 'sec', tone: 'accent' },
  { code: 'RST-ENV-001', key: 'ffmpeg', tone: 'muted' },
  { code: 'RST-ENV-002', key: 'gpu', tone: 'muted' },
  { code: 'RST-ENV-003', key: 'font', tone: 'muted' },
] as const;
