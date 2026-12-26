import { createFileRoute } from '@tanstack/react-router';
import { RostraPage } from '@/components/pages/rostra-page';
import { getRostraDictionary } from '@/i18n/dictionaries/rostra';
import { buildPageHead } from '@/lib/head';
import { buildRostraSoftwareApplicationJsonLd } from '@/lib/product-jsonld';

const dict = getRostraDictionary('en');

export const Route = createFileRoute('/')({
  head: () =>
    buildPageHead({
      title: dict.metaTitle,
      description: dict.metaDescription,
      enPath: '/',
      locale: 'en',
      jsonLd: [buildRostraSoftwareApplicationJsonLd('en')],
    }),
  component: EnglishIndexRoute,
});

function EnglishIndexRoute() {
  return <RostraPage locale="en" />;
}
