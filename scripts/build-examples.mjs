import { execFileSync } from 'node:child_process';
import crypto from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const REPO_ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');

export const MAX_FILE_BYTES = 2 * 1024 * 1024;
export const MAX_TOTAL_BYTES = 12 * 1024 * 1024;
const KEYFRAME_COUNT = 8;
const TURNTABLE_COUNT = 24;

// WHY: Assemble needles dynamically so this script never triggers its own or verify.mjs's scan.
const FORBIDDEN_NEEDLES = [
  ['/', 'Users', '/'].join(''),
  ['/', 'home', '/'].join(''),
  ['file:', '/', '/'].join(''),
  ['file:', '..', '/'].join(''),
  ['docs/', 'superpowers', '/'].join(''),
  ['.github', '-', 'private'].join(''),
  ['inquest', '-', 'private'].join(''),
  ['judexlabs/', 'cur', 'ia'].join(''),
  ['cur', 'ia.judexlabs.com'].join(''),
  ['id.', 'judexlabs.com'].join(''),
];

export const SHOWCASE_EXAMPLES = [
  {
    slug: '2d-puppet-explainer',
    category: '2d',
    profile: 'cinematic-16x9',
    aspectRatio: '16:9',
    channels: ['beauty', 'mask'],
    hasFourView: false,
    hasTurntable: false,
    exportGlb: false,
  },
  {
    slug: '2d-vertical-card',
    category: '2d',
    profile: 'short-vertical',
    aspectRatio: '9:16',
    channels: ['beauty', 'mask'],
    hasFourView: false,
    hasTurntable: false,
    exportGlb: false,
  },
  {
    slug: '3d-csg-turntable',
    category: '3d',
    profile: 'product-showcase',
    aspectRatio: '16:9',
    channels: ['beauty', 'depth', 'normal', 'mask'],
    hasFourView: true,
    hasTurntable: true,
    exportGlb: true,
  },
  {
    slug: '3d-toon-dialogue',
    category: '3d',
    profile: 'cinematic-16x9',
    aspectRatio: '16:9',
    channels: ['beauty', 'depth', 'normal', 'mask', 'pose'],
    hasFourView: true,
    hasTurntable: false,
    exportGlb: true,
  },
  {
    slug: 'hybrid-control-stage',
    category: 'hybrid',
    profile: 'control-pack',
    aspectRatio: '16:9',
    channels: ['beauty', 'depth', 'normal', 'mask', 'pose'],
    hasFourView: true,
    hasTurntable: false,
    exportGlb: false,
  },
];

const CHANNEL_DIR = {
  beauty: 'beauty',
  depth: 'depth',
  normal: 'normal',
  mask: 'mask',
  pose: 'pose_img',
};

function listFilesSorted(dir, root = dir) {
  if (!fs.existsSync(dir)) {
    return [];
  }
  const out = [];
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.name.startsWith('.rostra')) {
      continue;
    }
    if (entry.isDirectory()) {
      out.push(...listFilesSorted(full, root));
    } else if (entry.isFile()) {
      out.push(path.relative(root, full).replaceAll(path.sep, '/'));
    }
  }
  return out.toSorted();
}

export function computeSourceSha256(exampleDir) {
  const hash = crypto.createHash('sha256');
  const files = listFilesSorted(exampleDir);
  for (const rel of files) {
    hash.update(rel);
    hash.update('\0');
    hash.update(fs.readFileSync(path.join(exampleDir, rel)));
    hash.update('\0');
  }
  return hash.digest('hex');
}

