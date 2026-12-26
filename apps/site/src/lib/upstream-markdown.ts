import { ROSTRA_SITE_DATA } from '../data/site-data.ts';
import type { Locale } from '../i18n/locales.ts';
import { toDocsPath } from '../i18n/urls.ts';

type ProductKey = 'rostra';
type ProductArtifact = 'cli' | 'sdk';
type UpstreamSource = 'rostra';
type RuleCategoryFilter = 'geom' | 'spatial' | 'frame' | 'continuity';
type UpstreamMetric =
  | 'rules'
  | 'geomRules'
  | 'spatialRules'
  | 'frameRules'
  | 'continuityRules'
  | 'autofixRules'
  | 'mcpTools'
  | 'cliSubcommands'
  | 'benchmarkTasks'
  | 'profiles';

interface RuleIndexRow {
  readonly id: string;
  readonly category: RuleCategoryFilter;
  readonly layer: string;
  readonly severity: string;
  readonly autofixable: boolean;
  readonly href: string;
}

export function resolveProductVersion(product: ProductKey, artifact?: ProductArtifact): string {
  if (product !== 'rostra') {
    throw new Error(`Unsupported product "${String(product)}".`);
  }

  switch (artifact ?? 'cli') {
    case 'cli':
      return ROSTRA_SITE_DATA.cliVersion;
    case 'sdk':
      return ROSTRA_SITE_DATA.sdkVersion;
    default:
      throw new Error(`Unsupported artifact "${String(artifact)}" for product "rostra".`);
  }
}

export function resolveUpstreamCount(source: UpstreamSource, metric: UpstreamMetric): number {
  if (source !== 'rostra') {
    throw new Error(`Unsupported source "${String(source)}".`);
  }

  switch (metric) {
    case 'rules':
      return ROSTRA_SITE_DATA.rules.length;
    case 'geomRules':
      return ROSTRA_SITE_DATA.rules.filter((rule) => rule.category === 'geom').length;
    case 'spatialRules':
      return ROSTRA_SITE_DATA.rules.filter((rule) => rule.category === 'spatial').length;
    case 'frameRules':
      return ROSTRA_SITE_DATA.rules.filter((rule) => rule.category === 'frame').length;
    case 'continuityRules':
      return ROSTRA_SITE_DATA.rules.filter((rule) => rule.category === 'continuity').length;
    case 'autofixRules':
      return ROSTRA_SITE_DATA.rules.filter((rule) => rule.autofixable).length;
    case 'mcpTools':
      return ROSTRA_SITE_DATA.mcpTools.length;
    case 'cliSubcommands':
      return ROSTRA_SITE_DATA.cliSubcommands.length;
    case 'benchmarkTasks':
      return ROSTRA_SITE_DATA.benchmarkTasks.length;
    case 'profiles':
      return ROSTRA_SITE_DATA.profiles.length;
    default:
      throw new Error(`Unsupported metric "${String(metric)}" for source "rostra".`);
  }
}

export function getRuleIndexHeaders(
  source: UpstreamSource,
  locale: Locale,
): readonly [string, string, string, string, string] {
  if (source !== 'rostra') {
    throw new Error(`Unsupported source "${String(source)}".`);
  }

  return locale === 'zh-cn'
    ? ['规则 ID', '分类', '层级', '默认级别', '自动修复']
    : ['Rule ID', 'Category', 'Layer', 'Severity', 'Autofix'];
}

export function renderRuleIndexRows(
  source: UpstreamSource,
  locale: Locale,
  category?: RuleCategoryFilter,
): ReadonlyArray<RuleIndexRow> {
  if (source !== 'rostra') {
    throw new Error(`Unsupported source "${String(source)}".`);
  }

  const filtered =
    category === undefined
      ? ROSTRA_SITE_DATA.rules
      : ROSTRA_SITE_DATA.rules.filter((rule) => rule.category === category);

  return filtered.map((rule) => {
    const targetSlug =
      rule.category === 'geom' || rule.category === 'spatial'
        ? 'rules/geom-and-spatial'
        : 'rules/frame-and-continuity';

    return {
      id: rule.id,
      category: rule.category,
      layer: rule.layer,
      severity: rule.severity.toUpperCase(),
      autofixable: rule.autofixable,
      href: `${toDocsPath(targetSlug, locale)}#${rule.slug}`,
    };
  });
}

export function renderRuleIndexMarkdown(
  source: UpstreamSource,
  locale: Locale,
  category?: RuleCategoryFilter,
): string {
  const headers = getRuleIndexHeaders(source, locale);
  const rows = renderRuleIndexRows(source, locale, category);

  return [
    `| ${headers.join(' | ')} |`,
    '| --- | --- | --- | --- | --- |',
    ...rows.map((row) => {
      const autofix =
        locale === 'zh-cn' ? (row.autofixable ? '是' : '否') : row.autofixable ? 'yes' : 'no';
      return `| [\`${row.id}\`](${row.href}) | \`${row.category}\` | \`${row.layer}\` | \`${row.severity}\` | \`${autofix}\` |`;
    }),
  ].join('\n');
}
