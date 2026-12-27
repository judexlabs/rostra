import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const SEMVER_RE = /^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$/;
const BINARY_EXTS = new Set([
  '.ttf',
  '.otf',
  '.woff',
  '.woff2',
  '.png',
  '.jpg',
  '.jpeg',
  '.webp',
  '.gif',
  '.ico',
  '.mp4',
  '.mkv',
  '.mov',
  '.webm',
  '.glb',
  '.stl',
  '.zip',
  '.gz',
]);

const INTERNAL_CRATES = ['rostra-ir', 'rostra-geom', 'rostra-gate', 'rostra-render'];

const REQUIRED_SDK_FILES = ['dist', 'LICENSE', 'NOTICE', 'README.md'];

const REQUIRED_SDK_STATIC = [
  'packages/rostra-sdk/README.md',
  'packages/rostra-sdk/LICENSE',
  'packages/rostra-sdk/NOTICE',
];

const PLUGIN_MANIFESTS = [
  'plugins/rostra/.claude-plugin/plugin.json',
  'plugins/rostra/.codex-plugin/plugin.json',
  'plugins/rostra/.antigravity-plugin/plugin.json',
];

const MARKETPLACE_MANIFESTS = [
  '.claude-plugin/marketplace.json',
  '.agents/plugins/marketplace.json',
];

const MCP_CONFIGS = ['plugins/rostra/.mcp.json', 'plugins/rostra/mcp_config.json'];

const REQUIRED_LICENSES = [
  { path: 'LICENSE', mustContain: ['MIT License'] },
  { path: 'LICENSE-DOCS', mustContain: ['Attribution 4.0 International'] },
  { path: 'NOTICE', mustContain: ['Judex Labs', 'MIT', 'CC BY 4.0', 'SIL OFL-1.1'] },
  {
    path: 'crates/rostra-geom/assets/OFL-Inter.txt',
    mustContain: ['SIL OPEN FONT LICENSE'],
  },
  { path: 'crates/rostra-geom/assets/Inter-Regular.ttf', mustContain: [] },
];

const EXACT_LINE_ALLOW = {
  'local absolute path': new Map([
    [
      'crates/rostra-cli/tests/plugin_manifests.rs',
      new Set(['"' + '/Us' + 'ers/' + '",', '"' + '/ho' + 'me/' + '",', '"C' + ':\\\\",']),
    ],
  ]),
  'file URI scheme': new Map([
    ['crates/rostra-cli/tests/plugin_manifests.rs', new Set(['"' + 'file:' + '//",'])],
    [
      'crates/rostra-cli/tests/mcp_security_fixes.rs',
      new Set([
        'minimal_gltf_with_buffer_uri("' + 'file:' + '///etc/passwd"),',
        '"gltf ' + 'file:' + '// scheme",',
      ]),
    ],
  ]),
  'private repository or internal domain': new Map([
    [
      'crates/rostra-cli/tests/plugin_manifests.rs',
      new Set(['"inquest' + '-private",', '".github' + '-private",']),
    ],
    [
      'tools/release/verify.mjs',
      new Set([
        'regex: /\\.github' +
          '-private|inquest' +
          '-private|judexlabs\\/curia|curia\\.judexlabs\\.com|id\\.judexlabs\\.com/,',
      ]),
    ],
  ]),
};

const HYGIENE_RULES = [
  {
    label: 'local absolute path',
    regex: /\/Users\/|\/home\/|\x43:\\/,
  },
  {
    label: 'sibling file dependency',
    regex: /file:\.\.\//,
  },
  {
    label: 'file URI scheme',
    regex: /file:\/\//,
  },
  {
    label: 'private repository or internal domain',
    regex: /\.github-private|inquest-private|judexlabs\/curia|curia\.judexlabs\.com|id\.judexlabs\.com/,
  },
  {
    label: 'potential secret or private key',
    regex: /ghp_[A-Za-z0-9]{20,}|github_pat_[A-Za-z0-9_]{20,}|AKIA[0-9A-Z]{16}|-----BEGIN (?:RSA |OPENSSH |EC |DSA )?PRIVATE KEY-----/,
  },
];

function extractWorkspaceVersion(cargoToml) {
  let inSection = false;
  for (const rawLine of cargoToml.split(/\r?\n/)) {
    const line = rawLine.trim();
    if (line.startsWith('[')) {
      inSection = line === '[workspace.package]';
      continue;
    }
    if (!inSection) continue;
    const match = /^version\s*=\s*"([^"]+)"/.exec(line);
    if (match) return match[1] ?? null;
  }
  return null;
}

