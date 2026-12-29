<script setup lang="ts">
import { useData } from 'vitepress';
import { computed } from 'vue';
import type { Locale } from '../../../src/i18n/locales.ts';
import { getRuleIndexHeaders, renderRuleIndexRows } from '../../../src/lib/upstream-markdown.ts';
import DocsBadge, { type DocsBadgeVariant } from './DocsBadge.vue';

const props = defineProps<{
  source: 'rostra';
  category?: 'geom' | 'spatial' | 'frame' | 'continuity';
  locale?: Locale;
}>();

const { lang } = useData();

const resolvedLocale = computed<Locale>(() => {
  if (props.locale !== undefined) {
    return props.locale;
  }
  return lang.value.toLowerCase().startsWith('zh') ? 'zh-cn' : 'en';
});

const headers = computed(() => getRuleIndexHeaders(props.source, resolvedLocale.value));
const rows = computed(() =>
  renderRuleIndexRows(props.source, resolvedLocale.value, props.category),
);
const regionLabel = computed(() =>
  resolvedLocale.value === 'zh-cn' ? 'Rostra 规则索引表' : 'Rostra rule index table',
);

function getSeverityBadgeVariant(severity: string): DocsBadgeVariant {
  if (severity === 'ERROR') {
    return 'danger';
  }
  if (severity === 'WARN') {
    return 'caution';
  }
  return 'default';
}
</script>

<template>
  <div tabindex="0" role="region" :aria-label="regionLabel" class="judex-rule-table-wrap">
    <table class="judex-rule-table">
      <thead>
        <tr>
          <th v-for="header in headers" :key="header">{{ header }}</th>
        </tr>
      </thead>
      <tbody>
        <tr v-for="row in rows" :key="row.id">
          <td>
            <a :href="row.href">
              <code>{{ row.id }}</code>
            </a>
          </td>
          <td>
            <code>{{ row.category }}</code>
          </td>
          <td>
            <code>{{ row.layer }}</code>
          </td>
          <td>
            <DocsBadge :text="row.severity" :variant="getSeverityBadgeVariant(row.severity)" />
          </td>
          <td>
            <code>{{
              resolvedLocale === 'zh-cn'
                ? row.autofixable
                  ? '是'
                  : '否'
                : row.autofixable
                  ? 'yes'
                  : 'no'
            }}</code>
          </td>
        </tr>
      </tbody>
    </table>
  </div>
</template>
