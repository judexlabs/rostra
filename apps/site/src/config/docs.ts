import { ROSTRA_SITE_DATA } from '../data/site-data.ts';
import { LOCALES, type Locale } from '../i18n/locales.ts';
import { toDocsPath } from '../i18n/urls.ts';
import { SITE_CONFIG } from './site.ts';

interface SidebarItem {
  readonly slug: string;
  readonly label: Record<Locale, string>;
}

export interface SidebarGroup {
  readonly id: string;
  readonly label: Record<Locale, string>;
  readonly items: readonly SidebarItem[];
}

const geomSpatialCount = ROSTRA_SITE_DATA.rules.filter(
  (rule) => rule.category === 'geom' || rule.category === 'spatial',
).length;
const frameContinuityCount = ROSTRA_SITE_DATA.rules.filter(
  (rule) => rule.category === 'frame' || rule.category === 'continuity',
).length;

export const ROSTRA_DOCS_CONFIG = {
  siteUrl: SITE_CONFIG.siteUrl,
  docsBasePath: '/docs',
  locales: LOCALES,
  defaultLocale: 'en' as Locale,
  staticPaths: ['/'] as const,
} as const;

const SIDEBAR_GROUPS: readonly SidebarGroup[] = [
  {
    id: 'getting-started',
    label: { en: 'Getting Started', 'zh-cn': '快速入门' },
    items: [
      { slug: '', label: { en: 'Overview', 'zh-cn': '概览' } },
      { slug: 'installation', label: { en: 'Installation', 'zh-cn': '安装与环境配置' } },
      { slug: 'quick-start', label: { en: 'Quick Start', 'zh-cn': '快速开始' } },
    ],
  },
  {
    id: 'authoring',
    label: { en: 'Authoring & Engine', 'zh-cn': '场景编排与引擎' },
    items: [
      { slug: 'scene-ir', label: { en: 'Scene IR v1 & Profiles', 'zh-cn': 'Scene IR v1 与配置' } },
      {
        slug: 'assets-and-rigs',
        label: { en: 'Assets, Rigs & 2D SVG', 'zh-cn': '资产、骨骼与 2D SVG' },
      },
      {
        slug: 'constraints-and-camera',
        label: { en: 'Constraints & Camera', 'zh-cn': '约束、动作与镜头' },
      },
      {
        slug: 'rendering-and-control-packs',
        label: { en: 'Rendering & Control Packs', 'zh-cn': '无头渲染与 Control Pack' },
      },
    ],
  },
  {
    id: 'rules',
    label: { en: 'Quality Gate', 'zh-cn': '质量门禁' },
    items: [
      { slug: 'rules', label: { en: 'Overview', 'zh-cn': '概览' } },
      {
        slug: 'rules/geom-and-spatial',
        label: {
          en: `Geometry & Spatial (${geomSpatialCount})`,
          'zh-cn': `几何与空间（${geomSpatialCount} 条）`,
        },
      },
      {
        slug: 'rules/frame-and-continuity',
        label: {
          en: `Framing & Continuity (${frameContinuityCount})`,
          'zh-cn': `构图与连续性（${frameContinuityCount} 条）`,
        },
      },
    ],
  },
  {
    id: 'integration',
    label: { en: 'Integration & Workflows', 'zh-cn': '集成与工作流' },
    items: [
      {
        slug: 'cli-and-benchmarks',
        label: { en: 'CLI & Benchmarks', 'zh-cn': 'CLI 与离线基准' },
      },
      {
        slug: 'mcp-and-plugins',
        label: { en: 'MCP & Agent Plugins', 'zh-cn': 'MCP 与多宿主插件' },
      },
      {
        slug: 'typescript-sdk',
        label: { en: 'TypeScript SDK & FAQ', 'zh-cn': 'TypeScript SDK 与排查' },
      },
    ],
  },
] as const;

const FLAT_SIDEBAR_ITEMS = SIDEBAR_GROUPS.flatMap((group) =>
  group.items.map((item) => ({ group, item })),
);

export const ALL_DOC_SLUGS: readonly string[] = FLAT_SIDEBAR_ITEMS.map(({ item }) => item.slug);

export function getSidebarGroups(): readonly SidebarGroup[] {
  return SIDEBAR_GROUPS;
}

export function getBreadcrumbs(
  slug: string,
  locale: Locale,
): Array<{ label: string; href: string | null }> {
  const entry = FLAT_SIDEBAR_ITEMS.find(({ item }) => item.slug === slug);

  if (entry === undefined) {
    return [];
  }

  const docsLabel = locale === 'en' ? 'Docs' : '文档';

  if (slug === '') {
    return [{ label: docsLabel, href: null }];
  }

  const docsRoot = {
    label: docsLabel,
    href: toDocsPath('', locale),
  };

  const firstItem = entry.group.items[0];
  const isRootGroup = firstItem?.slug === '';

  if (isRootGroup) {
    return [docsRoot, { label: entry.item.label[locale], href: null }];
  }

  const isOverviewIndex = firstItem?.label.en === 'Overview';

  if (isOverviewIndex && firstItem.slug === slug) {
    return [docsRoot, { label: entry.group.label[locale], href: null }];
  }

  return [
    docsRoot,
    {
      label: entry.group.label[locale],
      href: toDocsPath(firstItem?.slug ?? '', locale),
    },
    { label: entry.item.label[locale], href: null },
  ];
}

export function getPagination(
  slug: string,
  locale: Locale,
): {
  prev: { label: string; href: string } | null;
  next: { label: string; href: string } | null;
} {
  const index = FLAT_SIDEBAR_ITEMS.findIndex(({ item }) => item.slug === slug);

  if (index === -1) {
    return { prev: null, next: null };
  }

  const prevEntry = index > 0 ? FLAT_SIDEBAR_ITEMS[index - 1] : undefined;
  const nextEntry =
    index < FLAT_SIDEBAR_ITEMS.length - 1 ? FLAT_SIDEBAR_ITEMS[index + 1] : undefined;

  return {
    prev:
      prevEntry === undefined
        ? null
        : { label: prevEntry.item.label[locale], href: toDocsPath(prevEntry.item.slug, locale) },
    next:
      nextEntry === undefined
        ? null
        : { label: nextEntry.item.label[locale], href: toDocsPath(nextEntry.item.slug, locale) },
  };
}
