import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { runInNewContext } from 'node:vm';
import { describe, expect, it } from 'vite-plus/test';
import { buildTransformHead } from '../.vitepress/lib/head.ts';
import { emitStaticEndpoints } from '../.vitepress/lib/llms.ts';
import { normalizeVitepressMarkdown } from '../.vitepress/lib/markdown-normalize.ts';
import { tokenizeCjkAndLatin } from '../.vitepress/lib/search-tokenize.ts';
import { buildSitemapXml } from '../.vitepress/lib/sitemap.ts';
import { ALL_DOC_SLUGS } from '../src/config/docs.ts';
import { ROSTRA_SITE_DATA } from '../src/data/site-data.ts';

const SITE_URL = 'https://rostra.judexlabs.com';
const OG_IMAGE_ALT = 'Rostra — Deterministic 2D/2.5D/3D Video Compiler & Continuity Gate';
const SITE_DIR = path.resolve(import.meta.dirname, '..');
const CUSTOM_CSS_PATH = path.resolve(SITE_DIR, '.vitepress/theme/custom.css');

type HeadEntry = readonly [string, Record<string, string>, string?];

function findMetaContent(
  head: readonly HeadEntry[],
  key: 'name' | 'property',
  value: string,
): string | undefined {
  const entry = head.find(([tag, attrs]) => tag === 'meta' && attrs[key] === value);
  return entry?.[1]?.['content'];
}

function findLinks(head: readonly HeadEntry[], rel: string): Array<Record<string, string>> {
  return head
    .filter(([tag, attrs]) => tag === 'link' && attrs['rel'] === rel)
    .map(([, attrs]) => attrs);
}

function findJsonLd(head: readonly HeadEntry[]): Array<Record<string, unknown>> {
  return head
    .filter(([tag, attrs]) => tag === 'script' && attrs['type'] === 'application/ld+json')
    .map(([, , content]) => JSON.parse(content ?? '{}') as Record<string, unknown>);
}

