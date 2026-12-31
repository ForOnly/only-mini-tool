<script setup lang="ts">
import { useI18n } from "vue-i18n";
import { showTooltip, vTip } from "@/components/common/tooltip";

defineProps<{ label: string; text: string }>();
const { t } = useI18n();
</script>

<template>
  <button
    v-tip="text"
    type="button"
    class="help-tip"
    :aria-label="t('common.helpFor', { label })"
    :aria-description="text"
    @click="showTooltip($event.currentTarget as HTMLElement, text)"
  >
    <svg
      width="16"
      height="16"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      stroke-width="1.75"
      stroke-linecap="round"
      aria-hidden="true"
    >
      <circle cx="12" cy="12" r="9.5" />
      <path d="M9.2 9a2.85 2.85 0 1 1 4.4 2.4c-1.2.8-1.6 1.1-1.6 2.1M12 16.8h.01" />
    </svg>
  </button>
</template>

<style scoped>
.help-tip {
  display: inline-grid;
  place-items: center;
  align-self: center;
  flex: none;
  width: 24px;
  height: 24px;
  margin: -2px -4px;
  padding: 0;
  border: 0;
  border-radius: 50%;
  background: transparent;
  color: var(--text-muted);
  cursor: pointer;
  transition:
    color 120ms,
    background-color 120ms;
}
.help-tip:hover,
.help-tip:focus-visible {
  color: var(--accent);
  background: color-mix(in srgb, var(--accent) 10%, transparent);
}
</style>
