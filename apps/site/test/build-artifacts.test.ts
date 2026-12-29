import fs from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vite-plus/test';
import { ALL_CANONICAL_ROUTES, EN_CANONICAL_ROUTES } from '../src/config/routes.ts';
import { ROSTRA_SITE_DATA } from '../src/data/site-data.ts';
import { getAlternateUrls, getCanonicalUrl } from '../src/i18n/urls.ts';

const SITE_ROOT = path.resolve(import.meta.dirname, '..');
const REPO_ROOT = path.resolve(SITE_ROOT, '..', '..');
const DIST_DIR = path.join(SITE_ROOT, 'dist');
const EXPECTED_PER_LOCALE = EN_CANONICAL_ROUTES.length;
const EXPECTED_CANONICAL = ALL_CANONICAL_ROUTES.length;
const EXPECTED_HTML = EXPECTED_CANONICAL + 1;

const DIRECTORY_INDEX_PATHS = new Set([
  '',
  'docs',
  'docs/rules',
  'zh-cn',
  'zh-cn/docs',
  'zh-cn/docs/rules',
]);

// WHY: Assemble needles dynamically so this test file never matches its own scan.
const LOCAL_HOME_NEEDLES: readonly string[] = [
  ['/', 'Users', '/'].join(''),
  ['/', 'home', '/'].join(''),
];

const FORBIDDEN_PUBLIC_TOKENS: readonly string[] = [
  ['file:', '..', '/'].join(''),
  ['file:', '/', '/'].join(''),
  ...LOCAL_HOME_NEEDLES,
  ['docs/', 'superpowers', '/'].join(''),
  ['inquest', '-', 'private'].join(''),
  ['judexlabs/', 'cur', 'ia'].join(''),
  ['cur', 'ia.judexlabs.com'].join(''),
  ['id.', 'judexlabs.com'].join(''),
  ['.github', '-', 'private'].join(''),
  ['@judexlabs/', 'inquest-', 'core'].join(''),
  ['@judexlabs/', 'inquest-', 'extension'].join(''),
  ['@judexlabs/', 'cur', 'ia-contract'].join(''),
];

const TEXT_EXTENSIONS = new Set([
  '',
  '.cjs',
  '.css',
  '.html',
  '.js',
  '.json',
  '.jsonc',
  '.md',
  '.mjs',
  '.mts',
  '.svg',
  '.ts',
  '.txt',
  '.vue',
  '.xml',
]);

const STATIC_EXTENSIONS = new Set(['.glb', '.mp4', '.png', '.svg', '.txt', '.webp', '.xml']);

function walkFiles(dir: string): string[] {
  if (!fs.existsSync(dir)) {
    return [];
  }

  const results: string[] = [];

  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const fullPath = path.join(dir, entry.name);

    if (entry.isDirectory()) {
      results.push(...walkFiles(fullPath));
    } else if (entry.isFile()) {
      results.push(fullPath);
    }
  }

  return results.toSorted();
}

function readDistFile(relativePath: string): string {
  return fs.readFileSync(path.join(DIST_DIR, relativePath), 'utf8');
}

function resolveHtmlTarget(pathname: string): string {
  const clean = pathname.replace(/^\/+|\/+$/g, '');

  if (clean === '404') {
    return path.join(DIST_DIR, '404.html');
  }

  if (DIRECTORY_INDEX_PATHS.has(clean)) {
    return clean === ''
      ? path.join(DIST_DIR, 'index.html')
      : path.join(DIST_DIR, clean, 'index.html');
  }

  return path.join(DIST_DIR, `${clean}.html`);
}

