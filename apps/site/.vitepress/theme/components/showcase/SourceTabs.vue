<script setup lang="ts">
import { Check, CheckCircle2, Copy } from 'lucide-vue-next';
import { computed, onBeforeUnmount, ref } from 'vue';
import type { ShowcaseExample } from '../../../../src/data/showcase.ts';
import type { ShowcaseDictionary } from '../../../../src/i18n/dictionaries/showcase.ts';
import type { Locale } from '../../../../src/i18n/locales.ts';
import DocsTabItem from '../DocsTabItem.vue';
import DocsTabs from '../DocsTabs.vue';

const props = defineProps<{
  example: ShowcaseExample;
  locale: Locale;
  dict: ShowcaseDictionary;
}>();

const copyState = ref<Record<string, 'copied' | 'error'>>({});
const resetTimers = new Map<string, ReturnType<typeof setTimeout>>();

onBeforeUnmount(() => {
  for (const timer of resetTimers.values()) {
    clearTimeout(timer);
  }
  resetTimers.clear();
});

const copyLabels = computed(() =>
  props.locale === 'zh-cn'
    ? { label: '复制', copied: '已复制', error: '复制失败' }
    : { label: 'Copy', copied: 'Copied', error: 'Copy failed' },
);

const tabItems = computed(() => [
  { value: 'gate', label: props.dict.tabs.gate },
  { value: 'json', label: props.dict.tabs.sceneJson },
  { value: 'sdk', label: props.dict.tabs.sdkTs },
  { value: 'cli', label: props.dict.tabs.cli },
]);

const cmdRows = computed(() => {
  const { cliCommands } = props.example.sources;
  return [
    { label: props.dict.tabs.cmdCheck, cmd: cliCommands.check },
    ...(cliCommands.inspect
      ? [{ label: props.dict.tabs.cmdInspect, cmd: cliCommands.inspect }]
      : []),
    { label: props.dict.tabs.cmdRender, cmd: cliCommands.render },
    ...(cliCommands.exportScene
      ? [{ label: props.dict.tabs.cmdExportScene, cmd: cliCommands.exportScene }]
      : []),
    ...(cliCommands.exportModel
      ? [{ label: props.dict.tabs.cmdExportModel, cmd: cliCommands.exportModel }]
      : []),
  ];
});

const gateRulesSummary = computed(() =>
  props.dict.tabs.gateRulesSummary
    .replace('{rules}', String(props.example.gateReport.rulesEvaluated))
    .replace('{profile}', props.example.gateReport.profile),
);

async function copyText(key: string, text: string): Promise<void> {
  const existing = resetTimers.get(key);
  if (existing !== undefined) {
    clearTimeout(existing);
  }

  try {
    await navigator.clipboard.writeText(text);
    copyState.value = { ...copyState.value, [key]: 'copied' };
  } catch {
    copyState.value = { ...copyState.value, [key]: 'error' };
  }

  const timer = setTimeout(() => {
    const next = { ...copyState.value };
    delete next[key];
    copyState.value = next;
    resetTimers.delete(key);
  }, 1800);
  resetTimers.set(key, timer);
}

function getCopyLabel(key: string): string {
  const state = copyState.value[key];
  if (state === 'copied') return copyLabels.value.copied;
  if (state === 'error') return copyLabels.value.error;
  return copyLabels.value.label;
}
</script>

