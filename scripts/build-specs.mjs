import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const CATEGORIES = ['geom', 'spatial', 'frame', 'continuity'];
const VALID_CATEGORIES = new Set(CATEGORIES);
const VALID_LAYERS = new Set(['static', 'sim', 'camera', 'rendered', 'timeline']);
const VALID_PROFILES = new Set([
  'short-vertical',
  'cinematic-16x9',
  'product-showcase',
  'control-pack',
]);
const VALID_SEVERITIES = new Set(['error', 'warn']);
const VALID_PROFILE_SEVERITIES = new Set(['error', 'warn', 'off']);
const VALID_STATUSES = new Set(['active', 'draft', 'deprecated']);
const REQUIRED_HEADINGS = ['Summary', 'Why', 'Implement & Fix', 'Do NOT'];

function toLf(input) {
  return input.replace(/\r\n/g, '\n');
}

function unquote(value) {
  const trimmed = value.trim();
  if (
    (trimmed.startsWith('"') && trimmed.endsWith('"')) ||
    (trimmed.startsWith("'") && trimmed.endsWith("'"))
  ) {
    return trimmed.slice(1, -1);
  }
  return trimmed;
}

function parseInlineArray(raw) {
  const inner = raw.slice(1, -1).trim();
  return inner === '' ? [] : inner.split(',').map((item) => unquote(item));
}

function parseInlineMap(raw) {
  const inner = raw.slice(1, -1).trim();
  const map = {};
  if (inner === '') return map;
  for (const pair of inner.split(',')) {
    const colonIdx = pair.indexOf(':');
    if (colonIdx === -1) {
      throw new Error(`Invalid inline YAML map entry: ${pair}`);
    }
    map[unquote(pair.slice(0, colonIdx))] = unquote(pair.slice(colonIdx + 1));
  }
  return map;
}

function parseFrontmatter(block, filePath) {
  const result = {};
  let activeListKey = null;

  for (const rawLine of block.split('\n')) {
    const line = rawLine.trimEnd();
    if (line.trim() === '' || line.trimStart().startsWith('#')) {
      continue;
    }
    const listMatch = /^\s+-\s+(.*)$/.exec(line);
    if (listMatch) {
      if (!activeListKey) {
        throw new Error(`Unexpected list item in ${filePath}: ${line}`);
      }
      const existing = result[activeListKey];
      if (!Array.isArray(existing)) {
        throw new Error(`Invalid list continuation in ${filePath} for key ${activeListKey}`);
      }
      existing.push(unquote(listMatch[1] ?? ''));
      continue;
    }

    activeListKey = null;
    const kvMatch = /^([A-Za-z0-9_]+):\s*(.*)$/.exec(line);
    if (!kvMatch) {
      throw new Error(`Malformed frontmatter line in ${filePath}: ${line}`);
    }
    const key = kvMatch[1] ?? '';
    const rawVal = (kvMatch[2] ?? '').trim();

    if (rawVal === '') {
      result[key] = [];
      activeListKey = key;
    } else if (rawVal.startsWith('[') && rawVal.endsWith(']')) {
      result[key] = parseInlineArray(rawVal);
    } else if (rawVal.startsWith('{') && rawVal.endsWith('}')) {
      result[key] = parseInlineMap(rawVal);
    } else if (rawVal === 'true') {
      result[key] = true;
    } else if (rawVal === 'false') {
      result[key] = false;
    } else {
      result[key] = unquote(rawVal);
    }
  }
  return result;
}

