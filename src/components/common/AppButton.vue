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
    background var(--motion-normal),
    color var(--motion-normal),
    border-color var(--motion-normal);
}

.icon {
  min-width: 32px;
  padding: var(--space-1);
  display: inline-flex;
  align-items: center;
  justify-content: center;
}

.primary {
  background: var(--accent);
  color: var(--on-accent);
  border-color: var(--accent);
}

.primary:hover {
  background: var(--accent-hover);
  border-color: var(--accent-hover);
}

.ghost {
  background: color-mix(in srgb, var(--paper) 55%, transparent);
  color: var(--text);
  border-color: var(--glass-control-border);
}

.ghost:hover {
  background: color-mix(in srgb, var(--text) 8%, transparent);
}

.btn:disabled {
  opacity: 0.55;
  cursor: not-allowed;
}
</style>
