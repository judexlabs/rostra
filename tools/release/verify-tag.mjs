import fs from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

const SEMVER_RE =
  /^(?:0|[1-9]\d*)\.(?:0|[1-9]\d*)\.(?:0|[1-9]\d*)(?:-([0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*))?$/;

const INTERNAL_CRATES = ['rostra-ir', 'rostra-geom', 'rostra-gate', 'rostra-render'];

const PLUGIN_MANIFESTS = [
  'plugins/rostra/.claude-plugin/plugin.json',
  'plugins/rostra/.codex-plugin/plugin.json',
  'plugins/rostra/.antigravity-plugin/plugin.json',
];

function escapeRegExp(value) {
  return value.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
}

function readJson(rootDir, relPath) {
  const fullPath = path.resolve(rootDir, relPath);
  const parsed = JSON.parse(fs.readFileSync(fullPath, 'utf8'));
  if (typeof parsed !== 'object' || parsed === null || Array.isArray(parsed)) {
    throw new Error(`Expected JSON object in ${relPath}`);
  }
  return parsed;
}

function parseCargoSection(cargoToml, sectionName) {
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
    entries.set(line.slice(0, eqIdx).trim(), line.slice(eqIdx + 1).trim());
  }
  return entries;
}

function stripTomlString(rawValue) {
  const match = /^"([^"]+)"/.exec(rawValue);
  return match ? (match[1] ?? null) : null;
}

function extractInlineVersion(rawValue) {
  const match = /\bversion\s*=\s*"([^"]+)"/.exec(rawValue);
  return match ? (match[1] ?? null) : null;
}

/**
 * Parse a Rostra release tag (`rostra@<semver>` or `@judexlabs/rostra@<semver>`).
 */
export function parseReleaseTag(tag) {
  if (typeof tag !== 'string' || tag.length === 0 || tag.trim() !== tag) {
    throw new Error(`Invalid release tag: ${String(tag)}`);
  }

  let target;
  let packageName;
  let version;
  if (tag.startsWith('rostra@')) {
    target = 'cli';
    packageName = 'rostra-cli';
    version = tag.slice('rostra@'.length);
  } else if (tag.startsWith('@judexlabs/rostra@')) {
    target = 'sdk';
    packageName = '@judexlabs/rostra';
    version = tag.slice('@judexlabs/rostra@'.length);
  } else {
    throw new Error(
      `Unsupported release tag "${tag}" (expected rostra@<semver> or @judexlabs/rostra@<semver>)`,
    );
  }

  const semverMatch = SEMVER_RE.exec(version);
  if (!semverMatch) {
    throw new Error(`Invalid SemVer version in release tag "${tag}": ${version}`);
  }

  const isPrerelease = Boolean(semverMatch[1]);
  return {
    target,
    packageName,
    version,
    isPrerelease,
    distTag: isPrerelease ? 'next' : 'latest',
    // Keep GitHub /releases/latest pinned to CLI releases so scripts/install.sh resolves cleanly.
    isLatestRelease: target === 'cli' && !isPrerelease,
  };
}

