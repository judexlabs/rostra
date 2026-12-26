import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';

import { verifyRepository } from './verify.mjs';

const REPO_ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');

function makeMinimalFixture() {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'rostra-verify-'));
  const write = (rel, content, mode) => {
    const full = path.join(dir, rel);
    fs.mkdirSync(path.dirname(full), { recursive: true });
    fs.writeFileSync(full, content);
    if (mode !== undefined) fs.chmodSync(full, mode);
  };

  write('Cargo.toml', '[workspace.package]\nversion = "0.1.0"\n');
  write('packages/rostra-sdk/package.json', JSON.stringify({ name: '@judexlabs/rostra', version: '0.1.0' }));
  for (const rel of [
    'plugins/rostra/.claude-plugin/plugin.json',
    'plugins/rostra/.codex-plugin/plugin.json',
    'plugins/rostra/.antigravity-plugin/plugin.json',
  ]) {
    write(rel, JSON.stringify({ name: 'rostra', version: '0.1.0' }));
  }
  for (const rel of ['plugins/rostra/.mcp.json', 'plugins/rostra/mcp_config.json']) {
    write(rel, JSON.stringify({ mcpServers: { rostra: { command: 'rostra', args: ['mcp'] } } }));
  }
  write('plugins/rostra/rules/AGENTS.md', '# Rostra\nUse rostra_check.\n');
  write('plugins/rostra/skills/rostra/SKILL.md', '---\nname: rostra\n---\n');
  write('plugins/rostra/skills/stage-craft/SKILL.md', '---\nname: stage-craft\n---\n');
  write('LICENSE', 'MIT License\n');
  write('LICENSE-DOCS', 'Attribution 4.0 International\n');
  write('NOTICE', 'Judex Labs\nMIT\nCC BY 4.0\nSIL OFL-1.1\n');
  write('crates/rostra-geom/assets/OFL-Inter.txt', 'SIL OPEN FONT LICENSE\n');
  write('crates/rostra-geom/assets/Inter-Regular.ttf', Buffer.from([0, 1, 0, 0]));
  write('scripts/install.sh', '#!/usr/bin/env sh\n', 0o755);
  write('specs/dist/catalog.json', JSON.stringify({ schemaVersion: 1, rules: [{ id: 'r1' }] }));

  return { dir, write };
}

test('verifyRepository passes on the real rostra checkout', () => {
  const result = verifyRepository(REPO_ROOT);
  assert.equal(result.ok, true, result.errors.join('\n'));
  assert.equal(result.summary.version, '0.1.0');
  assert.equal(result.summary.ruleCount, 18);
});

test('verifyRepository fails on version drift across plugin and SDK manifests', () => {
  const fx = makeMinimalFixture();
  try {
    fx.write(
      'packages/rostra-sdk/package.json',
      JSON.stringify({ name: '@judexlabs/rostra', version: '0.2.0' }),
    );
    fx.write(
      'plugins/rostra/.codex-plugin/plugin.json',
      JSON.stringify({ name: 'rostra', version: '0.1.1' }),
    );
    const result = verifyRepository(fx.dir, { checkSpecs: false });
    assert.equal(result.ok, false);
    assert.match(result.errors.join('\n'), /packages\/rostra-sdk\/package\.json/);
    assert.match(result.errors.join('\n'), /\.codex-plugin\/plugin\.json/);
  } finally {
    fs.rmSync(fx.dir, { recursive: true, force: true });
  }
});

test('verifyRepository fails on missing license, bad MCP config, and non-executable installer', () => {
  const fx = makeMinimalFixture();
  try {
    fs.unlinkSync(path.join(fx.dir, 'crates/rostra-geom/assets/OFL-Inter.txt'));
    fx.write(
      'plugins/rostra/.mcp.json',
      JSON.stringify({ mcpServers: { rostra: { command: 'node', args: ['bad'] } } }),
    );
    fs.chmodSync(path.join(fx.dir, 'scripts/install.sh'), 0o644);
    const result = verifyRepository(fx.dir, { checkSpecs: false });
    assert.equal(result.ok, false);
    const joined = result.errors.join('\n');
    assert.match(joined, /OFL-Inter\.txt/);
    assert.match(joined, /\.mcp\.json/);
    assert.match(joined, /not executable/);
  } finally {
    fs.rmSync(fx.dir, { recursive: true, force: true });
  }
});

test('verifyRepository flags local paths, private refs, sibling deps, and secrets', () => {
  const fx = makeMinimalFixture();
  try {
    const fakeUserPath = '/' + 'Users' + '/alice/project';
    const fakePrivateRef = 'inquest' + '-private';
    const fakeSiblingDep = 'file:' + '../other';
    const fakeToken = 'ghp_' + 'a'.repeat(24);
    fx.write('src/leak.txt', `${fakeUserPath}\n${fakePrivateRef}\n${fakeSiblingDep}\n${fakeToken}\n`);
    const result = verifyRepository(fx.dir, { checkSpecs: false });
    assert.equal(result.ok, false);
    const joined = result.errors.join('\n');
    assert.match(joined, /local absolute path/);
    assert.match(joined, /private repository or internal domain/);
    assert.match(joined, /sibling file dependency/);
    assert.match(joined, /potential secret or private key/);
  } finally {
    fs.rmSync(fx.dir, { recursive: true, force: true });
  }
});

test('verifyRepository catches unapproved leaks added to allowlisted test files', () => {
  const fx = makeMinimalFixture();
  try {
    const fakeLeak = '/' + 'Users' + '/alice/secret';
    fx.write(
      'crates/rostra-cli/tests/plugin_manifests.rs',
      `        "${'/' + 'Users/'}",\n        "${fakeLeak}",\n`,
    );
    fx.write(
      'crates/rostra-cli/tests/mcp_security_fixes.rs',
      `        minimal_gltf_with_buffer_uri("${'file:' + '///etc/passwd'}"),\n        let leaked = "${fakeLeak}";\n`,
    );
    const result = verifyRepository(fx.dir, { checkSpecs: false });
    assert.equal(result.ok, false);
    const joined = result.errors.join('\n');
    assert.doesNotMatch(joined, /plugin_manifests\.rs:1/);
    assert.doesNotMatch(joined, /mcp_security_fixes\.rs:1/);
    assert.match(joined, /plugin_manifests\.rs:2/);
    assert.match(joined, /mcp_security_fixes\.rs:2/);
  } finally {
    fs.rmSync(fx.dir, { recursive: true, force: true });
  }
});
