import { createFileRoute } from '@tanstack/react-router';
import { RostraPage } from '@/components/pages/rostra-page';
import { getRostraDictionary } from '@/i18n/dictionaries/rostra';
import { buildPageHead } from '@/lib/head';
import { buildRostraSoftwareApplicationJsonLd } from '@/lib/product-jsonld';

const dict = getRostraDictionary('zh-cn');

export const Route = createFileRoute('/zh-cn/')({
  head: () =>
    buildPageHead({
      title: dict.metaTitle,
      description: dict.metaDescription,
      enPath: '/',
      locale: 'zh-cn',
      jsonLd: [buildRostraSoftwareApplicationJsonLd('zh-cn')],
    }),
  component: ChineseIndexRoute,
});

function ChineseIndexRoute() {
  return <RostraPage locale="zh-cn" />;
}
