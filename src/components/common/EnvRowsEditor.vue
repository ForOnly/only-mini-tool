<script setup lang="ts">
/** 环境变量行编辑器（键 / 值）：脚本配置段与设置页共用。
 *  内部允许保留空键的草稿行；对外只报出有键的行。 */

import { ref, watch } from "vue";

import AppButton from "@/components/common/AppButton.vue";
import AppInput from "@/components/common/AppInput.vue";

export interface EnvRow {
  key: string;
  value: string;
}

const props = defineProps<{
  modelValue: EnvRow[];
  addLabel: string;
  removeLabel: string;
  keyPlaceholder: string;
  valuePlaceholder: string;
}>();

const emit = defineEmits<{
  "update:modelValue": [rows: EnvRow[]];
}>();

const rows = ref<EnvRow[]>([]);

watch(
  () => props.modelValue,
  (next) => {
    // 保留正在编辑的空键行，避免外部 patch 冲掉刚点的「添加」
    const blanks = rows.value.filter((r) => !r.key.trim());
    rows.value = [...next, ...blanks];
  },
  { immediate: true, deep: true },
);

function commit(next: EnvRow[]) {
  rows.value = next;
  emit(
    "update:modelValue",
    next.filter((r) => r.key.trim()),
  );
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
        :placeholder="keyPlaceholder"
        :aria-label="keyPlaceholder"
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
        ✕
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

.shrink {
  flex-shrink: 0;
}

.add {
  align-self: flex-start;
}
</style>
