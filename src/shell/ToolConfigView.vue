<script setup lang="ts">
import { computed } from "vue";
import { useI18n } from "vue-i18n";
import { useRoute, useRouter } from "vue-router";

import AppButton from "@/components/common/AppButton.vue";
import AppIcon from "@/components/common/AppIcon.vue";
import { tools } from "@/tools/registry";

const { t } = useI18n();
const route = useRoute();
const router = useRouter();

const toolId = computed(() => route.meta.configTool);
const title = computed(() => {
  const tool = tools.find((item) => item.id === toolId.value);
  return tool ? t(tool.labelKey) : t("settings.toolConfig");
});
</script>

<template>
  <section class="config">
    <div class="inner">
      <header class="head">
        <AppButton
          v-if="toolId"
          variant="ghost"
          class="back"
          @click="router.push(`/tool/${toolId}`)"
        >
          <AppIcon name="back" />
          {{ t("settings.backToTool", { tool: title }) }}
        </AppButton>
        <h1>{{ t("settings.toolConfig") }} · {{ title }}</h1>
      </header>

      <RouterView />
    </div>
  </section>
</template>

<style scoped>
.config {
  scrollbar-gutter: stable both-edges;
  width: 100%;
  height: 100%;
  overflow: auto;
  background: transparent;
}

.inner {
  max-width: 720px;
  margin-inline: auto;
  padding: var(--space-5);
}

.head {
  margin-bottom: var(--space-5);
}

.back {
  margin: 0 0 var(--space-2) calc(var(--space-3) * -1);
}

h1 {
  margin: 0;
  font-family: var(--font-display);
  font-size: var(--text-lg);
  font-weight: var(--font-weight-title);
}
</style>
