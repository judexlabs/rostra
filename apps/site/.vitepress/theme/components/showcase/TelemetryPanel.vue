<script setup lang="ts">
import { Check, Copy, Download } from 'lucide-vue-next';
import { computed, onBeforeUnmount, ref } from 'vue';
import type { ShowcaseExample, ShowcaseKeyframe } from '../../../../src/data/showcase.ts';
import type { ShowcaseDictionary } from '../../../../src/i18n/dictionaries/showcase.ts';
import type { Locale } from '../../../../src/i18n/locales.ts';

const props = defineProps<{
  example: ShowcaseExample;
  keyframe: ShowcaseKeyframe | undefined;
  locale: Locale;
  dict: ShowcaseDictionary;
}>();

const copyState = ref<'idle' | 'copied' | 'error'>('idle');
let resetTimer: ReturnType<typeof setTimeout> | null = null;

onBeforeUnmount(() => {
  if (resetTimer !== null) {
    clearTimeout(resetTimer);
    resetTimer = null;
  }
});

function formatBytes(bytes: number): string {
  if (bytes < 1024) {
    return `${String(bytes)} B`;
  }
  if (bytes < 1024 * 1024) {
    return `${(bytes / 1024).toFixed(0)} KB`;
  }
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

const hash = computed(() => props.keyframe?.blake3Hash ?? '');
const shortHash = computed(() =>
  hash.value.length > 14 ? `${hash.value.slice(0, 6)}…${hash.value.slice(-4)}` : hash.value,
);
const srcShort = computed(
  () => `${props.example.sourceSha256.slice(0, 8)}…${props.example.sourceSha256.slice(-4)}`,
);
const camPos = computed(() =>
  props.keyframe
    ? props.keyframe.camera.position.map((v) => v.toFixed(2)).join(', ')
    : '0.00, 0.00, 0.00',
);
const fovText = computed(() =>
  props.keyframe?.camera.mode === 'orthographic'
    ? 'ortho'
    : `${String(props.keyframe?.camera.fovDeg ?? 0)}°`,
);
const poseText = computed(() => {
  const pose = props.keyframe?.pose;
  if (!pose || pose.actorCount <= 0) {
    return props.dict.telemetry.poseNone;
  }
  const unit =
    pose.actorCount === 1 ? props.dict.telemetry.actorUnit : props.dict.telemetry.actorsUnit;
  return `${String(pose.actorCount)} ${unit} · ${String(pose.visibleKeypoints)} ${props.dict.telemetry.keypointsUnit}`;
});

const copyLabel = computed(() => {
  if (props.locale === 'zh-cn') {
    if (copyState.value === 'copied') return '已复制';
    if (copyState.value === 'error') return '复制失败';
    return '复制';
  }
  if (copyState.value === 'copied') return 'Copied';
  if (copyState.value === 'error') return 'Copy failed';
  return 'Copy';
});

async function copyHash(): Promise<void> {
  if (hash.value.length === 0) return;
  if (resetTimer !== null) clearTimeout(resetTimer);
  try {
    await navigator.clipboard.writeText(hash.value);
    copyState.value = 'copied';
  } catch {
    copyState.value = 'error';
  }
  resetTimer = setTimeout(() => {
    copyState.value = 'idle';
    resetTimer = null;
  }, 1800);
}
</script>

<template>
  <aside
    class="flex h-fit flex-col gap-3 rounded-xl border border-solid border-border bg-card p-4 text-card-foreground"
  >
    <h3 class="m-0 font-mono text-xs font-semibold tracking-wide text-muted-foreground uppercase">
      {{ dict.telemetry.heading }}
    </h3>

    <div class="flex flex-col gap-3 text-xs">
      <dl
        class="m-0 divide-y divide-border overflow-hidden rounded-lg border border-solid border-border bg-background/60"
      >
        <div class="flex items-center justify-between gap-3 px-3 py-2">
          <dt class="shrink-0 whitespace-nowrap text-muted-foreground">
            {{ dict.telemetry.frame }}
          </dt>
          <dd
            class="m-0 text-right font-mono font-medium whitespace-nowrap text-foreground tabular-nums"
          >
            #{{ keyframe?.frameNumber ?? 1 }} / {{ example.totalFrames }}
          </dd>
        </div>

        <div class="flex items-center justify-between gap-3 px-3 py-2">
          <dt class="shrink-0 whitespace-nowrap text-muted-foreground">
            {{ dict.telemetry.shot }}
          </dt>
          <dd class="m-0 text-right font-mono whitespace-nowrap text-foreground">
            {{ keyframe?.shotId ?? 'shot_01' }}
          </dd>
        </div>

        <div class="flex items-center justify-between gap-3 px-3 py-2">
          <dt class="shrink-0 whitespace-nowrap text-muted-foreground">
            {{ dict.telemetry.resolution }}
          </dt>
          <dd class="m-0 text-right font-mono whitespace-nowrap text-foreground tabular-nums">
            {{ example.resolution[0] }}×{{ example.resolution[1] }} · {{ example.fps }} fps
          </dd>
        </div>

        <div class="flex items-center justify-between gap-3 px-3 py-2">
          <dt class="shrink-0 whitespace-nowrap text-muted-foreground">
            {{ dict.telemetry.look }}
          </dt>
          <dd class="m-0 text-right font-mono whitespace-nowrap text-foreground">
            {{ example.lookPreset }}
          </dd>
        </div>

        <div class="flex items-center justify-between gap-3 px-3 py-2">
          <dt class="shrink-0 whitespace-nowrap text-muted-foreground">
            {{ dict.telemetry.backend }}
          </dt>
          <dd class="m-0 text-right font-mono whitespace-nowrap text-foreground">
            {{ example.backend }}
          </dd>
        </div>

        <div class="flex items-center justify-between gap-3 px-3 py-2">
          <dt class="shrink-0 whitespace-nowrap text-muted-foreground">
            {{ dict.telemetry.camera }}
          </dt>
          <dd class="m-0 text-right font-mono whitespace-nowrap text-foreground tabular-nums">
            [{{ camPos }}]
          </dd>
        </div>

        <div class="flex items-center justify-between gap-3 px-3 py-2">
          <dt class="shrink-0 whitespace-nowrap text-muted-foreground">
            {{ dict.telemetry.fov }}
          </dt>
          <dd class="m-0 text-right font-mono whitespace-nowrap text-foreground tabular-nums">
            {{ fovText }}
          </dd>
        </div>

        <div class="flex items-center justify-between gap-3 px-3 py-2">
          <dt class="shrink-0 whitespace-nowrap text-muted-foreground">
            {{ dict.telemetry.pose }}
          </dt>
          <dd class="m-0 text-right font-mono text-foreground tabular-nums">
            {{ poseText }}
          </dd>
        </div>

        <div class="flex items-center justify-between gap-2 px-3 py-2">
          <dt class="shrink-0 whitespace-nowrap text-muted-foreground">
            {{ dict.telemetry.blake3 }}
          </dt>
          <dd class="m-0 flex shrink-0 items-center gap-1">
            <code
              data-testid="telemetry-blake3"
              class="font-mono text-[0.6875rem] whitespace-nowrap text-foreground tabular-nums"
              :title="hash"
            >
              {{ shortHash }}
            </code>
            <button
              v-if="hash.length > 0"
              type="button"
              :aria-label="dict.telemetry.copyHash"
              class="inline-flex appearance-none cursor-pointer items-center gap-1 rounded border border-solid border-transparent bg-transparent px-1.5 py-0.5 font-sans text-[0.6875rem] font-medium text-muted-foreground transition-colors hover:bg-muted hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring"
              @click="copyHash"
            >
              <Check v-if="copyState === 'copied'" class="size-3" aria-hidden="true" />
              <Copy v-else class="size-3" aria-hidden="true" />
              <span class="judex-sr-only">{{ copyLabel }}</span>
            </button>
          </dd>
        </div>

        <div class="flex items-center justify-between gap-3 px-3 py-2">
          <dt class="shrink-0 whitespace-nowrap text-muted-foreground">
            {{ dict.telemetry.sourceHash }}
          </dt>
          <dd
            class="m-0 text-right font-mono text-[0.6875rem] whitespace-nowrap text-muted-foreground tabular-nums"
          >
            {{ srcShort }}
          </dd>
        </div>
      </dl>

      <a
        v-if="example.media.glbUrl"
        :href="example.media.glbUrl"
        :download="`${example.slug}.glb`"
        class="inline-flex w-full items-center justify-center gap-2 rounded-md border border-solid border-border bg-background px-3 py-1.5 font-sans text-xs font-medium text-foreground no-underline transition-colors hover:bg-muted focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring"
      >
        <Download class="size-3.5" aria-hidden="true" />
        <span>
          {{ dict.telemetry.downloadGlb
          }}{{
            example.media.glbBytes !== undefined ? ` (${formatBytes(example.media.glbBytes)})` : ''
          }}
        </span>
      </a>
    </div>
  </aside>
</template>
