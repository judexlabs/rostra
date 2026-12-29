<script setup lang="ts">
import { computed, onMounted, ref } from 'vue';
import {
  getShowcaseExample,
  SHOWCASE_MANIFEST,
  type ControlPackChannel,
  type ShowcaseCategory,
  type ShowcaseExample,
} from '../../../../src/data/showcase.ts';
import { getShowcaseDictionary } from '../../../../src/i18n/dictionaries/showcase.ts';
import type { Locale } from '../../../../src/i18n/locales.ts';
import ChannelInspector from './ChannelInspector.vue';
import ShowcaseStage, { type StageMode } from './ShowcaseStage.vue';
import SourceTabs from './SourceTabs.vue';
import TelemetryPanel from './TelemetryPanel.vue';
import TurntableViewer from './TurntableViewer.vue';

type FilterCategory = 'all' | ShowcaseCategory;

const props = defineProps<{
  locale: Locale;
}>();

const SHOWCASE_EXAMPLES = SHOWCASE_MANIFEST.examples;
const FILTER_OPTIONS: readonly FilterCategory[] = ['all', '2d', '3d', 'hybrid'];

const dict = computed(() => getShowcaseDictionary(props.locale));
const filter = ref<FilterCategory>('all');
const activeSlug = ref<string>(SHOWCASE_EXAMPLES[0]?.slug ?? '');
const mode = ref<StageMode>('playback');
const keyframeIndex = ref(0);
const activeChannel = ref<ControlPackChannel>('beauty');
const leftChannel = ref<ControlPackChannel>('beauty');
const rightChannel = ref<ControlPackChannel>('mask');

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

function syncChannelsForExample(next: ShowcaseExample): void {
  const validChannels = next.channels;
  activeChannel.value = validChannels[0] ?? 'beauty';
  leftChannel.value = validChannels[0] ?? 'beauty';
  rightChannel.value = validChannels[1] ?? validChannels[0] ?? 'beauty';
}

onMounted(() => {
  if (typeof window === 'undefined') {
    return;
  }
  const requested = new URLSearchParams(window.location.search).get('example');
  if (requested) {
    const matched = getShowcaseExample(requested);
    activeSlug.value = matched.slug;
    syncChannelsForExample(matched);
    if (!supportedModes(matched).includes(mode.value)) {
      mode.value = 'playback';
    }
  }
});

const filtered = computed(() => {
  if (filter.value === 'all') {
    return SHOWCASE_EXAMPLES;
  }
  return SHOWCASE_EXAMPLES.filter((item) => item.category === filter.value);
});

const activeExample = computed(() => getShowcaseExample(activeSlug.value));
const activeModes = computed(() => supportedModes(activeExample.value));
const currentKeyframe = computed(
  () => activeExample.value.keyframes[keyframeIndex.value] ?? activeExample.value.keyframes[0],
);
const itemCopy = computed(() => dict.value.examples[activeExample.value.slug]);
const sizeMb = (SHOWCASE_MANIFEST.totalAssetBytes / (1024 * 1024)).toFixed(2);
const statsText = computed(() =>
  dict.value.statsTemplate
    .replace('{count}', String(SHOWCASE_EXAMPLES.length))
    .replace('{sizeMb}', sizeMb),
);

const counts: Record<FilterCategory, number> = {
  all: SHOWCASE_EXAMPLES.length,
  '2d': SHOWCASE_EXAMPLES.filter((e) => e.category === '2d').length,
  '3d': SHOWCASE_EXAMPLES.filter((e) => e.category === '3d').length,
  hybrid: SHOWCASE_EXAMPLES.filter((e) => e.category === 'hybrid').length,
};

const modeLabels = computed<Record<StageMode, string>>(() => ({
  playback: dict.value.modes.playback,
  channels: dict.value.modes.channels,
  turntable: dict.value.modes.turntable,
  fourView: dict.value.modes.fourView,
}));

function selectExample(next: ShowcaseExample): void {
  activeSlug.value = next.slug;
  keyframeIndex.value = 0;
  syncChannelsForExample(next);
  if (!supportedModes(next).includes(mode.value)) {
    mode.value = 'playback';
  }
  if (typeof window !== 'undefined') {
    const url = new URL(window.location.href);
    url.searchParams.set('example', next.slug);
    window.history.replaceState({}, '', url);
  }
}

function handleFilterChange(nextFilter: FilterCategory): void {
  filter.value = nextFilter;
  const nextList =
    nextFilter === 'all'
      ? SHOWCASE_EXAMPLES
      : SHOWCASE_EXAMPLES.filter((item) => item.category === nextFilter);
  if (nextList.length > 0 && !nextList.some((item) => item.slug === activeExample.value.slug)) {
    const fallback = nextList[0];
    if (fallback) {
      selectExample(fallback);
    }
  }
}
</script>

