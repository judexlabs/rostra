import { createFileRoute } from '@tanstack/react-router';
import { ShowcasePage } from '@/components/pages/showcase-page';
import { getShowcaseDictionary } from '@/i18n/dictionaries/showcase';
import { buildPageHead } from '@/lib/head';

const dict = getShowcaseDictionary('zh-cn');

export const Route = createFileRoute('/zh-cn/showcase')({
  head: () =>
    buildPageHead({
      title: dict.metaTitle,
      description: dict.metaDescription,
      enPath: '/showcase',
      locale: 'zh-cn',
    }),
  component: ChineseShowcaseRoute,
});

function ChineseShowcaseRoute() {
  return <ShowcasePage locale="zh-cn" />;
}