<template>
  <DocsTabs :items="tabItems" default-value="gate">
    <DocsTabItem value="gate">
      <div
        class="flex flex-col gap-4 rounded-xl border border-solid border-border bg-card p-5 text-sm"
      >
        <div class="flex flex-wrap items-center gap-2.5">
          <span class="judex-badge gap-1.5" data-badge-variant="tip">
            <CheckCircle2 class="size-3.5" aria-hidden="true" />
            <span>{{ dict.tabs.gatePass }}</span>
          </span>
          <span class="text-xs text-muted-foreground">{{ gateRulesSummary }}</span>
        </div>

        <div class="grid grid-cols-1 gap-3 sm:grid-cols-3">
          <div class="rounded-lg border border-solid border-border bg-muted/30 px-3.5 py-2.5">
            <p class="m-0 text-xs text-muted-foreground">{{ dict.tabs.gateProfile }}</p>
            <p class="m-0 mt-0.5 font-mono text-sm font-medium text-foreground">
              {{ example.gateReport.profile }}
            </p>
          </div>
          <div class="rounded-lg border border-solid border-border bg-muted/30 px-3.5 py-2.5">
            <p class="m-0 text-xs text-muted-foreground">{{ dict.tabs.gateErrors }}</p>
            <p class="m-0 mt-0.5 font-mono text-sm font-medium text-foreground tabular-nums">
              {{ example.gateReport.errorCount }}
            </p>
          </div>
          <div class="rounded-lg border border-solid border-border bg-muted/30 px-3.5 py-2.5">
            <p class="m-0 text-xs text-muted-foreground">{{ dict.tabs.gateWarnings }}</p>
            <p class="m-0 mt-0.5 font-mono text-sm font-medium text-foreground tabular-nums">
              {{ example.gateReport.warnCount }}
            </p>
          </div>
        </div>

        <p
          v-if="example.gateReport.skippedChecks.length === 0"
          class="m-0 text-xs text-muted-foreground"
        >
          {{ dict.tabs.gateSkippedNone }}
        </p>
        <div v-else class="text-xs">
          <p class="m-0 font-mono font-medium text-foreground">{{ dict.tabs.gateSkippedLabel }}</p>
          <ul class="m-0 mt-1.5 list-disc space-y-1 pl-5 text-muted-foreground">
            <li
              v-for="item in example.gateReport.skippedChecks"
              :key="item.ruleId"
              class="font-mono"
            >
              {{ item.ruleId }} ({{ item.reason }})
            </li>
          </ul>
        </div>
      </div>
    </DocsTabItem>

    <DocsTabItem value="json">
      <div class="overflow-hidden rounded-xl border border-solid border-border bg-card">
        <div
          class="flex items-center justify-between gap-2 border-b border-solid border-border bg-muted/40 px-3.5 py-2"
        >
          <span class="font-mono text-xs text-muted-foreground">
            examples/{{ example.slug }}/rostra.scene.json
          </span>
          <button
            type="button"
            :aria-label="dict.tabs.copyJson"
            class="inline-flex appearance-none cursor-pointer items-center gap-1.5 rounded-md border border-solid border-border bg-background px-2.5 py-1 font-sans text-xs font-medium text-foreground transition-colors hover:bg-muted focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring"
            @click="copyText('json', example.sources.sceneJson)"
          >
            <Check v-if="copyState['json'] === 'copied'" class="size-3.5" aria-hidden="true" />
            <Copy v-else class="size-3.5" aria-hidden="true" />
            <span>{{ getCopyLabel('json') }}</span>
          </button>
        </div>
        <pre
          class="m-0 max-h-96 overflow-auto p-4 font-mono text-xs leading-relaxed text-foreground"
        ><code>{{ example.sources.sceneJson }}</code></pre>
      </div>
    </DocsTabItem>

    <DocsTabItem value="sdk">
      <div class="overflow-hidden rounded-xl border border-solid border-border bg-card">
        <div
          class="flex items-center justify-between gap-2 border-b border-solid border-border bg-muted/40 px-3.5 py-2"
        >
          <span class="font-mono text-xs text-muted-foreground">
            examples/{{ example.slug }}/scene.ts
          </span>
          <button
            type="button"
            :aria-label="dict.tabs.copyTs"
            class="inline-flex appearance-none cursor-pointer items-center gap-1.5 rounded-md border border-solid border-border bg-background px-2.5 py-1 font-sans text-xs font-medium text-foreground transition-colors hover:bg-muted focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring"
            @click="copyText('sdk', example.sources.sdkTs)"
          >
            <Check v-if="copyState['sdk'] === 'copied'" class="size-3.5" aria-hidden="true" />
            <Copy v-else class="size-3.5" aria-hidden="true" />
            <span>{{ getCopyLabel('sdk') }}</span>
          </button>
        </div>
        <pre
          class="m-0 max-h-96 overflow-auto p-4 font-mono text-xs leading-relaxed text-foreground"
        ><code>{{ example.sources.sdkTs }}</code></pre>
      </div>
    </DocsTabItem>

    <DocsTabItem value="cli">
      <div class="flex flex-col gap-3 rounded-xl border border-solid border-border bg-card p-5">
        <p class="m-0 text-xs text-muted-foreground">{{ dict.tabs.cliNote }}</p>
        <div class="flex flex-col gap-2.5">
          <div
            v-for="row in cmdRows"
            :key="row.label"
            class="flex flex-col gap-2 rounded-lg border border-solid border-border bg-muted/30 p-3 sm:flex-row sm:items-center sm:justify-between"
          >
            <div class="min-w-0 flex-1">
              <p class="m-0 text-[0.6875rem] font-medium text-muted-foreground">
                {{ row.label }}
              </p>
              <code class="mt-0.5 block overflow-x-auto font-mono text-xs text-foreground">
                {{ row.cmd }}
              </code>
            </div>
            <button
              type="button"
              :aria-label="`${dict.tabs.copyCmd}: ${row.label}`"
              class="inline-flex w-fit shrink-0 appearance-none cursor-pointer items-center gap-1 rounded-md border border-solid border-border bg-background px-2 py-1 font-sans text-xs font-medium text-foreground transition-colors hover:bg-muted focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring"
              @click="copyText(`cmd:${row.label}`, row.cmd)"
            >
              <Check
                v-if="copyState[`cmd:${row.label}`] === 'copied'"
                class="size-3"
                aria-hidden="true"
              />
              <Copy v-else class="size-3" aria-hidden="true" />
              <span>{{ getCopyLabel(`cmd:${row.label}`) }}</span>
            </button>
          </div>
        </div>
      </div>
    </DocsTabItem>
  </DocsTabs>
</template>
