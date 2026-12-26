import { ArrowUpRightIcon } from 'lucide-react';
import { buttonVariants } from '@/components/ui/button';
import { SITE_CONFIG } from '@/config/site';
import { getCommonDictionary } from '@/i18n/dictionaries/common';
import type { Locale } from '@/i18n/locales';
import { toDocsPath, toSitePath } from '@/i18n/urls';
import { cn } from '@/lib/utils';

export interface NotFoundViewProps {
  readonly locale: Locale;
}

export function NotFoundView({ locale }: NotFoundViewProps) {
  const dict = getCommonDictionary(locale);
  const orgHomeHref =
    locale === 'zh-cn' ? `${SITE_CONFIG.orgHomeUrl}/zh-cn` : SITE_CONFIG.orgHomeUrl;

  return (
    <section className="mx-auto flex w-full max-w-2xl flex-1 flex-col items-start justify-center px-4 py-24 sm:px-6 sm:py-32">
      <p className="font-mono text-xs font-semibold tracking-[0.08em] text-muted-foreground tabular-nums">
        404
      </p>
      <h1 className="mt-3 text-3xl font-semibold tracking-[-0.025em] text-foreground text-balance sm:text-4xl">
        {dict.notFound.heading}
      </h1>
      <p className="mt-4 max-w-[54ch] text-[0.9375rem] leading-[1.7] text-muted-foreground text-pretty">
        {dict.notFound.body}
      </p>
      <div className="mt-8 flex flex-wrap items-center gap-3">
        <a
          href={toSitePath('/', locale)}
          className={cn(buttonVariants({ variant: 'default', size: 'lg' }))}
        >
          {dict.notFound.returnHome}
        </a>
        <a
          href={toDocsPath('', locale)}
          className={cn(buttonVariants({ variant: 'outline', size: 'lg' }))}
        >
          {dict.nav.docs}
        </a>
      </div>
      <nav
        aria-label={dict.notFound.externalLinksAria}
        className="mt-6 flex flex-wrap items-center gap-x-5 gap-y-2 text-sm text-muted-foreground"
      >
        <a
          href={orgHomeHref}
          target="_blank"
          rel="noopener noreferrer"
          className="inline-flex min-h-8 items-center gap-1 underline-offset-4 transition-colors hover:text-foreground hover:underline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring"
        >
          <span>{dict.brandName}</span>
          <ArrowUpRightIcon className="size-3.5" aria-hidden="true" />
          <span className="sr-only"> {dict.nav.externalHint}</span>
        </a>
        <a
          href={SITE_CONFIG.repoUrl}
          target="_blank"
          rel="noopener noreferrer"
          className="inline-flex min-h-8 items-center gap-1 underline-offset-4 transition-colors hover:text-foreground hover:underline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring"
        >
          <span>{dict.nav.github}</span>
          <ArrowUpRightIcon className="size-3.5" aria-hidden="true" />
          <span className="sr-only"> {dict.nav.externalHint}</span>
        </a>
      </nav>
    </section>
  );
}