function getIdsFromFile(filePath: string, cache: Map<string, Set<string>>): Set<string> {
  let cached = cache.get(filePath);

  if (cached === undefined) {
    const content = fs.readFileSync(filePath, 'utf8');
    cached = new Set([...content.matchAll(/\bid="([^"]+)"/g)].map((match) => match[1] ?? ''));
    cache.set(filePath, cached);
  }

  return cached;
}

function parseSitemapUrlBlocks(xml: string) {
  return [...xml.matchAll(/<url>([\s\S]*?)<\/url>/g)].map((match) => {
    const block = match[1] ?? '';
    const loc = block.match(/<loc>([^<]+)<\/loc>/)?.[1]?.trim() ?? '';
    const alternates = new Map(
      [...block.matchAll(/<xhtml:link\b[^>]*hreflang="([^"]+)"[^>]*href="([^"]+)"[^>]*\/?>/g)].map(
        (alt) => [alt[1] ?? '', alt[2] ?? ''],
      ),
    );

    return { loc, alternates };
  });
}

function stripFencedCodeBlocks(markdown: string): string {
  const lines = markdown.replaceAll('\r\n', '\n').split('\n');
  const kept: string[] = [];
  let activeFence: { char: '`' | '~'; len: number } | null = null;

  for (const line of lines) {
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

      kept.push(line);
      continue;
    }

    if (new RegExp(`^[ \\t]*${activeFence.char}{${activeFence.len},}[ \\t]*$`).test(line)) {
      activeFence = null;
    }
  }

  return kept.join('\n');
}