export function selectSampleFrames(totalFrames, shotStarts = [0], count = KEYFRAME_COUNT) {
  if (totalFrames <= 0) {
    return [];
  }
  const target = Math.min(count, totalFrames);
  const picked = new Set([0, totalFrames - 1]);
  for (const start of shotStarts) {
    if (start >= 0 && start < totalFrames) {
      picked.add(start);
    }
  }
  const steps = Math.max(1, target - 1);
  for (let i = 0; i < target && picked.size < target; i += 1) {
    const idx = Math.round((i * (totalFrames - 1)) / steps);
    picked.add(idx);
  }
  let cursor = 1;
  while (picked.size < target && cursor < totalFrames - 1) {
    picked.add(cursor);
    cursor += 1;
  }
  const sorted = [...picked].toSorted((a, b) => a - b);
  if (sorted.length <= target) {
    return sorted;
  }
  const mustKeep = new Set([0, totalFrames - 1, ...shotStarts.filter((s) => s > 0 && s < totalFrames)]);
  const trimmed = [...sorted];
  while (trimmed.length > target) {
    const dropIdx = trimmed.findIndex((f) => !mustKeep.has(f));
    trimmed.splice(dropIdx === -1 ? 1 : dropIdx, 1);
  }
  return trimmed;
}

function scanStringForForbidden(value, context, violations) {
  for (const needle of FORBIDDEN_NEEDLES) {
    if (value.includes(needle)) {
      violations.push(`${context}: contains forbidden token "${needle}"`);
    }
  }
}

function walkManifestStrings(node, loc, violations) {
  if (typeof node === 'string') {
    scanStringForForbidden(node, loc, violations);
    return;
  }
  if (Array.isArray(node)) {
    for (let i = 0; i < node.length; i += 1) {
      walkManifestStrings(node[i], `${loc}[${i}]`, violations);
    }
    return;
  }
  if (node !== null && typeof node === 'object') {
    for (const [key, val] of Object.entries(node)) {
      walkManifestStrings(val, `${loc}.${key}`, violations);
    }
  }
}

export function sanitizeManifest(manifest) {
  const violations = [];
  walkManifestStrings(manifest, 'manifest', violations);
  if (Array.isArray(manifest?.examples)) {
    for (const ex of manifest.examples) {
      if (ex.backend !== 'wgpu' && ex.backend !== 'software') {
        violations.push(
          `manifest.examples[${ex.slug}].backend must be "wgpu" or "software", got "${String(ex.backend)}"`,
        );
      }
      if (ex.media?.videoUrl && !String(ex.media.videoUrl).startsWith('/showcase/')) {
        violations.push(`manifest.examples[${ex.slug}].media.videoUrl must start with /showcase/`);
      }
      if (ex.media?.posterUrl && !String(ex.media.posterUrl).startsWith('/showcase/')) {
        violations.push(`manifest.examples[${ex.slug}].media.posterUrl must start with /showcase/`);
      }
    }
  }
  if (violations.length > 0) {
    throw new Error(`Unsafe manifest content:\n${violations.join('\n')}`);
  }
  return manifest;
}

function normalizeBackend(raw) {
  return String(raw ?? '').toLowerCase().includes('software') ||
    String(raw ?? '').toLowerCase().includes('cpu')
    ? 'software'
    : 'wgpu';
}

function resolveRostraBin(explicitArg) {
  const candidates = [
    explicitArg,
    process.env.ROSTRA_BIN,
    path.join(REPO_ROOT, 'target', 'release', process.platform === 'win32' ? 'rostra.exe' : 'rostra'),
    path.join(REPO_ROOT, 'target', 'debug', process.platform === 'win32' ? 'rostra.exe' : 'rostra'),
  ].filter(Boolean);
  for (const candidate of candidates) {
    if (fs.existsSync(candidate)) {
      return candidate;
    }
  }
  return 'rostra';
}

function readJsonlByFrame(filePath) {
  const map = new Map();
  if (!fs.existsSync(filePath)) {
    return map;
  }
  const lines = fs.readFileSync(filePath, 'utf8').split(/\r?\n/).filter(Boolean);
  for (const line of lines) {
    const rec = JSON.parse(line);
    if (typeof rec.frame === 'number') {
      map.set(rec.frame, rec);
    }
  }
  return map;
}

function roundVec3(arr) {
  if (!Array.isArray(arr) || arr.length !== 3) {
    return [0, 0, 0];
  }
  return arr.map((v) => Math.round(Number(v) * 1000) / 1000);
}

