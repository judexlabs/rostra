<script lang="ts">
export type StageMode = 'playback' | 'channels' | 'turntable' | 'fourView';
</script>

<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue';
import type { ShowcaseExample } from '../../../../src/data/showcase.ts';
import type { ShowcaseDictionary } from '../../../../src/i18n/dictionaries/showcase.ts';

const props = defineProps<{
  example: ShowcaseExample;
  mode: StageMode;
  dict: ShowcaseDictionary;
}>();

const prefersReducedMotion = ref(false);
let mediaQuery: MediaQueryList | null = null;

function handleMotionChange(event: MediaQueryListEvent): void {
  prefersReducedMotion.value = event.matches;
}

onMounted(() => {
  if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') {
    return;
  }
  mediaQuery = window.matchMedia('(prefers-reduced-motion: reduce)');
  prefersReducedMotion.value = mediaQuery.matches;
  mediaQuery.addEventListener('change', handleMotionChange);
});

onBeforeUnmount(() => {
  mediaQuery?.removeEventListener('change', handleMotionChange);
  mediaQuery = null;
});

const isPortrait = computed(() => props.example.aspectRatio === '9:16');
const itemTitle = computed(
  () => props.dict.examples[props.example.slug]?.title ?? props.example.slug,
);
</script>

<template>
  <div v-if="mode !== 'playback'" class="flex flex-col gap-3">
    <slot />
  </div>
  <div
    v-else
    :class="[
      'relative flex w-full items-center justify-center overflow-hidden rounded-xl border border-solid border-border bg-muted/40',
      isPortrait ? 'mx-auto aspect-[9/16] max-h-[70vh] max-w-sm' : 'aspect-video',
    ]"
  >
    <video
      :key="example.media.videoUrl"
      :src="example.media.videoUrl"
      :poster="example.media.posterUrl"
      :autoplay="!prefersReducedMotion"
      loop
      muted
      playsinline
      controls
      preload="metadata"
      :aria-label="itemTitle"
      class="h-full w-full bg-background object-contain"
    />
  </div>
</template>