describe('built VitePress artifacts, SEO head, sitemap, and headers', () => {
  it('emits exactly 31 HTML files (15 EN + 15 ZH-CN + flat 404.html), zero pagefind/, and required static endpoints', () => {
    expect(EXPECTED_PER_LOCALE).toBe(15);
    expect(EXPECTED_CANONICAL).toBe(30);
    expect(EXPECTED_HTML).toBe(31);
    expect(fs.existsSync(path.join(DIST_DIR, '404'))).toBe(false);
    expect(fs.existsSync(path.join(DIST_DIR, 'pagefind'))).toBe(false);

    const requiredFiles = [
      'index.html',
      'showcase.html',
      'zh-cn/index.html',
      'zh-cn/showcase.html',
      'docs/index.html',
      'docs/installation.html',
      'docs/rules/index.html',
      'docs/rules/geom-and-spatial.html',
      'docs/rules/frame-and-continuity.html',
      'zh-cn/docs/index.html',
      'zh-cn/docs/installation.html',
      'zh-cn/docs/rules/index.html',
      'zh-cn/docs/rules/geom-and-spatial.html',
      'zh-cn/docs/rules/frame-and-continuity.html',
      '404.html',
      'llms.txt',
      'llms-full.txt',
      'sitemap.xml',
      'robots.txt',
      '_headers',
    ];

    for (const rel of requiredFiles) {
      expect(fs.existsSync(path.join(DIST_DIR, rel)), `expected dist/${rel}`).toBe(true);
    }

    for (const route of ALL_CANONICAL_ROUTES) {
      const target = resolveHtmlTarget(route);
      expect(fs.existsSync(target), `expected ${path.relative(SITE_ROOT, target)}`).toBe(true);
    }

    const htmlFiles = walkFiles(DIST_DIR).filter((file) => file.endsWith('.html'));
    expect(htmlFiles).toHaveLength(EXPECTED_HTML);
  });

  it('emits transformHead canonical, zh-Hans hreflang, og:image, and Organization JSON-LD on canonical pages, and noindex on 404.html', () => {
    for (const route of ALL_CANONICAL_ROUTES) {
      const html = fs.readFileSync(resolveHtmlTarget(route), 'utf8');
      const expectedCanonical = getCanonicalUrl(route);
      const expectedAlts = getAlternateUrls(route);

      expect(html, `${route} canonical`).toContain(
        `<link rel="canonical" href="${expectedCanonical}">`,
      );
      expect(html, `${route} en hreflang`).toContain(
        `<link rel="alternate" hreflang="en" href="${expectedAlts.en}">`,
      );
      expect(html, `${route} zh-Hans hreflang`).toContain(
        `<link rel="alternate" hreflang="zh-Hans" href="${expectedAlts.zhHans}">`,
      );
      expect(html, `${route} x-default hreflang`).toContain(
        `<link rel="alternate" hreflang="x-default" href="${expectedAlts.xDefault}">`,
      );
      expect(html, `${route} og:image`).toContain(
        '<meta property="og:image" content="https://rostra.judexlabs.com/og-image.png">',
      );
      expect(html, `${route} Organization JSON-LD`).toContain('"@type":"Organization"');
      expect(html, `${route} should not be noindex`).not.toContain('content="noindex"');
    }

    const notFoundHtml = readDistFile('404.html');
    expect(notFoundHtml).toContain('<meta name="robots" content="noindex">');
    expect(notFoundHtml).not.toContain('rel="canonical"');
    expect(notFoundHtml).not.toContain('rel="alternate"');
  });

  it('emits org security headers in _headers and rostra sitemap URL in robots.txt', () => {
    const headers = readDistFile('_headers');

    expect(headers).toContain('X-Content-Type-Options: nosniff');
    expect(headers).toContain('Referrer-Policy: strict-origin-when-cross-origin');
    expect(headers).toContain('X-Frame-Options: DENY');

    const robots = readDistFile('robots.txt');

    expect(robots).toContain('Sitemap: https://rostra.judexlabs.com/sitemap.xml');
    expect(robots).not.toContain('sitemap-index.xml');
  });

  it('emits 30 slashless rostra.judexlabs.com sitemap.xml entries with hreflang alternates and zero /404', () => {
    const xml = readDistFile('sitemap.xml');

    expect(xml).toContain('xmlns:xhtml="http://www.w3.org/1999/xhtml"');
    const entries = parseSitemapUrlBlocks(xml);

    expect(entries).toHaveLength(EXPECTED_CANONICAL);
    const byLoc = new Map(entries.map((entry) => [entry.loc, entry.alternates]));

    for (const entry of entries) {
      expect(entry.loc).toMatch(/^https:\/\/rostra\.judexlabs\.com(\/|$)/);
      expect(entry.loc).not.toContain('/404');
    }

    const trailingSlashLocs = entries
      .map((entry) => entry.loc)
      .filter((loc) => loc !== 'https://rostra.judexlabs.com/' && loc.endsWith('/'));

    expect(trailingSlashLocs).toEqual([]);

    for (const route of ALL_CANONICAL_ROUTES) {
      const loc = getCanonicalUrl(route);
      const expected = getAlternateUrls(route);
      const actual = byLoc.get(loc);

      expect(actual, `missing sitemap entry ${loc}`).toBeDefined();
      expect(actual?.get('en'), `${loc} en alternate`).toBe(expected.en);
      expect(actual?.get('zh-Hans'), `${loc} zh-Hans alternate`).toBe(expected.zhHans);
      expect(actual?.get('x-default'), `${loc} x-default alternate`).toBe(expected.xDefault);
    }
  });

  it('renders bilingual VitePress home pages with escaped hero/feature HTML, install code-group, Control Pack, and exit codes', () => {
    const enHome = readDistFile('index.html');
    const zhHome = readDistFile('zh-cn/index.html');

    expect(enHome).toContain('Deterministic staging &amp; rendering for coding agents.');
    expect(enHome).toContain('Scene IR v1 &amp; Kinematics');
    expect(enHome).toContain('Headless wgpu / Vello &amp; Cache');
    expect(enHome).toContain('Control Packs &amp; Sandboxed MCP');
    expect(enHome).toContain('RST-SEC-001');
    expect(enHome).toContain('RST-ENV-003');
    expect(enHome).toContain('ControlPackWriter');
    expect(enHome).toContain('judex-switcher-trigger');
    expect(enHome).toContain('aria-label="Rostra — Products"');

    expect(zhHome).toContain('面向编码 Agent 的确定性制片与渲染内核。');
    expect(zhHome).toContain('RST-SEC-001');
    expect(zhHome).toContain('ControlPackWriter');

    for (const [label, html] of [
      ['index.html', enHome],
      ['zh-cn/index.html', zhHome],
    ] as const) {
      const vpDocMatch = /class="[^"]*\bvp-doc\b[^"]*"/.exec(html);
      const vpDocStart = vpDocMatch?.index ?? -1;
      const heroAndFeatures = html.slice(html.indexOf('VPHomeHero'), vpDocStart);
      expect(vpDocStart, `${label} missing vp-doc region`).toBeGreaterThan(0);
      expect(heroAndFeatures.length, `${label} missing hero/features region`).toBeGreaterThan(0);

      for (const bdiMatch of heroAndFeatures.matchAll(/<bdi\b[^>]*>([\s\S]*?)<\/bdi>/g)) {
        const inner = bdiMatch[1] ?? '';
        expect(inner, `${label} unescaped HTML tag inside <bdi>`).not.toMatch(/<[a-zA-Z/]/);
        expect(inner, `${label} bare ampersand inside <bdi>`).not.toMatch(
          /&(?!(?:amp|lt|gt|quot|#\d+|#x[0-9a-f]+);)/i,
        );
      }

      for (const textMatch of heroAndFeatures.matchAll(
        /<span\b[^>]*class="text"[^>]*>([\s\S]*?)<\/span>/g,
      )) {
        const inner = textMatch[1] ?? '';
        expect(inner, `${label} unescaped HTML tag inside hero text`).not.toMatch(/<[a-zA-Z/]/);
        expect(inner, `${label} bare ampersand inside hero text`).not.toMatch(
          /&(?!(?:amp|lt|gt|quot|#\d+|#x[0-9a-f]+);)/i,
        );
      }

      const vpDoc = html.slice(vpDocStart);
      expect(vpDoc, `${label} -amp- heading id`).not.toMatch(
        /<h[1-6]\b[^>]*\bid="[^"]*-amp-[^"]*"/i,
      );
      expect(vpDoc, `${label} double-escaped aria-label`).not.toMatch(
        /\baria-label="[^"]*&amp;amp;[^"]*"/i,
      );
    }

    expect(enHome).toContain('id="exit-environment-codes"');
    expect(enHome).toContain('id="documentation-showcase"');
  });

  it('renders bilingual /showcase and /zh-cn/showcase SSR HTML with selector, stage, channels, and telemetry', () => {
    const enShowcase = readDistFile('showcase.html');
    const zhShowcase = readDistFile('zh-cn/showcase.html');

    expect(enShowcase).toContain('Interactive Showcase');
    expect(enShowcase).toContain('All (5)');
    expect(enShowcase).toContain('Control Pack');
    expect(enShowcase).toContain('Frame Telemetry');
    expect(enShowcase).toContain('2D Vector Puppet Explainer');
    expect(enShowcase).toContain('2.5D Hybrid Control Stage');
    expect(enShowcase).toContain('data-testid="telemetry-blake3"');
    expect(enShowcase).toContain('/showcase/2d-puppet-explainer/beauty.mp4');

    expect(zhShowcase).toContain('交互成品展示');
    expect(zhShowcase).toContain('全部 (5)');
    expect(zhShowcase).toContain('当帧遥测');
    expect(zhShowcase).toContain('2D 矢量关节木偶讲解');
    expect(zhShowcase).toContain('2.5D Hybrid 混合舞台');
    expect(zhShowcase).toContain('data-testid="telemetry-blake3"');
  });

  it('sets active sidebar aria-current="page" and exact prev/next pager links on all 4 directory-index pages', () => {
    const cases: ReadonlyArray<{
      route: string;
      activeHref: string;
      prevHref: string | undefined;
      nextHref: string | undefined;
    }> = [
      {
        route: '/docs',
        activeHref: '/docs/',
        prevHref: undefined,
        nextHref: '/docs/installation',
      },
      {
        route: '/docs/rules',
        activeHref: '/docs/rules/',
        prevHref: '/docs/rendering-and-control-packs',
        nextHref: '/docs/rules/geom-and-spatial',
      },
      {
        route: '/zh-cn/docs',
        activeHref: '/zh-cn/docs/',
        prevHref: undefined,
        nextHref: '/zh-cn/docs/installation',
      },
      {
        route: '/zh-cn/docs/rules',
        activeHref: '/zh-cn/docs/rules/',
        prevHref: '/zh-cn/docs/rendering-and-control-packs',
        nextHref: '/zh-cn/docs/rules/geom-and-spatial',
      },
    ];

    for (const item of cases) {
      const html = fs.readFileSync(resolveHtmlTarget(item.route), 'utf8');
      expect(html, `${item.route} active sidebar link`).toContain(
        `href="${item.activeHref}" aria-current="page"`,
      );

      const pagerSection = html.match(/<nav class="prev-next"[\s\S]*?<\/nav>/)?.[0] ?? '';
      expect(pagerSection, `${item.route} missing prev-next nav`).not.toBe('');

      const prevHref = pagerSection.match(
        /class="[^"]*pager-link prev[^"]*"[^>]*href="([^"]+)"/,
      )?.[1];
      const nextHref = pagerSection.match(
        /class="[^"]*pager-link next[^"]*"[^>]*href="([^"]+)"/,
      )?.[1];
      expect(prevHref, `${item.route} prev pager`).toBe(item.prevHref);
      expect(nextHref, `${item.route} next pager`).toBe(item.nextHref);
    }
  });
});

