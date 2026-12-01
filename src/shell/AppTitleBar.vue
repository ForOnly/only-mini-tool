<script setup lang="ts">
import { computed } from "vue";
import { useI18n } from "vue-i18n";
import { useRoute, useRouter } from "vue-router";

import AppButton from "@/components/common/AppButton.vue";
import { useWindowControls } from "@/composables/useWindowControls";
import { tools } from "@/tools/registry";
import WindowControls from "@/shell/WindowControls.vue";

const { t } = useI18n();
const route = useRoute();
const router = useRouter();
const { isMaximized, minimize, toggleMaximize, close } = useWindowControls();

const showSettings = computed(() => route.name !== "settings");
const showBack = computed(() => route.name !== "home");

const backLabel = computed(() => (route.meta.tool ? t("shell.backHome") : t("settings.back")));

const titleText = computed(() => {
  if (route.name === "settings") {
    return t("settings.title");
  }
  if (route.name === "tool-config") {
    const tool = tools.find((item) => item.id === route.params.toolId);
    const name = tool ? t(tool.labelKey) : "";
    return name ? `${t("settings.toolConfig")} · ${name}` : t("settings.toolConfig");
  }
  if (route.meta.tool) {
    const tool = tools.find((item) => item.id === route.meta.tool);
    if (tool) return t(tool.labelKey);
  }
  return t("app.name");
});

/** 工具内的返回键回桌面而不是上一页；其余视图有历史就走历史 */
function goBack() {
  if (route.meta.tool) {
    void router.push("/");
  } else if (router.options.history.state.back) {
    router.back();
  } else {
    void router.replace("/");
  }
}
</script>

<template>
  <!-- 双击最大化由 data-tauri-drag-region 的内置行为负责；这里再绑 dblclick 会切换两次 -->
  <header class="titlebar">
    <div class="leading">
      <AppButton
        v-if="showBack"
        class="icon-btn"
        variant="ghost"
        :title="backLabel"
        :aria-label="backLabel"
        @click="goBack"
      >
        <!-- 弯曲回退箭头（undo 形） -->
        <svg class="icon" viewBox="0 0 24 24" fill="none" aria-hidden="true">
          <path
            d="M9 14L4 9l5-5"
            stroke="currentColor"
            stroke-width="1.5"
            stroke-linecap="round"
            stroke-linejoin="round"
          />
          <path
            d="M4 9h10.5a5.5 5.5 0 0 1 0 11H14"
            stroke="currentColor"
            stroke-width="1.5"
            stroke-linecap="round"
            stroke-linejoin="round"
          />
        </svg>
        <span class="sr">{{ backLabel }}</span>
      </AppButton>
    </div>

    <div class="drag" data-tauri-drag-region />

    <h1 class="title" data-tauri-drag-region>{{ titleText }}</h1>

    <div class="trailing">
      <AppButton
        v-if="showSettings"
        class="icon-btn"
        variant="ghost"
        :title="t('settings.title')"
        @click="router.push({ name: 'settings' })"
      >
        <svg class="gear" viewBox="0 0 24 24" fill="none" aria-hidden="true">
          <path
            d="M12 15.5a3.5 3.5 0 1 0 0-7 3.5 3.5 0 0 0 0 7Z"
            stroke="currentColor"
            stroke-width="1.5"
          />
          <path
            d="M19.4 15a1.7 1.7 0 0 0 .3 1.9l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.9-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.2a1.7 1.7 0 0 0-1-1.5 1.7 1.7 0 0 0-1.9.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.9 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.2a1.7 1.7 0 0 0 1.5-1 1.7 1.7 0 0 0-.3-1.9l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.9.3h.1A1.7 1.7 0 0 0 11 3.2V3a2 2 0 1 1 4 0v.2a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.9-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.9v.1a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.2a1.7 1.7 0 0 0-1.5 1Z"
            stroke="currentColor"
            stroke-width="1.5"
          />
        </svg>
        <span class="sr">{{ t("settings.title") }}</span>
      </AppButton>

      <WindowControls
        :is-maximized="isMaximized"
        @minimize="minimize"
        @toggle-maximize="toggleMaximize"
        @close="close"
      />
    </div>
  </header>
</template>

<style scoped>
.titlebar {
  display: flex;
  align-items: stretch;
  height: var(--titlebar-height);
  flex-shrink: 0;
  background: var(--surface);
  border-bottom: 1px solid var(--border);
  user-select: none;
  position: relative;
}

.leading {
  display: flex;
  align-items: center;
  gap: var(--space-1);
  min-width: 0;
  padding-left: var(--space-2);
  flex-shrink: 1;
}

/* 居中标题：盒子紧贴文字（fit-content），透明区不遮挡两端按钮点击 */
.title {
  position: absolute;
  left: 50%;
  top: 50%;
  transform: translate(-50%, -50%);
  width: fit-content;
  max-width: calc(100% - 260px);
  margin: 0;
  padding-inline: var(--space-1);
  font-family: var(--font-display);
  font-size: var(--text-md);
  font-weight: var(--font-weight-title);
  line-height: 1;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.drag {
  flex: 1;
  min-width: var(--space-4);
}

.trailing {
  display: flex;
  align-items: stretch;
  flex-shrink: 0;
}

.icon-btn {
  position: relative;
  align-self: center;
  min-height: 28px;
  min-width: 28px;
  padding: var(--space-1);
  border-color: transparent;
  margin-right: var(--space-1);
}

.leading .icon-btn {
  margin-right: 0;
}

.icon {
  width: 16px;
  height: 16px;
  display: block;
}

.gear {
  width: 16px;
  height: 16px;
  display: block;
}

.sr {
  position: absolute;
  width: 1px;
  height: 1px;
  overflow: hidden;
  clip: rect(0 0 0 0);
}
</style>
