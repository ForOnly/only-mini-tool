<script setup lang="ts">
import { markRaw, nextTick, onBeforeUnmount, onMounted, ref, watch, type Component } from "vue";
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
const rootEl = ref<HTMLElement | null>(null);
/** 顶部胶囊当前指着的分区 */
const current = ref<SettingsSection>("appearance");

function sectionOf(value: unknown): SettingsSection | null {
  return typeof value === "string" && isSettingsSection(value) ? value : null;
}

async function scrollToSection(value: unknown) {
  const section = sectionOf(value);
  if (!section) return;
  await nextTick();
  // 点胶囊后先认它：最后几段矮得顶不到页首，按位置算会落到别的段上；等这次滚动落定再交还给滚动
  suppressUntil = performance.now() + 350;
  current.value = section;
  document.getElementById(`settings-${section}`)?.scrollIntoView({ block: "start" });
}

/** 最后一个顶到页首附近的分区为当前。阈值 = .anchor 的 scroll-margin-top + 1，点胶囊滚到位后刚好落在它里面；
 *  不能取大，否则矮分区（关着的「调试」）会被紧随其后的分区盖掉 */
const TOP_THRESHOLD = 13;

let raf = 0;
let suppressUntil = 0;

function updateCurrent() {
  raf = 0;
  const root = rootEl.value;
  if (!root || performance.now() < suppressUntil) return;
  const anchors = root.querySelectorAll<HTMLElement>(".anchor");
  let index = 0;
  anchors.forEach((anchor, i) => {
    if (anchor.getBoundingClientRect().top <= TOP_THRESHOLD) index = i;
  });
  // 最后一段可能矮得顶不到页首：滚到底就认它
  if (root.scrollTop + root.clientHeight >= root.scrollHeight - 2) index = anchors.length - 1;
  current.value = SECTIONS[index].id;
}

function onScroll() {
  raf ||= requestAnimationFrame(updateCurrent);
}

onMounted(() => {
  updateCurrent();
  void scrollToSection(route.query.section);
});
onBeforeUnmount(() => cancelAnimationFrame(raf));
watch(
  () => route.query.section,
  (value) => void scrollToSection(value),
);
</script>

<template>
  <section ref="rootEl" class="settings" data-scrollbar="thin" @scroll.passive="onScroll">
    <div class="settings-inner">
      <header class="head">
        <h1>{{ t("settings.title") }}</h1>
        <nav class="jump" :aria-label="t('settings.sections')">
          <button
            v-for="section in SECTIONS"
            :key="section.id"
            type="button"
            class="jump-item"
            :aria-current="current === section.id ? 'true' : undefined"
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

/* 当前分区：与页签徽标、运行时徽标同一套强调色 */
.jump-item[aria-current="true"] {
  border-color: transparent;
  background: color-mix(in srgb, var(--accent) 12%, transparent);
  color: var(--accent-text);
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
