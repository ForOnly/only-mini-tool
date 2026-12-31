<script setup lang="ts">
import { vTip } from "@/components/common/tooltip";

withDefaults(
  defineProps<{
    variant?: "primary" | "ghost";
    type?: "button" | "submit";
    /** 方形内边距，只放图标 */
    icon?: boolean;
    /** 图标按钮的可访问名称，同时作为悬停提示 */
    label?: string;
  }>(),
  {
    variant: "primary",
    type: "button",
    icon: false,
    label: undefined,
  },
);
</script>

<template>
  <button v-tip="label" class="btn" :class="[variant, { icon }]" :type="type" :aria-label="label">
    <slot />
  </button>
</template>

<style scoped>
.btn {
  position: relative;
  box-sizing: border-box;
  border: 1px solid transparent;
  border-radius: var(--radius);
  min-height: 36px;
  padding: var(--space-2) var(--space-3);
  cursor: pointer;
  font-size: var(--text-md);
  line-height: 1.25;
  transition:
    box-shadow var(--motion-normal),
    background-color var(--motion-normal),
    color var(--motion-normal),
    border-color var(--motion-normal),
    opacity var(--motion-fast),
    transform var(--motion-spring);
}

.icon {
  min-width: 32px;
  padding: var(--space-1);
  display: inline-flex;
  align-items: center;
  justify-content: center;
}

.primary {
  background-color: var(--accent);
  color: var(--on-accent);
  border-color: var(--accent);
}

.primary:hover:enabled {
  box-shadow: 0 3px 10px -3px color-mix(in srgb, var(--accent) 48%, transparent);
  background-color: var(--accent-hover);
  border-color: var(--accent-hover);
}

.ghost {
  background-color: var(--secondary-fill);
  color: var(--text);
  border-color: var(--glass-control-border);
}

.ghost:hover:enabled {
  border-color: color-mix(in srgb, var(--accent-text) 32%, var(--glass-control-border));
  background-color: color-mix(in srgb, var(--text) 8%, transparent);
}

/* 按压微缩，与桌面卡片同一档 */
.btn:active:not(:disabled) {
  transition-duration: 75ms;
  box-shadow: none;
  transform: scale(0.98);
}

:root[data-motion="off"] .btn:active:enabled {
  transform: none;
}
.btn:disabled {
  opacity: 0.55;
  cursor: not-allowed;
}
</style>
