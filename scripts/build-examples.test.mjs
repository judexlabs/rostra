import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { test } from 'node:test';
import {
  SHOWCASE_EXAMPLES,
  computeSourceSha256,
  sanitizeManifest,
  selectSampleFrames,
  verifyShowcaseOutput,
} from './build-examples.mjs';

test('selectSampleFrames returns exact count including frame 0, shot boundaries, and last frame', () => {
  const frames = selectSampleFrames(72, [0, 36], 8);
  assert.equal(frames.length, 8);
  assert.equal(frames[0], 0);
  assert.ok(frames.includes(36), `expected shot boundary 36 in ${frames.join(',')}`);
  assert.equal(frames[frames.length - 1], 71);
  for (let i = 1; i < frames.length; i += 1) {
    assert.ok(frames[i] > frames[i - 1], `frames must be strictly ascending: ${frames.join(',')}`);
  }

  const single = selectSampleFrames(48, [0], 8);
  assert.equal(single.length, 8);
  assert.equal(single[0], 0);
  assert.equal(single[7], 47);
});

test('sanitizeManifest rejects leaked host paths and non-canonical backend strings', () => {
  const fakeHomePath = ['/', 'Us', 'ers/', 'dev/driver'].join('');
  const dirty = {
    schemaVersion: '1.0',
    generatedBy: 'scripts/build-examples.mjs',
    totalAssetBytes: 123,
    examples: [
      {
        slug: 'demo',
        backend: `Metal (${fakeHomePath})`,
        media: {
          videoUrl: '/showcase/demo/beauty.mp4',
          posterUrl: '/showcase/demo/poster.webp',
        },
        sources: {
          sceneJson: '{}',
          sdkTs: '',
          cliCommands: {
            check: 'rostra check examples/demo/rostra.scene.json',
            render: 'rostra render examples/demo/rostra.scene.json',
          },
        },
      },
    ],
  };

  assert.throws(
    () => sanitizeManifest(dirty),
    /forbidden token|unsafe|backend/i,
    'sanitizeManifest must reject leaked host paths',
  );

  const clean = sanitizeManifest({
    ...dirty,
    examples: [
      {
        ...dirty.examples[0],
        backend: 'wgpu',
      },
    ],
  });
  assert.equal(clean.examples[0].backend, 'wgpu');
});

test('verifyShowcaseOutput catches source hash drift and missing media files', () => {
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'rostra-examples-verify-'));
  try {
    const slug = SHOWCASE_EXAMPLES[0].slug;
    const exDir = path.join(tmp, 'examples', slug);
    const pubDir = path.join(tmp, 'apps', 'site', 'public', 'showcase', slug);
    const dataDir = path.join(tmp, 'apps', 'site', 'src', 'data');
    fs.mkdirSync(exDir, { recursive: true });
    fs.mkdirSync(pubDir, { recursive: true });
    fs.mkdirSync(dataDir, { recursive: true });

    fs.writeFileSync(path.join(exDir, 'rostra.toml'), 'default_profile = "cinematic-16x9"\n');
    fs.writeFileSync(path.join(exDir, 'rostra.scene.json'), '{"schemaVersion":"1.0"}\n');
    fs.writeFileSync(
      path.join(exDir, 'scene.ts'),
      'process.stdout.write(\'{"schemaVersion":"1.0"}\\n\');\n',
    );
    fs.writeFileSync(path.join(pubDir, 'beauty.mp4'), Buffer.alloc(64));
    fs.writeFileSync(path.join(pubDir, 'poster.webp'), Buffer.alloc(32));

    const sha = computeSourceSha256(exDir);
    const manifest = {
      schemaVersion: '1.0',
      generatedBy: 'scripts/build-examples.mjs',
      totalAssetBytes: 96,
      examples: [
        {
          slug,
          category: SHOWCASE_EXAMPLES[0].category,
          profile: SHOWCASE_EXAMPLES[0].profile,
          aspectRatio: '16:9',
          resolution: [960, 540],
          fps: 24,
          totalFrames: 48,
          durationSec: 2,
          lookPreset: 'toon-clean',
          sourceSha256: sha,
          backend: 'wgpu',
          channels: ['beauty', 'mask'],
          media: {
            videoUrl: `/showcase/${slug}/beauty.mp4`,
            posterUrl: `/showcase/${slug}/poster.webp`,
          },
          keyframes: [],
          gateReport: {
            status: 'pass',
            profile: SHOWCASE_EXAMPLES[0].profile,
            errorCount: 0,
            warnCount: 0,
            rulesEvaluated: 18,
            skippedChecks: [],
          },
          sources: {
            sceneJson: '{"schemaVersion":"1.0"}\n',
            sdkTs: '',
            cliCommands: {
              check: `rostra check examples/${slug}/rostra.scene.json`,
              render: `rostra render examples/${slug}/rostra.scene.json`,
            },
          },
        },
      ],
    };
    const manifestPath = path.join(dataDir, 'showcase-manifest.json');
    fs.writeFileSync(manifestPath, JSON.stringify(manifest, null, 2));

    // Drift: modify rostra.toml
    fs.writeFileSync(path.join(exDir, 'rostra.toml'), 'default_profile = "product-showcase"\n');
    const driftErrors = verifyShowcaseOutput({
      repoRoot: tmp,
      examples: [SHOWCASE_EXAMPLES[0]],
    });
    assert.ok(
      driftErrors.some((msg) => /sourceSha256|drift/i.test(msg)),
      `expected hash drift error, got: ${driftErrors.join('; ')}`,
    );

    // Restore hash, delete poster.webp
    fs.writeFileSync(path.join(exDir, 'rostra.toml'), 'default_profile = "cinematic-16x9"\n');
    fs.rmSync(path.join(pubDir, 'poster.webp'));
    const missingErrors = verifyShowcaseOutput({
      repoRoot: tmp,
      examples: [SHOWCASE_EXAMPLES[0]],
    });
    assert.ok(
      missingErrors.some((msg) => /missing.*poster\.webp/i.test(msg)),
      `expected missing asset error, got: ${missingErrors.join('; ')}`,
    );
  } finally {
    fs.rmSync(tmp, { recursive: true, force: true });
  }
});
