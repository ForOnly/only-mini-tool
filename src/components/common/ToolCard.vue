<script setup lang="ts">
import type { Component } from "vue";

defineProps<{
  title: string;
  description?: string;
  icon: Component;
  running?: boolean;
}>();

defineEmits<{
  click: [event: MouseEvent];
}>();
</script>

<template>
  <button
    type="button"
    class="card"
    data-menu-anchor
    :title="description || undefined"
    @click="$emit('click', $event)"
  >
    <span class="icon-wrap">
      <component :is="icon" />
      <span
        class="status"
        :class="running ? 'on' : 'off'"
        :aria-label="running ? $t('launcher.running') : $t('launcher.stopped')"
      />
    </span>
    <span class="label">{{ title }}</span>
  </button>
</template>

<style scoped>
.card {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: var(--space-2);
  width: 100%;
  padding: var(--space-2);
  border: 1px solid var(--border);
  border-radius: calc(var(--radius) + 2px);
  background: var(--surface);
  color: var(--text);
  cursor: pointer;
  transition:
    transform var(--motion-fast),
    border-color var(--motion-fast),
    box-shadow var(--motion-fast);
  min-height: var(--launcher-card-min);
  aspect-ratio: 1;
  box-sizing: border-box;
}

.card:hover {
  border-color: var(--accent);
  box-shadow: var(--shadow-panel);
  transform: translateY(-2px);
}

.card[aria-expanded="true"] {
  border-color: var(--accent);
  box-shadow: var(--shadow-panel);
  transform: none;
}

.card[aria-expanded="true"]:hover {
  transform: none;
}

.card:focus-visible {
  outline: 2px solid var(--focus-ring);
  outline-offset: 2px;
}

.icon-wrap {
  position: relative;
  display: flex;
  align-items: center;
  justify-content: center;
  width: var(--launcher-icon-size);
  height: var(--launcher-icon-size);
  border-radius: calc(var(--radius) + 2px);
  background: color-mix(in srgb, var(--accent) 14%, var(--surface));
  color: var(--accent);
  flex-shrink: 0;
}

.icon {
  width: 80%;
  height: 80%;
  display: block;
}

.status {
  position: absolute;
  top: 0;
  right: 0;
  width: 8px;
  height: 8px;
  border-radius: 50%;
  box-shadow: 0 0 0 2px color-mix(in srgb, var(--accent) 14%, var(--surface));
  transform: translate(15%, -15%);
}

.status.on {
  background: var(--status-running);
}

.status.off {
  background: var(--status-stopped);
}

.label {
  font-family: var(--font-display);
  font-weight: var(--font-weight-title);
  font-size: var(--text-md);
  line-height: 1.2;
  text-align: center;
  max-width: 100%;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

@media (prefers-reduced-motion: reduce) {
  .card:hover,
  .card[aria-expanded="true"]:hover {
    transform: none;
  }
}
</style>
