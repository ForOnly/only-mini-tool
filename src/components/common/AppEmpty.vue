<script setup lang="ts">
import AppIcon, { type IconName } from "./AppIcon.vue";

defineProps<{
  icon?: IconName;
  title: string;
  description?: string;
  /** 紧凑模式：面板内小空态/错误态（小号标题、去装饰间距） */
  compact?: boolean;
}>();
</script>

<template>
  <div class="empty" :class="{ compact }">
    <span v-if="icon && !compact" class="mark"><AppIcon :name="icon" :size="28" /></span>
    <h2>{{ title }}</h2>
    <p v-if="description">{{ description }}</p>
    <div v-if="$slots.default" class="actions">
      <slot />
    </div>
  </div>
</template>

<style scoped>
.empty {
  text-align: center;
  max-width: min(420px, 100%);
  overflow-wrap: anywhere;
}

.mark {
  display: inline-grid;
  place-items: center;
  width: 56px;
  height: 56px;
  margin-bottom: var(--space-4);
  border-radius: calc(var(--radius) + 4px);
  color: var(--accent-text);
  background: color-mix(in srgb, var(--accent) 10%, transparent);
  box-shadow: var(--glass-icon-edge);
}
@media (max-height: 540px) {
  .mark {
    display: none;
  }
}
.empty.compact {
  max-width: none;
}

h2 {
  margin: 0 0 var(--space-2);
  font-family: var(--font-display);
  font-size: var(--text-lg);
  font-weight: var(--font-weight-title);
  color: var(--text);
}

.compact h2 {
  font-size: var(--text-md);
  margin-bottom: var(--space-1);
}

p {
  margin: 0;
  color: var(--text-muted);
  font-size: var(--text-md);
  line-height: 1.6;
  text-wrap: pretty;
}

.actions {
  margin-top: var(--space-4);
  display: flex;
  gap: var(--space-2);
  justify-content: center;
  flex-wrap: wrap;
}
</style>
