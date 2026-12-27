import { useCallback, useRef, useState } from 'react';
import { Button } from '@/components/ui/button';
import type { ControlPackChannel, ShowcaseExample } from '@/data/showcase';
import type { ShowcaseDictionary } from '@/i18n/dictionaries/showcase';
import { cn } from '@/lib/utils';

type InspectorView = 'single' | 'split' | 'grid';

export interface ChannelInspectorProps {
  readonly example: ShowcaseExample;
  readonly keyframeIndex: number;
  readonly onKeyframeIndexChange: (next: number) => void;
  readonly activeChannel: ControlPackChannel;
  readonly onActiveChannelChange: (ch: ControlPackChannel) => void;
  readonly leftChannel: ControlPackChannel;
  readonly onLeftChannelChange: (ch: ControlPackChannel) => void;
  readonly rightChannel: ControlPackChannel;
  readonly onRightChannelChange: (ch: ControlPackChannel) => void;
  readonly dict: ShowcaseDictionary;
}

export function ChannelInspector({
  example,
  keyframeIndex,
  onKeyframeIndexChange,
  activeChannel,
  onActiveChannelChange,
  leftChannel,
  onLeftChannelChange,
  rightChannel,
  onRightChannelChange,
  dict,
}: ChannelInspectorProps) {
  const [viewMode, setViewMode] = useState<InspectorView>('single');
  const [splitPercent, setSplitPercent] = useState(50);
  const splitBoxRef = useRef<HTMLDivElement | null>(null);
  const draggingRef = useRef(false);

  const keyframe = example.keyframes[keyframeIndex] ?? example.keyframes[0];
  const isPortrait = example.aspectRatio === '9:16';
  const itemTitle = dict.examples[example.slug]?.title ?? example.slug;

  const updateSplitFromClientX = useCallback((clientX: number) => {
    const rect = splitBoxRef.current?.getBoundingClientRect();
    if (!rect || rect.width <= 0) {
      return;
    }
    const pct = ((clientX - rect.left) / rect.width) * 100;
    setSplitPercent(Math.round(Math.max(0, Math.min(100, pct))));
  }, []);

  if (!keyframe) {
    return null;
  }

  const singleUrl = keyframe.channels[activeChannel] ?? keyframe.channels.beauty ?? '';
  const leftUrl = keyframe.channels[leftChannel] ?? keyframe.channels.beauty ?? '';
  const rightUrl = keyframe.channels[rightChannel] ?? keyframe.channels.beauty ?? '';
  const keyframeLabel = dict.inspector.keyframeOf
    .replace('{current}', String(keyframeIndex + 1))
    .replace('{total}', String(example.keyframes.length));

  return (
    <div className="flex flex-col gap-3">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div
          role="group"
          aria-label={dict.inspector.viewModeAria}
          className="inline-flex items-center gap-1 rounded-lg bg-muted p-0.5"
        >
          {(
            [
              ['single', dict.inspector.singleView],
              ['split', dict.inspector.splitView],
              ['grid', dict.inspector.gridView],
            ] as const
          ).map(([id, label]) => (
            <Button
              key={id}
              type="button"
              size="xs"
              variant={viewMode === id ? 'secondary' : 'ghost'}
              aria-pressed={viewMode === id}
              onClick={() => {
                setViewMode(id);
              }}
              className={cn(viewMode === id && 'bg-background text-foreground shadow-xs')}
            >
              {label}
            </Button>
          ))}
        </div>

        {viewMode === 'single' && (
          <div className="flex flex-wrap items-center gap-1">
            {example.channels.map((ch) => (
              <Button
                key={ch}
                type="button"
                size="xs"
                variant={activeChannel === ch ? 'default' : 'outline'}
                aria-pressed={activeChannel === ch}
                onClick={() => {
                  onActiveChannelChange(ch);
                }}
              >
                {dict.channels[ch]}
              </Button>
            ))}
          </div>
        )}

        {viewMode === 'split' && (
          <div className="flex flex-wrap items-center gap-2 text-xs">
            <div className="flex items-center gap-1">
              <span className="font-mono text-muted-foreground">{dict.inspector.leftChannel}:</span>
              {example.channels.map((ch) => (
                <Button
                  key={`l-${ch}`}
                  type="button"
                  size="xs"
                  variant={leftChannel === ch ? 'default' : 'outline'}
                  aria-pressed={leftChannel === ch}
                  onClick={() => {
                    onLeftChannelChange(ch);
                  }}
                >
                  {dict.channels[ch]}
                </Button>
              ))}
            </div>
            <div className="flex items-center gap-1">
              <span className="font-mono text-muted-foreground">
                {dict.inspector.rightChannel}:
              </span>
              {example.channels.map((ch) => (
                <Button
                  key={`r-${ch}`}
                  type="button"
                  size="xs"
                  variant={rightChannel === ch ? 'default' : 'outline'}
                  aria-pressed={rightChannel === ch}
                  onClick={() => {
                    onRightChannelChange(ch);
                  }}
                >
                  {dict.channels[ch]}
                </Button>
              ))}
            </div>
          </div>
        )}
      </div>

      {viewMode === 'single' && (
        <div
          className={cn(
            'relative overflow-hidden rounded-xl border border-border bg-background',
            isPortrait ? 'mx-auto max-h-[70vh] max-w-sm aspect-[9/16]' : 'aspect-video w-full',
          )}
        >
          <img
            src={singleUrl}
            alt={`${itemTitle} — ${dict.channels[activeChannel]} (frame ${keyframe.frameNumber})`}
            className="h-full w-full object-contain"
          />
          <span className="pointer-events-none absolute top-2.5 left-2.5 rounded-md border border-border bg-background/85 px-2 py-0.5 font-mono text-xs text-foreground backdrop-blur-sm">
            {dict.channels[activeChannel]}
          </span>
        </div>
      )}

      {viewMode === 'split' && (
        <div
          ref={splitBoxRef}
          className={cn(
            'relative select-none overflow-hidden rounded-xl border border-border bg-background touch-pan-y',
            isPortrait ? 'mx-auto max-h-[70vh] max-w-sm aspect-[9/16]' : 'aspect-video w-full',
          )}
          onPointerDown={(event) => {
            draggingRef.current = true;
            event.currentTarget.setPointerCapture(event.pointerId);
            updateSplitFromClientX(event.clientX);
          }}
          onPointerMove={(event) => {
            if (draggingRef.current) {
              updateSplitFromClientX(event.clientX);
            }
          }}
          onPointerUp={() => {
            draggingRef.current = false;
          }}
          onPointerCancel={() => {
            draggingRef.current = false;
          }}
        >
          <img
            src={rightUrl}
            alt={`${itemTitle} — ${dict.channels[rightChannel]}`}
            draggable={false}
            className="h-full w-full object-contain"
          />
          <img
            src={leftUrl}
            alt={`${itemTitle} — ${dict.channels[leftChannel]}`}
            draggable={false}
            style={{ clipPath: `inset(0 ${String(100 - splitPercent)}% 0 0)` }}
            className="pointer-events-none absolute inset-0 h-full w-full object-contain"
          />
          <span className="pointer-events-none absolute top-2.5 left-2.5 rounded-md border border-border bg-background/85 px-2 py-0.5 font-mono text-xs text-foreground backdrop-blur-sm">
            {dict.channels[leftChannel]}
          </span>
          <span className="pointer-events-none absolute top-2.5 right-2.5 rounded-md border border-border bg-background/85 px-2 py-0.5 font-mono text-xs text-foreground backdrop-blur-sm">
            {dict.channels[rightChannel]}
          </span>
          <div
            role="slider"
            tabIndex={0}
            aria-label={dict.inspector.splitSliderAria}
            aria-valuemin={0}
            aria-valuemax={100}
            aria-valuenow={splitPercent}
            style={{ left: `${String(splitPercent)}%` }}
            onKeyDown={(event) => {
              if (event.key === 'ArrowLeft') {
                event.preventDefault();
                setSplitPercent((prev) => Math.max(0, prev - 5));
              } else if (event.key === 'ArrowRight') {
                event.preventDefault();
                setSplitPercent((prev) => Math.min(100, prev + 5));
              } else if (event.key === 'Home') {
                event.preventDefault();
                setSplitPercent(0);
              } else if (event.key === 'End') {
                event.preventDefault();
                setSplitPercent(100);
              }
            }}
            className="group absolute inset-y-0 z-10 flex w-6 -translate-x-1/2 cursor-ew-resize items-center justify-center outline-none"
          >
            <span
              aria-hidden="true"
              className="h-full w-0.5 bg-foreground ring-1 ring-background/70"
            />
            <span
              aria-hidden="true"
              className="absolute flex size-7 items-center justify-center rounded-full border border-border bg-background font-mono text-[0.6875rem] text-foreground shadow-md group-focus-visible:ring-2 group-focus-visible:ring-ring group-focus-visible:ring-offset-2 group-focus-visible:ring-offset-background"
            >
              ↔
            </span>
          </div>
        </div>
      )}

      {viewMode === 'grid' && (
        <div
          className={cn(
            'grid gap-3',
            example.channels.length <= 2
              ? 'grid-cols-1 sm:grid-cols-2'
              : 'grid-cols-1 sm:grid-cols-2 lg:grid-cols-3',
          )}
        >
          {example.channels.map((ch) => (
            <div key={ch} className="overflow-hidden rounded-lg border border-border bg-background">
              <div className="flex items-center justify-between border-b border-border bg-muted/40 px-2.5 py-1">
                <span className="font-mono text-xs font-medium text-foreground">
                  {dict.channels[ch]}
                </span>
                <span className="font-mono text-[0.6875rem] text-muted-foreground tabular-nums">
                  #{keyframe.frameNumber}
                </span>
              </div>
              <img
                src={keyframe.channels[ch] ?? ''}
                alt={`${itemTitle} — ${dict.channels[ch]}`}
                className={cn(
                  'w-full object-contain',
                  isPortrait ? 'aspect-[9/16] max-h-64' : 'aspect-video',
                )}
              />
            </div>
          ))}
        </div>
      )}

      <div className="flex flex-col gap-1.5 rounded-lg border border-border bg-card px-3.5 py-2.5">
        <div className="flex items-center justify-between gap-2 text-xs">
          <span className="font-mono font-medium text-foreground">
            {dict.inspector.keyframeLabel} {keyframeLabel}
          </span>
          <span className="font-mono text-muted-foreground tabular-nums">
            f{keyframe.frameNumber} · {keyframe.shotId}
          </span>
        </div>
        <input
          type="range"
          min={0}
          max={Math.max(0, example.keyframes.length - 1)}
          step={1}
          value={keyframeIndex}
          aria-label={dict.inspector.keyframeSliderAria}
          onChange={(event) => {
            onKeyframeIndexChange(Number(event.target.value));
          }}
          className="h-2 w-full cursor-pointer accent-foreground"
        />
      </div>
    </div>
  );
}
