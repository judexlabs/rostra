import { useEffect, useMemo, useState } from 'react';
import { ChannelInspector } from '@/components/showcase/channel-inspector';
import { ShowcaseStage, type StageMode } from '@/components/showcase/showcase-stage';
import { SourceTabs } from '@/components/showcase/source-tabs';
import { TelemetryPanel } from '@/components/showcase/telemetry-panel';
import { TurntableViewer } from '@/components/showcase/turntable-viewer';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import {
  getShowcaseExample,
  SHOWCASE_MANIFEST,
  type ControlPackChannel,
  type ShowcaseCategory,
  type ShowcaseExample,
} from '@/data/showcase';
import { getShowcaseDictionary } from '@/i18n/dictionaries/showcase';
import type { Locale } from '@/i18n/locales';
import { cn } from '@/lib/utils';

type FilterCategory = 'all' | ShowcaseCategory;

export interface ShowcasePageProps {
  readonly locale: Locale;
}

function supportedModes(example: ShowcaseExample): readonly StageMode[] {
  const modes: StageMode[] = ['playback', 'channels'];
  if ((example.media.turntableUrls?.length ?? 0) > 0) {
    modes.push('turntable');
  }
  if (example.media.fourViewUrl) {
    modes.push('fourView');
  }
  return modes;
}

const SHOWCASE_EXAMPLES = SHOWCASE_MANIFEST.examples;

