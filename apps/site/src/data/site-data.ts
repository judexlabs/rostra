import rawBenchSuite from '../../../../benchmarks/suite.json' with { type: 'json' };
import sdkPackageJson from '../../../../packages/rostra-sdk/package.json' with { type: 'json' };
import rawCatalog from '../../../../specs/dist/catalog.json' with { type: 'json' };

type RostraRuleCategory = 'geom' | 'spatial' | 'frame' | 'continuity';
type RostraRuleLayer = 'static' | 'sim' | 'camera' | 'rendered' | 'timeline';
type RostraRuleSeverity = 'error' | 'warn' | 'off';
type RostraProfileId = 'short-vertical' | 'cinematic-16x9' | 'product-showcase' | 'control-pack';

export interface RostraRule {
  readonly id: string;
  readonly slug: string;
  readonly category: RostraRuleCategory;
  readonly layer: RostraRuleLayer;
  readonly profiles: readonly RostraProfileId[];
  readonly severity: RostraRuleSeverity;
  readonly profileSeverities: Readonly<Partial<Record<RostraProfileId, RostraRuleSeverity>>>;
  readonly autofixable: boolean;
  readonly summary: string;
  readonly why: string;
  readonly implementAndFix: string;
  readonly doNot: string;
}

export interface RostraBenchmarkTask {
  readonly id: string;
  readonly level: string;
  readonly scene: string;
  readonly description: string;
}

export interface RostraMcpTool {
  readonly name: string;
  readonly description: string;
}

function asCategory(value: string): RostraRuleCategory {
  switch (value) {
    case 'geom':
    case 'spatial':
    case 'frame':
    case 'continuity':
      return value;
    default:
      throw new Error(`Unsupported rule category "${value}" in specs/dist/catalog.json.`);
  }
}

function asLayer(value: string): RostraRuleLayer {
  switch (value) {
    case 'static':
    case 'sim':
    case 'camera':
    case 'rendered':
    case 'timeline':
      return value;
    default:
      throw new Error(`Unsupported rule layer "${value}" in specs/dist/catalog.json.`);
  }
}

function asSeverity(value: string): RostraRuleSeverity {
  switch (value) {
    case 'error':
    case 'warn':
    case 'off':
      return value;
    default:
      throw new Error(`Unsupported rule severity "${value}" in specs/dist/catalog.json.`);
  }
}

function asProfileId(value: string): RostraProfileId {
  switch (value) {
    case 'short-vertical':
    case 'cinematic-16x9':
    case 'product-showcase':
    case 'control-pack':
      return value;
    default:
      throw new Error(`Unsupported profile "${value}" in specs/dist/catalog.json.`);
  }
}

function parseProfileSeverities(
  raw: Record<string, string> | undefined,
): Readonly<Partial<Record<RostraProfileId, RostraRuleSeverity>>> {
  if (raw === undefined) {
    return {};
  }

  const out: Partial<Record<RostraProfileId, RostraRuleSeverity>> = {};

  for (const [key, value] of Object.entries(raw)) {
    out[asProfileId(key)] = asSeverity(value);
  }

  return out;
}

function resolveCliVersion(): string {
  // WHY: Vite replaces __ROSTRA_CLI_VERSION__ at build/test time while native Node 24 scripts set it on globalThis.
  if (typeof __ROSTRA_CLI_VERSION__ !== 'undefined' && __ROSTRA_CLI_VERSION__.trim().length > 0) {
    return __ROSTRA_CLI_VERSION__;
  }

  const fallback: unknown = Reflect.get(globalThis, '__ROSTRA_CLI_VERSION__');
  if (typeof fallback === 'string' && fallback.trim().length > 0) {
    return fallback;
  }

  throw new Error(
    'Missing __ROSTRA_CLI_VERSION__. Inject it via Vite define or globalThis before loading site-data.ts.',
  );
}

function resolveSdkVersion(): string {
  const version = sdkPackageJson.version.trim();
  if (version.length === 0) {
    throw new Error('Missing version in packages/rostra-sdk/package.json.');
  }
  return version;
}