function readJson(rootDir, relPath, errors) {
  const full = path.join(rootDir, relPath);
  if (!fs.existsSync(full)) {
    errors.push(`missing JSON file: ${relPath}`);
    return null;
  }
  try {
    return JSON.parse(fs.readFileSync(full, 'utf8'));
  } catch (err) {
    errors.push(`invalid JSON in ${relPath}: ${err.message}`);
    return null;
  }
}

function collectFiles(rootDir) {
  const gitDir = path.join(rootDir, '.git');
  if (fs.existsSync(gitDir)) {
    const out = execFileSync('git', ['ls-files', '-z', '--cached', '--others', '--exclude-standard'], {
      cwd: rootDir,
      encoding: 'buffer',
      maxBuffer: 16 * 1024 * 1024,
    });
    return [...new Set(out.toString('utf8').split('\0').filter(Boolean))].sort();
  }

  const results = [];
  const walk = (dir) => {
    for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
      if (entry.name === '.git' || entry.name === 'target' || entry.name === 'node_modules') {
        continue;
      }
      const full = path.join(dir, entry.name);
      if (entry.isDirectory()) {
        walk(full);
      } else if (entry.isFile()) {
        results.push(path.relative(rootDir, full).replaceAll(path.sep, '/'));
      }
    }
  };
  walk(rootDir);
  return results.sort();
}

function extractWorkspaceSection(cargoToml, sectionName) {
  const entries = new Map();
  let inSection = false;
  for (const rawLine of cargoToml.split(/\r?\n/)) {
    const line = rawLine.trim();
    if (line.startsWith('[')) {
      inSection = line === `[${sectionName}]`;
      continue;
    }
    if (!inSection || line.length === 0 || line.startsWith('#')) continue;
    const eqIdx = line.indexOf('=');
    if (eqIdx === -1) continue;
    const key = line.slice(0, eqIdx).trim();
    const val = line.slice(eqIdx + 1).trim();
    entries.set(key, val);
  }
  return entries;
}

function extractInlineVersion(rawValue) {
  const match = /\bversion\s*=\s*"([^"]+)"/.exec(rawValue);
  return match ? (match[1] ?? null) : null;
}

function checkWorkspaceCrateVersions(cargoToml, version, errors) {
  const deps = extractWorkspaceSection(cargoToml, 'workspace.dependencies');
  for (const crateName of INTERNAL_CRATES) {
    const raw = deps.get(crateName);
    if (!raw) {
      errors.push(`missing [workspace.dependencies].${crateName} in Cargo.toml`);
      continue;
    }
    const depVersion = extractInlineVersion(raw);
    if (depVersion !== version) {
      errors.push(
        `version mismatch: [workspace.dependencies].${crateName} has ${depVersion}, expected ${version}`,
      );
    }
  }
}

function checkMarketplaceManifests(rootDir, version, errors) {
  const claudePath = '.claude-plugin/marketplace.json';
  const claude = readJson(rootDir, claudePath, errors);
  if (claude) {
    if (claude.name !== 'rostra') {
      errors.push(`${claudePath} name mismatch: ${claude.name}`);
    }
    if (claude.version !== version) {
      errors.push(`version mismatch: ${claudePath} has ${claude.version}, expected ${version}`);
    }
    const plugin = Array.isArray(claude.plugins) ? claude.plugins[0] : null;
    if (!plugin || plugin.name !== 'rostra' || plugin.source !== './plugins/rostra') {
      errors.push(`${claudePath} plugins[0] must target name "rostra" at "./plugins/rostra"`);
    } else if (plugin.version !== version) {
      errors.push(
        `version mismatch: ${claudePath} plugins[0] has ${plugin.version}, expected ${version}`,
      );
    }
  }

  const agentsPath = '.agents/plugins/marketplace.json';
  const agents = readJson(rootDir, agentsPath, errors);
  if (agents) {
    if (agents.name !== 'rostra') {
      errors.push(`${agentsPath} name mismatch: ${agents.name}`);
    }
    if (agents.version !== version) {
      errors.push(`version mismatch: ${agentsPath} has ${agents.version}, expected ${version}`);
    }
    const plugin = Array.isArray(agents.plugins) ? agents.plugins[0] : null;
    if (!plugin || plugin.name !== 'rostra' || plugin.source?.path !== './plugins/rostra') {
      errors.push(
        `${agentsPath} plugins[0] must target name "rostra" with source.path "./plugins/rostra"`,
      );
    } else if (plugin.version !== version) {
      errors.push(
        `version mismatch: ${agentsPath} plugins[0] has ${plugin.version}, expected ${version}`,
      );
    }
  }
}

