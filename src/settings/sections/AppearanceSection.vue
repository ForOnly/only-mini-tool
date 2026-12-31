<script setup lang="ts">
import { storeToRefs } from "pinia";
import { computed, onMounted, ref } from "vue";
import { useI18n } from "vue-i18n";

import type { UiTheme } from "@/api/types";
import AppIcon from "@/components/common/AppIcon.vue";
import AppField from "@/components/common/AppField.vue";
import AppSelect, { type AppSelectOption } from "@/components/common/AppSelect.vue";
import { useAppearanceStore, type MotionPreference } from "@/composables/appearanceStore";
import { useMessageStore } from "@/composables/messageStore";

import type { SettingField } from "@/settings/sections";

defineProps<{ fields?: SettingField[] }>();
const { t } = useI18n();
const { appearance, errorMessage, motionPreference } = storeToRefs(useAppearanceStore());
const { refresh, setTheme, setMotion } = useAppearanceStore();
const { error } = useMessageStore();

const themeOptions = computed<{ value: UiTheme; label: string }[]>(() => [
  { value: "system", label: t("settings.themeSystem") },
  { value: "light", label: t("settings.themeLight") },
  { value: "dark", label: t("settings.themeDark") },
]);

const motionOptions = computed<AppSelectOption<MotionPreference>[]>(() => [
  { value: "system", label: t("settings.motionSystem") },
  { value: "on", label: t("settings.motionOn") },
  { value: "off", label: t("settings.motionOff") },
]);

function reportError() {
  if (errorMessage.value) {
    error(errorMessage.value);
  }
}

const saving = ref(true);
onMounted(async () => {
  await refresh();
  saving.value = false;
  reportError();
});
async function onThemeChange(value: UiTheme) {
  if (saving.value || value === appearance.value?.preference) return;
  saving.value = true;
  try {
    await setTheme(value);
    reportError();
  } finally {
    saving.value = false;
  }
}
</script>

<template>
  <section class="section glass">
    <h2>{{ t("settings.section.appearance") }}</h2>
    <fieldset v-show="!fields || fields.includes('theme')" class="themes" :aria-busy="saving">
      <legend>{{ t("settings.theme") }}</legend>
      <div class="options">
        <button
          v-for="option in themeOptions"
          :key="option.value"
          type="button"
          :aria-pressed="(appearance?.preference ?? 'system') === option.value"
          :aria-disabled="saving"
          @click="onThemeChange(option.value)"
        >
          <span class="sample" :class="option.value" aria-hidden="true">
            <span class="preview light"></span>
            <span class="preview dark"></span>
          </span>
          <span class="choice">{{ option.label }} <AppIcon name="check" :size="16" /></span>
        </button>
      </div>
    </fieldset>
    <AppField
      v-show="!fields || fields.includes('motion')"
      :label="t('settings.motion')"
      :tip="t('settings.motionHint')"
    >
      <AppSelect
        class="theme-select"
        :model-value="motionPreference"
        :options="motionOptions"
        @update:model-value="setMotion"
      />
    </AppField>
  </section>
</template>

<style scoped>
.section {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
  padding: var(--space-4);
  margin-bottom: var(--space-4);
  border-radius: var(--radius);
  box-shadow: var(--glass-edge-shadow), var(--shadow-panel);
}

h2 {
  margin: 0;
  font-size: var(--text-base);
  font-weight: var(--font-weight-title);
  color: var(--text);
}

.themes {
  border: 0;
  min-width: 0;
  margin: 0;
  padding: 0;
}
legend {
  padding: 0;
  font-size: var(--text-md);
  font-weight: var(--font-weight-title);
  margin-bottom: var(--space-2);
}
.options {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: var(--space-2);
}
.options button {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
  background: color-mix(in srgb, var(--paper) 50%, transparent);
  color: var(--text);
  border: 1px solid var(--glass-control-border);
  border-radius: var(--radius);
  padding: 6px;
  cursor: pointer;
  transition:
    border-color var(--motion-fast),
    background-color var(--motion-fast);
}
.options button:hover {
  border-color: var(--accent-text);
}
.options button[aria-pressed="true"] {
  background: color-mix(in srgb, var(--accent-text) 10%, transparent);
  color: var(--accent-text);
  border-color: var(--accent-text);
}
.options button[aria-disabled="true"] {
  cursor: wait;
}
.choice {
  display: flex;
  align-items: center;
  justify-content: space-between;
  width: 100%;
  padding: 0 var(--space-1) 2px;
  font-size: var(--text-sm);
  text-align: left;
}
.choice .app-icon {
  opacity: 0;
  transition: opacity var(--motion-fast);
}
button[aria-pressed="true"] .app-icon {
  opacity: 1;
}
.sample {
  position: relative;
  width: 100%;
  height: 62px;
  border-radius: calc(var(--radius) - 5px);
  overflow: hidden;
}
.preview {
  position: absolute;
  inset: 0;
  background: linear-gradient(135deg, #c7ebea, #e0eaff);
  --tile: white;
  --ink: #718096;
  --mark: #0d6b64;
}
.preview.dark {
  background: linear-gradient(135deg, #13312f, #232233);
  --tile: #2b2f38;
  --ink: #adb4c2;
  --mark: #86e3ce;
}
.sample.light .dark,
.sample.dark .light {
  display: none;
}
.system .dark {
  clip-path: polygon(57% 0, 100% 0, 100% 100%, 43% 100%);
}
.preview::before {
  content: "";
  position: absolute;
  inset: 13px 14% -8px;
  border-radius: 7px;
  background:
    linear-gradient(var(--mark), var(--mark)) 12% 22% / 26% 4px no-repeat,
    linear-gradient(var(--ink), var(--ink)) 23% 50% / 62% 3px no-repeat,
    linear-gradient(var(--ink), var(--ink)) 15% 73% / 42% 3px no-repeat,
    var(--tile);
  box-shadow: 0 2px 8px #02061726;
  transition: transform var(--motion-spring);
}
:root:not([data-motion="off"]) .options button:is(:hover, :focus-visible) .preview::before {
  transform: translateY(-3px);
}
@media (max-width: 500px) {
  .options {
    grid-template-columns: 1fr;
  }
  .options button {
    flex-direction: row;
    align-items: center;
  }
  .sample {
    width: 72px;
    height: 42px;
    flex-shrink: 0;
  }
}

.theme-select {
  max-width: 420px;
}
</style>
