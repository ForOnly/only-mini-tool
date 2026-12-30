<script setup lang="ts">
import type { Component } from "vue";
import { vTip } from "@/components/common/tooltip";

defineProps<{
  title: string;
  description?: string;
  icon: Component;
  running?: boolean;
}>();
</script>

<template>
  <!-- 菜单触发、展开态与键盘操作由外层 DropdownMenuTrigger 经属性透传接管 -->
  <button type="button" class="card glass glass-soft" v-tip="description || undefined">
    <span class="icon-wrap">
      <component :is="icon" />
      <span
        class="status"
        :class="running ? 'on' : 'off'"
        role="img"
        :aria-label="running ? $t('launcher.running') : $t('launcher.stopped')"
      />
    </span>
    <span class="label">{{ title }}</span>
    <span v-if="description" class="desc">{{ description }}</span>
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
  border: 0;
  border-radius: calc(var(--radius) + 4px);
  box-shadow: var(--glass-edge-shadow), var(--shadow-panel);
  color: var(--text);
  cursor: pointer;
  transition:
    transform var(--motion-spring),
    background-color var(--motion-spring),
    box-shadow var(--motion-spring);
  min-height: var(--launcher-card-min);
  aspect-ratio: 1;
  box-sizing: border-box;
}

.card:hover {
  --glass-rim: var(--glass-rim-hover);
  background-color: var(--glass-soft-hover);
  box-shadow: var(--glass-edge-shadow), var(--shadow-panel-hover);
  transform: translateY(-2px) scale(1.02);
}

.card:active {
  transform: scale(0.98);
  box-shadow: var(--glass-edge-shadow), var(--shadow-panel);
}

.card[aria-expanded="true"] {
  --glass-rim: var(--glass-rim-hover);
  background-color: var(--glass-soft-hover);
  box-shadow:
    var(--glass-edge-shadow),
    0 0 0 1px var(--accent-text),
    var(--shadow-panel-hover);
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
  border-radius: var(--radius);
  background: var(--glass-icon-bg);
  box-shadow: var(--glass-icon-edge);
  color: var(--accent-text);
  flex-shrink: 0;
}

.icon-wrap > :first-child {
  filter: drop-shadow(0 0 6px var(--glass-icon-glow));
}

.icon {
  width: 80%;
  height: 80%;
  display: block;
}

.status {
  position: absolute;
  top: -1px;
  right: -1px;
  width: 7px;
  height: 7px;
  border-radius: 50%;
  transform: translate(15%, -15%);
}

.status.on {
  background: var(--status-running);
  box-shadow:
    inset 0 1px 1px var(--glass-highlight),
    0 0 0 1.5px var(--glass-badge-ring),
    0 0 8px 1px color-mix(in srgb, var(--status-running) 48%, transparent);
}

.status.off {
  background: var(--status-stopped);
  box-shadow:
    inset 0 1px 1px var(--glass-highlight),
    0 0 0 1.5px var(--glass-badge-ring),
    0 0 8px 1px color-mix(in srgb, var(--status-stopped) 52%, transparent);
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

/* 描述最多两行；放不下的靠卡片 title 兜底 */
.desc {
  max-width: 100%;
  display: -webkit-box;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 2;
  overflow: hidden;
  color: var(--text-muted);
  font-size: var(--text-xs);
  line-height: 1.4;
  text-align: center;
}

:root[data-motion="off"] .card:hover,
:root[data-motion="off"] .card[aria-expanded="true"]:hover {
  transform: none;
}
</style>
