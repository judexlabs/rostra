<script setup lang="ts">
import { computed, ref } from 'vue';
import type { ControlPackChannel, ShowcaseExample } from '../../../../src/data/showcase.ts';
import type { ShowcaseDictionary } from '../../../../src/i18n/dictionaries/showcase.ts';

type InspectorView = 'single' | 'split' | 'grid';

const props = defineProps<{
  example: ShowcaseExample;
  keyframeIndex: number;
  activeChannel: ControlPackChannel;
  leftChannel: ControlPackChannel;
  rightChannel: ControlPackChannel;
  dict: ShowcaseDictionary;
}>();

const emit = defineEmits<{
  'update:keyframeIndex': [next: number];
  'update:activeChannel': [channel: ControlPackChannel];
  'update:leftChannel': [channel: ControlPackChannel];
  'update:rightChannel': [channel: ControlPackChannel];
}>();

const viewMode = ref<InspectorView>('single');
const splitPercent = ref(50);
const splitBoxRef = ref<HTMLDivElement | null>(null);
let isDragging = false;

const keyframe = computed(
  () => props.example.keyframes[props.keyframeIndex] ?? props.example.keyframes[0],
);
const isPortrait = computed(() => props.example.aspectRatio === '9:16');
const itemTitle = computed(
  () => props.dict.examples[props.example.slug]?.title ?? props.example.slug,
);

const singleUrl = computed(
  () => keyframe.value?.channels[props.activeChannel] ?? keyframe.value?.channels.beauty ?? '',
);
const leftUrl = computed(
  () => keyframe.value?.channels[props.leftChannel] ?? keyframe.value?.channels.beauty ?? '',
);
const rightUrl = computed(
  () => keyframe.value?.channels[props.rightChannel] ?? keyframe.value?.channels.beauty ?? '',
);

const keyframeLabel = computed(() =>
  props.dict.inspector.keyframeOf
    .replace('{current}', String(props.keyframeIndex + 1))
    .replace('{total}', String(props.example.keyframes.length)),
);

const viewOptions = computed<ReadonlyArray<readonly [InspectorView, string]>>(() => [
  ['single', props.dict.inspector.singleView],
  ['split', props.dict.inspector.splitView],
  ['grid', props.dict.inspector.gridView],
]);

function updateSplitFromClientX(clientX: number): void {
  const rect = splitBoxRef.value?.getBoundingClientRect();
  if (!rect || rect.width <= 0) {
    return;
  }
  const pct = ((clientX - rect.left) / rect.width) * 100;
  splitPercent.value = Math.round(Math.max(0, Math.min(100, pct)));
}

function onSplitPointerDown(event: PointerEvent): void {
  isDragging = true;
  const target = event.currentTarget;
  if (target instanceof HTMLElement && typeof target.setPointerCapture === 'function') {
    target.setPointerCapture(event.pointerId);
  }
  updateSplitFromClientX(event.clientX);
}

function onSplitPointerMove(event: PointerEvent): void {
  if (isDragging) {
    updateSplitFromClientX(event.clientX);
  }
}

function onSplitPointerUp(): void {
  isDragging = false;
}

function onDividerKeyDown(event: KeyboardEvent): void {
  if (event.key === 'ArrowLeft') {
    event.preventDefault();
    splitPercent.value = Math.max(0, splitPercent.value - 5);
  } else if (event.key === 'ArrowRight') {
    event.preventDefault();
    splitPercent.value = Math.min(100, splitPercent.value + 5);
  } else if (event.key === 'Home') {
    event.preventDefault();
    splitPercent.value = 0;
  } else if (event.key === 'End') {
    event.preventDefault();
    splitPercent.value = 100;
  }
}

function onKeyframeInput(event: Event): void {
  const target = event.target;
  if (target instanceof HTMLInputElement) {
    emit('update:keyframeIndex', Number(target.value));
  }
}

