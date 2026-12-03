<script setup lang="ts">
import { storeToRefs } from "pinia";
import { computed, onMounted } from "vue";
import { useI18n } from "vue-i18n";

import type { UiTheme } from "@/api/types";
import AppField from "@/components/common/AppField.vue";
import AppSelect, { type AppSelectOption } from "@/components/common/AppSelect.vue";
import { useAppearanceStore } from "@/composables/appearanceStore";
import { useMessageStore } from "@/composables/messageStore";

const { t } = useI18n();
const { appearance, errorMessage } = storeToRefs(useAppearanceStore());
const { refresh, setTheme } = useAppearanceStore();
const { error } = useMessageStore();

const themeOptions = computed<AppSelectOption<UiTheme>[]>(() => [
  { value: "system", label: t("settings.themeSystem") },
  { value: "light", label: t("settings.themeLight") },
  { value: "dark", label: t("settings.themeDark") },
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
    <AppField :label="t('settings.theme')">
      <!-- 主题经 setTheme 写入后由 store 刷新，状态不在这里双向绑定 -->
      <AppSelect
        class="theme-select"
        :model-value="appearance?.preference ?? 'system'"
        :options="themeOptions"
        @update:model-value="onThemeChange"
      />
    </AppField>
  </section>
</template>

<style scoped>
.section {
  padding: var(--space-4);
  margin-bottom: var(--space-4);
  border-radius: var(--radius);
  box-shadow: var(--glass-edge-shadow), var(--shadow-panel);
}

.section :deep(.field) {
  margin-bottom: 0;
}

.theme-select {
  max-width: 420px;
}
</style>
