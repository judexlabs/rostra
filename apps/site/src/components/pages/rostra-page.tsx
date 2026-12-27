import { ArrowRightIcon } from 'lucide-react';
import { RostraInstaller } from '@/components/sections/rostra-installer';
import { ShowcasePreview } from '@/components/sections/showcase-preview';
import { Badge } from '@/components/ui/badge';
import { buttonVariants } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@/components/ui/table';
import {
  ROSTRA_CONTROL_PACK_ENTRIES,
  ROSTRA_EXIT_CODES,
  ROSTRA_PILLARS,
} from '@/data/rostra-install';
import { getRostraDictionary } from '@/i18n/dictionaries/rostra';
import type { Locale } from '@/i18n/locales';
import { toDocsPath, toSitePath } from '@/i18n/urls';
import { cn } from '@/lib/utils';

export interface RostraPageProps {
  readonly locale: Locale;
}

type ExitTone = (typeof ROSTRA_EXIT_CODES)[number]['tone'];

function renderExitCodeBadge(code: string, tone: ExitTone) {
  if (tone === 'accent') {
    return (
      <Badge variant="destructive" className="min-w-6 justify-center font-mono tabular-nums">
        {code}
      </Badge>
    );
  }

  if (tone === 'muted') {
    return (
      <Badge variant="secondary" className="min-w-6 justify-center font-mono tabular-nums">
        {code}
      </Badge>
    );
  }

  const toneClass =
    tone === 'pass'
      ? 'border-emerald-500/30 bg-emerald-500/10 text-emerald-700 dark:text-emerald-400'
      : 'border-amber-500/30 bg-amber-500/10 text-amber-700 dark:text-amber-400';

  return (
    <Badge
      variant="outline"
      className={cn('min-w-6 justify-center font-mono tabular-nums', toneClass)}
    >
      {code}
    </Badge>
  );
}