function parseSections(body, filePath) {
  const sections = new Map();
  const headingOrder = [];
  let currentHeading = null;
  let buffer = [];

  for (const line of body.split('\n')) {
    const h2Match = /^##\s+(.+)$/.exec(line);
    if (h2Match) {
      if (currentHeading !== null) {
        sections.set(currentHeading, buffer.join('\n').trim());
      }
      currentHeading = (h2Match[1] ?? '').trim();
      headingOrder.push(currentHeading);
      buffer = [];
    } else if (currentHeading !== null) {
      buffer.push(line);
    } else if (line.trim() !== '') {
      throw new Error(`Unexpected text before first ## heading in ${filePath}`);
    }
  }
  if (currentHeading !== null) {
    sections.set(currentHeading, buffer.join('\n').trim());
  }

  for (let idx = 0; idx < REQUIRED_HEADINGS.length; idx += 1) {
    const expected = REQUIRED_HEADINGS[idx];
    if (headingOrder[idx] !== expected) {
      throw new Error(
        `Rule ${filePath} must define ordered H2 headings (${REQUIRED_HEADINGS.join(', ')}); got (${headingOrder.join(', ')})`,
      );
    }
    if (!sections.get(expected)) {
      throw new Error(`Rule ${filePath} has empty section "## ${expected}"`);
    }
  }
  for (const heading of headingOrder.slice(REQUIRED_HEADINGS.length)) {
    if (heading !== 'Examples') {
      throw new Error(`Unsupported extra H2 heading "## ${heading}" in ${filePath}`);
    }
  }
  return sections;
}

function listFilesRecursive(dirPath, prefix) {
  const files = [];
  const entries = fs
    .readdirSync(dirPath, { withFileTypes: true })
    .filter((entry) => !entry.name.startsWith('.'))
    .toSorted((a, b) => (a.name < b.name ? -1 : a.name > b.name ? 1 : 0));

  for (const entry of entries) {
    const fullPath = path.join(dirPath, entry.name);
    const relPath = `${prefix}/${entry.name}`;
    if (entry.isDirectory()) {
      files.push(...listFilesRecursive(fullPath, relPath));
    } else if (entry.isFile()) {
      files.push(relPath);
    }
  }
  return files;
}

function collectFixtures(repoRoot, category, slug, status) {
  const fixtureRoot = path.join(repoRoot, 'specs', 'fixtures', category, slug);
  if (!fs.existsSync(fixtureRoot)) {
    if (status === 'active') {
      throw new Error(
        `Active rule rostra/${category}/${slug} is missing fixture directory (pass and fail directories required)`,
      );
    }
    return { pass: [], fail: [] };
  }

  const dirs = fs
    .readdirSync(fixtureRoot, { withFileTypes: true })
    .filter((entry) => entry.isDirectory() && !entry.name.startsWith('.'))
    .map((entry) => entry.name)
    .toSorted();

  const passDirs = dirs.filter((name) => name.startsWith('pass'));
  const failDirs = dirs.filter((name) => name.startsWith('fail'));

  const collectGroup = (names, label) => {
    const files = [];
    for (const dirName of names) {
      const groupFiles = listFilesRecursive(
        path.join(fixtureRoot, dirName),
        `specs/fixtures/${category}/${slug}/${dirName}`,
      );
      if (groupFiles.length === 0 && status === 'active') {
        throw new Error(
          `Active rule rostra/${category}/${slug} has empty ${label} fixture directory "${dirName}"`,
        );
      }
      files.push(...groupFiles);
    }
    return files;
  };

  const pass = collectGroup(passDirs, 'pass');
  const fail = collectGroup(failDirs, 'fail');

  if (status === 'active') {
    if (passDirs.length === 0 || pass.length === 0) {
      throw new Error(`Active rule rostra/${category}/${slug} is missing a pass fixture directory`);
    }
    if (failDirs.length === 0 || fail.length === 0) {
      throw new Error(`Active rule rostra/${category}/${slug} is missing a fail fixture directory`);
    }
  }

  return { pass, fail };
}

function validateEnum(value, allowed, field, filePath) {
  if (typeof value !== 'string' || !allowed.has(value)) {
    throw new Error(`Invalid "${field}" in ${filePath}: ${String(value)}`);
  }
  return value;
}

