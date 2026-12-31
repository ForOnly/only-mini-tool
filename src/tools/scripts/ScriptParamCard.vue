<script setup lang="ts">
/** 参数卡：常显标签 + 当前值；展开后编辑定义（key、类型、传参方式、必填、默认值、选项、说明）。
 *  editable=false（运行模式）时只剩「标签 + 值」这一行，不能展开。 */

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

const props = withDefaults(
  defineProps<{
    def: ScriptParamDef;
    expanded: boolean;
    /** 能否展开改定义；运行模式只填值 */
    editable?: boolean;
    value?: string;
    invalid?: boolean;
    /** 就地显示的校验提示 */
    issue?: string;
    /** key 的即时校验问题（与后端保存校验同一口径），显示在 key 输入框下 */
    keyIssue?: string | null;
    /** 语言的参数模块能给这个参数的取值写法：显示「插入到正文」 */
    insertable?: boolean;
  }>(),
  { editable: true, value: undefined, issue: undefined, keyIssue: null, insertable: false },
);

const emit = defineEmits<{
  toggle: [];
  remove: [];
  /** 把这个参数在正文里的取值写法插到编辑器光标处（页面做） */
  insert: [];
  "update:def": [partial: Partial<ScriptParamDef>];
  "update:value": [value: string];
}>();

const { t } = useI18n();

const PARAM_TYPES: ScriptParamType[] = [
  "string",
  "number",
  "boolean",
  "select",
  "path",
  "text",
  "secret",
];
const PASS_AS: ScriptParamPassAs[] = ["env", "arg", "stdin"];

const typeOptions = computed<AppSelectOption<ScriptParamType>[]>(() =>
  PARAM_TYPES.map((value) => ({ value, label: t(`scripts.paramType_${value}`) })),
);

/** secret 不能走命令行：那一项不给选 */
const passAsOptions = computed<AppSelectOption<ScriptParamPassAs>[]>(() =>
  PASS_AS.filter((value) => value !== "arg" || props.def.type !== "secret").map((value) => ({
    value,
    label: t(`scripts.passAs_${value}`),
  })),
);

const pathModeOptions = computed<AppSelectOption<ScriptPathMode>[]>(() => [
  { value: "file", label: t("scripts.pathFile") },
  { value: "dir", label: t("scripts.pathDir") },
]);

const defaultOptions = computed<AppSelectOption[]>(() =>
  props.def.options.filter((opt) => opt.trim()).map((opt) => ({ value: opt, label: opt })),
);

/** 数字输入框清空时给 undefined；没填完的负号、小数点取到的也是空串 */
function optionalNumber(raw: string): number | undefined {
  return raw.trim() === "" ? undefined : Number(raw);
}

function numberText(value: number | null | undefined): string {
  return value == null ? "" : String(value);
}

function onTypeChange(type: ScriptParamType) {
  const patch: Partial<ScriptParamDef> = {
    type,
    options: type === "select" ? props.def.options : [],
    pathMode: type === "path" ? "file" : undefined,
  };
  // 范围只对 number 有意义；secret 不带默认值，也不走命令行
  if (type !== "number") {
    patch.min = undefined;
    patch.max = undefined;
    patch.step = undefined;
  }
  if (type === "secret") {
    patch.default = undefined;
    if (props.def.passAs === "arg") patch.passAs = "env";
  }
  emit("update:def", patch);
}
</script>

