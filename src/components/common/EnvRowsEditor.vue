<script setup lang="ts">
/** 环境变量行编辑器（键 / 值）：脚本配置段与设置页共用。
 *  内部保留空键行和重复键行，只对外报出其余的行。重复行不进草稿，
 *  调用方在保存 / 运行前按 update:duplicates 拦下。 */

import { computed, ref, watch } from "vue";

import AppButton from "@/components/common/AppButton.vue";
import AppIcon from "@/components/common/AppIcon.vue";
import AppInput from "@/components/common/AppInput.vue";
import {
  duplicateEnvKeys,
  duplicateEnvRowIndexes,
  mergeEnvRows,
  reportedEnvRows,
  type EnvRow,
} from "./envRows";

export type { EnvRow };

const props = defineProps<{
  modelValue: EnvRow[];
  addLabel: string;
  removeLabel: string;
  keyPlaceholder: string;
  valuePlaceholder: string;
}>();

const emit = defineEmits<{
  "update:modelValue": [rows: EnvRow[]];
  /** 当前重复的键：非空时调用方应拦下保存 / 运行 */
  "update:duplicates": [keys: string[]];
}>();

const rows = ref<EnvRow[]>([]);
const duplicateIndexes = computed(() => duplicateEnvRowIndexes(rows.value));

// 父组件回环：本地行原位保留，否则清空某个键后这一行会挪到末尾，输入焦点落到别的行上
watch(
  () => props.modelValue,
  (next) => setRows(mergeEnvRows(rows.value, next)),
  { immediate: true, deep: true },
);

function setRows(next: EnvRow[]) {
  rows.value = next;
  emit("update:duplicates", duplicateEnvKeys(next));
}

function commit(next: EnvRow[]) {
  setRows(next);
  emit("update:modelValue", reportedEnvRows(next));
}

function setRow(index: number, patch: Partial<EnvRow>) {
  commit(rows.value.map((r, i) => (i === index ? { ...r, ...patch } : r)));
}

function addRow() {
  commit([...rows.value, { key: "", value: "" }]);
}

function removeRow(index: number) {
  commit(rows.value.filter((_, i) => i !== index));
}
</script>

<template>
  <div class="env-editor">
    <div v-for="(row, index) in rows" :key="index" class="row">
      <AppInput
        :model-value="row.key"
        :class="{ invalid: duplicateIndexes.has(index) }"
        :placeholder="keyPlaceholder"
        :aria-label="keyPlaceholder"
        :aria-invalid="duplicateIndexes.has(index) ? 'true' : undefined"
        autocomplete="off"
        @update:model-value="setRow(index, { key: $event })"
      />
      <AppInput
        :model-value="row.value"
        :placeholder="valuePlaceholder"
        :aria-label="valuePlaceholder"
        @update:model-value="setRow(index, { value: $event })"
      />
      <AppButton variant="ghost" icon class="shrink" :label="removeLabel" @click="removeRow(index)">
        <AppIcon name="close" :size="14" />
      </AppButton>
    </div>
    <AppButton variant="ghost" class="add" @click="addRow">{{ addLabel }}</AppButton>
  </div>
</template>

<style scoped>
.env-editor {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
  align-items: flex-start;
}

.row {
  display: flex;
  gap: var(--space-2);
  align-items: center;
  width: 100%;
}

.row > :deep(.app-input) {
  flex: 1;
  /* 允许收缩：窄栏里不被长值挤出新横向滚动 */
  min-width: 0;
}

/* 重复 KEY 的红框要压过 AppInput 自己的悬停描边 */
.app-input.invalid,
.app-input.invalid:hover:not(:disabled) {
  border-color: var(--danger);
}

.shrink {
  flex-shrink: 0;
}

.add {
  align-self: flex-start;
}
</style>