function checkVersionsAndPlugins(rootDir, errors) {
  const cargoPath = path.join(rootDir, 'Cargo.toml');
  if (!fs.existsSync(cargoPath)) {
    errors.push('missing Cargo.toml');
    return null;
  }
  const cargoToml = fs.readFileSync(cargoPath, 'utf8');
  const version = extractWorkspaceVersion(cargoToml);
  if (!version || !SEMVER_RE.test(version)) {
    errors.push(`invalid or missing [workspace.package].version in Cargo.toml: ${version}`);
    return null;
  }

  checkWorkspaceCrateVersions(cargoToml, version, errors);

  const sdkPkg = readJson(rootDir, 'packages/rostra-sdk/package.json', errors);
  if (sdkPkg) {
    if (sdkPkg.version !== version) {
      errors.push(
        `version mismatch: packages/rostra-sdk/package.json has ${sdkPkg.version}, expected ${version}`,
      );
    }
    if (sdkPkg.main !== './dist/index.js') {
      errors.push(
        `packages/rostra-sdk/package.json main must be "./dist/index.js" (got ${sdkPkg.main})`,
      );
    }
    if (sdkPkg.types !== './dist/index.d.ts') {
      errors.push(
        `packages/rostra-sdk/package.json types must be "./dist/index.d.ts" (got ${sdkPkg.types})`,
      );
    }
    const rootExport = sdkPkg.exports?.['.'];
    if (rootExport?.import !== './dist/index.js' || rootExport?.types !== './dist/index.d.ts') {
      errors.push(
        'packages/rostra-sdk/package.json exports["."] must map import -> "./dist/index.js" and types -> "./dist/index.d.ts"',
      );
    }
    if (sdkPkg.publishConfig?.access !== 'public') {
      errors.push('packages/rostra-sdk/package.json publishConfig.access must be "public"');
    }
    const files = Array.isArray(sdkPkg.files) ? sdkPkg.files : [];
    for (const requiredFile of REQUIRED_SDK_FILES) {
      if (!files.includes(requiredFile)) {
        errors.push(`packages/rostra-sdk/package.json files must include "${requiredFile}"`);
      }
    }
  }

  for (const rel of REQUIRED_SDK_STATIC) {
    const full = path.join(rootDir, rel);
    if (!fs.existsSync(full) || fs.statSync(full).size === 0) {
      errors.push(`missing or empty SDK package file: ${rel}`);
    }
  }

  for (const rel of PLUGIN_MANIFESTS) {
    const manifest = readJson(rootDir, rel, errors);
    if (!manifest) continue;
    if (manifest.name !== 'rostra') {
      errors.push(`${rel} name mismatch: ${manifest.name}`);
    }
    if (manifest.version !== version) {
      errors.push(`version mismatch: ${rel} has ${manifest.version}, expected ${version}`);
    }
  }

  if (MARKETPLACE_MANIFESTS.length > 0) {
    checkMarketplaceManifests(rootDir, version, errors);
  }

  for (const rel of MCP_CONFIGS) {
    const cfg = readJson(rootDir, rel, errors);
    if (!cfg) continue;
    const server = cfg?.mcpServers?.rostra;
    const argsOk = Array.isArray(server?.args) && server.args.length === 1 && server.args[0] === 'mcp';
    if (server?.command !== 'rostra' || !argsOk) {
      errors.push(`${rel} must configure mcpServers.rostra as { command: "rostra", args: ["mcp"] }`);
    }
  }

  const agentsPath = path.join(rootDir, 'plugins/rostra/rules/AGENTS.md');
  if (!fs.existsSync(agentsPath)) {
    errors.push('missing plugins/rostra/rules/AGENTS.md');
  } else {
    const lines = fs.readFileSync(agentsPath, 'utf8').replace(/\r\n/g, '\n').trimEnd().split('\n');
    if (lines.length > 12) {
      errors.push(`plugins/rostra/rules/AGENTS.md exceeds 12 lines (${lines.length})`);
    }
  }

  for (const skill of [
    'plugins/rostra/skills/rostra/SKILL.md',
    'plugins/rostra/skills/stage-craft/SKILL.md',
  ]) {
    const full = path.join(rootDir, skill);
    if (!fs.existsSync(full) || fs.statSync(full).size === 0) {
      errors.push(`missing or empty skill file: ${skill}`);
    }
  }

  return version;
}

