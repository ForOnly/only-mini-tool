<script setup lang="ts" generic="T extends string">
/** 下拉选择（Reka Select 封装）：键盘漫游、输入定位、越界翻转由 Reka 负责。
 *  Reka 的选项值不能为空串，空串在内部映射为哨兵值——对外 modelValue 仍以空串表示未设置。 */

import { computed, inject } from "vue";
import type { AcceptableValue } from "reka-ui";
import {
  SelectContent,
  SelectIcon,
  SelectItem,
  SelectItemIndicator,
  SelectItemText,
  SelectPortal,
  SelectRoot,
  SelectTrigger,
  SelectValue,
  SelectViewport,
} from "reka-ui";

import AppIcon from "@/components/common/AppIcon.vue";
import { FIELD_KEY } from "@/components/common/fieldContext";

export interface AppSelectOption<T extends string = string> {
  value: T;
  label: string;
}

const UNSET = "\u0000unset";

const props = withDefaults(
  defineProps<{
    modelValue: T | "";
    options: AppSelectOption<T>[];
    /** 传入即在最前加一项「未设置」（值为空串） */
    unsetLabel?: string;
    placeholder?: string;
    disabled?: boolean;
    /** 不在 AppField 里时给触发按钮的可访问名称 */
    ariaLabel?: string;
  }>(),
  {
    unsetLabel: undefined,
    placeholder: undefined,
    disabled: false,
    ariaLabel: undefined,
  },
);

const emit = defineEmits<{
  "update:modelValue": [value: T];
}>();

// 放在 AppField 里时自动关联其标签与提示
const field = inject(FIELD_KEY, null);
const id = computed(() => field?.controlId);
const describedBy = computed(() => field?.describedBy.value);

const innerValue = computed(() => (props.modelValue === "" ? UNSET : props.modelValue));

const allOptions = computed<AppSelectOption<T | typeof UNSET>[]>(() =>
  props.unsetLabel ? [{ value: UNSET, label: props.unsetLabel }, ...props.options] : props.options,
);

function onUpdate(value: AcceptableValue) {
  // 带 unsetLabel 的调用方 T 为 string，空串即「未设置」
  emit("update:modelValue", (value === UNSET ? "" : value) as T);
}
</script>

<template>
  <!-- SelectRoot 无 DOM：包一层真实根元素，调用方的 class 与 scoped 作用域才落得下来 -->
  <div class="app-select">
    <SelectRoot :model-value="innerValue" :disabled="disabled" @update:model-value="onUpdate">
      <SelectTrigger
        :id="id"
        class="trigger"
        :disabled="disabled"
        :aria-label="ariaLabel"
        :aria-describedby="describedBy"
      >
        <SelectValue :placeholder="placeholder" />
        <SelectIcon class="icon" aria-hidden="true">
          <AppIcon name="chevronDown" />
        </SelectIcon>
      </SelectTrigger>
      <SelectPortal>
        <!-- 弹层根元素由 Reka 经 Teleport 渲染，且 SelectContent 的根是片段：scoped 的作用域属性传不到它上，
             这一处改用 CSS Modules（类名直接写在元素上）。插槽里的选项仍走 scoped -->
        <SelectContent
          :class="[$style.content, 'glass', 'glass-strong', 'popup-motion']"
          position="popper"
          :side-offset="4"
        >
          <SelectViewport class="viewport">
            <!-- key 带上文案：Reka 只在选项挂载时登记一次显示文案，同值项的文案变了要靠重挂刷新 -->
            <SelectItem
              v-for="opt in allOptions"
              :key="`${opt.value}\u0000${opt.label}`"
              :value="opt.value"
              class="item"
            >
              <SelectItemText>{{ opt.label }}</SelectItemText>
              <SelectItemIndicator class="indicator" aria-hidden="true">
                <AppIcon name="check" :size="16" />
              </SelectItemIndicator>
            </SelectItem>
          </SelectViewport>
        </SelectContent>
      </SelectPortal>
    </SelectRoot>
  </div>
</template>

<style scoped>
.app-select {
  min-width: 0;
}

.trigger {
  box-sizing: border-box;
  display: inline-flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-2);
  width: 100%;
  min-height: 36px;
  padding: var(--space-2) var(--space-3);
  border-radius: var(--radius);
  border: 1px solid var(--glass-control-border);
  background: var(--control-fill);
  color: var(--text);
  font-size: var(--text-md);
  line-height: 1.25;
  text-align: left;
  cursor: pointer;
  transition:
    background-color var(--motion-fast),
    box-shadow var(--motion-fast),
    border-color var(--motion-fast),
    opacity var(--motion-fast);
}

.trigger:hover:not(:disabled) {
  border-color: color-mix(in srgb, var(--accent-text) 45%, var(--glass-control-border));
}

.trigger[data-state="open"] {
  border-color: var(--accent-text);
  background-color: var(--paper);
  box-shadow: 0 0 0 3px color-mix(in srgb, var(--accent) 12%, transparent);
}

.trigger:focus-visible {
  outline: 2px solid var(--focus-ring);
  outline-offset: var(--input-focus-offset);
}

.trigger:disabled {
  opacity: 0.55;
  cursor: not-allowed;
}

.trigger[data-placeholder] {
  color: var(--text-muted);
}

.trigger[data-state="open"] .icon {
  transform: rotate(180deg);
  color: var(--accent-text);
}

.icon {
  transition:
    transform var(--motion-spring),
    color var(--motion-fast);
  display: inline-flex;
  flex-shrink: 0;
  width: 16px;
  height: 16px;
  color: var(--text-muted);
}

.viewport {
  padding: var(--space-1);
}

.item {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-2);
  padding: var(--space-2);
  border-radius: calc(var(--radius) - 2px);
  font-size: var(--text-md);
  color: var(--text);
  cursor: pointer;
  outline: none;
  transition: background-color var(--motion-fast);
}

.item[data-highlighted] {
  background: color-mix(in srgb, var(--text) 10%, transparent);
}

.item[data-state="checked"] {
  color: var(--accent-text);
}
.item[data-state="checked"][data-highlighted] {
  background: color-mix(in srgb, var(--accent-text) 10%, transparent);
}

.indicator {
  color: var(--accent-text);
}
</style>

<style module>
.content {
  /* 对话框里放下拉时，选项要盖过 AppConfirm 的遮罩和本体 */
  z-index: calc(var(--z-dialog) + 2);
  min-width: var(--reka-select-trigger-width);
  max-height: var(--reka-select-content-available-height);
  border-radius: var(--radius);
  box-shadow: var(--glass-edge-shadow), var(--shadow-menu);
  overflow: hidden;
}
</style>
