<script setup lang="ts">
/** 参数卡：常显标签 + 当前值；展开后编辑定义（key、类型、传参方式、必填、默认值、选项）。 */

import { computed } from "vue";
import { useI18n } from "vue-i18n";

import AppButton from "@/components/common/AppButton.vue";
import AppIcon from "@/components/common/AppIcon.vue";
import AppInput from "@/components/common/AppInput.vue";
import AppSelect, { type AppSelectOption } from "@/components/common/AppSelect.vue";
import type {
  ScriptParamDef,
  ScriptParamPassAs,
  ScriptParamType,
  ScriptPathMode,
} from "@/api/types";
import ScriptParamValue from "@/tools/scripts/ScriptParamValue.vue";

const props = defineProps<{
  def: ScriptParamDef;
  expanded: boolean;
  value?: string;
  invalid?: boolean;
}>();

const emit = defineEmits<{
  toggle: [];
  remove: [];
  "update:def": [partial: Partial<ScriptParamDef>];
  "update:value": [value: string];
}>();

const { t } = useI18n();

const PARAM_TYPE_OPTIONS: AppSelectOption<ScriptParamType>[] = [
  { value: "string", label: "string" },
  { value: "number", label: "number" },
  { value: "boolean", label: "boolean" },
  { value: "select", label: "select" },
  { value: "path", label: "path" },
];

const PASS_AS_OPTIONS: AppSelectOption<ScriptParamPassAs>[] = [
  { value: "env", label: "env" },
  { value: "arg", label: "arg" },
  { value: "stdin", label: "stdin" },
];

const pathModeOptions = computed<AppSelectOption<ScriptPathMode>[]>(() => [
  { value: "file", label: t("scripts.pathFile") },
  { value: "dir", label: t("scripts.pathDir") },
]);

const defaultOptions = computed<AppSelectOption[]>(() =>
  props.def.options.map((opt) => ({ value: opt, label: opt })),
);

function onTypeChange(type: ScriptParamType) {
  emit("update:def", {
    type,
    options: type === "select" ? (props.def.options.length ? props.def.options : [""]) : [],
    pathMode: type === "path" ? "file" : undefined,
  });
}
</script>

