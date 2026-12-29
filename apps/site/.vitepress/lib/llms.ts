import fs from 'node:fs/promises';
import path from 'node:path';
import { ALL_DOC_SLUGS, getSidebarGroups } from '../../src/config/docs.ts';
import { SITE_CONFIG } from '../../src/config/site.ts';
import { getCanonicalUrl, toDocsPath } from '../../src/i18n/urls.ts';
import { normalizeVitepressMarkdown, parseFrontmatter } from './markdown-normalize.ts';
import { buildSitemapXml } from './sitemap.ts';

export interface LlmsDocRecord {
  readonly slug: string;
  readonly title: string;
  readonly description: string;
  readonly body: string;
}

async function exists(filePath: string): Promise<boolean> {
  try {
    await fs.access(filePath);
    return true;
  } catch {
    return false;
  }
}

async function resolveDocFilePath(docsDir: string, slug: string): Promise<string> {
  if (slug === '') {
    return path.join(docsDir, 'index.md');
  }
  const directPath = path.join(docsDir, `${slug}.md`);
  return (await exists(directPath)) ? directPath : path.join(docsDir, slug, 'index.md');
}

async function loadEnglishDocRecords(siteRoot: string): Promise<LlmsDocRecord[]> {
  const docsDir = path.join(siteRoot, 'docs');
  const records: LlmsDocRecord[] = [];

  for (const slug of ALL_DOC_SLUGS) {
    const filePath = await resolveDocFilePath(docsDir, slug);
    if (!(await exists(filePath))) {
      throw new Error(`Missing English markdown file for slug "${slug}" under ${docsDir}.`);
    }
    const source = await fs.readFile(filePath, 'utf8');
    const { title, description, body } = parseFrontmatter(source, filePath);
    records.push({ slug, title, description, body });
  }

  return records;
}

export function buildLlmsIndex(records: readonly LlmsDocRecord[]): string {
  const bySlug = new Map(records.map((record) => [record.slug, record]));

  const sections: string[] = [
    '# Rostra',
    `> Deterministic 2D/2.5D/3D video compiler, 18-rule continuity gate, and 5-channel Control Pack exporter by Judex Labs (CLI v${SITE_CONFIG.cliVersion}, TS SDK ${SITE_CONFIG.sdkPackageName} v${SITE_CONFIG.sdkVersion}).`,
    `For the complete single-file plain-text documentation corpus, see [llms-full.txt](${SITE_CONFIG.siteUrl}/llms-full.txt).`,
    [
      '## Key Links',
      '',
      `- [Rostra Home](${SITE_CONFIG.siteUrl}/): Product overview, Control Pack contract, and installation instructions.`,
      `- [Rostra Interactive Showcase](${SITE_CONFIG.siteUrl}/showcase): Pre-rendered 2D, 3D, and Hybrid examples with Control Pack channel inspection, 360-degree turntable, 4-view snapshots, and Scene IR / TS SDK source.`,
      `- [Rostra Documentation](${SITE_CONFIG.docsUrl}): Bilingual guides for Scene IR v1, rigs, rendering, 18 rules, CLI, MCP, and TypeScript SDK.`,
      `- [Source Repository](${SITE_CONFIG.repoUrl}): MIT source code, CC BY 4.0 specs and docs, Rust crates, benchmarks, and multi-harness plugins.`,
      `- [Judex Labs Portal](${SITE_CONFIG.orgHomeUrl}/): Organization portal and ecosystem directory.`,
      `- [Remand](${SITE_CONFIG.remandUrl}): Static lint, format, and integrity gate.`,
      `- [Inquest](${SITE_CONFIG.inquestUrl}): Live-DOM audit extension and loopback MCP server.`,
      `- [Docket](${SITE_CONFIG.docketUrl}): Open evidence docket for falsifying assumptions before code.`,
      `- [Rubric](${SITE_CONFIG.rubricUrl}): Neutral OKLCH UI component registry.`,
      `- [Privacy Policy](${SITE_CONFIG.privacyUrl}): Zero-tracking privacy commitments for Judex Labs sites.`,
    ].join('\n'),
  ];

  for (const group of getSidebarGroups()) {
    const lines = group.items
      .map((item) => {
        const record = bySlug.get(item.slug);
        if (record === undefined) return null;
        const canonicalUrl = getCanonicalUrl(toDocsPath(item.slug, 'en'));
        return `- [${record.title}](${canonicalUrl}): ${record.description}`;
      })
      .filter((line): line is string => line !== null);

    if (lines.length > 0) {
      sections.push(`## ${group.label.en}\n\n${lines.join('\n')}`);
    }
  }

  return `${sections.join('\n\n')}\n`;
}

export function buildLlmsFull(records: readonly LlmsDocRecord[]): string {
  const slugOrder = new Map(ALL_DOC_SLUGS.map((slug, index) => [slug, index]));
  const slugSet = new Set(ALL_DOC_SLUGS);

  const ordered = records
    .filter((record) => slugSet.has(record.slug))
    .toSorted(
      (a, b) =>
        (slugOrder.get(a.slug) ?? Number.MAX_SAFE_INTEGER) -
        (slugOrder.get(b.slug) ?? Number.MAX_SAFE_INTEGER),
    );

  const sections = ordered.map((record) => {
    const canonicalUrl = getCanonicalUrl(toDocsPath(record.slug, 'en'));
    const markdown = normalizeVitepressMarkdown(record.body);
    return [
      `# ${record.title}`,
      '',
      `URL: ${canonicalUrl}`,
      '',
      `> ${record.description}`,
      '',
      markdown,
    ].join('\n');
  });

  return `${sections.join('\n\n---\n\n')}\n`;
}

export async function emitStaticEndpoints(distDir: string, siteRoot: string): Promise<void> {
  const records = await loadEnglishDocRecords(siteRoot);
  await fs.mkdir(distDir, { recursive: true });
  await Promise.all([
    fs.writeFile(path.join(distDir, 'llms.txt'), buildLlmsIndex(records), 'utf8'),
    fs.writeFile(path.join(distDir, 'llms-full.txt'), buildLlmsFull(records), 'utf8'),
    fs.writeFile(path.join(distDir, 'sitemap.xml'), buildSitemapXml(), 'utf8'),
  ]);
}
