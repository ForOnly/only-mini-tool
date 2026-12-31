<script setup lang="ts">
import { vTip } from "@/components/common/tooltip";
defineProps<{
  isMaximized: boolean;
}>();

const emit = defineEmits<{
  minimize: [];
  "toggle-maximize": [];
  close: [];
}>();
</script>

<template>
  <div class="controls" data-tauri-drag-region>
    <button
      type="button"
      class="ctrl"
      v-tip="$t('shell.windowMinimize')"
      :aria-label="$t('shell.windowMinimize')"
      @click="emit('minimize')"
    >
      <svg class="ico" viewBox="0 0 24 24" fill="none" aria-hidden="true">
        <path
          d="M5 12h14"
          stroke="currentColor"
          stroke-width="2"
          stroke-linecap="round"
          stroke-linejoin="round"
        />
      </svg>
    </button>
    <button
      type="button"
      class="ctrl"
      v-tip="isMaximized ? $t('shell.windowRestore') : $t('shell.windowMaximize')"
      :aria-label="isMaximized ? $t('shell.windowRestore') : $t('shell.windowMaximize')"
      @click="emit('toggle-maximize')"
    >
      <svg
        v-if="isMaximized"
        class="ico ico-restore"
        viewBox="0 0 24 24"
        fill="none"
        aria-hidden="true"
      >
        <rect
          x="8"
          y="8"
          width="12"
          height="12"
          rx="2"
          stroke="currentColor"
          stroke-width="2"
          stroke-linecap="round"
          stroke-linejoin="round"
        />
        <path
          d="M4 16V6a2 2 0 0 1 2-2h10"
          stroke="currentColor"
          stroke-width="2"
          stroke-linecap="round"
          stroke-linejoin="round"
        />
      </svg>
      <svg v-else class="ico ico-max" viewBox="0 0 24 24" fill="none" aria-hidden="true">
        <rect
          x="5"
          y="5"
          width="14"
          height="14"
          rx="2"
          stroke="currentColor"
          stroke-width="2"
          stroke-linecap="round"
          stroke-linejoin="round"
        />
      </svg>
    </button>
    <button
      type="button"
      class="ctrl close"
      v-tip="$t('shell.windowClose')"
      :aria-label="$t('shell.windowClose')"
      @click="emit('close')"
    >
      <svg class="ico" viewBox="0 0 24 24" fill="none" aria-hidden="true">
        <path
          d="M18 6L6 18M6 6l12 12"
          stroke="currentColor"
          stroke-width="2"
          stroke-linecap="round"
          stroke-linejoin="round"
        />
      </svg>
    </button>
  </div>
</template>

<style scoped>
.controls {
  display: flex;
  align-items: stretch;
  height: 100%;
  flex-shrink: 0;
}

.controls::before {
  content: "";
  align-self: center;
  height: 16px;
  width: 1px;
  background: color-mix(in srgb, var(--text) 14%, transparent);
  margin-inline: 7px;
  pointer-events: none;
}

.ctrl {
  outline-offset: -3px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 46px;
  height: 100%;
  margin: 0;
  padding: 0;
  border: none;
  background: transparent;
  color: var(--text-muted);
  cursor: pointer;
  transition:
    background-color var(--motion-fast),
    color var(--motion-fast);
}

.ico {
  width: 18px;
  height: 18px;
  display: block;
}

.ico-max,
.ico-restore {
  width: 16px;
  height: 16px;
}

.ctrl:hover {
  color: var(--text);
  background: color-mix(in srgb, var(--text) 8%, transparent);
}

.ctrl.close:hover {
  background: var(--danger-solid);
  color: var(--on-danger);
}
.ctrl:active {
  background: color-mix(in srgb, var(--text) 14%, transparent);
}
.ctrl.close:active {
  background: color-mix(in srgb, var(--danger-solid) 88%, black);
  color: var(--on-danger);
}
@media (max-width: 620px) {
  .ctrl {
    width: 36px;
  }
  .controls::before {
    margin-inline: 3px;
  }
}
</style>
