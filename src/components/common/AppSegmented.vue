<script setup lang="ts" generic="T extends string">
/** 分段控件：几个互斥选项里选一个（运行 | 编辑）。原生按钮加 aria-pressed，Tab 即可到达。 */

withDefaults(
  defineProps<{
    modelValue: T;
    options: { value: T; label: string }[];
    /** 整组的可访问名称 */
    label: string;
    disabled?: boolean;
  }>(),
  {
    disabled: false,
  },
);

const emit = defineEmits<{
  "update:modelValue": [value: T];
}>();
</script>

<template>
  <div class="segmented" role="group" :aria-label="label">
    <button
      v-for="option in options"
      :key="option.value"
      type="button"
      class="seg"
      :class="{ active: option.value === modelValue }"
      :aria-pressed="option.value === modelValue"
      :disabled="disabled"
      @click="emit('update:modelValue', option.value)"
    >
      {{ option.label }}
    </button>
  </div>
</template>

<style scoped>
.segmented {
  display: inline-flex;
  flex-shrink: 0;
  gap: 2px;
  padding: 2px;
  border: 1px solid var(--glass-control-border);
  border-radius: var(--radius);
  background: var(--control-fill);
}

.seg {
  border: 0;
  border-radius: calc(var(--radius) - 2px);
  padding: 2px 10px;
  min-height: 24px;
  background: transparent;
  color: var(--text-muted);
  font: inherit;
  font-size: var(--text-sm);
  cursor: pointer;
  transition:
    background-color var(--motion-fast),
    box-shadow var(--motion-fast),
    color var(--motion-fast),
    opacity var(--motion-fast);
}

.seg:hover:not(.active):not(:disabled) {
  color: var(--text);
}

.seg.active {
  background: var(--segment-active);
  color: var(--text);
  box-shadow: 0 1px 2px rgb(0 0 0 / 14%);
}

.seg:disabled {
  cursor: default;
  opacity: 0.6;
}

.seg:focus-visible {
  outline: 2px solid var(--focus-ring);
  outline-offset: 1px;
}
</style>
