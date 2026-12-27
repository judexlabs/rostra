import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';

import { parseReleaseTag, verifyReleaseTag } from './verify-tag.mjs';

const REPO_ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');

function makeFixture(version = '0.2.0', dateLabel = '2026-12-27') {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'rostra-verify-tag-'));
  const write = (rel, content) => {
    const full = path.join(dir, rel);
    fs.mkdirSync(path.dirname(full), { recursive: true });
    fs.writeFileSync(full, content);
  };

  write(
    'Cargo.toml',
    [
      '[workspace.package]',
      `version = "${version}"`,
      '',
      '[workspace.dependencies]',
      `rostra-ir = { version = "${version}", path = "crates/rostra-ir" }`,
      `rostra-geom = { version = "${version}", path = "crates/rostra-geom" }`,
      `rostra-gate = { version = "${version}", path = "crates/rostra-gate" }`,
      `rostra-render = { version = "${version}", path = "crates/rostra-render" }`,
      '',
    ].join('\n'),
  );
  write(
    'packages/rostra-sdk/package.json',
    JSON.stringify({
      name: '@judexlabs/rostra',
      version,
      exports: { '.': { types: './dist/index.d.ts', import: './dist/index.js' } },
      publishConfig: { access: 'public' },
    }),
  );
  for (const rel of [
    'plugins/rostra/.claude-plugin/plugin.json',
    'plugins/rostra/.codex-plugin/plugin.json',
    'plugins/rostra/.antigravity-plugin/plugin.json',
  ]) {
    write(rel, JSON.stringify({ name: 'rostra', version }));
  }
  write(
    '.claude-plugin/marketplace.json',
    JSON.stringify({
      name: 'rostra',
      version,
      plugins: [{ name: 'rostra', version, source: './plugins/rostra' }],
    }),
  );
  write(
    '.agents/plugins/marketplace.json',
    JSON.stringify({
      name: 'rostra',
      version,
      plugins: [
        { name: 'rostra', version, source: { source: 'local', path: './plugins/rostra' } },
      ],
    }),
  );
  write(
    'CHANGELOG.md',
    `# Changelog\n\n## [${version}] - ${dateLabel}\n\n- Added release pipeline.\n`,
  );
  return { dir, write };
}

test('parseReleaseTag handles CLI, SDK, and prerelease tags', () => {
  assert.deepEqual(parseReleaseTag('rostra@0.1.0'), {
    target: 'cli',
    packageName: 'rostra-cli',
    version: '0.1.0',
    isPrerelease: false,
    distTag: 'latest',
    isLatestRelease: true,
  });
  assert.deepEqual(parseReleaseTag('rostra@0.2.0-rc.1'), {
    target: 'cli',
    packageName: 'rostra-cli',
    version: '0.2.0-rc.1',
    isPrerelease: true,
    distTag: 'next',
    isLatestRelease: false,
  });
  assert.deepEqual(parseReleaseTag('@judexlabs/rostra@0.1.0'), {
    target: 'sdk',
    packageName: '@judexlabs/rostra',
    version: '0.1.0',
    isPrerelease: false,
    distTag: 'latest',
    isLatestRelease: false,
  });
  assert.deepEqual(parseReleaseTag('@judexlabs/rostra@0.2.0-beta.1'), {
    target: 'sdk',
    packageName: '@judexlabs/rostra',
    version: '0.2.0-beta.1',
    isPrerelease: true,
    distTag: 'next',
    isLatestRelease: false,
  });
  assert.throws(() => parseReleaseTag('v0.1.0'), /Unsupported release tag/);
  assert.throws(() => parseReleaseTag('rostra@not-semver'), /Invalid SemVer/);
});

test('verifyReleaseTag rejects Unreleased changelog sections and version mismatches', () => {
  const unreleased = makeFixture('0.2.0', 'Unreleased');
  try {
    assert.throws(
      () => verifyReleaseTag({ tag: 'rostra@0.2.0', rootDir: unreleased.dir }),
      /Unreleased/,
    );
    assert.throws(
      () => verifyReleaseTag({ tag: '@judexlabs/rostra@0.2.0', rootDir: unreleased.dir }),
      /Unreleased/,
    );
  } finally {
    fs.rmSync(unreleased.dir, { recursive: true, force: true });
  }

  const mismatch = makeFixture('0.2.0', '2026-12-27');
  try {
    mismatch.write(
      '.agents/plugins/marketplace.json',
      JSON.stringify({
        name: 'rostra',
        version: '0.1.9',
        plugins: [
          { name: 'rostra', version: '0.2.0', source: { source: 'local', path: './plugins/rostra' } },
        ],
      }),
    );
    assert.throws(
      () => verifyReleaseTag({ tag: 'rostra@0.2.0', rootDir: mismatch.dir }),
      /marketplace\.json/,
    );
    assert.throws(
      () => verifyReleaseTag({ tag: '@judexlabs/rostra@0.9.9', rootDir: mismatch.dir }),
      /Version mismatch/,
    );
  } finally {
    fs.rmSync(mismatch.dir, { recursive: true, force: true });
  }
});

test('verifyReleaseTag prefers SDK CHANGELOG.md when present', () => {
  const fx = makeFixture('0.2.0', '2026-12-27');
  try {
    fx.write(
      'packages/rostra-sdk/CHANGELOG.md',
      '## [0.2.0] - 2026-12-27\n\n- SDK-specific note.\n',
    );
    const sdkResult = verifyReleaseTag({ tag: '@judexlabs/rostra@0.2.0', rootDir: fx.dir });
    assert.match(sdkResult.releaseNotes, /SDK-specific note/);
    assert.equal(sdkResult.isLatestRelease, false);

    const cliResult = verifyReleaseTag({ tag: 'rostra@0.2.0', rootDir: fx.dir });
    assert.match(cliResult.releaseNotes, /Added release pipeline/);
    assert.equal(cliResult.isLatestRelease, true);
  } finally {
    fs.rmSync(fx.dir, { recursive: true, force: true });
  }
});

test('verifyReleaseTag passes on the real repository for rostra@0.1.0 and @judexlabs/rostra@0.1.0', () => {
  const cli = verifyReleaseTag({ tag: 'rostra@0.1.0', rootDir: REPO_ROOT });
  assert.equal(cli.target, 'cli');
  assert.equal(cli.isLatestRelease, true);
  assert.match(cli.releaseNotes, /## \[0\.1\.0\]/);

  const sdk = verifyReleaseTag({ tag: '@judexlabs/rostra@0.1.0', rootDir: REPO_ROOT });
  assert.equal(sdk.target, 'sdk');
  assert.equal(sdk.isLatestRelease, false);
  assert.match(sdk.releaseNotes, /## \[0\.1\.0\]/);
});