function parseRuleFile(repoRoot, filePath, expectedCategory, slug) {
  const raw = toLf(fs.readFileSync(filePath, 'utf8'));
  const fmMatch = /^---\n([\s\S]*?)\n---\n([\s\S]*)$/.exec(raw);
  if (!fmMatch) {
    throw new Error(`Missing YAML frontmatter in ${filePath}`);
  }
  const fm = parseFrontmatter(fmMatch[1] ?? '', filePath);
  const sections = parseSections(fmMatch[2] ?? '', filePath);

  const expectedId = `rostra/${expectedCategory}/${slug}`;
  if (typeof fm.id !== 'string' || fm.id !== expectedId) {
    throw new Error(`Invalid "id" in ${filePath}: expected ${expectedId}`);
  }
  const category = validateEnum(fm.category, VALID_CATEGORIES, 'category', filePath);
  if (category !== expectedCategory) {
    throw new Error(`Category mismatch in ${filePath}: ${category} !== ${expectedCategory}`);
  }
  const layer = validateEnum(fm.layer, VALID_LAYERS, 'layer', filePath);
  const severity = validateEnum(fm.severity, VALID_SEVERITIES, 'severity', filePath);
  const status = validateEnum(fm.status, VALID_STATUSES, 'status', filePath);

  if (typeof fm.autofixable !== 'boolean') {
    throw new Error(`Invalid "autofixable" boolean in ${filePath}`);
  }
  if (!Array.isArray(fm.profiles) || fm.profiles.length === 0) {
    throw new Error(`Invalid non-empty "profiles" array in ${filePath}`);
  }
  const profiles = fm.profiles.map((p) => validateEnum(p, VALID_PROFILES, 'profiles', filePath));

  if (!Array.isArray(fm.standards)) {
    throw new Error(`Invalid "standards" array in ${filePath}`);
  }
  const standards = fm.standards.map((s) => String(s));

  let profileSeverities;
  if (fm.profileSeverities !== undefined) {
    if (
      typeof fm.profileSeverities !== 'object' ||
      fm.profileSeverities === null ||
      Array.isArray(fm.profileSeverities)
    ) {
      throw new Error(`Invalid "profileSeverities" map in ${filePath}`);
    }
    profileSeverities = {};
    for (const [k, v] of Object.entries(fm.profileSeverities).toSorted(([a], [b]) =>
      a < b ? -1 : a > b ? 1 : 0,
    )) {
      const pKey = validateEnum(k, VALID_PROFILES, 'profileSeverities key', filePath);
      const sVal = validateEnum(
        v,
        VALID_PROFILE_SEVERITIES,
        'profileSeverities value',
        filePath,
      );
      profileSeverities[pKey] = sVal;
    }
  }

  const fixtures = collectFixtures(repoRoot, category, slug, status);

  return {
    id: fm.id,
    slug,
    category,
    layer,
    profiles,
    severity,
    ...(profileSeverities ? { profileSeverities } : {}),
    autofixable: fm.autofixable,
    status,
    standards,
    summary: sections.get('Summary') ?? '',
    why: sections.get('Why') ?? '',
    implementAndFix: sections.get('Implement & Fix') ?? '',
    doNot: sections.get('Do NOT') ?? '',
    ...(sections.get('Examples') ? { examples: sections.get('Examples') } : {}),
    fixtures,
  };
}

function renderMarkdownTable(headers, rows) {
  const widths = headers.map((h, i) =>
    Math.max(h.length, 4, ...rows.map((r) => (r[i] ?? '').length)),
  );
  const pad = (val, idx) => val.padEnd(widths[idx] ?? val.length, ' ');
  const headerLine = `| ${headers.map((h, i) => pad(h, i)).join(' | ')} |`;
  const sepLine = `| ${widths.map((w) => `:${'-'.repeat(w - 1)}`).join(' | ')} |`;
  const bodyLines = rows.map((r) => `| ${r.map((c, i) => pad(c, i)).join(' | ')} |`);
  return [headerLine, sepLine, ...bodyLines].join('\n');
}

function formatSeverity(rule) {
  if (!rule.profileSeverities) {
    return rule.severity;
  }
  const overrides = Object.entries(rule.profileSeverities)
    .map(([profile, sev]) => `${profile}:${sev}`)
    .join(', ');
  return `${rule.severity} (${overrides})`;
}

