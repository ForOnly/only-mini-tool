<script setup lang="ts">
/** 参数值控件：按参数类型渲染（布尔勾选 / 下拉 / 路径带浏览 / 数字 / 多行文本 / 掩码输入）。
 *  说明显示在控件下方；校验没过时红框加一句原因。填过与默认值不同的值时，旁边给「恢复默认值」。
 *  展开与否都常显——改参数值、重跑是最高频的操作。 */

import { computed } from "vue";
import { useI18n } from "vue-i18n";
import { open } from "@tauri-apps/plugin-dialog";

import AppButton from "@/components/common/AppButton.vue";
import AppIcon from "@/components/common/AppIcon.vue";
import AppInput from "@/components/common/AppInput.vue";
import AppSelect, { type AppSelectOption } from "@/components/common/AppSelect.vue";
import type { ScriptParamDef } from "@/api/types";

const props = defineProps<{
  def: ScriptParamDef;
  modelValue?: string;
  /** 校验未过：红框 */
  invalid?: boolean;
  /** 就地显示的校验提示 */
  issue?: string;
}>();

const emit = defineEmits<{
  "update:modelValue": [value: string];
}>();

const { t } = useI18n();

const options = computed<AppSelectOption[]>(() =>
  (props.def.options ?? []).filter((opt) => opt.trim()).map((opt) => ({ value: opt, label: opt })),
);

/** 空值在运行时按默认值算（withSchemaDefaults）：没碰过的布尔参数要显示出默认值的状态 */
const checked = computed(
  () =>
    props.modelValue === "true" ||
    props.modelValue === "1" ||
    (!props.modelValue && props.def.default === "true"),
);

/** 有默认值、且填了一个与它不同的值：清空就回到默认 */
const canReset = computed(() => {
  const fallback = props.def.default;
  return (
    fallback != null &&
    fallback !== "" &&
    props.modelValue != null &&
    props.modelValue !== "" &&
    props.modelValue !== fallback
  );
});

const inputType = computed(() =>
  props.def.type === "number" ? "number" : props.def.type === "secret" ? "password" : "text",
);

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
      v-else-if="def.type === 'text'"
      multiline
      :model-value="modelValue ?? ''"
      :aria-label="def.label || def.key"
      :aria-invalid="invalid ? 'true' : undefined"
      @update:model-value="emit('update:modelValue', $event)"
    />
    <AppInput
      v-else
      :type="inputType"
      :model-value="modelValue ?? ''"
      :min="def.min ?? undefined"
      :max="def.max ?? undefined"
      :step="def.step ?? undefined"
      :aria-label="def.label || def.key"
      :aria-invalid="invalid ? 'true' : undefined"
      @update:model-value="emit('update:modelValue', $event)"
    />
    <AppButton
      v-if="canReset"
      variant="ghost"
      icon
      class="reset"
      :label="t('scripts.paramResetDefault')"
      @click="emit('update:modelValue', '')"
    >
      <AppIcon name="reset" :size="14" />
    </AppButton>
    <p v-if="def.description" class="desc">{{ def.description }}</p>
    <p v-if="issue" class="error" role="alert">{{ issue }}</p>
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

/* 图标钮贴着输入框，高度对齐；带 .param-value 提高特异性，压过 AppButton 自己的尺寸 */
.param-value .reset {
  flex-shrink: 0;
  min-height: 26px;
  padding: var(--space-1);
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

.desc,
.error {
  flex-basis: 100%;
  margin: 0;
  font-size: var(--text-xs, 12px);
}

.desc {
  color: var(--text-muted);
  white-space: pre-wrap;
}

.error {
  color: var(--danger);
}
</style>