function verifyCliManifests(rootDir, version) {
  const cargoToml = fs.readFileSync(path.resolve(rootDir, 'Cargo.toml'), 'utf8');
  const pkgSection = parseCargoSection(cargoToml, 'workspace.package');
  const workspaceVersion = stripTomlString(pkgSection.get('version') ?? '');
  if (workspaceVersion !== version) {
    throw new Error(
      `Version mismatch in Cargo.toml [workspace.package]: expected "${version}", found "${String(workspaceVersion)}"`,
    );
  }

  const depSection = parseCargoSection(cargoToml, 'workspace.dependencies');
  for (const crateName of INTERNAL_CRATES) {
    const raw = depSection.get(crateName);
    const depVersion = raw ? extractInlineVersion(raw) : null;
    if (depVersion !== version) {
      throw new Error(
        `Version mismatch in Cargo.toml [workspace.dependencies].${crateName}: expected "${version}", found "${String(depVersion)}"`,
      );
    }
  }

  for (const rel of PLUGIN_MANIFESTS) {
    const manifest = readJson(rootDir, rel);
    if (manifest.name !== 'rostra') {
      throw new Error(`Plugin name mismatch in ${rel}: expected "rostra", found "${String(manifest.name)}"`);
    }
    if (manifest.version !== version) {
      throw new Error(`Version mismatch in ${rel}: expected "${version}", found "${String(manifest.version)}"`);
    }
  }

  const claudeMarket = readJson(rootDir, '.claude-plugin/marketplace.json');
  const claudePlugin = Array.isArray(claudeMarket.plugins) ? claudeMarket.plugins[0] : null;
  if (
    claudeMarket.name !== 'rostra' ||
    claudeMarket.version !== version ||
    claudePlugin?.name !== 'rostra' ||
    claudePlugin?.version !== version ||
    claudePlugin?.source !== './plugins/rostra'
  ) {
    throw new Error(`.claude-plugin/marketplace.json must match rostra version "${version}"`);
  }

  const agentsMarket = readJson(rootDir, '.agents/plugins/marketplace.json');
  const agentsPlugin = Array.isArray(agentsMarket.plugins) ? agentsMarket.plugins[0] : null;
  if (
    agentsMarket.name !== 'rostra' ||
    agentsMarket.version !== version ||
    agentsPlugin?.name !== 'rostra' ||
    agentsPlugin?.version !== version ||
    agentsPlugin?.source?.path !== './plugins/rostra'
  ) {
    throw new Error(`.agents/plugins/marketplace.json must match rostra version "${version}"`);
  }
}

function verifySdkManifest(rootDir, version) {
  const pkgPath = 'packages/rostra-sdk/package.json';
  const pkg = readJson(rootDir, pkgPath);
  if (pkg.name !== '@judexlabs/rostra') {
    throw new Error(
      `Package name mismatch in ${pkgPath}: expected "@judexlabs/rostra", found "${String(pkg.name)}"`,
    );
  }
  if (pkg.version !== version) {
    throw new Error(
      `Version mismatch in ${pkgPath}: expected "${version}", found "${String(pkg.version)}"`,
    );
  }
  if (pkg.publishConfig?.access !== 'public') {
    throw new Error(`${pkgPath} publishConfig.access must be "public"`);
  }
  const rootExport = pkg.exports?.['.'];
  if (rootExport?.import !== './dist/index.js' || rootExport?.types !== './dist/index.d.ts') {
    throw new Error(
      `${pkgPath} exports["."] must map import -> "./dist/index.js" and types -> "./dist/index.d.ts"`,
    );
  }
}

function extractReleaseNotes(rootDir, target, version) {
  const sdkChangelog = 'packages/rostra-sdk/CHANGELOG.md';
  const relPath =
    target === 'sdk' && fs.existsSync(path.resolve(rootDir, sdkChangelog))
      ? sdkChangelog
      : 'CHANGELOG.md';
  const raw = fs.readFileSync(path.resolve(rootDir, relPath), 'utf8');
  const lines = raw.split(/\r?\n/);

  const headingRe = new RegExp(`^##\\s+\\[${escapeRegExp(version)}\\](?:\\s+-\\s+(.+)|\\s*)$`);
  const nextSectionRe = /^##\s+\[/;
  const linkRefRe = /^\s*\[[^\]]+\]:\s+\S+/;

  const startIdx = lines.findIndex((line) => headingRe.test(line.trimEnd()));
  if (startIdx === -1) {
    throw new Error(`Missing "## [${version}]" section in ${relPath}`);
  }

  const headingLine = (lines[startIdx] ?? '').trimEnd();
  const match = headingRe.exec(headingLine);
  const datePart = (match?.[1] ?? '').trim();
  if (/^unreleased$/i.test(datePart)) {
    throw new Error(`Release section "## [${version}]" in ${relPath} is still marked Unreleased`);
  }

  const sectionLines = [];
  for (let i = startIdx + 1; i < lines.length; i += 1) {
    const line = lines[i] ?? '';
    if (nextSectionRe.test(line)) break;
    sectionLines.push(line);
  }

  while (sectionLines.length > 0) {
    const tail = (sectionLines[sectionLines.length - 1] ?? '').trim();
    if (tail.length === 0 || linkRefRe.test(tail)) {
      sectionLines.pop();
    } else {
      break;
    }
  }
  while (sectionLines.length > 0 && (sectionLines[0] ?? '').trim().length === 0) {
    sectionLines.shift();
  }

  const body = sectionLines.join('\n').trim();
  if (body.length === 0) {
    throw new Error(`Release notes section "## [${version}]" in ${relPath} is empty`);
  }

  return `${headingLine}\n\n${body}`;
}

