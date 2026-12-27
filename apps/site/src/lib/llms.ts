import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { ALL_DOC_SLUGS, getSidebarGroups } from '../config/docs.ts';
import { SITE_CONFIG } from '../config/site.ts';
import { getCanonicalUrl, toDocsPath } from '../i18n/urls.ts';
import { normalizeMdxToMarkdown, parseFrontmatter } from './mdx-markdown.ts';

export interface LlmsDocRecord {
  slug: string;
  title: string;
  description: string;
  body: string;
}

export { normalizeMdxToMarkdown };

function resolveEnglishDocsDir(): string {
  const cwdDir = path.resolve(process.cwd(), 'src/content/docs/en');

  return fs.existsSync(cwdDir)
    ? cwdDir
    : fileURLToPath(new URL('../content/docs/en', import.meta.url));
}

function resolveDocFilePath(docsDir: string, slug: string): string {
  if (slug === '') {
    return path.join(docsDir, 'index.mdx');
  }

  const directPath = path.join(docsDir, `${slug}.mdx`);

  return fs.existsSync(directPath) ? directPath : path.join(docsDir, slug, 'index.mdx');
}

function renderLlmsCorpus(records: readonly LlmsDocRecord[], orderedSlugs: readonly string[]) {
  const slugOrder = new Map(orderedSlugs.map((slug, index) => [slug, index]));
  const slugSet = new Set(orderedSlugs);

  const ordered = records
    .filter((record) => slugSet.has(record.slug))
    .toSorted(
      (a, b) =>
        (slugOrder.get(a.slug) ?? Number.MAX_SAFE_INTEGER) -
        (slugOrder.get(b.slug) ?? Number.MAX_SAFE_INTEGER),
    );

  const sections = ordered.map((record) => {
    const canonicalUrl = getCanonicalUrl(toDocsPath(record.slug, 'en'));
    const markdown = normalizeMdxToMarkdown(record.body);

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

export function loadEnglishLlmsRecords(): LlmsDocRecord[] {
  const docsDir = resolveEnglishDocsDir();

  return ALL_DOC_SLUGS.map((slug) => {
    const filePath = resolveDocFilePath(docsDir, slug);

    if (!fs.existsSync(filePath)) {
      throw new Error(`Missing English MDX file for slug "${slug}" under ${docsDir}.`);
    }

    const { title, description, body } = parseFrontmatter(
      fs.readFileSync(filePath, 'utf8'),
      filePath,
    );

    return { slug, title, description, body };
  });
}

export function buildLlmsIndex(records: readonly LlmsDocRecord[]): string {
  const bySlug = new Map(records.map((record) => [record.slug, record]));
  const sections: string[] = [
    '# Rostra',
    `> Deterministic 2D/2.5D/3D video compiler, 18-rule continuity gate, and 5-channel Control Pack exporter by Judex Labs. Pre-release source-only (CLI v${SITE_CONFIG.cliVersion}, TS SDK ${SITE_CONFIG.sdkPackageName} v${SITE_CONFIG.sdkVersion}).`,
    [
      '## Key Links',
      '',
      `- [Rostra Home](${SITE_CONFIG.siteUrl}/): Product overview, Control Pack contract, and source-build instructions.`,
      `- [Rostra Interactive Showcase](${SITE_CONFIG.siteUrl}/showcase): Pre-rendered 2D, 3D, and Hybrid examples with Control Pack channel inspection, 360-degree turntable, 4-view snapshots, and Scene IR / TS SDK source.`,
      `- [Rostra Documentation](${SITE_CONFIG.docsUrl}): Bilingual guides for Scene IR v1, rigs, rendering, 18 rules, CLI, MCP, and TypeScript SDK.`,
      `- [Full Documentation Corpus](${SITE_CONFIG.siteUrl}/llms-full.txt): Complete plain-text corpus of all English Rostra docs with expanded rule tables.`,
      `- [Source Repository](${SITE_CONFIG.repoUrl}): MIT source code, CC BY 4.0 specs and docs, Rust crates, benchmarks, and multi-harness plugins.`,
      `- [Judex Labs Portal](${SITE_CONFIG.orgHomeUrl}/): Organization portal and ecosystem directory.`,
      `- [Remand](${SITE_CONFIG.remandUrl}): Static lint, format, and integrity gate.`,
      `- [Inquest](${SITE_CONFIG.inquestUrl}): Live-DOM audit extension and loopback MCP server.`,
      `- [Docket](${SITE_CONFIG.docketUrl}): Open evidence docket for falsifying assumptions before code.`,
      `- [Privacy Policy](${SITE_CONFIG.privacyUrl}): Zero-tracking privacy commitments for Judex Labs sites.`,
    ].join('\n'),
  ];

  for (const group of getSidebarGroups()) {
    const lines = group.items.map((item) => {
      const record = bySlug.get(item.slug);
      const url = getCanonicalUrl(toDocsPath(item.slug, 'en'));
      const title = record?.title ?? item.label.en;
      const desc = record?.description ?? '';

      return desc === '' ? `- [${title}](${url})` : `- [${title}](${url}): ${desc}`;
    });

    sections.push(`## ${group.label.en}\n\n${lines.join('\n')}`);
  }

  return `${sections.join('\n\n')}\n`;
}

export function buildLlmsFull(records: readonly LlmsDocRecord[]): string {
  return renderLlmsCorpus(records, ALL_DOC_SLUGS);
}