function renderSkillMd(rules) {
  const tableRows = rules.map((rule) => [
    `\`${rule.id}\``,
    rule.layer,
    formatSeverity(rule),
    rule.autofixable ? 'yes' : 'no',
  ]);
  const table = renderMarkdownTable(['Rule ID', 'Layer', 'Severity', 'Autofix'], tableRows);

  return [
    '---',
    'name: stage-craft',
    'description: Author deterministic 2D/3D scenes, rigs, framing, and multi-shot timelines that pass Rostra geometry, spatial, framing, and continuity gates.',
    '---',
    '',
    '# Stage Craft Guide (Compiled from Rostra Specs)',
    '',
    '> Generated by `scripts/build-specs.mjs`. Do not edit manually.',
    '',
    '## Choose Your Project Profile First',
    '',
    'Set `project.profile` explicitly in `rostra.scene.json`:',
    '',
    '- **`short-vertical`**: `1080x1920`, `30fps`, safe margins `8%` top, `5%` left, `12%` right, `20%` bottom (all 18 rules active).',
    '- **`cinematic-16x9`**: `1920x1080`, `24fps`, `5%` action / `10%` title safe margins (all 18 rules active).',
    '- **`product-showcase`**: `1920x1080`, `30fps`, `5%` safe margins (`axis-180-rule` and `audio-lip-sync-bounds` default `off`).',
    '- **`control-pack`**: project-defined size, full geometric/spatial/identity gating (`readability-contrast` defaults `off`).',
    '',
    '## Authoring Discipline',
    '',
    '1. Use right-handed glTF/VRM coordinates (`+X` right, `+Y` up, `+Z` forward), meters for 3D, `deg` in `YXZ` order or unit quaternions, and explicit `pixelsPerUnit` (default `100.0`) for 2D/2.5D.',
    '2. Keep `bevel`/`chamfer` before CSG booleans so solids remain watertight with outward winding; validate bone, expression, and `puppet_2d` variant names against declared rigs.',
    '3. Stage support chains topologically (`on_ground`, `on_top_of`, `attach_to`), mark intentional overlaps with `exemptPairs` or `contactIntent: "sit"`, and keep camera paths `>= 0.08m` clear of non-background geometry.',
    '4. Lock each actor once in `cast` (`assetId`, `heightMeters`, `maskColorHex`), stay on one side of the 180-degree dialogue axis, shift angles by `>= 20°` or scale by `>= 15%` across cuts, and keep visemes inside shot frame bounds.',
    '5. Treat `rostra fix` conservatively: only the 4 mathematically deterministic rules (`valid-normals`, `grounded-contact`, `pose-joint-limits`, `audio-lip-sync-bounds`) are autofixable.',
    '',
    `## Rule Matrix (${String(rules.length)} Active Rules)`,
    '',
    table,
    '',
    '## Category References',
    '',
    '- [references/geom.md](references/geom.md) — Watertight manifolds, outward normals, rig/weight bindings, metric scale sanity',
    '- [references/spatial.md](references/spatial.md) — Interpenetration, grounded contact, camera clearance, joint limits, constraint residuals',
    '- [references/frame.md](references/frame.md) — Profile safe areas, subject visibility, WCAG readability contrast, shot scale bands',
    '- [references/continuity.md](references/continuity.md) — Actor identity lock, 180-degree axis, jump cuts, teleport velocity, audio/lip-sync bounds',
    '',
  ].join('\n');
}