const RULES: readonly RostraRule[] = rawCatalog.rules.map((entry) => ({
  id: entry.id,
  slug: entry.slug,
  category: asCategory(entry.category),
  layer: asLayer(entry.layer),
  profiles: entry.profiles.map(asProfileId),
  severity: asSeverity(entry.severity),
  profileSeverities: parseProfileSeverities(
    'profileSeverities' in entry
      ? (entry.profileSeverities as Record<string, string> | undefined)
      : undefined,
  ),
  autofixable: entry.autofixable,
  summary: entry.summary,
  why: entry.why,
  implementAndFix: entry.implementAndFix,
  doNot: entry.doNot,
}));

const BENCHMARK_TASKS: readonly RostraBenchmarkTask[] = rawBenchSuite.tasks.map((task) => ({
  id: task.id,
  level: task.level,
  scene: task.scene,
  description: task.description,
}));

const PROFILES = [
  {
    id: 'short-vertical',
    resolution: '1080×1920',
    fps: 30,
    safeMargins: 'top 8% · left 5% · right 12% · bottom 20%',
  },
  {
    id: 'cinematic-16x9',
    resolution: '1920×1080',
    fps: 24,
    safeMargins: '5% all edges',
  },
  {
    id: 'product-showcase',
    resolution: '1920×1080',
    fps: 30,
    safeMargins: '5% all edges',
  },
  {
    id: 'control-pack',
    resolution: 'Project-defined',
    fps: 30,
    safeMargins: '0% (unclipped)',
  },
] as const;

const CLI_SUBCOMMANDS = [
  'init',
  'check',
  'fix',
  'inspect',
  'render',
  'export-model',
  'export-scene',
  'explain',
  'bench',
  'mcp',
] as const;

const MCP_TOOLS: readonly RostraMcpTool[] = [
  {
    name: 'rostra_check',
    description:
      'Run all 18 deterministic geometry, spatial, framing, and continuity gates and return diagnostics JSON.',
  },
  {
    name: 'rostra_fix',
    description:
      'Preview (default dry-run) or apply conservative fixes for the 4 autofixable rules.',
  },
  {
    name: 'rostra_inspect',
    description:
      'Render 4view or camera PNG snapshots plus bounds, visibility ratios, occluders, and pose JSON.',
  },
  {
    name: 'rostra_render_preview',
    description: 'Render one low-resolution frame returning beauty, depth, mask, and pose PNGs.',
  },
  {
    name: 'rostra_render_video',
    description:
      'Incrementally render video or PNG frames plus an optional 5-channel Control Pack with BLAKE3 caching.',
  },
  {
    name: 'rostra_export_model',
    description: 'Validate watertight manifoldness and export a 3D mesh to .glb, .stl, or .obj.',
  },
  {
    name: 'rostra_explain_rule',
    description: 'Return canonical Why, Implement & Fix, and Do NOT metadata for a single rule ID.',
  },
  {
    name: 'rostra_list_rules',
    description: 'Filter the 18-rule catalog by profile, category, or evaluation layer.',
  },
] as const;

const CONTROL_PACK_CHANNELS = ['beauty', 'depth', 'normal', 'mask', 'pose'] as const;

export const ROSTRA_SITE_DATA = {
  cliVersion: resolveCliVersion(),
  sdkVersion: resolveSdkVersion(),
  sdkPackageName: '@judexlabs/rostra',
  rules: RULES,
  benchmarkTasks: BENCHMARK_TASKS,
  profiles: PROFILES,
  cliSubcommands: CLI_SUBCOMMANDS,
  mcpTools: MCP_TOOLS,
  controlPackChannels: CONTROL_PACK_CHANNELS,
  installScriptUrl: 'https://github.com/judexlabs/rostra/blob/release/scripts/install.sh',
  changelogUrl: 'https://github.com/judexlabs/rostra/blob/release/CHANGELOG.md',
} as const;
