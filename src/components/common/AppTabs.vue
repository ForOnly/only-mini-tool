<script setup lang="ts">
/** 统一标签条（TerminalTabs / ScriptBottomPanel / ResultInspector 共用）：
 *  键盘漫游与方向键切换由 Reka Tabs 负责；关闭钮是触发器的兄弟元素（不嵌套按钮），可单独聚焦。
 *  30px 密度、底部 2px accent 指示线；徽标与关闭钮按项可选。 */

import { useI18n } from "vue-i18n";
import { TabsList, TabsRoot, TabsTrigger } from "reka-ui";

import { vTip } from "@/components/common/tooltip";

import AppIcon from "@/components/common/AppIcon.vue";

export interface AppTabItem {
  value: string;
  label: string;
  badge?: string;
  closable?: boolean;
}

defineProps<{
  modelValue: string;
  items: AppTabItem[];
  /** 标签列表的无障碍名称 */
  label: string;
}>();

const emit = defineEmits<{
  "update:modelValue": [value: string];
  close: [value: string];
}>();

const { t } = useI18n();
</script>

<template>
  <TabsRoot
    :model-value="modelValue"
    @update:model-value="(value) => emit('update:modelValue', String(value))"
  >
    <TabsList class="tabs" :aria-label="label">
      <div v-for="item in items" :key="item.value" class="tab-wrap">
        <TabsTrigger :value="item.value" class="tab">
          <span class="label">{{ item.label }}</span>
          <span v-if="item.badge" class="badge">{{ item.badge }}</span>
        </TabsTrigger>
        <button
          v-if="item.closable"
          type="button"
          class="close"
          :aria-label="t('common.close')"
          v-tip="t('common.close')"
          @click="emit('close', item.value)"
        >
          <AppIcon name="close" :size="12" />
        </button>
      </div>
    </TabsList>
  </TabsRoot>
</template>

<style scoped>
.tabs {
  display: inline-flex;
  align-items: center;
  gap: var(--space-1);
}

.tab-wrap {
  position: relative;
  display: inline-flex;
  align-items: center;
  min-height: 30px;
  border-bottom: 2px solid transparent;
}

.tab-wrap::after {
  content: "";
  position: absolute;
  inset: auto 0 -2px;
  height: 2px;
  border-radius: 2px;
  background: var(--accent-text);
  opacity: 0;
  transform: scaleX(0.5);
  transition:
    opacity var(--motion-fast),
    transform var(--motion-spring);
}

.tab-wrap:has(.tab[data-state="active"])::after {
  transform: scaleX(1);
  opacity: 1;
}

.tab {
  appearance: none;
  border: 0;
  background: transparent;
  color: var(--text-muted);
  min-height: 30px;
  padding: 0 var(--space-2);
  font-size: var(--text-sm);
  font-weight: 600;
  cursor: pointer;
  white-space: nowrap;
  transition: color var(--motion-fast);
}

.tab[data-state="active"] {
  color: var(--accent-text);
}
.tab:hover:not([data-state="active"]) {
  color: var(--text);
}

.tab:focus-visible {
  outline: 2px solid var(--focus-ring);
  outline-offset: -2px;
}

.label {
  overflow: hidden;
  text-overflow: ellipsis;
}

.badge {
  font-size: var(--text-xs, 12px);
  font-weight: 500;
  color: var(--accent-text);
  background: color-mix(in srgb, var(--accent) 12%, transparent);
  border-radius: var(--radius);
  padding: 0 5px;
}

.close {
  appearance: none;
  border: 0;
  padding: 0;
  width: 16px;
  height: 16px;
  margin-right: var(--space-1);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  border-radius: var(--radius);
  background: transparent;
  color: var(--text-muted);
  cursor: pointer;
  transition:
    background-color var(--motion-fast),
    color var(--motion-fast);
}

.close:hover {
  background: color-mix(in srgb, var(--danger) 14%, transparent);
  color: var(--danger);
}

.close:focus-visible {
  outline: 2px solid var(--focus-ring);
  outline-offset: 1px;
}
</style>