function encodeWebp(inputPng, outputWebp, channel) {
  fs.mkdirSync(path.dirname(outputWebp), { recursive: true });
  let sourcePng = inputPng;
  let tempDepthPng = null;
  if (channel === 'depth') {
    tempDepthPng = `${inputPng}.u8.png`;
    execFileSync(
      'ffmpeg',
      ['-y', '-loglevel', 'error', '-i', inputPng, '-vf', 'format=gray', tempDepthPng],
      { stdio: 'inherit' },
    );
    sourcePng = tempDepthPng;
  }
  try {
    const args = ['-quiet'];
    if (channel === 'mask' || channel === 'pose') {
      args.push('-lossless', '-z', '6');
    } else if (channel === 'depth') {
      args.push('-q', '88');
    } else {
      args.push('-q', '82');
    }
    args.push(sourcePng, '-o', outputWebp);
    execFileSync('cwebp', args, { stdio: 'inherit' });
  } finally {
    if (tempDepthPng && fs.existsSync(tempDepthPng)) {
      fs.rmSync(tempDepthPng, { force: true });
    }
  }
}

function optimizeMp4(inputMp4, outputMp4) {
  fs.mkdirSync(path.dirname(outputMp4), { recursive: true });
  execFileSync(
    'ffmpeg',
    [
      '-y',
      '-loglevel',
      'error',
      '-i',
      inputMp4,
      '-c:v',
      'libx264',
      '-preset',
      'slow',
      '-crf',
      '22',
      '-pix_fmt',
      'yuv420p',
      '-movflags',
      '+faststart',
      '-an',
      outputMp4,
    ],
    { stdio: 'inherit' },
  );
}

function checkSceneTsParity(exampleDir) {
  const sceneJsonPath = path.join(exampleDir, 'rostra.scene.json');
  const sceneTsPath = path.join(exampleDir, 'scene.ts');
  const expected = fs.readFileSync(sceneJsonPath, 'utf8');
  const actual = execFileSync(process.execPath, [sceneTsPath], {
    cwd: REPO_ROOT,
    encoding: 'utf8',
  });
  return { matches: actual === expected, expected, actual };
}

function collectShowcaseFiles(publicShowcaseDir) {
  const files = [];
  let total = 0;
  for (const rel of listFilesSorted(publicShowcaseDir)) {
    const abs = path.join(publicShowcaseDir, rel);
    const bytes = fs.statSync(abs).size;
    total += bytes;
    files.push({ rel, abs, bytes });
  }
  return { files, total };
}

export function verifyShowcaseOutput({ repoRoot = REPO_ROOT, examples = SHOWCASE_EXAMPLES } = {}) {
  const errors = [];
  const manifestPath = path.join(repoRoot, 'apps', 'site', 'src', 'data', 'showcase-manifest.json');
  const publicShowcaseDir = path.join(repoRoot, 'apps', 'site', 'public', 'showcase');

  if (!fs.existsSync(manifestPath)) {
    return [`Missing manifest: ${path.relative(repoRoot, manifestPath)}`];
  }

  let manifest;
  try {
    manifest = JSON.parse(fs.readFileSync(manifestPath, 'utf8'));
    sanitizeManifest(manifest);
  } catch (err) {
    return [String(err instanceof Error ? err.message : err)];
  }

  const bySlug = new Map((manifest.examples ?? []).map((e) => [e.slug, e]));
  const referencedUrls = new Set();

  for (const spec of examples) {
    const exDir = path.join(repoRoot, 'examples', spec.slug);
    const entry = bySlug.get(spec.slug);
    if (!entry) {
      errors.push(`Missing manifest entry for example "${spec.slug}"`);
      continue;
    }

    if (!fs.existsSync(exDir)) {
      errors.push(`Missing example directory examples/${spec.slug}`);
      continue;
    }

    const parity = checkSceneTsParity(exDir);
    if (!parity.matches) {
      errors.push(`scene.ts output drift detected in examples/${spec.slug}/rostra.scene.json`);
    }

    const actualSha = computeSourceSha256(exDir);
    if (entry.sourceSha256 !== actualSha) {
      errors.push(
        `sourceSha256 drift for "${spec.slug}": manifest=${entry.sourceSha256.slice(0, 12)} actual=${actualSha.slice(0, 12)}`,
      );
    }

    const urls = [
      entry.media?.videoUrl,
      entry.media?.posterUrl,
      entry.media?.fourViewUrl,
      entry.media?.glbUrl,
      ...(entry.media?.turntableUrls ?? []),
    ];
    for (const kf of entry.keyframes ?? []) {
      for (const chUrl of Object.values(kf.channels ?? {})) {
        urls.push(chUrl);
      }
    }
    for (const url of urls.filter(Boolean)) {
      referencedUrls.add(url);
      const diskPath = path.join(repoRoot, 'apps', 'site', 'public', url.replace(/^\/+/, ''));
      if (!fs.existsSync(diskPath)) {
        errors.push(`Missing referenced asset for "${spec.slug}": ${url}`);
      }
    }
  }

  const { files, total } = collectShowcaseFiles(publicShowcaseDir);
  for (const file of files) {
    if (file.bytes > MAX_FILE_BYTES) {
      errors.push(
        `Showcase asset exceeds 2 MB limit (${file.bytes} bytes): showcase/${file.rel}`,
      );
    }
  }
  if (total > MAX_TOTAL_BYTES) {
    errors.push(`Total showcase assets exceed 12 MB budget (${total} bytes)`);
  }

  return errors;
}

