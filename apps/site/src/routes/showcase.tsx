import { createFileRoute } from '@tanstack/react-router';
import { ShowcasePage } from '@/components/pages/showcase-page';
import { getShowcaseDictionary } from '@/i18n/dictionaries/showcase';
import { buildPageHead } from '@/lib/head';

const dict = getShowcaseDictionary('en');

export const Route = createFileRoute('/showcase')({
  head: () =>
    buildPageHead({
      title: dict.metaTitle,
      description: dict.metaDescription,
      enPath: '/showcase',
      locale: 'en',
    }),
  component: EnglishShowcaseRoute,
});

function EnglishShowcaseRoute() {
  return <ShowcasePage locale="en" />;
}
