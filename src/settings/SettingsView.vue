<script setup lang="ts">
import { markRaw, nextTick, onMounted, watch, type Component } from "vue";
import { useI18n } from "vue-i18n";
import { useRoute } from "vue-router";

import AboutSection from "@/settings/sections/AboutSection.vue";
import AppearanceSection from "@/settings/sections/AppearanceSection.vue";
import DebugSection from "@/settings/sections/DebugSection.vue";
import GeneralSection from "@/settings/sections/GeneralSection.vue";
import HotkeysSection from "@/settings/sections/HotkeysSection.vue";
import LanguageSection from "@/settings/sections/LanguageSection.vue";
import { isSettingsSection, type SettingsSection } from "@/settings/sections";

/** 分区及其渲染顺序。托盘菜单、启动器按分区 id 带着 query 进来，页面滚到那一段。 */
const SECTIONS: { id: SettingsSection; component: Component }[] = [
  { id: "appearance", component: markRaw(AppearanceSection) },
  { id: "general", component: markRaw(GeneralSection) },
  { id: "hotkeys", component: markRaw(HotkeysSection) },
  { id: "language", component: markRaw(LanguageSection) },
  { id: "debug", component: markRaw(DebugSection) },
  { id: "about", component: markRaw(AboutSection) },
];

const { t } = useI18n();
const route = useRoute();

function sectionOf(value: unknown): SettingsSection | null {
  return typeof value === "string" && isSettingsSection(value) ? value : null;
}

async function scrollToSection(value: unknown) {
  const section = sectionOf(value);
  if (!section) return;
  await nextTick();
  document.getElementById(`settings-${section}`)?.scrollIntoView({ block: "start" });
}

onMounted(() => void scrollToSection(route.query.section));
watch(
  () => route.query.section,
  (value) => void scrollToSection(value),
);
</script>

<template>
  <section class="settings" data-scrollbar="thin">
    <div class="settings-inner">
      <header class="head">
        <h1>{{ t("settings.title") }}</h1>
        <nav class="jump" :aria-label="t('settings.sections')">
          <button
            v-for="section in SECTIONS"
            :key="section.id"
            type="button"
            class="jump-item"
            @click="scrollToSection(section.id)"
          >
            {{ t(`settings.section.${section.id}`) }}
          </button>
        </nav>
      </header>

      <div
        v-for="section in SECTIONS"
        :id="`settings-${section.id}`"
        :key="section.id"
        class="anchor"
      >
        <component :is="section.component" />
      </div>
    </div>
  </section>
</template>

<style scoped>
.settings {
  /* 两缘常留 gutter：720px 列永久居中不跳（滚动条贴窗右裁定不变） */
  scrollbar-gutter: stable both-edges;
  width: 100%;
  height: 100%;
  overflow: auto;
  background: transparent;
}

.settings-inner {
  max-width: 720px;
  margin-inline: auto;
  padding: var(--space-5);
}

.head {
  margin-bottom: var(--space-5);
}

h1 {
  margin: 0;
  font-family: var(--font-display);
  font-size: var(--text-lg);
  font-weight: var(--font-weight-title);
}

.jump {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-1);
  margin-top: var(--space-3);
}

.jump-item {
  padding: var(--space-1) var(--space-3);
  border: 1px solid var(--glass-control-border);
  border-radius: 999px;
  background: color-mix(in srgb, var(--paper) 55%, transparent);
  color: var(--text);
  font: inherit;
  font-size: var(--text-sm);
  cursor: pointer;
}

.jump-item:hover {
  background: color-mix(in srgb, var(--text) 8%, transparent);
}

.jump-item:focus-visible {
  outline: 2px solid var(--focus-ring);
  outline-offset: 2px;
}

/* 滚到某一段时上方留一点空 */
.anchor {
  scroll-margin-top: var(--space-3);
}
</style>