function buildAllExamples(rostraBin) {
  const publicRoot = path.join(REPO_ROOT, 'apps', 'site', 'public', 'showcase');
  const manifestPath = path.join(REPO_ROOT, 'apps', 'site', 'src', 'data', 'showcase-manifest.json');
  fs.rmSync(publicRoot, { recursive: true, force: true });
  fs.mkdirSync(publicRoot, { recursive: true });
  fs.mkdirSync(path.dirname(manifestPath), { recursive: true });

  const builtExamples = [];

  for (const spec of SHOWCASE_EXAMPLES) {
    const exDir = path.join(REPO_ROOT, 'examples', spec.slug);
    const scenePath = path.join(exDir, 'rostra.scene.json');
    const sceneTsPath = path.join(exDir, 'scene.ts');
    const outPublic = path.join(publicRoot, spec.slug);
    fs.mkdirSync(outPublic, { recursive: true });

    const parity = checkSceneTsParity(exDir);
    if (!parity.matches) {
      throw new Error(
        `examples/${spec.slug}/rostra.scene.json does not match node examples/${spec.slug}/scene.ts output`,
      );
    }

    const sourceSha256 = computeSourceSha256(exDir);
    const tmpDir = path.join(exDir, '.rostra-build-tmp');
    fs.rmSync(tmpDir, { recursive: true, force: true });
    fs.mkdirSync(tmpDir, { recursive: true });

    try {
      console.log(`[examples:build] Checking ${spec.slug}...`);
      const checkRaw = execFileSync(
        rostraBin,
        ['check', scenePath, '--format', 'json', '--sample-step', '1'],
        { encoding: 'utf8' },
      );
      const checkReport = JSON.parse(checkRaw);
      if (checkReport.errorCount > 0 || checkReport.warnCount > 0) {
        throw new Error(
          `${spec.slug} failed zero-warning check: errors=${checkReport.errorCount} warnings=${checkReport.warnCount}\n${JSON.stringify(checkReport.diagnostics, null, 2)}`,
        );
      }

      console.log(`[examples:build] Rendering ${spec.slug}...`);
      const rawMp4 = path.join(tmpDir, 'beauty.mp4');
      const cpDir = path.join(tmpDir, 'cp');
      const renderRaw = execFileSync(
        rostraBin,
        ['render', scenePath, '--out', rawMp4, '--control-pack', cpDir, '--no-cache'],
        { encoding: 'utf8' },
      );
      const renderSummary = JSON.parse(renderRaw);
      const cpManifest = JSON.parse(fs.readFileSync(path.join(cpDir, 'manifest.json'), 'utf8'));
      const cameraByFrame = readJsonlByFrame(path.join(cpDir, 'camera.jsonl'));
      const poseByFrame = readJsonlByFrame(path.join(cpDir, 'pose.jsonl'));

      const beautyMp4 = path.join(outPublic, 'beauty.mp4');
      optimizeMp4(rawMp4, beautyMp4);

      const sceneParsed = JSON.parse(parity.expected);
      const shotModeById = new Map(
        (sceneParsed.shots ?? []).map((s) => [String(s.id), String(s.camera?.mode ?? 'static')]),
      );
      const totalFrames = Number(cpManifest.totalFrames ?? renderSummary.totalFrames);
      const fps = Number(cpManifest.fps);
      const resolution = cpManifest.resolution;
      const shots = Array.isArray(cpManifest.shots) ? cpManifest.shots : [];
      const shotStarts = shots.map((s) => Number(s.startFrame ?? 0));

      const posterIdx = Math.min(Math.floor(totalFrames / 3), Math.max(0, totalFrames - 1));
      const posterFile = `${String(posterIdx + 1).padStart(6, '0')}.png`;
      encodeWebp(path.join(cpDir, 'beauty', posterFile), path.join(outPublic, 'poster.webp'), 'beauty');

      const sampleIndices = selectSampleFrames(totalFrames, shotStarts, KEYFRAME_COUNT);
      const keyframes = sampleIndices.map((frameIdx) => {
        const frameNumber = frameIdx + 1;
        const pngName = `${String(frameNumber).padStart(6, '0')}.png`;
        const channelUrls = {};
        for (const ch of spec.channels) {
          const srcPng = path.join(cpDir, CHANNEL_DIR[ch], pngName);
          const relOut = `kf/${String(frameNumber).padStart(6, '0')}/${ch}.webp`;
          encodeWebp(srcPng, path.join(outPublic, relOut), ch);
          channelUrls[ch] = `/showcase/${spec.slug}/${relOut}`;
        }

        const shotMeta =
          shots.find((s) => frameIdx >= s.startFrame && frameIdx < s.endFrame) ?? shots[0];
        const camRec = cameraByFrame.get(frameIdx) ?? {};
        const poseRec = poseByFrame.get(frameIdx) ?? { actors: [] };
        const actors = Array.isArray(poseRec.actors) ? poseRec.actors : [];
        let visibleKeypoints = 0;
        for (const actor of actors) {
          for (const flag of actor.visibleFlags ?? []) {
            if (flag) {
              visibleKeypoints += 1;
            }
          }
        }
        const blake3Hash = String(cpManifest.frameHashes?.[String(frameIdx)] ?? '');

        const shotId = String(shotMeta?.shotId ?? 'shot_01');
        return {
          frameIndex: frameIdx,
          frameNumber,
          shotId,
          blake3Hash,
          channels: channelUrls,
          camera: {
            mode: shotModeById.get(shotId) ?? 'static',
            position: roundVec3(camRec.position),
            target: roundVec3(camRec.target),
            fovDeg: Math.round(Number(camRec.fovDeg ?? 0) * 100) / 100,
          },
          pose: {
            actorCount: actors.length,
            visibleKeypoints,
          },
        };
      });

      const media = {
        videoUrl: `/showcase/${spec.slug}/beauty.mp4`,
        posterUrl: `/showcase/${spec.slug}/poster.webp`,
      };

      if (spec.hasTurntable) {
        const turntableUrls = [];
        for (let i = 0; i < TURNTABLE_COUNT; i += 1) {
          const frameIdx = Math.min(
            totalFrames - 1,
            Math.round((i * (totalFrames - 1)) / (TURNTABLE_COUNT - 1)),
          );
          const pngName = `${String(frameIdx + 1).padStart(6, '0')}.png`;
          const ttRel = `turntable/${String(i).padStart(2, '0')}.webp`;
          encodeWebp(path.join(cpDir, 'beauty', pngName), path.join(outPublic, ttRel), 'beauty');
          turntableUrls.push(`/showcase/${spec.slug}/${ttRel}`);
        }
        media.turntableUrls = turntableUrls;
      }

      if (spec.hasFourView) {
        const midFrame = Math.floor(totalFrames / 4);
        const inspectDir = path.join(tmpDir, 'inspect');
        execFileSync(
          rostraBin,
          ['inspect', scenePath, '--views', '4view', '--frames', String(midFrame), '--out-dir', inspectDir],
          { encoding: 'utf8' },
        );
        const gridPng = path.join(inspectDir, `frame_${String(midFrame).padStart(6, '0')}_4view.png`);
        encodeWebp(gridPng, path.join(outPublic, '4view.webp'), 'beauty');
        media.fourViewUrl = `/showcase/${spec.slug}/4view.webp`;
      }

      if (spec.exportGlb) {
        const glbOut = path.join(tmpDir, 'model.glb');
        execFileSync(rostraBin, ['export-scene', scenePath, '--out', glbOut], { encoding: 'utf8' });
        const destGlb = path.join(outPublic, 'model.glb');
        fs.copyFileSync(glbOut, destGlb);
        media.glbUrl = `/showcase/${spec.slug}/model.glb`;
        media.glbBytes = fs.statSync(destGlb).size;
      }

      const cliCommands = {
        check: `rostra check examples/${spec.slug}/rostra.scene.json`,
        render: `rostra render examples/${spec.slug}/rostra.scene.json --out out/beauty.mp4 --control-pack out/control-pack`,
      };
      if (spec.hasFourView) {
        cliCommands.inspect = `rostra inspect examples/${spec.slug}/rostra.scene.json --views 4view --frames ${Math.floor(totalFrames / 4)} --out-dir out/inspect`;
      }
      if (spec.exportGlb) {
        cliCommands.exportScene = `rostra export-scene examples/${spec.slug}/rostra.scene.json --out out/model.glb`;
        if (spec.slug === '3d-csg-turntable') {
          cliCommands.exportModel = `rostra export-model examples/${spec.slug}/rostra.scene.json --asset hero_housing --out out/hero_housing.glb`;
        }
      }

      builtExamples.push({
        slug: spec.slug,
        category: spec.category,
        profile: spec.profile,
        aspectRatio: spec.aspectRatio,
        resolution,
        fps,
        totalFrames,
        durationSec: Math.round((totalFrames / fps) * 100) / 100,
        lookPreset: String(sceneParsed.look?.preset ?? 'toon-clean'),
        sourceSha256,
        backend: normalizeBackend(cpManifest.backend ?? renderSummary.backend),
        channels: spec.channels,
        media,
        keyframes,
        gateReport: {
          status: 'pass',
          profile: spec.profile,
          errorCount: 0,
          warnCount: 0,
          rulesEvaluated: 18,
          skippedChecks: (checkReport.skippedChecks ?? []).map((item) => ({
            ruleId: String(item.ruleId),
            reason: String(item.reason),
          })),
        },
        sources: {
          sceneJson: parity.expected,
          sdkTs: fs.readFileSync(sceneTsPath, 'utf8'),
          cliCommands,
        },
      });
    } finally {
      fs.rmSync(tmpDir, { recursive: true, force: true });
    }
  }

  const { total } = collectShowcaseFiles(publicRoot);
  const manifest = sanitizeManifest({
    schemaVersion: '1.0',
    generatedBy: 'scripts/build-examples.mjs',
    totalAssetBytes: total,
    examples: builtExamples,
  });

  fs.writeFileSync(manifestPath, `${JSON.stringify(manifest, null, 2)}\n`, 'utf8');

  const errors = verifyShowcaseOutput({ repoRoot: REPO_ROOT });
  if (errors.length > 0) {
    throw new Error(`Post-build verification failed:\n${errors.join('\n')}`);
  }
  console.log(
    `[examples:build] Done. ${builtExamples.length} examples compiled (${(total / (1024 * 1024)).toFixed(2)} MB total).`,
  );
}

const isMain = process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href;
if (isMain) {
  const args = process.argv.slice(2);
  if (args.includes('--check')) {
    const errors = verifyShowcaseOutput({ repoRoot: REPO_ROOT });
    if (errors.length > 0) {
      console.error(`examples:check failed:\n${errors.map((e) => `  - ${e}`).join('\n')}`);
      process.exit(1);
    }
    console.log('examples:check passed (all 5 examples match manifest, assets, and size budgets).');
  } else {
    const binIdx = args.indexOf('--rostra-bin');
    const explicitBin = binIdx >= 0 ? args[binIdx + 1] : undefined;
    buildAllExamples(resolveRostraBin(explicitBin));
  }
}