export function RostraPage({ locale }: RostraPageProps) {
  const dict = getRostraDictionary(locale);
  const docsHref = toDocsPath('', locale);

  const docsLinks = [
    { label: dict.install.docsLinks.overview, href: docsHref },
    { label: dict.install.docsLinks.rules, href: toDocsPath('rules', locale) },
    { label: dict.install.docsLinks.sceneIr, href: toDocsPath('scene-ir', locale) },
    { label: dict.install.docsLinks.mcp, href: toDocsPath('mcp-and-plugins', locale) },
  ] as const;

  return (
    <div data-pagefind-body className="flex flex-col">
      <section aria-labelledby="rostra-hero-heading" className="bg-background">
        <div className="mx-auto w-full max-w-6xl px-4 pt-16 pb-12 sm:px-6 sm:pt-24 sm:pb-16">
          <div className="max-w-3xl">
            <h1
              id="rostra-hero-heading"
              className="text-[clamp(2.125rem,4.5vw,3.375rem)] leading-[1.08] font-semibold tracking-[-0.03em] text-foreground text-balance"
            >
              {dict.hero.heading}
            </h1>
            <p className="mt-4 max-w-[62ch] text-[1.0625rem] leading-[1.65] text-muted-foreground text-pretty">
              {dict.hero.lead}
            </p>

            <div className="mt-8 flex flex-wrap items-center gap-3">
              <a
                href="#install"
                className={cn(buttonVariants({ variant: 'default', size: 'lg' }), 'px-4.5')}
              >
                {dict.hero.installCta}
              </a>
              <a
                href={toSitePath('/showcase', locale)}
                className={cn(buttonVariants({ variant: 'outline', size: 'lg' }), 'px-4.5')}
              >
                {dict.hero.showcaseCta}
              </a>
              <a
                href={docsHref}
                className={cn(buttonVariants({ variant: 'ghost', size: 'lg' }), 'px-4.5')}
              >
                {dict.hero.docsCta}
              </a>
            </div>

            <p className="mt-6 font-mono text-xs leading-relaxed text-muted-foreground tabular-nums">
              {dict.hero.metaLine}
            </p>
          </div>
        </div>
      </section>

      <ShowcasePreview locale={locale} />

      <section
        id="pipeline"
        aria-labelledby="pipeline-heading"
        className="scroll-mt-20 border-t border-border bg-background"
      >
        <div className="mx-auto w-full max-w-6xl px-4 py-14 sm:px-6 sm:py-18">
          <div className="max-w-2xl">
            <h2
              id="pipeline-heading"
              className="text-2xl font-semibold tracking-[-0.02em] text-foreground text-balance sm:text-3xl"
            >
              {dict.pipeline.heading}
            </h2>
            <p className="mt-3 text-[0.9375rem] leading-relaxed text-muted-foreground text-pretty">
              {dict.pipeline.lead}
            </p>
          </div>

          <div className="mt-8 grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-4">
            {ROSTRA_PILLARS.map((pillar) => {
              const copy = dict.pipeline.pillars[pillar.id];

              return (
                <Card key={pillar.id} className="gap-3">
                  <CardHeader className="gap-1.5">
                    <span className="font-mono text-xs font-medium text-muted-foreground tabular-nums">
                      {pillar.index}
                    </span>
                    <CardTitle className="text-base leading-snug">{copy.title}</CardTitle>
                  </CardHeader>
                  <CardContent>
                    <p className="text-sm leading-relaxed text-muted-foreground">{copy.body}</p>
                  </CardContent>
                </Card>
              );
            })}
          </div>
        </div>
      </section>

      <section
        id="contract"
        aria-labelledby="contract-heading"
        className="scroll-mt-20 border-t border-border bg-muted/20"
      >
        <div className="mx-auto w-full max-w-6xl px-4 py-14 sm:px-6 sm:py-18">
          <div className="max-w-2xl">
            <h2
              id="contract-heading"
              className="text-2xl font-semibold tracking-[-0.02em] text-foreground text-balance sm:text-3xl"
            >
              {dict.contract.heading}
            </h2>
            <p className="mt-3 text-[0.9375rem] leading-relaxed text-muted-foreground text-pretty">
              {dict.contract.lead}
            </p>
          </div>

          <div className="mt-8 grid grid-cols-1 gap-6 lg:grid-cols-2">
            <Card className="gap-4">
              <CardHeader className="gap-1.5">
                <CardTitle className="text-base">{dict.contract.controlPackHeading}</CardTitle>
                <p className="text-xs leading-relaxed text-muted-foreground">
                  {dict.contract.controlPackLead}
                </p>
              </CardHeader>
              <CardContent>
                <ul className="divide-y divide-border rounded-lg border border-border bg-background/60">
                  {ROSTRA_CONTROL_PACK_ENTRIES.map((entry) => (
                    <li
                      key={entry.path}
                      className="flex flex-col gap-1 px-3.5 py-2.5 sm:flex-row sm:items-baseline sm:justify-between sm:gap-4"
                    >
                      <code className="shrink-0 font-mono text-xs font-medium text-foreground">
                        {entry.path}
                      </code>
                      <span className="text-xs text-muted-foreground">
                        {dict.contract.controlPackKinds[entry.kind]}
                      </span>
                    </li>
                  ))}
                </ul>
              </CardContent>
            </Card>

            <Card className="gap-4">
              <CardHeader className="gap-1.5">
                <CardTitle className="text-base">{dict.contract.exitCodesHeading}</CardTitle>
              </CardHeader>
              <CardContent>
                <div className="overflow-x-auto rounded-lg border border-border bg-background/60">
                  <Table className="my-0 min-w-[420px]">
                    <TableHeader className="bg-muted/40">
                      <TableRow>
                        <TableHead className="px-3 py-2 font-mono text-xs font-semibold">
                          {dict.contract.exitCodeCol}
                        </TableHead>
                        <TableHead className="px-3 py-2 font-mono text-xs font-semibold">
                          {dict.contract.meaningCol}
                        </TableHead>
                        <TableHead className="px-3 py-2 font-mono text-xs font-semibold">
                          {dict.contract.detailCol}
                        </TableHead>
                      </TableRow>
                    </TableHeader>
                    <TableBody>
                      {ROSTRA_EXIT_CODES.map((row) => {
                        const copy = dict.contract.exitCodes[row.key];

                        return (
                          <TableRow key={row.code}>
                            <TableCell className="px-3 py-2 align-top">
                              {renderExitCodeBadge(row.code, row.tone)}
                            </TableCell>
                            <TableCell className="px-3 py-2 align-top text-xs font-medium text-foreground whitespace-nowrap">
                              {copy.meaning}
                            </TableCell>
                            <TableCell className="px-3 py-2 align-top text-xs leading-relaxed text-muted-foreground">
                              {copy.detail}
                            </TableCell>
                          </TableRow>
                        );
                      })}
                    </TableBody>
                  </Table>
                </div>
              </CardContent>
            </Card>
          </div>
        </div>
      </section>

      <section
        id="install"
        aria-labelledby="install-heading"
        className="scroll-mt-20 border-t border-border bg-background"
      >
        <div className="mx-auto w-full max-w-6xl px-4 py-14 sm:px-6 sm:py-20">
          <div className="max-w-2xl">
            <h2
              id="install-heading"
              className="text-2xl font-semibold tracking-[-0.02em] text-foreground text-balance sm:text-3xl"
            >
              {dict.install.heading}
            </h2>
            <p className="mt-3 text-[0.9375rem] leading-relaxed text-muted-foreground text-pretty">
              {dict.install.lead}
            </p>
          </div>

          <div className="mt-8">
            <RostraInstaller locale={locale} />
          </div>

          <div className="mt-8">
            <p className="font-mono text-xs font-medium text-muted-foreground">
              {dict.install.docsLinksHeading}
            </p>
            <div className="mt-3 grid grid-cols-1 gap-2.5 sm:grid-cols-2 lg:grid-cols-4">
              {docsLinks.map((link) => (
                <a
                  key={link.href}
                  href={link.href}
                  className="group flex min-h-10 items-center justify-between gap-2 rounded-lg border border-border bg-card px-3.5 py-2.5 text-sm font-medium text-foreground transition-colors hover:bg-muted focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring"
                >
                  <span>{link.label}</span>
                  <ArrowRightIcon
                    className="size-3.5 shrink-0 text-muted-foreground transition-transform group-hover:translate-x-0.5 group-hover:text-foreground"
                    aria-hidden="true"
                  />
                </a>
              ))}
            </div>
          </div>
        </div>
      </section>
    </div>
  );
}