<template>
  <div class="mx-auto flex w-full max-w-6xl flex-col gap-8 px-4 py-10 sm:px-6 sm:py-14">
    <section class="flex flex-col gap-4">
      <span class="judex-badge w-fit tabular-nums" data-badge-variant="note">
        {{ statsText }}
      </span>
      <h1
        class="m-0 text-[clamp(1.875rem,3.6vw,2.75rem)] leading-[1.12] font-semibold tracking-[-0.025em] text-foreground text-balance"
      >
        {{ dict.heading }}
      </h1>
      <p class="m-0 max-w-[66ch] text-sm leading-relaxed text-muted-foreground sm:text-[0.9375rem]">
        {{ dict.lead }}
      </p>

      <div
        role="group"
        :aria-label="dict.filtersAria"
        class="flex flex-wrap items-center gap-2 pt-1"
      >
        <button
          v-for="cat in FILTER_OPTIONS"
          :key="cat"
          type="button"
          :aria-pressed="filter === cat"
          :class="[
            'appearance-none cursor-pointer rounded-md border border-solid px-3 py-1.5 font-sans text-xs font-medium tabular-nums transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring',
            filter === cat
              ? 'border-primary bg-primary text-primary-foreground'
              : 'border-border bg-background text-foreground hover:bg-muted',
          ]"
          @click="handleFilterChange(cat)"
        >
          {{ dict.categories[cat] }} ({{ counts[cat] }})
        </button>
      </div>
    </section>

    <section
      :aria-label="dict.selectorAria"
      class="grid grid-cols-2 gap-3 sm:grid-cols-3 lg:grid-cols-5"
    >
      <button
        v-for="item in filtered"
        :key="item.slug"
        type="button"
        :aria-pressed="item.slug === activeExample.slug"
        :class="[
          'group flex appearance-none cursor-pointer flex-col overflow-hidden rounded-xl border border-solid bg-card p-0 text-left transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring',
          item.slug === activeExample.slug
            ? 'border-foreground ring-1 ring-foreground'
            : 'border-border hover:border-foreground/40',
        ]"
        @click="selectExample(item)"
      >
        <div class="relative aspect-video w-full overflow-hidden bg-muted/40">
          <img
            :src="item.media.posterUrl"
            :alt="dict.examples[item.slug]?.title ?? item.slug"
            loading="lazy"
            class="block h-full w-full object-cover transition-transform duration-200 group-hover:scale-[1.03]"
          />
          <span
            class="absolute right-1.5 bottom-1.5 rounded bg-background/85 px-1.5 py-0.5 font-mono text-[0.625rem] text-foreground tabular-nums backdrop-blur-sm"
          >
            {{ item.aspectRatio }}
          </span>
        </div>
        <div class="flex flex-col gap-1 p-2.5">
          <span class="line-clamp-1 text-xs font-medium text-foreground">
            {{ dict.examples[item.slug]?.title ?? item.slug }}
          </span>
          <span class="font-mono text-[0.6875rem] text-muted-foreground">
            {{ item.profile }}
          </span>
        </div>
      </button>
    </section>

    <section class="flex flex-col gap-4 border-t border-solid border-border pt-6">
      <div class="flex flex-col gap-3 sm:flex-row sm:items-end sm:justify-between">
        <div class="max-w-2xl">
          <h2 class="m-0 text-xl font-semibold tracking-tight text-foreground sm:text-2xl">
            {{ itemCopy?.title ?? activeExample.slug }}
          </h2>
          <p class="m-0 mt-1.5 text-sm leading-relaxed text-muted-foreground">
            {{ itemCopy?.summary }}
          </p>
        </div>

        <div
          role="group"
          :aria-label="dict.modesAria"
          class="flex flex-wrap items-center gap-1 rounded-lg bg-muted p-0.5"
        >
          <button
            v-for="m in activeModes"
            :key="m"
            type="button"
            :aria-pressed="mode === m"
            :class="[
              'appearance-none cursor-pointer rounded-md border border-solid px-2.5 py-1 font-sans text-xs font-medium transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring',
              mode === m
                ? 'border-border bg-background text-foreground'
                : 'border-transparent bg-transparent text-muted-foreground hover:text-foreground',
            ]"
            @click="mode = m"
          >
            {{ modeLabels[m] }}
          </button>
        </div>
      </div>

      <div class="grid grid-cols-1 gap-5 lg:grid-cols-[minmax(0,1fr)_320px]">
        <ShowcaseStage :example="activeExample" :mode="mode" :dict="dict">
          <ChannelInspector
            v-if="mode === 'channels'"
            :example="activeExample"
            :keyframe-index="keyframeIndex"
            :active-channel="activeChannel"
            :left-channel="leftChannel"
            :right-channel="rightChannel"
            :dict="dict"
            @update:keyframe-index="keyframeIndex = $event"
            @update:active-channel="activeChannel = $event"
            @update:left-channel="leftChannel = $event"
            @update:right-channel="rightChannel = $event"
          />
          <TurntableViewer v-else-if="mode === 'turntable'" :example="activeExample" :dict="dict" />
          <div
            v-else-if="mode === 'fourView' && activeExample.media.fourViewUrl"
            class="flex flex-col gap-2"
          >
            <div class="overflow-hidden rounded-xl border border-solid border-border bg-background">
              <img
                :src="activeExample.media.fourViewUrl"
                :alt="`${itemCopy?.title ?? activeExample.slug} — ${dict.fourView.altSuffix}`"
                class="block w-full object-contain"
              />
            </div>
            <p class="m-0 font-mono text-xs text-muted-foreground">
              {{ dict.fourView.caption }}
            </p>
          </div>
        </ShowcaseStage>

        <TelemetryPanel
          :example="activeExample"
          :keyframe="currentKeyframe"
          :locale="locale"
          :dict="dict"
        />
      </div>
    </section>

    <section class="border-t border-solid border-border pt-6">
      <SourceTabs :example="activeExample" :locale="locale" :dict="dict" />
    </section>
  </div>
</template>