describe('llms.txt and llms-full.txt corpora', () => {
  it('expands all Vue components and containers, covering all 18 rule IDs and 8 MCP tools with zero leaks', () => {
    const llmsIndex = readDistFile('llms.txt');
    const llmsFull = readDistFile('llms-full.txt');
    const combined = `${llmsIndex}\n${llmsFull}`;

    expect(llmsIndex).toContain('# Rostra');
    expect(llmsIndex).toContain(ROSTRA_SITE_DATA.cliVersion);
    expect(llmsIndex).toContain(ROSTRA_SITE_DATA.sdkVersion);
    expect(llmsIndex).toContain('https://rostra.judexlabs.com/llms-full.txt');
    expect(llmsIndex).toContain('https://rostra.judexlabs.com/');
    expect(llmsIndex).toContain('https://rostra.judexlabs.com/showcase');
    expect(llmsIndex).toContain('https://rostra.judexlabs.com/docs');
    expect(llmsIndex).toContain('https://judexlabs.com/privacy');
    expect(llmsIndex).toContain('https://judexlabs.com/');
    expect(llmsIndex).toContain('https://remand.judexlabs.com');
    expect(llmsIndex).toContain('https://inquest.judexlabs.com');
    expect(llmsIndex).toContain('https://docket.judexlabs.com');
    expect(llmsIndex).toContain('https://github.com/judexlabs/rostra');

    const leakedTagPattern =
      /<\/?(?:Docs[A-Za-z]+|Aside|ProductVersion|UpstreamCount|RuleIndexTable|ShowcasePage|Tabs|TabItem|Card|CardGrid|Steps|Badge)\b/;

    for (const [label, content] of [
      ['llms.txt', llmsIndex],
      ['llms-full.txt', llmsFull],
    ] as const) {
      const outsideFences = stripFencedCodeBlocks(content);

      expect(outsideFences, `${label} leaked Vue/MDX tag`).not.toMatch(leakedTagPattern);
      expect(outsideFences, `${label} leaked raw container fence`).not.toMatch(/^:::/m);
    }

    expect(ROSTRA_SITE_DATA.rules).toHaveLength(18);
    for (const rule of ROSTRA_SITE_DATA.rules) {
      expect(llmsFull, `llms-full.txt missing rule ${rule.id}`).toContain(rule.id);
    }

    expect(ROSTRA_SITE_DATA.mcpTools).toHaveLength(8);
    for (const tool of ROSTRA_SITE_DATA.mcpTools) {
      expect(llmsFull, `llms-full.txt missing MCP tool ${tool.name}`).toContain(tool.name);
    }

    expect(combined).toContain('https://rostra.judexlabs.com/docs/rules/');
  });
});