function viewBtnClass(active: boolean): string {
  return [
    'appearance-none cursor-pointer rounded-md border border-solid px-2.5 py-1 font-sans text-xs font-medium leading-tight transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring',
    active
      ? 'border-border bg-background text-foreground'
      : 'border-transparent bg-transparent text-muted-foreground hover:text-foreground',
  ].join(' ');
}

function chipBtnClass(active: boolean): string {
  return [
    'appearance-none cursor-pointer rounded-md border border-solid px-2 py-1 font-sans text-xs font-medium leading-tight transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring',
    active
      ? 'border-primary bg-primary text-primary-foreground'
      : 'border-border bg-background text-foreground hover:bg-muted',
  ].join(' ');
}
</script>

<template>
  <div v-if="keyframe" class="flex flex-col gap-3">
    <div class="flex flex-wrap items-center justify-between gap-2">
      <div
        role="group"
        :aria-label="dict.inspector.viewModeAria"
        class="inline-flex items-center gap-1 rounded-lg bg-muted p-0.5"
      >
        <button
          v-for="[id, label] in viewOptions"
          :key="id"
          type="button"
          :aria-pressed="viewMode === id"
          :class="viewBtnClass(viewMode === id)"
          @click="viewMode = id"
        >
          {{ label }}
        </button>
      </div>

      <div v-if="viewMode === 'single'" class="flex flex-wrap items-center gap-1">
        <button
          v-for="ch in example.channels"
          :key="ch"
          type="button"
          :aria-pressed="activeChannel === ch"
          :class="chipBtnClass(activeChannel === ch)"
          @click="emit('update:activeChannel', ch)"
        >
          {{ dict.channels[ch] }}
        </button>
      </div>

      <div v-else-if="viewMode === 'split'" class="flex flex-wrap items-center gap-2 text-xs">
        <div class="flex flex-wrap items-center gap-1">
          <span class="font-mono text-muted-foreground">{{ dict.inspector.leftChannel }}:</span>
          <button
            v-for="ch in example.channels"
            :key="`l-${ch}`"
            type="button"
            :aria-pressed="leftChannel === ch"
            :class="chipBtnClass(leftChannel === ch)"
            @click="emit('update:leftChannel', ch)"
          >
            {{ dict.channels[ch] }}
          </button>
        </div>
        <div class="flex flex-wrap items-center gap-1">
          <span class="font-mono text-muted-foreground">{{ dict.inspector.rightChannel }}:</span>
          <button
            v-for="ch in example.channels"
            :key="`r-${ch}`"
            type="button"
            :aria-pressed="rightChannel === ch"
            :class="chipBtnClass(rightChannel === ch)"
            @click="emit('update:rightChannel', ch)"
          >
            {{ dict.channels[ch] }}
          </button>
        </div>
      </div>
    </div>

    <div
      v-if="viewMode === 'single'"
      :class="[
        'relative overflow-hidden rounded-xl border border-solid border-border bg-background',
        isPortrait ? 'mx-auto aspect-[9/16] max-h-[70vh] max-w-sm' : 'aspect-video w-full',
      ]"
    >
      <img
        :src="singleUrl"
        :alt="`${itemTitle} — ${dict.channels[activeChannel]} (frame ${keyframe.frameNumber})`"
        class="block h-full w-full object-contain"
      />
      <span
        class="pointer-events-none absolute top-2.5 left-2.5 rounded-md border border-solid border-border bg-background/85 px-2 py-0.5 font-mono text-xs text-foreground backdrop-blur-sm"
      >
        {{ dict.channels[activeChannel] }}
      </span>
    </div>

    <div
      v-else-if="viewMode === 'split'"
      ref="splitBoxRef"
      :class="[
        'relative overflow-hidden rounded-xl border border-solid border-border bg-background select-none touch-pan-y',
        isPortrait ? 'mx-auto aspect-[9/16] max-h-[70vh] max-w-sm' : 'aspect-video w-full',
      ]"
      @pointerdown="onSplitPointerDown"
      @pointermove="onSplitPointerMove"
      @pointerup="onSplitPointerUp"
      @pointercancel="onSplitPointerUp"
    >
      <img
        :src="rightUrl"
        :alt="`${itemTitle} — ${dict.channels[rightChannel]}`"
        draggable="false"
        class="block h-full w-full object-contain"
      />
      <img
        :src="leftUrl"
        :alt="`${itemTitle} — ${dict.channels[leftChannel]}`"
        draggable="false"
        :style="{ clipPath: `inset(0 ${String(100 - splitPercent)}% 0 0)` }"
        class="pointer-events-none absolute inset-0 block h-full w-full object-contain"
      />
      <span
        class="pointer-events-none absolute top-2.5 left-2.5 rounded-md border border-solid border-border bg-background/85 px-2 py-0.5 font-mono text-xs text-foreground backdrop-blur-sm"
      >
        {{ dict.channels[leftChannel] }}
      </span>
      <span
        class="pointer-events-none absolute top-2.5 right-2.5 rounded-md border border-solid border-border bg-background/85 px-2 py-0.5 font-mono text-xs text-foreground backdrop-blur-sm"
      >
        {{ dict.channels[rightChannel] }}
      </span>
      <div
        role="slider"
        tabindex="0"
        :aria-label="dict.inspector.splitSliderAria"
        :aria-valuemin="0"
        :aria-valuemax="100"
        :aria-valuenow="splitPercent"
        :style="{ left: `${String(splitPercent)}%` }"
        class="group absolute inset-y-0 z-10 flex w-6 -translate-x-1/2 cursor-ew-resize items-center justify-center outline-none"
        @keydown="onDividerKeyDown"
      >
        <span aria-hidden="true" class="h-full w-0.5 bg-foreground" />
        <span
          aria-hidden="true"
          class="absolute flex size-7 items-center justify-center rounded-full border border-solid border-border bg-background font-mono text-[0.6875rem] text-foreground shadow-md group-focus-visible:outline-2 group-focus-visible:outline-offset-2 group-focus-visible:outline-ring"
        >
          ↔
        </span>
      </div>
    </div>

    <div
      v-else
      :class="[
        'grid gap-3',
        example.channels.length <= 2
          ? 'grid-cols-1 sm:grid-cols-2'
          : 'grid-cols-1 sm:grid-cols-2 lg:grid-cols-3',
      ]"
    >
      <div
        v-for="ch in example.channels"
        :key="ch"
        class="overflow-hidden rounded-lg border border-solid border-border bg-background"
      >
        <div
          class="flex items-center justify-between border-b border-solid border-border bg-muted/40 px-2.5 py-1"
        >
          <span class="font-mono text-xs font-medium text-foreground">
            {{ dict.channels[ch] }}
          </span>
          <span class="font-mono text-[0.6875rem] text-muted-foreground tabular-nums">
            #{{ keyframe.frameNumber }}
          </span>
        </div>
        <img
          :src="keyframe.channels[ch] ?? ''"
          :alt="`${itemTitle} — ${dict.channels[ch]}`"
          :class="[
            'block w-full object-contain',
            isPortrait ? 'aspect-[9/16] max-h-64' : 'aspect-video',
          ]"
        />
      </div>
    </div>

    <div
      class="flex flex-col gap-1.5 rounded-lg border border-solid border-border bg-card px-3.5 py-2.5"
    >
      <div class="flex items-center justify-between gap-2 text-xs">
        <span class="font-mono font-medium text-foreground">
          {{ dict.inspector.keyframeLabel }} {{ keyframeLabel }}
        </span>
        <span class="font-mono text-muted-foreground tabular-nums">
          f{{ keyframe.frameNumber }} · {{ keyframe.shotId }}
        </span>
      </div>
      <input
        type="range"
        :min="0"
        :max="Math.max(0, example.keyframes.length - 1)"
        :step="1"
        :value="keyframeIndex"
        :aria-label="dict.inspector.keyframeSliderAria"
        class="h-2 w-full cursor-pointer accent-foreground"
        @input="onKeyframeInput"
      />
    </div>
  </div>
</template>
