import fs from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vite-plus/test';
import { parseCargoWorkspaceVersion } from '../src/data/cargo-version.ts';
import { getShowcaseExample, SHOWCASE_MANIFEST } from '../src/data/showcase.ts';
import { ROSTRA_SITE_DATA } from '../src/data/site-data.ts';
import {
  resolveEcosystemHref,
  resolveOrgHomeHref,
  STATIC_ECOSYSTEM_CATALOG,
  validateEcosystemCatalog,
} from '../src/lib/ecosystem/catalog.ts';

const PUBLIC_DIR = path.resolve(import.meta.dirname, '..', 'public');

describe('parseCargoWorkspaceVersion', () => {
  it('parses [workspace.package].version with double or single quotes and ignores comments', () => {
    expect(
      parseCargoWorkspaceVersion('[workspace]\n[workspace.package]\nversion = "0.1.0" # rc\n'),
    ).toBe('0.1.0');
    expect(parseCargoWorkspaceVersion("[workspace.package]\nversion = '1.2.3'\n")).toBe('1.2.3');
  });

  it('throws when [workspace.package] or version is missing or empty', () => {
    expect(() => parseCargoWorkspaceVersion('[package]\nversion = "0.1.0"\n')).toThrow(
      /Missing \[workspace\.package\]/,
    );
    expect(() => parseCargoWorkspaceVersion('[workspace.package]\nedition = "2024"\n')).toThrow(
      /Missing version field/,
    );
    expect(() => parseCargoWorkspaceVersion('[workspace.package]\nversion = "  "\n')).toThrow(
      /Empty version/,
    );
  });
});

describe('ROSTRA_SITE_DATA', () => {
  it('loads same-repo versions, 18 rules, 12 benchmark tasks, 10 CLI subcommands, and 8 MCP tools', () => {
    expect(ROSTRA_SITE_DATA.cliVersion).toBe('0.1.0');
    expect(ROSTRA_SITE_DATA.sdkVersion).toBe('0.1.0');
    expect(ROSTRA_SITE_DATA.sdkPackageName).toBe('@judexlabs/rostra');
    expect(ROSTRA_SITE_DATA.rules).toHaveLength(18);
    expect(ROSTRA_SITE_DATA.rules.filter((rule) => rule.autofixable)).toHaveLength(4);
    expect(ROSTRA_SITE_DATA.rules.filter((rule) => rule.category === 'geom')).toHaveLength(4);
    expect(ROSTRA_SITE_DATA.rules.filter((rule) => rule.category === 'spatial')).toHaveLength(5);
    expect(ROSTRA_SITE_DATA.rules.filter((rule) => rule.category === 'frame')).toHaveLength(4);
    expect(ROSTRA_SITE_DATA.rules.filter((rule) => rule.category === 'continuity')).toHaveLength(5);
    expect(ROSTRA_SITE_DATA.benchmarkTasks).toHaveLength(12);
    expect(ROSTRA_SITE_DATA.cliSubcommands).toHaveLength(10);
    expect(ROSTRA_SITE_DATA.mcpTools).toHaveLength(8);
    expect(ROSTRA_SITE_DATA.profiles).toHaveLength(4);
    expect(ROSTRA_SITE_DATA.controlPackChannels).toHaveLength(5);
  });
});

describe('ecosystem catalog', () => {
  it('contains the canonical 7-product catalog with rostra live at rostra.judexlabs.com', () => {
    expect(STATIC_ECOSYSTEM_CATALOG.items.map((item) => item.id)).toEqual([
      'docket',
      'remand',
      'inquest',
      'rubric',
      'miter',
      'assize',
      'rostra',
    ]);

    const rostra = STATIC_ECOSYSTEM_CATALOG.items.find((item) => item.id === 'rostra');
    expect(rostra).toBeDefined();
    expect(rostra?.status).toBe('live');
    expect(rostra?.href).toBe('https://rostra.judexlabs.com');
    expect(rostra?.supportsLocalePrefix).toBe(true);
    expect(rostra?.docsHref).toBe('https://rostra.judexlabs.com/docs');
    expect(rostra && resolveEcosystemHref(rostra, 'en')).toBe('https://rostra.judexlabs.com');
    expect(rostra && resolveEcosystemHref(rostra, 'zh-cn')).toBe(
      'https://rostra.judexlabs.com/zh-cn',
    );
    expect(resolveOrgHomeHref(STATIC_ECOSYSTEM_CATALOG, 'en')).toBe('https://judexlabs.com');
    expect(resolveOrgHomeHref(STATIC_ECOSYSTEM_CATALOG, 'zh-cn')).toBe(
      'https://judexlabs.com/zh-cn',
    );
  });

  it('validates allowed HTTPS URLs and rejects untrusted hosts', () => {
    expect(validateEcosystemCatalog(STATIC_ECOSYSTEM_CATALOG)).not.toBeNull();
    const tampered = {
      ...STATIC_ECOSYSTEM_CATALOG,
      items: STATIC_ECOSYSTEM_CATALOG.items.map((item) =>
        item.id === 'rostra' ? { ...item, href: 'https://attacker.example/rostra' } : item,
      ),
    };
    expect(validateEcosystemCatalog(tampered)).toBeNull();
  });
});

describe('SHOWCASE_MANIFEST', () => {
  it('ships 5 verified examples across 2d, 3d, and hybrid with existing public assets', () => {
    expect(SHOWCASE_MANIFEST.examples).toHaveLength(5);
    expect(SHOWCASE_MANIFEST.totalAssetBytes).toBeGreaterThan(0);
    expect(SHOWCASE_MANIFEST.examples.filter((item) => item.category === '2d')).toHaveLength(2);
    expect(SHOWCASE_MANIFEST.examples.filter((item) => item.category === '3d')).toHaveLength(2);
    expect(SHOWCASE_MANIFEST.examples.filter((item) => item.category === 'hybrid')).toHaveLength(1);
    expect(getShowcaseExample('does-not-exist').slug).toBe(SHOWCASE_MANIFEST.examples[0]?.slug);
    expect(getShowcaseExample('3d-csg-turntable').media.glbUrl).toBe(
      '/showcase/3d-csg-turntable/model.glb',
    );

    for (const example of SHOWCASE_MANIFEST.examples) {
      const assetUrls = [
        example.media.videoUrl,
        example.media.posterUrl,
        ...(example.media.fourViewUrl ? [example.media.fourViewUrl] : []),
        ...(example.media.glbUrl ? [example.media.glbUrl] : []),
        ...(example.media.turntableUrls ?? []),
        ...example.keyframes.flatMap((kf) => Object.values(kf.channels)),
      ];

      for (const url of assetUrls) {
        if (typeof url !== 'string') continue;
        const target = path.join(PUBLIC_DIR, url.replace(/^\/+/, ''));
        expect(fs.existsSync(target), `missing showcase asset ${url}`).toBe(true);
      }
    }
  });
});
