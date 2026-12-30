<script setup lang="ts">
import { storeToRefs } from "pinia";
import { computed, onMounted } from "vue";
import { useI18n } from "vue-i18n";

import type { UiTheme } from "@/api/types";
import AppField from "@/components/common/AppField.vue";
import AppSelect, { type AppSelectOption } from "@/components/common/AppSelect.vue";
import { useAppearanceStore, type MotionPreference } from "@/composables/appearanceStore";
import { useMessageStore } from "@/composables/messageStore";

const { t } = useI18n();
const { appearance, errorMessage, motionPreference } = storeToRefs(useAppearanceStore());
const { refresh, setTheme, setMotion } = useAppearanceStore();
const { error } = useMessageStore();

const themeOptions = computed<AppSelectOption<UiTheme>[]>(() => [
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

onMounted(() => {
  void refresh().then(reportError);
});

async function onThemeChange(value: UiTheme) {
  await setTheme(value);
  reportError();
}
</script>

<template>
  <section class="section glass">
    <h2>{{ t("settings.section.appearance") }}</h2>
    <AppField :label="t('settings.theme')">
      <!-- 主题经 setTheme 写入后由 store 刷新，状态不在这里双向绑定 -->
      <AppSelect
        class="theme-select"
        :model-value="appearance?.preference ?? 'system'"
        :options="themeOptions"
        @update:model-value="onThemeChange"
      />
    </AppField>
    <AppField :label="t('settings.motion')" :hint="t('settings.motionHint')">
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

.section :deep(.field) {
  margin-bottom: 0;
}

.theme-select {
  max-width: 420px;
}
</style>
