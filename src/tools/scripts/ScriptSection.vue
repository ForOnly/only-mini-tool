<script setup lang="ts">
/** 左栏折叠段：标题行可点开合，折叠时右侧带一行摘要（如绑定的运行时、条数）。
 *  内容用 v-show 保留挂载（内部编辑状态不丢）。 */

import AppIcon from "@/components/common/AppIcon.vue";

withDefaults(
  defineProps<{
    title: string;
    summary?: string;
    /** 摘要是条告警（如运行时不可用）：用告警色，折叠时也看得见 */
    summaryWarn?: boolean;
    open: boolean;
  }>(),
  {
    summary: "",
    summaryWarn: false,
  },
);

const emit = defineEmits<{
  "update:open": [value: boolean];
}>();
</script>

<template>
  <section class="section">
    <button type="button" class="head" :aria-expanded="open" @click="emit('update:open', !open)">
      <AppIcon name="chevronRight" :size="14" class="chevron" :class="{ open }" />
      <span class="title">{{ title }}</span>
      <span v-if="!open && summary" class="summary" :class="{ warn: summaryWarn }">{{
        summary
      }}</span>
    </button>
    <div v-show="open" class="body">
      <slot />
    </div>
  </section>
</template>

<style scoped>
.section {
  display: flex;
  flex-direction: column;
}

.head {
  appearance: none;
  display: flex;
  align-items: center;
  gap: var(--space-1);
  min-width: 0;
  min-height: 32px;
  padding: var(--space-1);
  border: 0;
  border-radius: var(--radius);
  background: transparent;
  color: var(--text);
  font-size: var(--text-md);
  text-align: left;
  cursor: pointer;
  transition: background-color var(--motion-fast);
}

.head:hover {
  background: color-mix(in srgb, var(--text) 6%, transparent);
}

.head:focus-visible {
  outline: 2px solid var(--focus-ring);
  outline-offset: -2px;
}

.chevron {
  color: var(--text-muted);
  transition: transform var(--motion-fast);
}

.chevron.open {
  transform: rotate(90deg);
}

.title {
  font-weight: 600;
  white-space: nowrap;
}

.summary {
  flex: 1;
  min-width: 0;
  margin-left: var(--space-1);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  color: var(--text-muted);
  font-size: var(--text-sm);
}

.summary.warn {
  color: var(--warning);
}

.body {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
  padding: var(--space-2) 0 var(--space-2) var(--space-3);
}
</style>