<template>
  <div class="card" :class="{ expanded, invalid }">
    <div class="row">
      <button
        v-if="editable"
        type="button"
        class="toggle"
        :aria-expanded="expanded"
        @click="emit('toggle')"
      >
        <AppIcon name="chevronRight" :size="14" class="chevron" :class="{ open: expanded }" />
        <span class="label">{{ def.label || def.key || "?" }}</span>
        <em class="type">{{ t(`scripts.paramType_${def.type}`) }}</em>
        <span v-if="def.required" class="req" aria-hidden="true">*</span>
      </button>
      <span v-else class="toggle static">
        <span class="label">{{ def.label || def.key || "?" }}</span>
        <em class="type">{{ t(`scripts.paramType_${def.type}`) }}</em>
        <span v-if="def.required" class="req" aria-hidden="true">*</span>
      </span>
      <ScriptParamValue
        class="value"
        :def="def"
        :model-value="value"
        :invalid="invalid"
        :issue="issue"
        @update:model-value="(v) => emit('update:value', v)"
      />
    </div>

    <div v-if="expanded && editable" class="def-editor">
      <div class="key-field" :class="{ invalid: keyIssue }">
        <label class="field">
          <span class="mini">key</span>
          <AppInput
            :model-value="def.key"
            :placeholder="t('scripts.paramKey')"
            :aria-label="t('scripts.paramKey')"
            :aria-invalid="keyIssue ? 'true' : undefined"
            @update:model-value="emit('update:def', { key: $event.trim() })"
          />
        </label>
        <AppButton
          v-if="insertable"
          variant="ghost"
          icon
          class="insert"
          :label="t('scripts.insertParamRef')"
          @click="emit('insert')"
        >
          <AppIcon name="code" :size="14" />
        </AppButton>
      </div>
      <p v-if="keyIssue" class="error" role="alert">{{ keyIssue }}</p>
      <label class="field">
        <span class="mini">{{ t("scripts.paramLabel") }}</span>
        <AppInput
          :model-value="def.label"
          :placeholder="t('scripts.paramLabel')"
          :aria-label="t('scripts.paramLabel')"
          @update:model-value="emit('update:def', { label: $event })"
        />
      </label>
      <label class="field">
        <span class="mini">{{ t("scripts.paramDescription") }}</span>
        <AppInput
          :model-value="def.description ?? ''"
          :placeholder="t('scripts.paramDescriptionHint')"
          :aria-label="t('scripts.paramDescription')"
          @update:model-value="emit('update:def', { description: $event || undefined })"
        />
      </label>
      <div class="row2">
        <AppSelect
          :model-value="def.type"
          :options="typeOptions"
          :aria-label="t('scripts.paramType')"
          @update:model-value="onTypeChange"
        />
        <AppSelect
          :model-value="def.passAs"
          :options="passAsOptions"
          :aria-label="t('scripts.paramPassAs')"
          @update:model-value="(passAs) => emit('update:def', { passAs })"
        />
      </div>
      <p class="explain">{{ t(`scripts.paramTypeHint_${def.type}`) }}</p>
      <p class="explain">{{ t(`scripts.passAsHint_${def.passAs}`) }}</p>
      <label class="check">
        <input
          type="checkbox"
          :checked="def.required"
          @change="emit('update:def', { required: ($event.target as HTMLInputElement).checked })"
        />
        {{ t("scripts.required") }}
      </label>
      <!-- default：secret 没有；boolean 勾选、select 下拉（有选项时）、其余文本 -->
      <template v-if="def.type !== 'secret'">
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
            v-if="def.type === 'select' && defaultOptions.length"
            :model-value="def.default ?? ''"
            :options="defaultOptions"
            unset-label="—"
            :aria-label="t('scripts.paramDefault')"
            @update:model-value="(value) => emit('update:def', { default: value || undefined })"
          />
          <AppInput
            v-else
            :multiline="def.type === 'text'"
            :model-value="def.default ?? ''"
            :placeholder="t('scripts.paramDefault')"
            :aria-label="t('scripts.paramDefault')"
            @update:model-value="emit('update:def', { default: $event || undefined })"
          />
        </label>
      </template>
      <!-- number 的范围与步长：只影响表单上的输入与校验 -->
      <div v-if="def.type === 'number'" class="row3">
        <label class="field">
          <span class="mini">{{ t("scripts.paramMin") }}</span>
          <AppInput
            type="number"
            :model-value="numberText(def.min)"
            :aria-label="t('scripts.paramMin')"
            @update:model-value="emit('update:def', { min: optionalNumber($event) })"
          />
        </label>
        <label class="field">
          <span class="mini">{{ t("scripts.paramMax") }}</span>
          <AppInput
            type="number"
            :model-value="numberText(def.max)"
            :aria-label="t('scripts.paramMax')"
            @update:model-value="emit('update:def', { max: optionalNumber($event) })"
          />
        </label>
        <label class="field">
          <span class="mini">{{ t("scripts.paramStep") }}</span>
          <AppInput
            type="number"
            :model-value="numberText(def.step)"
            :aria-label="t('scripts.paramStep')"
            @update:model-value="emit('update:def', { step: optionalNumber($event) })"
          />
        </label>
      </div>
      <div v-if="def.type === 'select'" class="options-editor">
        <span class="mini">{{ t("scripts.selectOptionsShort") }}</span>
        <ul class="options">
          <li v-for="(option, index) in def.options" :key="index">
            <AppInput
              :model-value="option"
              :aria-label="t('scripts.selectOption')"
              @update:model-value="
                emit('update:def', {
                  options: def.options.map((item, i) => (i === index ? $event : item)),
                })
              "
            />
            <AppButton
              variant="ghost"
              icon
              class="shrink"
              :label="t('scripts.remove')"
              @click="emit('update:def', { options: def.options.filter((_, i) => i !== index) })"
            >
              <AppIcon name="close" :size="14" />
            </AppButton>
          </li>
        </ul>
        <AppButton
          variant="ghost"
          class="add-option"
          @click="emit('update:def', { options: [...def.options, ''] })"
        >
          {{ t("scripts.addOption") }}
        </AppButton>
      </div>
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
  transition: border-color var(--motion-fast);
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
  transition: background-color var(--motion-fast);
}

.toggle:not(.static):hover {
  background: color-mix(in srgb, var(--text) 6%, transparent);
}

.toggle.static {
  cursor: default;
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

.key-field {
  display: flex;
  align-items: center;
  gap: var(--space-1);
}

.key-field > .field {
  flex: 1;
  min-width: 0;
}

.key-field .insert {
  flex-shrink: 0;
  min-height: 26px;
  padding: var(--space-1);
}

.key-field.invalid :deep(.app-input) {
  border-color: var(--danger);
}

.error {
  margin: 0;
  color: var(--danger);
  font-size: var(--text-xs, 12px);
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

.row3 {
  display: flex;
  gap: var(--space-2);
}

.row3 > .field {
  flex: 1;
  min-width: 0;
}

.explain {
  margin: 0;
  color: var(--text-muted);
  font-size: var(--text-xs, 12px);
}

.check {
  display: flex;
  align-items: center;
  gap: 4px;
  color: var(--text);
  font-size: var(--text-sm);
}

.options-editor {
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
}

.options {
  list-style: none;
  margin: 0;
  padding: 0;
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
}

.options li {
  display: flex;
  align-items: center;
  gap: var(--space-2);
}

.options li > :deep(.app-input) {
  flex: 1;
  min-width: 0;
}

.shrink {
  flex-shrink: 0;
}

.add-option,
.remove {
  align-self: flex-end;
}
</style>
