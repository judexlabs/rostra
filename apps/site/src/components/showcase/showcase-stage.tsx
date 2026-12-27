import { useEffect, useState } from 'react';
import type { ShowcaseExample } from '@/data/showcase';
import type { ShowcaseDictionary } from '@/i18n/dictionaries/showcase';
import { cn } from '@/lib/utils';

export type StageMode = 'playback' | 'channels' | 'turntable' | 'fourView';

export interface ShowcaseStageProps {
  readonly example: ShowcaseExample;
  readonly mode: StageMode;
  readonly dict: ShowcaseDictionary;
  readonly children?: React.ReactNode;
}

export function ShowcaseStage({ example, mode, dict, children }: ShowcaseStageProps) {
  const [prefersReducedMotion, setPrefersReducedMotion] = useState(false);

  useEffect(() => {
    if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') {
      return;
    }
    const query = window.matchMedia('(prefers-reduced-motion: reduce)');
    setPrefersReducedMotion(query.matches);
    const onChange = (event: MediaQueryListEvent) => {
      setPrefersReducedMotion(event.matches);
    };
    query.addEventListener('change', onChange);
    return () => {
      query.removeEventListener('change', onChange);
    };
  }, []);

  const isPortrait = example.aspectRatio === '9:16';
  const itemCopy = dict.examples[example.slug];

  if (mode !== 'playback') {
    return <div className="flex flex-col gap-3">{children}</div>;
  }

  return (
    <div
      className={cn(
        'relative flex w-full items-center justify-center overflow-hidden rounded-xl border border-border bg-muted/40',
        isPortrait ? 'mx-auto max-h-[70vh] max-w-sm aspect-[9/16]' : 'aspect-video',
      )}
    >
      <video
        key={example.media.videoUrl}
        src={example.media.videoUrl}
        poster={example.media.posterUrl}
        autoPlay={!prefersReducedMotion}
        loop
        muted
        playsInline
        controls
        preload="metadata"
        aria-label={itemCopy?.title ?? example.slug}
        className="h-full w-full bg-background object-contain"
      />
    </div>
  );
}