function renderCategoryReference(category, rules) {
  const titleMap = {
    geom: 'Geometry & Rig Integrity Rules (Static)',
    spatial: 'Spatial & Physics Rules (Simulation)',
    frame: 'Framing, Visibility & Readability Rules',
    continuity: 'Cross-Shot Continuity & Audio Timing Rules',
  };
  const parts = [
    `# Rostra ${titleMap[category]}`,
    '',
    '> Generated by `scripts/build-specs.mjs`. Do not edit manually.',
    '',
  ];
  for (const rule of rules.filter((r) => r.category === category)) {
    const stdLine =
      rule.standards.length > 0 ? `- **Standards:** ${rule.standards.join(', ')}\n` : '';
    parts.push(
      `## \`${rule.id}\`\n`,
      `- **Layer:** \`${rule.layer}\` | **Profiles:** \`${rule.profiles.join(', ')}\` | **Severity:** \`${formatSeverity(rule)}\` | **Autofixable:** \`${String(rule.autofixable)}\``,
      `${stdLine}\n### Summary\n\n${rule.summary}\n`,
      `### Why\n\n${rule.why}\n`,
      `### Implement & Fix\n\n${rule.implementAndFix}\n`,
      `### Do NOT\n\n${rule.doNot}\n`,
    );
  }
  return parts.join('\n');
}

function loadAllRules(repoRoot) {
  const rulesRoot = path.join(repoRoot, 'specs', 'rules');
  if (!fs.existsSync(rulesRoot)) {
    throw new Error(`Missing rules directory: ${rulesRoot}`);
  }
  const rules = [];
  for (const category of CATEGORIES) {
    const catDir = path.join(rulesRoot, category);
    if (!fs.existsSync(catDir)) {
      continue;
    }
    const files = fs
      .readdirSync(catDir, { withFileTypes: true })
      .filter((entry) => entry.isFile() && entry.name.endsWith('.md'))
      .map((entry) => entry.name)
      .toSorted();

    for (const file of files) {
      const slug = file.slice(0, -3);
      rules.push(parseRuleFile(repoRoot, path.join(catDir, file), category, slug));
    }
  }
  return rules.toSorted((a, b) => (a.id < b.id ? -1 : a.id > b.id ? 1 : 0));
}

export async function compileSpecs(repoRoot, options = {}) {
  const rules = loadAllRules(repoRoot);
  const catalogJson = `${JSON.stringify({ schemaVersion: 1, ruleCount: rules.length, rules }, null, 2)}\n`;

  const outputs = [
    { relPath: 'specs/dist/catalog.json', content: catalogJson },
    { relPath: 'crates/rostra-gate/catalog/catalog.json', content: catalogJson },
    { relPath: 'plugins/rostra/skills/stage-craft/SKILL.md', content: renderSkillMd(rules) },
    ...CATEGORIES.map((cat) => ({
      relPath: `plugins/rostra/skills/stage-craft/references/${cat}.md`,
      content: renderCategoryReference(cat, rules),
    })),
  ];

  const driftFiles = [];
  for (const { relPath, content } of outputs) {
    const absPath = path.join(repoRoot, relPath);
    const existing = fs.existsSync(absPath) ? fs.readFileSync(absPath) : null;
    const expected = Buffer.from(content, 'utf8');
    if (!existing || !existing.equals(expected)) {
      driftFiles.push(relPath);
      if (!options.check) {
        fs.mkdirSync(path.dirname(absPath), { recursive: true });
        fs.writeFileSync(absPath, expected);
      }
    }
  }

  return { ruleCount: rules.length, driftFiles };
}

async function runCli() {
  const check = process.argv.includes('--check');
  const repoRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
  const result = await compileSpecs(repoRoot, { check });
  if (check && result.driftFiles.length > 0) {
    process.stderr.write(
      `Spec build drift detected in ${String(result.driftFiles.length)} file(s):\n${result.driftFiles.map((f) => `  - ${f}`).join('\n')}\nRun: node scripts/build-specs.mjs\n`,
    );
    process.exitCode = 1;
    return;
  }
  process.stdout.write(
    `Compiled ${String(result.ruleCount)} rules (${check ? 'check: 0 drift' : `updated ${String(result.driftFiles.length)} file(s)`}).\n`,
  );
}

const entryArg = process.argv[1];
if (entryArg && path.resolve(entryArg) === fileURLToPath(import.meta.url)) {
  runCli().catch((error) => {
    const message = error instanceof Error ? error.message : String(error);
    process.stderr.write(`${message}\n`);
    process.exitCode = 1;
  });
}
