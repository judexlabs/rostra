<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import type { ShowcaseExample } from '../../../../src/data/showcase.ts';
import type { ShowcaseDictionary } from '../../../../src/i18n/dictionaries/showcase.ts';

const props = defineProps<{
  example: ShowcaseExample;
  dict: ShowcaseDictionary;
}>();

const frameIdx = ref(0);
let dragStart: { x: number; idx: number } | null = null;

watch(
  () => props.example.slug,
  () => {
    frameIdx.value = 0;
  },
);

const urls = computed(() => props.example.media.turntableUrls ?? []);
const count = computed(() => urls.value.length);
const currentUrl = computed(() => urls.value[frameIdx.value] ?? urls.value[0] ?? '');
const angleDeg = computed(() =>
  count.value > 0 ? Math.round((frameIdx.value / count.value) * 360) : 0,
);
const itemTitle = computed(
  () => props.dict.examples[props.example.slug]?.title ?? props.example.slug,
);

function onPointerDown(event: PointerEvent): void {
  dragStart = { x: event.clientX, idx: frameIdx.value };
  const target = event.currentTarget;
  if (target instanceof HTMLElement && typeof target.setPointerCapture === 'function') {
    target.setPointerCapture(event.pointerId);
  }
}

function onPointerMove(event: PointerEvent): void {
  if (dragStart === null || count.value === 0) {
    return;
  }
  const deltaSteps = Math.round((event.clientX - dragStart.x) / 14);
  frameIdx.value = (((dragStart.idx + deltaSteps) % count.value) + count.value) % count.value;
}

function onPointerUp(): void {
  dragStart = null;
}

function onRangeInput(event: Event): void {
  const target = event.target;
  if (target instanceof HTMLInputElement) {
    frameIdx.value = Number(target.value);
  }
}
</script>

<template>
  <div v-if="count > 0" class="flex flex-col gap-3">
    <div
      class="relative aspect-video w-full cursor-grab overflow-hidden rounded-xl border border-solid border-border bg-background select-none touch-pan-y active:cursor-grabbing"
      @pointerdown="onPointerDown"
      @pointermove="onPointerMove"
      @pointerup="onPointerUp"
      @pointercancel="onPointerUp"
    >
      <img
        :src="currentUrl"
        :alt="`${itemTitle} — ${dict.turntable.angleLabel} ${String(angleDeg)}°`"
        draggable="false"
        class="block h-full w-full object-contain"
      />
      <span
        class="pointer-events-none absolute top-2.5 right-2.5 rounded-md border border-solid border-border bg-background/85 px-2 py-0.5 font-mono text-xs text-foreground tabular-nums backdrop-blur-sm"
      >
        {{ String(angleDeg) }}°
      </span>
    </div>

    <div
      class="flex flex-col gap-1.5 rounded-lg border border-solid border-border bg-card px-3.5 py-2.5"
    >
      <div class="flex items-center justify-between gap-2 text-xs">
        <span class="text-muted-foreground">{{ dict.turntable.hint }}</span>
        <span class="shrink-0 font-mono font-medium text-foreground tabular-nums">
          {{ dict.turntable.angleLabel }} {{ String(angleDeg) }}°
        </span>
      </div>
      <input
        type="range"
        :min="0"
        :max="count - 1"
        :step="1"
        :value="frameIdx"
        :aria-label="dict.turntable.sliderAria"
        class="h-2 w-full cursor-pointer accent-foreground"
        @input="onRangeInput"
      />
    </div>
  </div>
</template>