export function ShowcasePage({ locale }: ShowcasePageProps) {
  const dict = getShowcaseDictionary(locale);
  const [filter, setFilter] = useState<FilterCategory>('all');
  const [activeSlug, setActiveSlug] = useState<string>(() => SHOWCASE_EXAMPLES[0]?.slug ?? '');
  const [mode, setMode] = useState<StageMode>('playback');
  const [keyframeIndex, setKeyframeIndex] = useState(0);
  const [activeChannel, setActiveChannel] = useState<ControlPackChannel>('beauty');
  const [leftChannel, setLeftChannel] = useState<ControlPackChannel>('beauty');
  const [rightChannel, setRightChannel] = useState<ControlPackChannel>('mask');

  useEffect(() => {
    if (typeof window === 'undefined') {
      return;
    }
    const requested = new URLSearchParams(window.location.search).get('example');
    if (requested) {
      const matched = getShowcaseExample(requested);
      setActiveSlug(matched.slug);
    }
  }, []);

  const filtered = useMemo(() => {
    if (filter === 'all') {
      return SHOWCASE_EXAMPLES;
    }
    return SHOWCASE_EXAMPLES.filter((item) => item.category === filter);
  }, [filter]);

  const activeExample = useMemo(() => getShowcaseExample(activeSlug), [activeSlug]);

  const selectExample = (next: ShowcaseExample) => {
    setActiveSlug(next.slug);
    setKeyframeIndex(0);
    const validChannels = next.channels;
    setActiveChannel(validChannels[0] ?? 'beauty');
    setLeftChannel(validChannels[0] ?? 'beauty');
    setRightChannel(validChannels[1] ?? validChannels[0] ?? 'beauty');
    if (!supportedModes(next).includes(mode)) {
      setMode('playback');
    }
    if (typeof window !== 'undefined') {
      const url = new URL(window.location.href);
      url.searchParams.set('example', next.slug);
      window.history.replaceState({}, '', url);
    }
  };

  const handleFilterChange = (nextFilter: FilterCategory) => {
    setFilter(nextFilter);
    const nextList =
      nextFilter === 'all'
        ? SHOWCASE_EXAMPLES
        : SHOWCASE_EXAMPLES.filter((item) => item.category === nextFilter);
    if (nextList.length > 0 && !nextList.some((item) => item.slug === activeExample.slug)) {
      const fallback = nextList[0];
      if (fallback) {
        selectExample(fallback);
      }
    }
  };

  const activeModes = supportedModes(activeExample);
  const currentKeyframe = activeExample.keyframes[keyframeIndex] ?? activeExample.keyframes[0];
  const itemCopy = dict.examples[activeExample.slug];
  const sizeMb = (SHOWCASE_MANIFEST.totalAssetBytes / (1024 * 1024)).toFixed(2);
  const statsText = dict.statsTemplate
    .replace('{count}', String(SHOWCASE_EXAMPLES.length))
    .replace('{sizeMb}', sizeMb);

  const counts: Record<FilterCategory, number> = {
    all: SHOWCASE_EXAMPLES.length,
    '2d': SHOWCASE_EXAMPLES.filter((e) => e.category === '2d').length,
    '3d': SHOWCASE_EXAMPLES.filter((e) => e.category === '3d').length,
    hybrid: SHOWCASE_EXAMPLES.filter((e) => e.category === 'hybrid').length,
  };

  const modeLabels: Record<StageMode, string> = {
    playback: dict.modes.playback,
    channels: dict.modes.channels,
    turntable: dict.modes.turntable,
    fourView: dict.modes.fourView,
  };

  return (
    <div
      data-pagefind-body
      className="mx-auto flex w-full max-w-6xl flex-col gap-8 px-4 py-10 sm:px-6 sm:py-14"
    >
      <section className="flex flex-col gap-4">
        <Badge variant="outline" className="w-fit font-mono text-xs font-normal tabular-nums">
          {statsText}
        </Badge>
        <h1 className="text-[clamp(1.875rem,3.6vw,2.75rem)] leading-[1.12] font-semibold tracking-[-0.025em] text-foreground text-balance">
          {dict.heading}
        </h1>
        <p className="max-w-[66ch] text-sm leading-relaxed text-muted-foreground sm:text-[0.9375rem]">
          {dict.lead}
        </p>

        <div
          role="group"
          aria-label={dict.filtersAria}
          className="flex flex-wrap items-center gap-2 pt-1"
        >
          {(['all', '2d', '3d', 'hybrid'] as const).map((cat) => (
            <Button
              key={cat}
              type="button"
              size="sm"
              variant={filter === cat ? 'default' : 'outline'}
              aria-pressed={filter === cat}
              onClick={() => {
                handleFilterChange(cat);
              }}
              className="tabular-nums"
            >
              {dict.categories[cat]} ({counts[cat]})
            </Button>
          ))}
        </div>
      </section>

      <section
        aria-label={dict.selectorAria}
        className="grid grid-cols-2 gap-3 sm:grid-cols-3 lg:grid-cols-5"
      >
        {filtered.map((item) => {
          const selected = item.slug === activeExample.slug;
          const copy = dict.examples[item.slug];
          return (
            <button
              key={item.slug}
              type="button"
              aria-pressed={selected}
              onClick={() => {
                selectExample(item);
              }}
              className={cn(
                'group flex flex-col overflow-hidden rounded-xl border bg-card text-left transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring',
                selected
                  ? 'border-foreground ring-1 ring-foreground'
                  : 'border-border hover:border-foreground/40',
              )}
            >
              <div className="relative aspect-video w-full overflow-hidden bg-muted/40">
                <img
                  src={item.media.posterUrl}
                  alt={copy?.title ?? item.slug}
                  loading="lazy"
                  className="h-full w-full object-cover transition-transform duration-200 group-hover:scale-[1.03]"
                />
                <span className="absolute right-1.5 bottom-1.5 rounded bg-background/85 px-1.5 py-0.5 font-mono text-[0.625rem] text-foreground tabular-nums backdrop-blur-sm">
                  {item.aspectRatio}
                </span>
              </div>
              <div className="flex flex-col gap-1 p-2.5">
                <span className="line-clamp-1 text-xs font-medium text-foreground">
                  {copy?.title ?? item.slug}
                </span>
                <span className="font-mono text-[0.6875rem] text-muted-foreground">
                  {item.profile}
                </span>
              </div>
            </button>
          );
        })}
      </section>

      <section className="flex flex-col gap-4 border-t border-border pt-6">
        <div className="flex flex-col gap-3 sm:flex-row sm:items-end sm:justify-between">
          <div className="max-w-2xl">
            <h2 className="text-xl font-semibold tracking-tight text-foreground sm:text-2xl">
              {itemCopy?.title ?? activeExample.slug}
            </h2>
            <p className="mt-1.5 text-sm leading-relaxed text-muted-foreground">
              {itemCopy?.summary}
            </p>
          </div>

          <div
            role="group"
            aria-label={dict.modesAria}
            className="flex flex-wrap items-center gap-1 rounded-lg bg-muted p-0.5"
          >
            {activeModes.map((m) => (
              <Button
                key={m}
                type="button"
                size="sm"
                variant={mode === m ? 'secondary' : 'ghost'}
                aria-pressed={mode === m}
                onClick={() => {
                  setMode(m);
                }}
                className={cn(mode === m && 'bg-background text-foreground shadow-xs')}
              >
                {modeLabels[m]}
              </Button>
            ))}
          </div>
        </div>

        <div className="grid grid-cols-1 gap-5 lg:grid-cols-[minmax(0,1fr)_320px]">
          <ShowcaseStage example={activeExample} mode={mode} dict={dict}>
            {mode === 'channels' && (
              <ChannelInspector
                example={activeExample}
                keyframeIndex={keyframeIndex}
                onKeyframeIndexChange={setKeyframeIndex}
                activeChannel={activeChannel}
                onActiveChannelChange={setActiveChannel}
                leftChannel={leftChannel}
                onLeftChannelChange={setLeftChannel}
                rightChannel={rightChannel}
                onRightChannelChange={setRightChannel}
                dict={dict}
              />
            )}
            {mode === 'turntable' && <TurntableViewer example={activeExample} dict={dict} />}
            {mode === 'fourView' && activeExample.media.fourViewUrl && (
              <div className="flex flex-col gap-2">
                <div className="overflow-hidden rounded-xl border border-border bg-background">
                  <img
                    src={activeExample.media.fourViewUrl}
                    alt={`${itemCopy?.title ?? activeExample.slug} — ${dict.fourView.altSuffix}`}
                    className="w-full object-contain"
                  />
                </div>
                <p className="font-mono text-xs text-muted-foreground">{dict.fourView.caption}</p>
              </div>
            )}
          </ShowcaseStage>

          <TelemetryPanel
            example={activeExample}
            keyframe={currentKeyframe}
            locale={locale}
            dict={dict}
          />
        </div>
      </section>

      <section className="border-t border-border pt-6">
        <SourceTabs example={activeExample} locale={locale} dict={dict} />
      </section>
    </div>
  );
}
