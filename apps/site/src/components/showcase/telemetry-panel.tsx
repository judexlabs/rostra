import { DownloadIcon } from 'lucide-react';
import { CopyButton } from '@/components/shell/copy-button';
import { buttonVariants } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import type { ShowcaseExample, ShowcaseKeyframe } from '@/data/showcase';
import { getCommonDictionary } from '@/i18n/dictionaries/common';
import type { ShowcaseDictionary } from '@/i18n/dictionaries/showcase';
import type { Locale } from '@/i18n/locales';
import { cn } from '@/lib/utils';

export interface TelemetryPanelProps {
  readonly example: ShowcaseExample;
  readonly keyframe: ShowcaseKeyframe | undefined;
  readonly locale: Locale;
  readonly dict: ShowcaseDictionary;
}

function formatBytes(bytes: number): string {
  if (bytes < 1024) {
    return `${String(bytes)} B`;
  }
  if (bytes < 1024 * 1024) {
    return `${(bytes / 1024).toFixed(0)} KB`;
  }
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

export function TelemetryPanel({ example, keyframe, locale, dict }: TelemetryPanelProps) {
  const common = getCommonDictionary(locale);
  const hash = keyframe?.blake3Hash ?? '';
  const shortHash = hash.length > 14 ? `${hash.slice(0, 6)}…${hash.slice(-4)}` : hash;
  const srcShort = `${example.sourceSha256.slice(0, 8)}…${example.sourceSha256.slice(-4)}`;
  const camPos = keyframe
    ? keyframe.camera.position.map((v) => v.toFixed(2)).join(', ')
    : '0.00, 0.00, 0.00';

  return (
    <Card className="h-fit gap-3">
      <CardHeader className="pb-0">
        <CardTitle className="font-mono text-xs font-semibold tracking-wide text-muted-foreground uppercase">
          {dict.telemetry.heading}
        </CardTitle>
      </CardHeader>
      <CardContent className="flex flex-col gap-3 text-xs">
        <dl className="divide-y divide-border rounded-lg border border-border bg-background/60">
          <div className="flex items-center justify-between gap-3 px-3 py-2">
            <dt className="shrink-0 whitespace-nowrap text-muted-foreground">
              {dict.telemetry.frame}
            </dt>
            <dd className="text-right font-mono font-medium whitespace-nowrap text-foreground tabular-nums">
              #{keyframe?.frameNumber ?? 1} / {example.totalFrames}
            </dd>
          </div>
          <div className="flex items-center justify-between gap-3 px-3 py-2">
            <dt className="shrink-0 whitespace-nowrap text-muted-foreground">
              {dict.telemetry.shot}
            </dt>
            <dd className="text-right font-mono whitespace-nowrap text-foreground">
              {keyframe?.shotId ?? 'shot_01'}
            </dd>
          </div>
          <div className="flex items-center justify-between gap-3 px-3 py-2">
            <dt className="shrink-0 whitespace-nowrap text-muted-foreground">
              {dict.telemetry.resolution}
            </dt>
            <dd className="text-right font-mono whitespace-nowrap text-foreground tabular-nums">
              {example.resolution[0]}×{example.resolution[1]} · {example.fps} fps
            </dd>
          </div>
          <div className="flex items-center justify-between gap-3 px-3 py-2">
            <dt className="shrink-0 whitespace-nowrap text-muted-foreground">
              {dict.telemetry.look}
            </dt>
            <dd className="text-right font-mono whitespace-nowrap text-foreground">
              {example.lookPreset}
            </dd>
          </div>
          <div className="flex items-center justify-between gap-3 px-3 py-2">
            <dt className="shrink-0 whitespace-nowrap text-muted-foreground">
              {dict.telemetry.backend}
            </dt>
            <dd className="text-right font-mono whitespace-nowrap text-foreground">
              {example.backend}
            </dd>
          </div>
          <div className="flex items-center justify-between gap-3 px-3 py-2">
            <dt className="shrink-0 whitespace-nowrap text-muted-foreground">
              {dict.telemetry.camera}
            </dt>
            <dd className="text-right font-mono whitespace-nowrap text-foreground tabular-nums">
              [{camPos}]
            </dd>
          </div>
          <div className="flex items-center justify-between gap-3 px-3 py-2">
            <dt className="shrink-0 whitespace-nowrap text-muted-foreground">
              {dict.telemetry.fov}
            </dt>
            <dd className="text-right font-mono whitespace-nowrap text-foreground tabular-nums">
              {keyframe?.camera.mode === 'orthographic'
                ? 'ortho'
                : `${String(keyframe?.camera.fovDeg ?? 0)}°`}
            </dd>
          </div>
          <div className="flex items-center justify-between gap-3 px-3 py-2">
            <dt className="shrink-0 whitespace-nowrap text-muted-foreground">
              {dict.telemetry.pose}
            </dt>
            <dd className="text-right font-mono text-foreground tabular-nums">
              {keyframe && keyframe.pose.actorCount > 0
                ? `${String(keyframe.pose.actorCount)} ${keyframe.pose.actorCount === 1 ? dict.telemetry.actorUnit : dict.telemetry.actorsUnit} · ${String(keyframe.pose.visibleKeypoints)} ${dict.telemetry.keypointsUnit}`
                : dict.telemetry.poseNone}
            </dd>
          </div>
          <div className="flex items-center justify-between gap-2 px-3 py-2">
            <dt className="shrink-0 whitespace-nowrap text-muted-foreground">
              {dict.telemetry.blake3}
            </dt>
            <dd className="flex shrink-0 items-center gap-1">
              <code
                data-testid="telemetry-blake3"
                className="font-mono text-[0.6875rem] whitespace-nowrap text-foreground tabular-nums"
                title={hash}
              >
                {shortHash}
              </code>
              {hash.length > 0 && (
                <CopyButton
                  text={hash}
                  size="xs"
                  variant="ghost"
                  label={common.copy.label}
                  copiedLabel={common.copy.copied}
                  errorLabel={common.copy.error}
                  aria-label={dict.telemetry.copyHash}
                />
              )}
            </dd>
          </div>
          <div className="flex items-center justify-between gap-3 px-3 py-2">
            <dt className="shrink-0 whitespace-nowrap text-muted-foreground">
              {dict.telemetry.sourceHash}
            </dt>
            <dd className="text-right font-mono text-[0.6875rem] whitespace-nowrap text-muted-foreground tabular-nums">
              {srcShort}
            </dd>
          </div>
        </dl>

        {example.media.glbUrl && (
          <a
            href={example.media.glbUrl}
            download={`${example.slug}.glb`}
            className={cn(
              buttonVariants({ variant: 'outline', size: 'sm' }),
              'w-full justify-center gap-2',
            )}
          >
            <DownloadIcon className="size-3.5" aria-hidden="true" />
            <span>
              {dict.telemetry.downloadGlb}
              {example.media.glbBytes !== undefined
                ? ` (${formatBytes(example.media.glbBytes)})`
                : ''}
            </span>
          </a>
        )}
      </CardContent>
    </Card>
  );
}