/**
 * Verify release tag parity against manifests and CHANGELOG notes.
 */
export function verifyReleaseTag({ tag, rootDir = process.cwd() }) {
  const parsed = parseReleaseTag(tag);
  const resolvedRoot = path.resolve(rootDir);

  if (parsed.target === 'cli') {
    verifyCliManifests(resolvedRoot, parsed.version);
  } else {
    verifySdkManifest(resolvedRoot, parsed.version);
  }

  const releaseNotes = extractReleaseNotes(resolvedRoot, parsed.target, parsed.version);
  return { ...parsed, releaseNotes };
}

function readFlagValue(argv, index, flag) {
  const value = argv[index + 1];
  if (!value) {
    throw new Error(`Missing value for ${flag}`);
  }
  return value;
}

function parseCliArgs(argv) {
  let tag = process.env.GITHUB_REF_NAME ?? '';
  let rootDir = process.cwd();
  let githubOutput = '';
  let notesOut = '';

  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === '--tag') {
      tag = readFlagValue(argv, i, '--tag');
      i += 1;
    } else if (arg?.startsWith('--tag=')) {
      tag = arg.slice('--tag='.length);
    } else if (arg === '--root') {
      rootDir = readFlagValue(argv, i, '--root');
      i += 1;
    } else if (arg?.startsWith('--root=')) {
      rootDir = arg.slice('--root='.length);
    } else if (arg === '--github-output') {
      githubOutput = readFlagValue(argv, i, '--github-output');
      i += 1;
    } else if (arg?.startsWith('--github-output=')) {
      githubOutput = arg.slice('--github-output='.length);
    } else if (arg === '--notes-out') {
      notesOut = readFlagValue(argv, i, '--notes-out');
      i += 1;
    } else if (arg?.startsWith('--notes-out=')) {
      notesOut = arg.slice('--notes-out='.length);
    } else {
      throw new Error(`Unknown argument: ${String(arg)}`);
    }
  }

  return { tag, rootDir, githubOutput, notesOut };
}

const isMain = process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href;
if (isMain) {
  try {
    const opts = parseCliArgs(process.argv.slice(2));
    const result = verifyReleaseTag({ tag: opts.tag, rootDir: opts.rootDir });

    if (opts.githubOutput) {
      const output = [
        `target=${result.target}`,
        `package_name=${result.packageName}`,
        `version=${result.version}`,
        `is_prerelease=${String(result.isPrerelease)}`,
        `dist_tag=${result.distTag}`,
        `is_latest_release=${String(result.isLatestRelease)}`,
        '',
      ].join('\n');
      fs.appendFileSync(opts.githubOutput, output, 'utf8');
    }

    if (opts.notesOut) {
      fs.mkdirSync(path.dirname(opts.notesOut), { recursive: true });
      fs.writeFileSync(opts.notesOut, `${result.releaseNotes}\n`, 'utf8');
    }

    process.stdout.write(`${JSON.stringify(result, null, 2)}\n`);
  } catch (err) {
    const message = err instanceof Error ? err.message : String(err);
    process.stderr.write(`verify-tag error: ${message}\n`);
    process.exitCode = 1;
  }
}
