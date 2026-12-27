import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { compileSpecs } from './build-specs.mjs';

test('compiles 18 rules deterministically with zero drift and <=250 line Craft SKILL.md', async () => {
  const repoRoot = path.resolve(import.meta.dirname, '..');
  const res = await compileSpecs(repoRoot, { check: true });
  assert.equal(res.ruleCount, 18);
  assert.deepEqual(res.driftFiles, []);
  const skill = fs.readFileSync(path.join(repoRoot, 'plugins/rostra/skills/stage-craft/SKILL.md'), 'utf8');
  assert.ok(skill.split('\n').length <= 250);
  assert.match(skill, /^---\nname: stage-craft\ndescription: /);
});

test('fails when an active rule misses its fail fixture directory', async () => {
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'rostra-spec-'));
  try {
    fs.mkdirSync(path.join(tmp, 'specs/rules/geom'), { recursive: true });
    fs.mkdirSync(path.join(tmp, 'specs/fixtures/geom/demo/pass'), { recursive: true });
    fs.writeFileSync(path.join(tmp, 'specs/rules/geom/demo.md'), '---\nid: rostra/geom/demo\ncategory: geom\nlayer: static\nprofiles: [short-vertical]\nseverity: error\nautofixable: false\nstatus: active\nstandards: []\n---\n\n## Summary\nS.\n\n## Why\nW.\n\n## Implement & Fix\nF.\n\n## Do NOT\nD.\n');
    fs.writeFileSync(path.join(tmp, 'specs/fixtures/geom/demo/pass/scene.json'), '{}');
    await assert.rejects(() => compileSpecs(tmp), /fail/);
  } finally {
    fs.rmSync(tmp, { recursive: true, force: true });
  }
});

test('fails when rule H2 headings are out of order', async () => {
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'rostra-spec-'));
  try {
    fs.mkdirSync(path.join(tmp, 'specs/rules/geom'), { recursive: true });
    fs.mkdirSync(path.join(tmp, 'specs/fixtures/geom/order/pass'), { recursive: true });
    fs.mkdirSync(path.join(tmp, 'specs/fixtures/geom/order/fail'), { recursive: true });
    fs.writeFileSync(
      path.join(tmp, 'specs/rules/geom/order.md'),
      '---\nid: rostra/geom/order\ncategory: geom\nlayer: static\nprofiles: [short-vertical]\nseverity: error\nautofixable: false\nstatus: active\nstandards: []\n---\n\n## Why\nW.\n\n## Summary\nS.\n\n## Implement & Fix\nF.\n\n## Do NOT\nD.\n',
    );
    fs.writeFileSync(path.join(tmp, 'specs/fixtures/geom/order/pass/scene.json'), '{}');
    fs.writeFileSync(path.join(tmp, 'specs/fixtures/geom/order/fail/scene.json'), '{}');
    await assert.rejects(() => compileSpecs(tmp), /ordered H2 headings/);
  } finally {
    fs.rmSync(tmp, { recursive: true, force: true });
  }
});

test('reports drift without writing when check is true', async () => {
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'rostra-spec-'));
  try {
    fs.mkdirSync(path.join(tmp, 'specs/rules/spatial'), { recursive: true });
    fs.mkdirSync(path.join(tmp, 'specs/fixtures/spatial/gap/pass'), { recursive: true });
    fs.mkdirSync(path.join(tmp, 'specs/fixtures/spatial/gap/fail'), { recursive: true });
    fs.writeFileSync(
      path.join(tmp, 'specs/rules/spatial/gap.md'),
      '---\nid: rostra/spatial/gap\ncategory: spatial\nlayer: sim\nprofiles: [short-vertical, product-showcase]\nseverity: warn\nprofileSeverities: { product-showcase: off }\nautofixable: true\nstatus: active\nstandards: []\n---\n\n## Summary\nS.\n\n## Why\nW.\n\n## Implement & Fix\nF.\n\n## Do NOT\nD.\n',
    );
    fs.writeFileSync(path.join(tmp, 'specs/fixtures/spatial/gap/pass/scene.json'), '{}');
    fs.writeFileSync(path.join(tmp, 'specs/fixtures/spatial/gap/fail/scene.json'), '{}');

    const checkBefore = await compileSpecs(tmp, { check: true });
    assert.equal(checkBefore.ruleCount, 1);
    assert.ok(checkBefore.driftFiles.includes('specs/dist/catalog.json'));
    assert.ok(checkBefore.driftFiles.includes('crates/rostra-gate/catalog/catalog.json'));
    assert.equal(fs.existsSync(path.join(tmp, 'specs/dist/catalog.json')), false);
    assert.equal(fs.existsSync(path.join(tmp, 'crates/rostra-gate/catalog/catalog.json')), false);

    await compileSpecs(tmp, { check: false });
    const distCatalog = fs.readFileSync(path.join(tmp, 'specs/dist/catalog.json'));
    const crateCatalog = fs.readFileSync(path.join(tmp, 'crates/rostra-gate/catalog/catalog.json'));
    assert.equal(crateCatalog.equals(distCatalog), true);
    const checkAfter = await compileSpecs(tmp, { check: true });
    assert.deepEqual(checkAfter.driftFiles, []);
  } finally {
    fs.rmSync(tmp, { recursive: true, force: true });
  }
});
