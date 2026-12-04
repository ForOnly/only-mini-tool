<script setup lang="ts">
/** 参数值控件：按参数类型渲染（布尔勾选 / 下拉 / 路径带浏览 / 文本与数字）。
 *  展开与否都常显——改参数值、重跑是最高频的操作。 */

import { computed } from "vue";
import { useI18n } from "vue-i18n";
import { open } from "@tauri-apps/plugin-dialog";

import AppButton from "@/components/common/AppButton.vue";
import AppInput from "@/components/common/AppInput.vue";
import AppSelect, { type AppSelectOption } from "@/components/common/AppSelect.vue";
import type { ScriptParamDef } from "@/api/types";

const props = defineProps<{
  def: ScriptParamDef;
  modelValue?: string;
  /** 校验未过（必填未填）：红框 + 就地提示 */
  invalid?: boolean;
}>();

const emit = defineEmits<{
  "update:modelValue": [value: string];
}>();

const { t } = useI18n();

const options = computed<AppSelectOption[]>(() =>
  (props.def.options ?? []).map((opt) => ({ value: opt, label: opt })),
);

const checked = computed(() => props.modelValue === "true" || props.modelValue === "1");

async function pickPath() {
  const selected = await open({
    directory: props.def.pathMode === "dir",
    multiple: false,
  });
  if (typeof selected === "string") {
    emit("update:modelValue", selected);
  }
}
</script>

<template>
  <div class="param-value" :class="{ invalid }">
    <input
      v-if="def.type === 'boolean'"
      type="checkbox"
      class="check"
      :aria-label="def.label || def.key"
      :checked="checked"
      @change="
        emit('update:modelValue', ($event.target as HTMLInputElement).checked ? 'true' : 'false')
      "
    />
    <AppSelect
      v-else-if="def.type === 'select'"
      :model-value="modelValue ?? ''"
      :options="options"
      unset-label="—"
      :aria-label="def.label || def.key"
      @update:model-value="(value) => emit('update:modelValue', value)"
    />
    <template v-else-if="def.type === 'path'">
      <AppInput
        :model-value="modelValue ?? ''"
        :aria-label="def.label || def.key"
        :aria-invalid="invalid ? 'true' : undefined"
        @update:model-value="emit('update:modelValue', $event)"
      />
      <AppButton variant="ghost" class="shrink" @click="pickPath">
        {{ t("scripts.browse") }}
      </AppButton>
    </template>
    <AppInput
      v-else
      :type="def.type === 'number' ? 'number' : 'text'"
      :model-value="modelValue ?? ''"
      :aria-label="def.label || def.key"
      :aria-invalid="invalid ? 'true' : undefined"
      @update:model-value="emit('update:modelValue', $event)"
    />
    <p v-if="invalid" class="error" role="alert">{{ t("scripts.paramRequiredMissing") }}</p>
  </div>
</template>

<style scoped>
.param-value {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--space-1) var(--space-2);
  min-width: 0;
}

.param-value > :deep(.app-input),
.param-value > :deep(.app-select) {
  flex: 1;
  min-width: 0;
}

.shrink {
  flex-shrink: 0;
}

.check {
  margin: 0;
  width: 16px;
  height: 16px;
  accent-color: var(--accent);
}

/* 无边框的勾选框：无效态用外圈提示 */
.invalid .check {
  outline: 2px solid var(--danger);
  outline-offset: 2px;
}

.invalid :deep(.app-input),
.invalid :deep(.trigger) {
  border-color: var(--danger);
}

.error {
  flex-basis: 100%;
  margin: 0;
  font-size: var(--text-xs, 12px);
  color: var(--danger);
}
</style>