function checkLicensesAndInstaller(rootDir, errors) {
  for (const item of REQUIRED_LICENSES) {
    const full = path.join(rootDir, item.path);
    if (!fs.existsSync(full) || fs.statSync(full).size === 0) {
      errors.push(`missing or empty required file: ${item.path}`);
      continue;
    }
    if (item.mustContain.length > 0) {
      const content = fs.readFileSync(full, 'utf8');
      for (const needle of item.mustContain) {
        if (!content.includes(needle)) {
          errors.push(`${item.path} missing expected marker: "${needle}"`);
        }
      }
    }
  }

  const installerPath = path.join(rootDir, 'scripts/install.sh');
  if (!fs.existsSync(installerPath)) {
    errors.push('missing scripts/install.sh');
  } else if (process.platform !== 'win32' && (fs.statSync(installerPath).mode & 0o111) === 0) {
    errors.push('scripts/install.sh is not executable');
  }
}

function checkSpecsCatalog(rootDir, checkSpecs, errors) {
  const catalog = readJson(rootDir, 'specs/dist/catalog.json', errors);
  const ruleCount = Array.isArray(catalog?.rules) ? catalog.rules.length : 0;
  if (catalog && ruleCount === 0) {
    errors.push('specs/dist/catalog.json contains zero rules');
  }

  if (checkSpecs) {
    const buildSpecs = path.join(rootDir, 'scripts/build-specs.mjs');
    if (!fs.existsSync(buildSpecs)) {
      errors.push('missing scripts/build-specs.mjs');
    } else {
      try {
        execFileSync(process.execPath, [buildSpecs, '--check'], {
          cwd: rootDir,
          stdio: 'pipe',
        });
      } catch (err) {
        const detail = err.stderr?.toString('utf8').trim() || err.message;
        errors.push(`specs drift check failed: ${detail}`);
      }
    }
  }

  return ruleCount;
}

function checkHygiene(rootDir, files, errors) {
  for (const rel of files) {
    if (rel.startsWith('.superpowers/') || rel.startsWith('docs/superpowers/')) {
      errors.push(`forbidden tracked planning artifact: ${rel}`);
      continue;
    }
    const full = path.join(rootDir, rel);
    if (!fs.existsSync(full) || !fs.statSync(full).isFile()) continue;
    if (BINARY_EXTS.has(path.extname(rel).toLowerCase())) continue;

    const buf = fs.readFileSync(full);
    if (buf.includes(0)) continue;
    const text = buf.toString('utf8');
    const lines = text.split(/\r?\n/);

    for (let i = 0; i < lines.length; i += 1) {
      const line = lines[i] ?? '';
      const trimmed = line.trim();
      for (const rule of HYGIENE_RULES) {
        if (!rule.regex.test(line)) continue;
        const allowedLines = EXACT_LINE_ALLOW[rule.label]?.get(rel);
        if (allowedLines?.has(trimmed)) continue;
        errors.push(`hygiene violation (${rule.label}) in ${rel}:${i + 1}`);
      }
    }
  }
}

/**
 * Verify version parity, plugin MCP configs, licenses, installer bit, spec catalog,
 * and public-repository hygiene across `rootDir`.
 */
export function verifyRepository(rootDir, options = {}) {
  const { checkSpecs = true } = options;
  const errors = [];

  const version = checkVersionsAndPlugins(rootDir, errors);
  checkLicensesAndInstaller(rootDir, errors);
  const ruleCount = checkSpecsCatalog(rootDir, checkSpecs, errors);
  const files = collectFiles(rootDir);
  checkHygiene(rootDir, files, errors);

  return {
    ok: errors.length === 0,
    errors,
    summary: {
      version,
      ruleCount,
      filesScanned: files.length,
    },
  };
}

const isMain = process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href;
if (isMain) {
  const rootDir = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
  const result = verifyRepository(rootDir);
  if (!result.ok) {
    for (const err of result.errors) {
      console.error(`ERROR: ${err}`);
    }
    console.error(`VERIFY_FAILED (${result.errors.length} issue(s))`);
    process.exit(1);
  }
  console.log(
    `VERIFY_OK version=${result.summary.version} rules=${result.summary.ruleCount} files=${result.summary.filesScanned}`,
  );
}
