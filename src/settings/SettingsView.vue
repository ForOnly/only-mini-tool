<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch, type Component } from "vue";
import { useI18n } from "vue-i18n";
import { useRoute } from "vue-router";

import { useLauncherStore } from "@/platform/launcherStore";
import AppIcon from "@/components/common/AppIcon.vue";
import AppEmpty from "@/components/common/AppEmpty.vue";
import AppButton from "@/components/common/AppButton.vue";
import AboutSection from "@/settings/sections/AboutSection.vue";
import AppearanceSection from "@/settings/sections/AppearanceSection.vue";
import DebugSection from "@/settings/sections/DebugSection.vue";
import GeneralSection from "@/settings/sections/GeneralSection.vue";
import HotkeysSection from "@/settings/sections/HotkeysSection.vue";
import LanguageSection from "@/settings/sections/LanguageSection.vue";
import {
  filterSettings,
  settingsIndex,
  SETTINGS_SECTIONS,
  isSettingsSection,
  type SettingsSection,
} from "@/settings/sections";

const components: Record<SettingsSection, Component> = {
  appearance: AppearanceSection,
  general: GeneralSection,
  hotkeys: HotkeysSection,
  language: LanguageSection,
  debug: DebugSection,
  about: AboutSection,
};

const { t } = useI18n();
const route = useRoute();
const launcher = useLauncherStore();
const query = ref("");
const search = ref<HTMLInputElement | null>(null);
const index = computed(() => settingsIndex(t));
const visible = computed(() => filterSettings(index.value, query.value));
const results = computed(() => new Map(visible.value.map((item) => [item.id, item])));

function clearSearch() {
  query.value = "";
  search.value?.focus();
}

const rootEl = ref<HTMLElement | null>(null);
/** 顶部胶囊当前指着的分区 */
const current = ref<SettingsSection>("appearance");

function sectionOf(value: unknown): SettingsSection | null {
  return typeof value === "string" && isSettingsSection(value) ? value : null;
}

defineExpose({
  showUpdates() {
    void scrollToSection("about", true);
  },
  scrollToTop() {
    const first = visible.value[0];
    if (first) void scrollToSection(first.id, true);
  },
});

let scrollFrame = 0;

function interruptScroll() {
  if (!scrollFrame) return;
  cancelAnimationFrame(scrollFrame);
  scrollFrame = 0;
  onScroll();
}

async function scrollToSection(value: unknown, animate = false) {
  const section = sectionOf(value);
  if (!section) return;
  if (!visible.value.some((item) => item.id === section)) query.value = "";
  await nextTick();
  const target = document.getElementById(`settings-${section}`);
  const root = rootEl.value;
  if (!target || !root) return;
  interruptScroll();
  current.value = section;
  const start = root.scrollTop;
  const padding = parseFloat(getComputedStyle(root).scrollPaddingTop) || 0;
  const offset = target.getBoundingClientRect().top - root.getBoundingClientRect().top - padding;
  const end = Math.max(0, Math.min(start + offset, root.scrollHeight - root.clientHeight));
  const distance = end - start;
  const duration = animate ? Math.min(240, 110 + Math.abs(distance) * 0.14) : 0;
  const started = performance.now();
  function step(now: number) {
    if (!root) return;
    const t =
      !duration || document.documentElement.dataset.motion === "off"
        ? 1
        : Math.min(1, Math.max(0, now - started) / duration);
    root.scrollTop = start + distance * (1 - (1 - t) ** 3);
    if (t < 1) {
      scrollFrame = requestAnimationFrame(step);
      return;
    }
    scrollFrame = 0;
    // 末尾的短分区可能到不了页首，保留点击目标直到用户滚离落点。
    jumpTop = root.scrollTop;
  }
  if (Math.abs(distance) < 1) jumpTop = start;
  else step(started);
}

let raf = 0;
let jumpTop: number | null = null;

function updateCurrent() {
  raf = 0;
  const root = rootEl.value;
  if (!root || scrollFrame || !visible.value.length || root.scrollTop === jumpTop) return;
  jumpTop = null;
  const threshold =
    root.getBoundingClientRect().top +
    (parseFloat(getComputedStyle(root).scrollPaddingTop) || 0) +
    1;
  const anchors = root.querySelectorAll<HTMLElement>(".anchor:not([hidden])");
  let index = 0;
  anchors.forEach((anchor, i) => {
    if (anchor.getBoundingClientRect().top <= threshold) index = i;
  });
  // 最后一段可能矮得顶不到页首：滚到底就认它
  if (root.scrollTop > 0 && root.scrollTop + root.clientHeight >= root.scrollHeight - 2)
    index = anchors.length - 1;
  current.value = visible.value[index].id;
}

function onScroll() {
  if (!scrollFrame) raf ||= requestAnimationFrame(updateCurrent);
}

watch(
  visible,
  (sections, previous) => {
    if (!query.value.trim() && sections.length === previous.length) return;
    interruptScroll();
    jumpTop = null;
    if (rootEl.value) rootEl.value.scrollTop = 0;
    if (sections.length) current.value = sections[0].id;
  },
  { flush: "post" },
);

