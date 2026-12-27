import { useRef, useState } from 'react';
import type { ShowcaseExample } from '@/data/showcase';
import type { ShowcaseDictionary } from '@/i18n/dictionaries/showcase';

export interface TurntableViewerProps {
  readonly example: ShowcaseExample;
  readonly dict: ShowcaseDictionary;
}

export function TurntableViewer({ example, dict }: TurntableViewerProps) {
  const urls = example.media.turntableUrls ?? [];
  const [frameIdx, setFrameIdx] = useState(0);
  const dragStartRef = useRef<{ x: number; idx: number } | null>(null);

  if (urls.length === 0) {
    return null;
  }

  const count = urls.length;
  const currentUrl = urls[frameIdx] ?? urls[0];
  const angleDeg = Math.round((frameIdx / count) * 360);
  const itemTitle = dict.examples[example.slug]?.title ?? example.slug;

  return (
    <div className="flex flex-col gap-3">
      <div
        className="relative aspect-video w-full cursor-grab overflow-hidden rounded-xl border border-border bg-background select-none active:cursor-grabbing touch-pan-y"
        onPointerDown={(event) => {
          dragStartRef.current = { x: event.clientX, idx: frameIdx };
          event.currentTarget.setPointerCapture(event.pointerId);
        }}
        onPointerMove={(event) => {
          const start = dragStartRef.current;
          if (!start) {
            return;
          }
          const deltaSteps = Math.round((event.clientX - start.x) / 14);
          const next = (((start.idx + deltaSteps) % count) + count) % count;
          setFrameIdx(next);
        }}
        onPointerUp={() => {
          dragStartRef.current = null;
        }}
        onPointerCancel={() => {
          dragStartRef.current = null;
        }}
      >
        <img
          src={currentUrl}
          alt={`${itemTitle} — ${dict.turntable.angleLabel} ${String(angleDeg)}°`}
          draggable={false}
          className="h-full w-full object-contain"
        />
        <span className="pointer-events-none absolute top-2.5 right-2.5 rounded-md border border-border bg-background/85 px-2 py-0.5 font-mono text-xs text-foreground tabular-nums backdrop-blur-sm">
          {String(angleDeg)}°
        </span>
      </div>

      <div className="flex flex-col gap-1.5 rounded-lg border border-border bg-card px-3.5 py-2.5">
        <div className="flex items-center justify-between gap-2 text-xs">
          <span className="text-muted-foreground">{dict.turntable.hint}</span>
          <span className="shrink-0 font-mono font-medium text-foreground tabular-nums">
            {dict.turntable.angleLabel} {String(angleDeg)}°
          </span>
        </div>
        <input
          type="range"
          min={0}
          max={count - 1}
          step={1}
          value={frameIdx}
          aria-label={dict.turntable.sliderAria}
          onChange={(event) => {
            setFrameIdx(Number(event.target.value));
          }}
          className="h-2 w-full cursor-pointer accent-foreground"
        />
      </div>
    </div>
  );
}