function stripFencedCodeBlocks(markdown: string): string {
  const out: string[] = [];
  let activeFence: { char: '`' | '~'; len: number } | null = null;

  for (const line of markdown.split('\n')) {
    if (activeFence === null) {
      const openMatch = line.match(/^[ \t]*(`{3,}|~{3,})(.*)$/);
      if (openMatch !== null) {
        const marker = openMatch[1] ?? '';
        const info = openMatch[2] ?? '';
        const char = marker[0] as '`' | '~';
        if (!(char === '`' && info.includes('`'))) {
          activeFence = { char, len: marker.length };
          continue;
        }
      }
      out.push(line);
      continue;
    }

    if (new RegExp(`^[ \\t]*${activeFence.char}{${activeFence.len},}[ \\t]*$`).test(line)) {
      activeFence = null;
    }
  }

  return out.join('\n');
}

function writeFixtureDoc(siteRoot: string, slug: string, body: string): void {
  const docsDir = path.join(siteRoot, 'docs');
  const relPath =
    slug === '' ? 'index.md' : slug === 'rules' ? path.join('rules', 'index.md') : `${slug}.md`;
  const target = path.join(docsDir, relPath);
  fs.mkdirSync(path.dirname(target), { recursive: true });
  fs.writeFileSync(
    target,
    `---\ntitle: "Doc ${slug || 'index'}"\ndescription: "Description for ${slug || 'index'}."\n---\n\n${body}\n`,
    'utf8',
  );
}

function extractCssBlock(css: string, selectorRe: RegExp): string {
  const match = selectorRe.exec(css);
  if (match === null || match.index === undefined) {
    return '';
  }
  const openBrace = css.indexOf('{', match.index);
  if (openBrace === -1) {
    return '';
  }
  let depth = 1;
  for (let index = openBrace + 1; index < css.length; index += 1) {
    const ch = css[index];
    if (ch === '{') depth += 1;
    else if (ch === '}') depth -= 1;
    if (depth === 0) {
      return css.slice(openBrace + 1, index);
    }
  }
  return '';
}

describe('tokenizeCjkAndLatin', () => {
  it('emits CJK unigrams and bigrams plus lowercased ASCII tokens', () => {
    const tokens = tokenizeCjkAndLatin('连续性门禁 RST-SEC-001 control');

    for (const expected of ['连续', '续性', '性门', '门禁', '连', 'rst', 'sec', '001', 'control']) {
      expect(tokens).toContain(expected);
    }
  });

  it('ignores punctuation and handles empty input', () => {
    expect(tokenizeCjkAndLatin('')).toEqual([]);
    expect(tokenizeCjkAndLatin('  — ，。（） ')).toEqual([]);
    expect(tokenizeCjkAndLatin('门')).toEqual(['门']);
  });

  it('remains self-contained after VitePress function serialization', () => {
    const input = '连续性门禁 RST-SEC-001 control';
    const deserialized = runInNewContext(`(${tokenizeCjkAndLatin.toString()})`) as (
      value: string,
    ) => string[];

    expect(deserialized(input)).toEqual(tokenizeCjkAndLatin(input));
  });
});

describe('buildTransformHead', () => {
  it('emits slashless canonical, hreflang alternates, og:image, and Organization JSON-LD for English docs page', () => {
    const head = buildTransformHead(
      {
        relativePath: 'docs/rules/geom-and-spatial.md',
        title: 'Geometry & Spatial Rules',
        description: 'Static geometry and spatial continuity checks.',
      },
      SITE_URL,
      OG_IMAGE_ALT,
    );

    expect(findMetaContent(head, 'name', 'robots')).toBeUndefined();
    expect(findMetaContent(head, 'property', 'og:locale')).toBe('en_US');
    expect(findMetaContent(head, 'property', 'og:url')).toBe(
      'https://rostra.judexlabs.com/docs/rules/geom-and-spatial',
    );
    expect(findMetaContent(head, 'property', 'og:image')).toBe(
      'https://rostra.judexlabs.com/og-image.png',
    );
    expect(findMetaContent(head, 'property', 'og:image:alt')).toBe(OG_IMAGE_ALT);

    expect(findLinks(head, 'canonical')).toEqual([
      { rel: 'canonical', href: 'https://rostra.judexlabs.com/docs/rules/geom-and-spatial' },
    ]);
    expect(findLinks(head, 'alternate')).toEqual([
      {
        rel: 'alternate',
        hreflang: 'en',
        href: 'https://rostra.judexlabs.com/docs/rules/geom-and-spatial',
      },
      {
        rel: 'alternate',
        hreflang: 'zh-Hans',
        href: 'https://rostra.judexlabs.com/zh-cn/docs/rules/geom-and-spatial',
      },
      {
        rel: 'alternate',
        hreflang: 'x-default',
        href: 'https://rostra.judexlabs.com/docs/rules/geom-and-spatial',
      },
    ]);

    const org = findJsonLd(head).find((entry) => entry['@type'] === 'Organization');
    expect(org).toMatchObject({
      '@context': 'https://schema.org',
      '@type': 'Organization',
      name: 'Judex Labs',
      url: 'https://judexlabs.com',
      logo: 'https://rostra.judexlabs.com/icon-512.png',
    });
  });

  it('emits slashless zh-cn canonical and hreflang alternates for zh-cn/index.md', () => {
    const head = buildTransformHead(
      {
        relativePath: 'zh-cn/index.md',
        title: 'Rostra',
        description: '确定性 2D/2.5D/3D 视频编译器与连续性门禁。',
      },
      SITE_URL,
      OG_IMAGE_ALT,
    );

    expect(findMetaContent(head, 'name', 'robots')).toBeUndefined();
    expect(findMetaContent(head, 'property', 'og:locale')).toBe('zh_CN');
    expect(findMetaContent(head, 'property', 'og:url')).toBe('https://rostra.judexlabs.com/zh-cn');
    expect(findLinks(head, 'canonical')).toEqual([
      { rel: 'canonical', href: 'https://rostra.judexlabs.com/zh-cn' },
    ]);
    expect(findLinks(head, 'alternate')).toEqual([
      { rel: 'alternate', hreflang: 'en', href: 'https://rostra.judexlabs.com/' },
      { rel: 'alternate', hreflang: 'zh-Hans', href: 'https://rostra.judexlabs.com/zh-cn' },
      { rel: 'alternate', hreflang: 'x-default', href: 'https://rostra.judexlabs.com/' },
    ]);
  });

  it('emits noindex with zero canonical or alternate links for 404.md', () => {
    const head = buildTransformHead(
      {
        relativePath: '404.md',
        title: '404 — Page Not Found',
        description: 'The requested page could not be found.',
      },
      SITE_URL,
      OG_IMAGE_ALT,
    );

    expect(findMetaContent(head, 'name', 'robots')).toBe('noindex');
    expect(findMetaContent(head, 'property', 'og:url')).toBeUndefined();
    expect(findLinks(head, 'canonical')).toEqual([]);
    expect(findLinks(head, 'alternate')).toEqual([]);
  });
});

describe('normalizeVitepressMarkdown', () => {
  it('lowers containers and Vue components across all 18 rules while preserving fenced code blocks', () => {
    const input = [
      '::: warning Strict boundary',
      'Body line inside warning.',
      ':::',
      '',
      '::: info',
      'Untitled info body.',
      ':::',
      '',
      '::: tip Quick tip',
      '- Item one',
      '- Item two',
      ':::',
      '',
      '::: danger Critical',
      'Do not bypass RST-SEC-001.',
      ':::',
      '',
      '::: code-group',
      '```sh [cargo]',
      'cargo install rostra-cli',
      '```',
      '```md [example]',
      '::: warning Inside fence',
      'Keep verbatim',
      ':::',
      '<ProductVersion product="rostra" artifact="cli" />',
      '```',
      ':::',
      '',
      'CLI <ProductVersion product="rostra" artifact="cli" /> and SDK <ProductVersion product="rostra" artifact="sdk" />.',
      'Counts: <UpstreamCount source="rostra" metric="rules" /> rules, <UpstreamCount source="rostra" metric="autofixRules" /> autofix, <UpstreamCount source="rostra" metric="geomRules" /> geom, <UpstreamCount source="rostra" metric="spatialRules" /> spatial, <UpstreamCount source="rostra" metric="frameRules" /> frame, <UpstreamCount source="rostra" metric="continuityRules" /> continuity, <UpstreamCount source="rostra" metric="mcpTools" /> MCP tools, <UpstreamCount source="rostra" metric="cliSubcommands" /> subcommands, <UpstreamCount source="rostra" metric="benchmarkTasks" /> benchmarks, <UpstreamCount source="rostra" metric="profiles" /> profiles.',
      '',
      '<DocsBadge text="ERROR" variant="danger" />',
      '',
      '<DocsCardGrid>',
      '  <DocsCard title="Scene IR" description="Declarative scene schema" href="/docs/scene-ir">',
      '    Details here.',
      '  </DocsCard>',
      '</DocsCardGrid>',
      '',
      '<DocsSteps>',
      '1. Run `rostra init`.',
      '2. Run `rostra check`.',
      '</DocsSteps>',
      '',
      '<DocsTabs :items=\'[{"value":"cli","label":"CLI"},{"value":"mcp","label":"MCP"}]\'>',
      '  <DocsTabItem value="cli">',
      '    Run `rostra check`.',
      '  </DocsTabItem>',
      '  <DocsTabItem value="mcp">',
      '    Call `rostra_check`.',
      '  </DocsTabItem>',
      '</DocsTabs>',
      '',
      '<RuleIndexTable source="rostra" locale="en" />',
    ].join('\n');

    const output = normalizeVitepressMarkdown(input);
    const outsideFences = stripFencedCodeBlocks(output);

    expect(output).toContain('> **Strict boundary:** Body line inside warning.');
    expect(output).toContain('> **Note:** Untitled info body.');
    expect(output).toContain('> **Quick tip:**\n> - Item one\n> - Item two');
    expect(output).toContain('> **Critical:** Do not bypass RST-SEC-001.');
    expect(output).toContain('::: warning Inside fence\nKeep verbatim\n:::');
    expect(output).toContain('<ProductVersion product="rostra" artifact="cli" />');

    expect(outsideFences).toContain(`CLI ${ROSTRA_SITE_DATA.cliVersion}`);
    expect(outsideFences).toContain(`SDK ${ROSTRA_SITE_DATA.sdkVersion}`);
    expect(outsideFences).toContain(`${ROSTRA_SITE_DATA.rules.length} rules`);
    expect(outsideFences).toContain(`${ROSTRA_SITE_DATA.mcpTools.length} MCP tools`);
    expect(outsideFences).toContain(`${ROSTRA_SITE_DATA.cliSubcommands.length} subcommands`);
    expect(outsideFences).toContain(`${ROSTRA_SITE_DATA.benchmarkTasks.length} benchmarks`);
    expect(outsideFences).toContain('`ERROR`');
    expect(outsideFences).toContain('### [Scene IR](/docs/scene-ir)');
    expect(outsideFences).toContain('### CLI');
    expect(outsideFences).toContain('### MCP');
    expect(ROSTRA_SITE_DATA.rules).toHaveLength(18);
    for (const rule of ROSTRA_SITE_DATA.rules) {
      expect(outsideFences).toContain(`\`${rule.id}\``);
    }

    expect(outsideFences).not.toMatch(/^:::/m);
    expect(outsideFences).not.toMatch(
      /<\/?(?:Docs[A-Za-z]+|ProductVersion|UpstreamCount|RuleIndexTable)\b/,
    );
  });

  it('expands zh-cn RuleIndexTable with localized headers and links', () => {
    const output = normalizeVitepressMarkdown('<RuleIndexTable source="rostra" locale="zh-cn" />');

    expect(output).toContain('| 规则 ID | 分类 | 层级 | 默认级别 | 自动修复 |');
    expect(output).toContain('(/zh-cn/docs/rules/geom-and-spatial#');
    expect(output).toContain('(/zh-cn/docs/rules/frame-and-continuity#');
  });

  it('covers all 18 rules and all 8 MCP tools in emitted llms-full.txt and emits 30 sitemap URLs', async () => {
    const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), 'rostra-vp-endpoints-'));
    try {
      const siteRoot = path.join(tmpDir, 'site');
      const distDir = path.join(tmpDir, 'dist');

      for (const slug of ALL_DOC_SLUGS) {
        if (slug === 'rules') {
          writeFixtureDoc(
            siteRoot,
            slug,
            '::: warning Heads up\nRule catalog.\n:::\n\n<RuleIndexTable source="rostra" locale="en" />',
          );
        } else if (slug === 'mcp-and-plugins') {
          writeFixtureDoc(
            siteRoot,
            slug,
            ROSTRA_SITE_DATA.mcpTools
              .map((tool) => `- \`${tool.name}\`: ${tool.description}`)
              .join('\n'),
          );
        } else {
          writeFixtureDoc(
            siteRoot,
            slug,
            'Rostra <ProductVersion product="rostra" artifact="cli" /> body.',
          );
        }
      }

      await emitStaticEndpoints(distDir, siteRoot);

      const llms = fs.readFileSync(path.join(distDir, 'llms.txt'), 'utf8');
      const llmsFull = fs.readFileSync(path.join(distDir, 'llms-full.txt'), 'utf8');
      const sitemap = fs.readFileSync(path.join(distDir, 'sitemap.xml'), 'utf8');

      expect(llms).toContain('https://rostra.judexlabs.com/llms-full.txt');
      expect(llms).toContain('https://rostra.judexlabs.com/showcase');
      expect(llmsFull).toContain('> **Heads up:** Rule catalog.');
      expect(llmsFull).toContain(ROSTRA_SITE_DATA.cliVersion);

      expect(ROSTRA_SITE_DATA.rules).toHaveLength(18);
      for (const rule of ROSTRA_SITE_DATA.rules) {
        expect(llmsFull).toContain(rule.id);
      }
      expect(ROSTRA_SITE_DATA.mcpTools).toHaveLength(8);
      for (const tool of ROSTRA_SITE_DATA.mcpTools) {
        expect(llmsFull).toContain(tool.name);
      }

      const outsideFences = stripFencedCodeBlocks(llmsFull);
      expect(outsideFences).not.toMatch(/^:::/m);
      expect(outsideFences).not.toMatch(
        /<\/?(?:Docs[A-Za-z]+|ProductVersion|UpstreamCount|RuleIndexTable)\b/,
      );

      const xml = buildSitemapXml();
      expect(xml).toBe(sitemap);
      const locs = [...xml.matchAll(/<loc>([^<]+)<\/loc>/g)].map((match) => match[1] ?? '');
      expect(locs).toHaveLength(30);
      expect(
        locs.filter((loc) => loc !== 'https://rostra.judexlabs.com/' && loc.endsWith('/')),
      ).toEqual([]);
    } finally {
      fs.rmSync(tmpDir, { recursive: true, force: true });
    }
  });
});

