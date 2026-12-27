import { ArrowRightIcon } from 'lucide-react';
import { Badge } from '@/components/ui/badge';
import { buttonVariants } from '@/components/ui/button';
import { SHOWCASE_MANIFEST } from '@/data/showcase';
import { getRostraDictionary } from '@/i18n/dictionaries/rostra';
import { getShowcaseDictionary } from '@/i18n/dictionaries/showcase';
import type { Locale } from '@/i18n/locales';
import { toSitePath } from '@/i18n/urls';
import { cn } from '@/lib/utils';

export interface ShowcasePreviewProps {
  readonly locale: Locale;
}

const FEATURED_SLUGS = ['2d-puppet-explainer', '3d-csg-turntable', 'hybrid-control-stage'] as const;

export function ShowcasePreview({ locale }: ShowcasePreviewProps) {
  const rostraDict = getRostraDictionary(locale);
  const showcaseDict = getShowcaseDictionary(locale);
  const featured = FEATURED_SLUGS.map((slug) =>
    SHOWCASE_MANIFEST.examples.find((item) => item.slug === slug),
  ).filter((item) => item !== undefined);

  return (
    <section
      id="showcase"
      aria-labelledby="showcase-preview-heading"
      className="scroll-mt-20 border-t border-border bg-muted/20"
    >
      <div className="mx-auto w-full max-w-6xl px-4 py-14 sm:px-6 sm:py-18">
        <div className="flex flex-col gap-4 sm:flex-row sm:items-end sm:justify-between">
          <div className="max-w-2xl">
            <h2
              id="showcase-preview-heading"
              className="text-2xl font-semibold tracking-[-0.02em] text-foreground text-balance sm:text-3xl"
            >
              {rostraDict.showcasePreview.heading}
            </h2>
            <p className="mt-3 text-[0.9375rem] leading-relaxed text-muted-foreground text-pretty">
              {rostraDict.showcasePreview.lead}
            </p>
          </div>
          <a
            href={toSitePath('/showcase', locale)}
            className={cn(buttonVariants({ variant: 'outline', size: 'sm' }), 'w-fit gap-1.5')}
          >
            <span>{rostraDict.showcasePreview.viewAllCta}</span>
            <ArrowRightIcon className="size-3.5" aria-hidden="true" />
          </a>
        </div>

        <div className="mt-8 grid grid-cols-1 gap-4 md:grid-cols-3">
          {featured.map((item) => {
            const copy = showcaseDict.examples[item.slug];
            return (
              <a
                key={item.slug}
                href={`${toSitePath('/showcase', locale)}?example=${item.slug}`}
                className="group flex flex-col overflow-hidden rounded-xl border border-border bg-card transition-colors hover:border-foreground/40 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring"
              >
                <div className="relative aspect-video w-full overflow-hidden bg-muted/40">
                  <img
                    src={item.media.posterUrl}
                    alt={copy?.title ?? item.slug}
                    loading="lazy"
                    className="h-full w-full object-cover transition-transform duration-200 group-hover:scale-[1.03]"
                  />
                </div>
                <div className="flex flex-1 flex-col gap-2 p-4">
                  <div className="flex items-center justify-between gap-2">
                    <Badge variant="outline" className="font-mono text-[0.6875rem] uppercase">
                      {item.category}
                    </Badge>
                    <span className="font-mono text-[0.6875rem] text-muted-foreground">
                      {item.profile}
                    </span>
                  </div>
                  <h3 className="text-base font-semibold leading-snug text-foreground">
                    {copy?.title ?? item.slug}
                  </h3>
                  <p className="text-xs leading-relaxed text-muted-foreground">{copy?.highlight}</p>
                  <span className="mt-auto inline-flex items-center gap-1 pt-2 font-mono text-xs font-medium text-foreground">
                    <span>{rostraDict.showcasePreview.inspectLabel}</span>
                    <ArrowRightIcon
                      className="size-3 transition-transform group-hover:translate-x-0.5"
                      aria-hidden="true"
                    />
                  </span>
                </div>
              </a>
            );
          })}
        </div>
      </div>
    </section>
  );
}
