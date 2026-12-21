<script setup lang="ts">
/** 界面语言：默认跟随系统，选了就记住。切换立即生效，别的窗口各自订阅跟着切。 */

import { computed } from "vue";
import { useI18n } from "vue-i18n";

import AppField from "@/components/common/AppField.vue";
import AppSelect, { type AppSelectOption } from "@/components/common/AppSelect.vue";
import { useAppSettingsStore, type LocalePreference } from "@/composables/appSettingsStore";
import { useMessageStore } from "@/composables/messageStore";

const { t } = useI18n();
const settings = useAppSettingsStore();
const { report } = useMessageStore();

const options = computed<AppSelectOption<LocalePreference>[]>(() => [
  { value: "system", label: t("settings.localeSystem") },
  { value: "zh-CN", label: t("settings.localeZh") },
  { value: "en", label: t("settings.localeEn") },
]);

async function onChange(value: LocalePreference) {
  try {
    await settings.setLocale(value);
  } catch (err) {
    report(err);
  }
}
</script>

<template>
  <section class="section glass">
    <h2>{{ t("settings.section.language") }}</h2>
    <AppField :label="t('settings.locale')" :hint="t('settings.localeHint')">
      <AppSelect :model-value="settings.locale" :options="options" @update:model-value="onChange" />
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
</style>
