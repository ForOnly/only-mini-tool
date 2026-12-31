<script setup lang="ts">
import type { Component } from "vue";
import AppIcon from "./AppIcon.vue";
import { vTip } from "@/components/common/tooltip";

defineProps<{
  title: string;
  description?: string;
  icon: Component;
  running?: boolean;
}>();
</script>

<template>
  <button type="button" class="card glass glass-soft">
    <span class="icon-wrap">
      <component :is="icon" />
    </span>
    <span class="identity">
      <span class="label">{{ title }}</span>
      <span class="status" :class="running ? 'on' : 'off'">
        {{ running ? $t("launcher.running") : $t("launcher.stopped") }}
      </span>
    </span>

    <span v-if="description" class="desc" v-tip.overflow="description">{{ description }}</span>
    <span class="open">{{ $t("launcher.open") }} <AppIcon name="chevronRight" :size="16" /></span>
  </button>
</template>

<style scoped>
.card {
  display: grid;
  grid-template-columns: auto minmax(0, 1fr) 34px;
  align-items: center;
  gap: var(--space-3);
  text-align: left;
  width: 100%;
  height: 100%;
  padding: var(--space-4);
  border: 0;
  border-radius: calc(var(--radius) + 4px);
  box-shadow: var(--glass-edge-shadow), var(--shadow-panel);
  color: var(--text);
  cursor: pointer;
  transition:
    opacity var(--motion-fast),
    background-color var(--motion-spring),
    box-shadow var(--motion-spring);
}

.card:hover:enabled,
.card:focus-visible {
  --glass-rim: var(--glass-rim-hover);
  background-color: var(--glass-soft-hover);
  box-shadow: var(--glass-edge-shadow), var(--shadow-panel-hover);
}

.card:active:enabled {
  box-shadow: var(--glass-edge-shadow), var(--shadow-panel);
}

.card:disabled {
  cursor: wait;
  opacity: 0.65;
}
.open {
  grid-column: 1 / -1;
  display: flex;
  align-items: center;
  gap: var(--space-1);
  padding-top: var(--space-3);
  border-top: 1px solid var(--glass-control-border);
  font-size: var(--text-sm);
  font-weight: var(--font-weight-title);
  color: var(--accent-text);
}
.open .app-icon,
.icon-wrap {
  transition: transform var(--motion-spring);
}
:root:not([data-motion="off"]) .card:is(:hover, :focus-visible):enabled .open .app-icon {
  transform: translateX(4px);
}
:root:not([data-motion="off"]) .card:is(:hover, :focus-visible):enabled .icon-wrap {
  transform: translateY(-2px);
}
:root:not([data-motion="off"]) .card:active:enabled .icon-wrap {
  transform: scale(0.94);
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
  color: var(--tool-ink);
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

.identity {
  display: grid;
  gap: var(--space-1);
}

.status {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: var(--text-xs);
  color: var(--text-muted);
}

.status::before {
  content: "";
  width: 7px;
  height: 7px;
  border-radius: 50%;
  background: var(--status-stopped);
  transition:
    background-color var(--motion-normal),
    box-shadow var(--motion-normal);
}

.status.on::before {
  background: var(--status-running);
  box-shadow: 0 0 0 3px color-mix(in srgb, var(--status-running) 14%, transparent);
}

.label {
  font-family: var(--font-display);
  font-weight: var(--font-weight-title);
  font-size: var(--text-base);
  line-height: 1.2;
  max-width: 100%;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.desc {
  grid-column: 1 / -1;
  min-height: 3em;
  max-width: 100%;
  display: -webkit-box;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 2;
  overflow: hidden;
  color: var(--text-muted);
  font-size: var(--text-sm);
  line-height: 1.5;
}
</style>
