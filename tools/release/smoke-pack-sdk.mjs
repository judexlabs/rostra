import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const REQUIRED_ENTRIES = [
  'package/package.json',
  'package/dist/index.js',
  'package/dist/index.d.ts',
  'package/LICENSE',
  'package/NOTICE',
  'package/README.md',
];

const repoRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const tmpRoot = fs.mkdtempSync(path.join(os.tmpdir(), 'rostra-sdk-smoke-'));
const packDir = path.join(tmpRoot, 'pack');
const unpackDir = path.join(tmpRoot, 'unpack');

try {
  fs.mkdirSync(packDir, { recursive: true });
  fs.mkdirSync(unpackDir, { recursive: true });

  execFileSync('pnpm', ['--filter', '@judexlabs/rostra', 'pack', '--pack-destination', packDir], {
    cwd: repoRoot,
    stdio: 'inherit',
  });

  const tarballs = fs.readdirSync(packDir).filter((name) => name.endsWith('.tgz'));
  assert.equal(tarballs.length, 1, `expected 1 tarball, found ${tarballs.length}`);
  const tarball = path.join(packDir, tarballs[0]);

  const listing = execFileSync('tar', ['-tzf', tarball], { encoding: 'utf8' })
    .split(/\r?\n/)
    .filter(Boolean);
  const entrySet = new Set(listing);

  for (const required of REQUIRED_ENTRIES) {
    assert.ok(entrySet.has(required), `missing required tarball entry: ${required}`);
  }
  for (const entry of listing) {
    assert.ok(!entry.startsWith('package/src/'), `unexpected source file in tarball: ${entry}`);
    assert.ok(!entry.startsWith('package/tests/'), `unexpected test file in tarball: ${entry}`);
  }

  execFileSync('tar', ['-xzf', tarball, '-C', unpackDir], { stdio: 'inherit' });
  const entryModuleUrl = pathToFileURL(path.join(unpackDir, 'package/dist/index.js')).href;
  const sdk = await import(entryModuleUrl);

  const scene = sdk
    .createScene('smoke-pack-demo')
    .profile('cinematic-16x9')
    .asset(sdk.parametric3d('pedestal').box([0.5, 0.6, 0.5]).chamfer(0.02))
    .asset(sdk.puppet2d('badge').svgPath('assets/badge.svg').size(120, 180))
    .asset(sdk.stylizedHumanoid('host').height(1.65))
    .asset(sdk.vector2d('backdrop').svgPath('assets/bg.svg').size(1920, 1080))
    .shot(
      sdk
        .shot('shot_01')
        .durationFrames(12)
        .stage({ entityId: 'pedestal', assetId: 'pedestal', position: [0, 0.3, 0] }),
    );

  const parsed = JSON.parse(sdk.serializeScene(scene));
  assert.equal(parsed.schemaVersion, '1.0');
  assert.equal(parsed.assets.length, 4);
  assert.equal(parsed.shots.length, 1);

  console.log(`SMOKE_PACK_OK tarball=${tarballs[0]} entries=${listing.length}`);
} finally {
  fs.rmSync(tmpRoot, { recursive: true, force: true });
}