onMounted(() => {
  void scrollToSection(route.query.section);
});
onBeforeUnmount(() => {
  cancelAnimationFrame(raf);
  cancelAnimationFrame(scrollFrame);
});
watch([() => route.query.section, () => launcher.settingsJump], ([value]) => {
  query.value = "";
  void scrollToSection(sectionOf(value) ?? "appearance");
});
</script>

<template>
  <section class="settings">
    <header class="head">
      <div class="title-row">
        <h1>{{ t("settings.title") }}</h1>
        <div class="search">
          <AppIcon name="search" />
          <input
            ref="search"
            v-model="query"
            :aria-label="t('settings.search')"
            :placeholder="t('settings.search')"
            autocomplete="off"
            @keydown.esc="!$event.isComposing && clearSearch()"
          />
          <button
            v-if="query"
            type="button"
            :aria-label="t('common.clearSearch')"
            @click="clearSearch"
          >
            <AppIcon name="close" :size="14" />
          </button>
        </div>
      </div>
      <nav v-if="visible.length" class="jump" :aria-label="t('settings.sections')">
        <button
          v-for="section in visible"
          :key="section.id"
          type="button"
          class="jump-item"
          :aria-current="current === section.id ? 'true' : undefined"
          @click="scrollToSection(section.id, true)"
        >
          {{ section.title }}
        </button>
      </nav>
    </header>
    <div
      ref="rootEl"
      class="scroll"
      data-scrollbar="thin"
      @scroll.passive="onScroll"
      @wheel.passive="interruptScroll"
      @pointerdown="interruptScroll"
      @keydown="interruptScroll"
    >
      <div class="settings-inner scroll-cards">
        <AppEmpty
          v-if="!visible.length"
          class="no-results"
          role="status"
          icon="search"
          :title="t('settings.noMatches')"
        >
          <AppButton variant="ghost" @click="clearSearch">{{ t("common.clearSearch") }}</AppButton>
        </AppEmpty>
        <div
          v-for="section in SETTINGS_SECTIONS"
          :id="`settings-${section.id}`"
          :key="section.id"
          class="anchor"
          :hidden="!results.has(section.id)"
        >
          <component
            :is="components[section.id]"
            v-bind="section.fields.length ? { fields: results.get(section.id)?.fields } : {}"
          />
        </div>
      </div>
    </div>
  </section>
</template>

<style scoped>
.settings {
  display: flex;
  flex-direction: column;
  height: 100%;
}
.scroll {
  flex: 1;
  min-height: 0;
  /* 两缘常留 gutter：720px 列永久居中不跳（滚动条贴窗右裁定不变） */
  scrollbar-gutter: stable both-edges;
  width: 100%;
  scroll-padding-top: var(--space-3);
  overflow: auto;
  background: transparent;
}

.head,
.settings-inner {
  width: 100%;
  max-width: 720px;
  margin-inline: auto;
  padding: var(--space-3) var(--space-5) var(--space-5);
}

.head {
  padding-block: var(--space-4);
  border-bottom: 1px solid var(--glass-control-border);
}

.title-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-3);
}
.search {
  width: min(260px, 65%);
  display: flex;
  align-items: center;
  gap: var(--space-2);
  padding: 0 var(--space-2) 0 var(--space-3);
  background: var(--control-fill);
  color: var(--text-muted);
  border: 1px solid var(--glass-control-border);
  border-radius: var(--radius);
  transition:
    box-shadow var(--motion-fast),
    border-color var(--motion-fast);
}
.search:focus-within {
  border-color: var(--accent-text);
  box-shadow: 0 0 0 3px color-mix(in srgb, var(--accent) 12%, transparent);
}
.search input {
  flex: 1;
  min-width: 0;
  height: 34px;
  background: transparent;
  border: 0;
  color: var(--text);
  font-size: var(--text-md);
  outline: none;
}
.search input::placeholder {
  color: var(--text-muted);
}
.search button {
  display: grid;
  place-items: center;
  width: 24px;
  height: 24px;
  border: 0;
  border-radius: 50%;
  background: transparent;
  color: inherit;
  cursor: pointer;
  transition: background-color var(--motion-fast);
}
.search button:hover {
  background: var(--glass-control-border);
}
.no-results {
  margin: var(--space-6) auto;
}
h1 {
  margin: 0;
  font-family: var(--font-display);
  font-size: var(--text-xl);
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
  border: 1px solid var(--nav-border);
  border-radius: 999px;
  background: var(--nav-fill);
  color: var(--nav-text);
  font: inherit;
  font-size: var(--text-sm);
  cursor: pointer;
  transition:
    background-color var(--motion-fast),
    border-color var(--motion-fast),
    color var(--motion-fast);
}

.jump-item:hover {
  color: var(--text);
  background: color-mix(in srgb, var(--text) 8%, transparent);
}

/* 当前分区：与页签徽标、运行时徽标同一套强调色 */
.jump-item[aria-current="true"] {
  border-color: color-mix(in srgb, var(--accent-text) 35%, transparent);
  background: color-mix(in srgb, var(--accent-text) 10%, transparent);
  color: var(--accent-text);
}

.jump-item:focus-visible {
  outline: 2px solid var(--focus-ring);
  outline-offset: 2px;
}
</style>