<template>
  <div class="card" :class="{ expanded, invalid }">
    <div class="row">
      <button type="button" class="toggle" :aria-expanded="expanded" @click="emit('toggle')">
        <AppIcon name="chevronRight" :size="14" class="chevron" :class="{ open: expanded }" />
        <span class="label">{{ def.label || def.key || "?" }}</span>
        <em class="type">{{ def.type }}</em>
        <span v-if="def.required" class="req" aria-hidden="true">*</span>
      </button>
      <ScriptParamValue
        class="value"
        :def="def"
        :model-value="value"
        :invalid="invalid"
        @update:model-value="(v) => emit('update:value', v)"
      />
    </div>

    <div v-if="expanded" class="def-editor">
      <label class="field">
        <span class="mini">key</span>
        <AppInput
          :model-value="def.key"
          :placeholder="t('scripts.paramKey')"
          :aria-label="t('scripts.paramKey')"
          @update:model-value="emit('update:def', { key: $event })"
        />
      </label>
      <label class="field">
        <span class="mini">{{ t("scripts.paramLabel") }}</span>
        <AppInput
          :model-value="def.label"
          :placeholder="t('scripts.paramLabel')"
          :aria-label="t('scripts.paramLabel')"
          @update:model-value="emit('update:def', { label: $event })"
        />
      </label>
      <div class="row2">
        <AppSelect
          :model-value="def.type"
          :options="PARAM_TYPE_OPTIONS"
          :aria-label="t('scripts.paramType')"
          @update:model-value="onTypeChange"
        />
        <AppSelect
          :model-value="def.passAs"
          :options="PASS_AS_OPTIONS"
          :aria-label="t('scripts.paramPassAs')"
          @update:model-value="(passAs) => emit('update:def', { passAs })"
        />
      </div>
      <label class="check">
        <input
          type="checkbox"
          :checked="def.required"
          @change="emit('update:def', { required: ($event.target as HTMLInputElement).checked })"
        />
        {{ t("scripts.required") }}
      </label>
      <!-- default：boolean 勾选、select 下拉（有选项时）、其余文本 -->
      <label v-if="def.type === 'boolean'" class="check">
        <input
          type="checkbox"
          :checked="def.default === 'true'"
          @change="
            emit('update:def', {
              default: ($event.target as HTMLInputElement).checked ? 'true' : undefined,
            })
          "
        />
        {{ t("scripts.paramDefault") }}
      </label>
      <label v-else class="field">
        <span class="mini">{{ t("scripts.paramDefault") }}</span>
        <AppSelect
          v-if="def.type === 'select' && def.options.length"
          :model-value="def.default ?? ''"
          :options="defaultOptions"
          unset-label="—"
          :aria-label="t('scripts.paramDefault')"
          @update:model-value="(value) => emit('update:def', { default: value || undefined })"
        />
        <AppInput
          v-else
          :model-value="def.default ?? ''"
          :placeholder="t('scripts.paramDefault')"
          :aria-label="t('scripts.paramDefault')"
          @update:model-value="emit('update:def', { default: $event || undefined })"
        />
      </label>
      <label v-if="def.type === 'select'" class="field">
        <span class="mini">{{ t("scripts.selectOptionsShort") }}</span>
        <AppInput
          :model-value="def.options.join(',')"
          :placeholder="t('scripts.selectOptions')"
          :aria-label="t('scripts.selectOptions')"
          @update:model-value="
            emit('update:def', {
              options: $event
                .split(',')
                .map((s) => s.trim())
                .filter(Boolean),
            })
          "
        />
      </label>
      <label v-if="def.type === 'path'" class="field">
        <span class="mini">{{ t("scripts.pathMode") }}</span>
        <AppSelect
          :model-value="def.pathMode ?? 'file'"
          :options="pathModeOptions"
          :aria-label="t('scripts.pathMode')"
          @update:model-value="(pathMode) => emit('update:def', { pathMode })"
        />
      </label>
      <AppButton variant="ghost" class="remove" @click="emit('remove')">
        {{ t("scripts.delete") }}
      </AppButton>
    </div>
  </div>
</template>

<style scoped>
.card {
  display: flex;
  flex-direction: column;
  padding: var(--space-1) var(--space-2);
  background: color-mix(in srgb, var(--paper) 42%, transparent);
  border: 1px solid var(--glass-control-border);
  border-radius: var(--radius);
}

.card.invalid {
  border-color: var(--danger);
}

.row {
  display: flex;
  align-items: center;
  gap: var(--space-1);
  min-width: 0;
}

/* 标签区最多占卡片一半：把宽度让给值控件 */
.toggle {
  appearance: none;
  display: flex;
  align-items: center;
  gap: 4px;
  flex: 0 1 auto;
  max-width: 55%;
  min-width: 0;
  margin: 0;
  padding: var(--space-1);
  border: 0;
  border-radius: var(--radius);
  background: transparent;
  color: var(--text);
  font-size: var(--text-sm);
  text-align: left;
  cursor: pointer;
}

.toggle:hover {
  background: color-mix(in srgb, var(--text) 6%, transparent);
}

.toggle:focus-visible {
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

.label {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-weight: 600;
}

.type {
  font-style: normal;
  color: var(--text-muted);
  font-size: var(--text-xs, 12px);
}

.req {
  color: var(--danger);
}

.value {
  flex: 1;
  min-width: 0;
}

.def-editor {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
  margin-top: var(--space-2);
  padding-top: var(--space-2);
  border-top: 1px solid var(--glass-control-border);
}

.field {
  display: flex;
  align-items: center;
  gap: var(--space-2);
}

.field > :deep(.app-input),
.field > :deep(.app-select) {
  flex: 1;
  min-width: 0;
}

.mini {
  flex: 0 0 3.2em;
  color: var(--text-muted);
  font-size: var(--text-sm);
}

.row2 {
  display: flex;
  gap: var(--space-2);
}

.row2 > :deep(.app-select) {
  flex: 1;
  min-width: 0;
}

.check {
  display: flex;
  align-items: center;
  gap: 4px;
  color: var(--text);
  font-size: var(--text-sm);
}

.remove {
  align-self: flex-end;
}
</style>