describe('custom.css utilities-only Tailwind v4 and neutral OKLCH theme', () => {
  it('imports only tailwindcss/theme.css and tailwindcss/utilities.css with zero Preflight', () => {
    const css = fs.readFileSync(CUSTOM_CSS_PATH, 'utf8');

    expect(css).toMatch(/@import\s+['"]tailwindcss\/theme\.css['"]\s+layer\(theme\);/);
    expect(css).toMatch(/@import\s+['"]tailwindcss\/utilities\.css['"]\s+layer\(utilities\);/);
    expect(css).toMatch(/@source\s+['"]\.\/components['"];/);
    expect(css).not.toMatch(/@import\s+['"]tailwindcss['"]/);
    expect(css).not.toContain('preflight.css');

    for (const token of [
      '--color-background:',
      '--color-foreground:',
      '--color-muted:',
      '--color-muted-foreground:',
      '--color-card:',
      '--color-card-foreground:',
      '--color-border:',
      '--color-popover:',
    ]) {
      expect(css).toContain(token);
    }
  });

  it('uses neutral OKLCH tokens, block-scoped important overrides, darkened light badges, and reduced motion', () => {
    const css = fs.readFileSync(CUSTOM_CSS_PATH, 'utf8');
    const rootBlock = extractCssBlock(css, /:root\s*\{/);
    const darkBlock = extractCssBlock(css, /\.dark\s*\{/);

    expect(css).toContain("@import '@fontsource-variable/inter';");
    expect(css).toContain("@import '@fontsource-variable/jetbrains-mono';");

    expect(rootBlock).toMatch(/--vp-c-brand-1:\s*oklch\(/);
    expect(darkBlock).toMatch(/--vp-c-brand-1:\s*oklch\(/);
    expect(rootBlock).toMatch(/--vp-c-important-1:\s*var\(--vp-c-text-1\)/);
    expect(darkBlock).toMatch(/--vp-c-important-1:\s*var\(--vp-c-text-1\)/);
    expect(rootBlock).toContain('--vp-custom-block-important-border:');
    expect(rootBlock).toContain('--vp-custom-block-important-bg:');
    expect(rootBlock).toContain('--judex-success: oklch(0.46');
    expect(rootBlock).toContain('--judex-warning: oklch(0.47');
    expect(rootBlock).toContain('--judex-danger: oklch(0.48');

    expect(css).not.toMatch(
      /#3451b2|#646cff|#3a5ccc|#5672cd|#a8b1ff|#5c73e7|#3e63dd|#6f42c1|#7e4cc9|#8e5cd9|#c8abfa|#a879e6/i,
    );
    expect(css).toContain('overflow-x: clip');
    expect(css).toContain('prefers-reduced-motion');
    expect(css).not.toMatch(/transition\s*:\s*all\b/i);
    expect(css).not.toMatch(/\btransition-all\b/);
  });

  it('mounts EcosystemSwitcher in #nav-bar-content-before with dialog ARIA and nextTick guard', () => {
    const layout = fs.readFileSync(path.resolve(SITE_DIR, '.vitepress/theme/Layout.vue'), 'utf8');
    const switcher = fs.readFileSync(
      path.resolve(SITE_DIR, '.vitepress/theme/components/EcosystemSwitcher.vue'),
      'utf8',
    );
    const css = fs.readFileSync(CUSTOM_CSS_PATH, 'utf8');

    expect(layout).toContain('#nav-bar-content-before');
    expect(layout).toContain('current-product-id="rostra"');
    expect(layout).not.toContain('#nav-bar-title-after');
    expect(switcher).toContain('aria-haspopup="dialog"');
    expect(switcher).toContain(':aria-controls=');
    expect(switcher).toContain('onDocumentFocusIn');
    expect(switcher).toMatch(/await nextTick\(\);\s*if \(!isOpen\.value\) return;/);
    expect(css).toMatch(/\.judex-switcher-panel\s*\{[\s\S]*max-height:/);
    expect(css).toMatch(/\.judex-switcher-panel\s*\{[\s\S]*overflow-y:\s*auto/);
  });

  it('wires ARIA IDs, keyboard focus transfer, and SSR slot collection in DocsTabs', () => {
    const tabs = fs.readFileSync(
      path.resolve(SITE_DIR, '.vitepress/theme/components/DocsTabs.vue'),
      'utf8',
    );
    const tabItem = fs.readFileSync(
      path.resolve(SITE_DIR, '.vitepress/theme/components/DocsTabItem.vue'),
      'utf8',
    );

    expect(tabs).toContain('useId()');
    expect(tabs).toContain(':aria-controls=');
    expect(tabs).toContain('?.focus()');
    expect(tabs).toContain('collectSlotTabOptions');
    expect(tabItem).toContain(':aria-labelledby=');
  });
});