describe('dual licensing, link scoping, hygiene, and internal link integrity', () => {
  it('ships CC BY 4.0 in root LICENSE-DOCS and reserves trademarks in NOTICE', () => {
    const licenseDocs = fs.readFileSync(path.join(REPO_ROOT, 'LICENSE-DOCS'), 'utf8');
    const notice = fs.readFileSync(path.join(REPO_ROOT, 'NOTICE'), 'utf8');

    expect(licenseDocs).toContain('Attribution 4.0 International');
    expect(notice).toMatch(/trademarks?.*All rights in these\s+marks\s+are reserved/is);
    expect(notice).toContain('MIT');
    expect(notice).toContain('CC BY 4.0');
    expect(notice).toContain('OFL-1.1');
  });

  it('has zero /docs/rostra hrefs, zero OS-native <select>, zero api/versions, and zero forbidden/local tokens', () => {
    const sourceFiles = [
      ...['.vitepress', 'src', 'public'].flatMap((dir) => walkFiles(path.join(SITE_ROOT, dir))),
      ...['package.json', 'tsconfig.json', 'vite.config.ts', 'wrangler.jsonc'].map((name) =>
        path.join(SITE_ROOT, name),
      ),
    ].filter((file) => {
      const normalized = file.replaceAll(path.sep, '/');
      if (normalized.includes('/.vitepress/cache/') || normalized.includes('/.vitepress/dist/')) {
        return false;
      }
      const ext = path.extname(file);
      return TEXT_EXTENSIONS.has(ext) && (ext !== '' || path.basename(file) === '_headers');
    });

    const distFiles = walkFiles(DIST_DIR).filter((file) =>
      ['.html', '.txt', '.xml', '.js', '.css'].includes(path.extname(file)),
    );

    const violations: string[] = [];

    for (const file of [...sourceFiles, ...distFiles]) {
      const content = fs.readFileSync(file, 'utf8');
      const rel = path.relative(REPO_ROOT, file).replaceAll(path.sep, '/');

      if (file.endsWith('.html')) {
        for (const match of content.matchAll(/\bhref="([^"]*)"/gi)) {
          const href = match[1] ?? '';
          if (href.includes('/docs/rostra')) {
            violations.push(`${rel}: forbidden href "${href}"`);
          }
        }
        if (/<select\b/i.test(content)) {
          violations.push(`${rel}: contains OS-native <select>`);
        }
      }

      if (sourceFiles.includes(file)) {
        if (content.includes('api/versions')) {
          violations.push(`${rel}: contains "api/versions"`);
        }
        if (content.includes('versions-provider')) {
          violations.push(`${rel}: contains "versions-provider"`);
        }
      }

      for (const token of FORBIDDEN_PUBLIC_TOKENS) {
        if (content.includes(token)) {
          violations.push(`${rel}: contains forbidden token "${token}"`);
        }
      }
    }

    for (const corpus of ['llms.txt', 'llms-full.txt'] as const) {
      if (readDistFile(corpus).includes('/docs/rostra')) {
        violations.push(`${corpus}: contains "/docs/rostra"`);
      }
    }

    expect(violations).toEqual([]);
  });

  it('resolves every internal <a href="/..."> and #fragment across all 30 canonical HTML pages', () => {
    const idCache = new Map<string, Set<string>>();
    const issues: string[] = [];

    for (const route of ALL_CANONICAL_ROUTES) {
      const file = resolveHtmlTarget(route);
      const html = fs.readFileSync(file, 'utf8');

      for (const match of html.matchAll(/<a\b[^>]*\bhref="(#[^"]*)"/gi)) {
        const rawHref = match[1] ?? '';
        const hash = decodeURIComponent(rawHref.slice(1));

        if (hash.length > 0 && !getIdsFromFile(file, idCache).has(hash)) {
          issues.push(`${route}: broken same-page anchor "${rawHref}"`);
        }
      }

      for (const match of html.matchAll(/<a\b[^>]*\bhref="(\/(?!\/)[^"]*)"/gi)) {
        const rawHref = match[1] ?? '';
        const [pathname = '', rawHash] = rawHref.split('#');
        const cleanPath = pathname.split('?')[0] ?? '';

        if (STATIC_EXTENSIONS.has(path.extname(cleanPath)) || cleanPath.startsWith('/assets/')) {
          const assetFile = path.join(DIST_DIR, cleanPath.replace(/^\/+/, ''));

          if (!fs.existsSync(assetFile)) {
            issues.push(`${route}: missing static target "${rawHref}"`);
          }

          continue;
        }

        const targetFile = resolveHtmlTarget(cleanPath);

        if (!fs.existsSync(targetFile)) {
          issues.push(`${route}: broken internal link "${rawHref}"`);
          continue;
        }

        if (rawHash !== undefined && rawHash.length > 0) {
          const hash = decodeURIComponent(rawHash);

          if (!getIdsFromFile(targetFile, idCache).has(hash)) {
            issues.push(`${route}: broken internal anchor "${rawHref}"`);
          }
        }
      }
    }

    expect(issues).toEqual([]);
  });
});
