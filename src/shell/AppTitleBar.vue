<script setup lang="ts">
import { computed } from "vue";
import { useI18n } from "vue-i18n";
import { useRoute, useRouter } from "vue-router";

import { useHotkeyStore } from "@/platform/hotkeyStore";
import { hotkeyLabel } from "@/platform/hotkeys";
import { closeTooltip } from "@/components/common/tooltip";
import AppButton from "@/components/common/AppButton.vue";
import AppIcon from "@/components/common/AppIcon.vue";
import { useUpdaterStore } from "@/composables/updaterStore";
import { useWindowControls } from "@/composables/useWindowControls";
import { useActivityStore } from "@/platform/activityStore";
import { tools } from "@/tools/registry";
import WindowControls from "@/shell/WindowControls.vue";

defineProps<{
  activityOpen: boolean;
}>();

const emit = defineEmits<{
  toggleActivity: [];
  openLauncher: [];
  settingsTop: [];
  showUpdates: [];
}>();

const { t } = useI18n();
const activity = useActivityStore();
const hotkeys = useHotkeyStore();
const shortcut = computed(() => {
  const key = hotkeys.registered.get("app:launcher");
  return key ? hotkeyLabel(key).replace(/ \+ /g, "+") : "";
});
const activityLabel = computed(() =>
  activity.count > 0
    ? t("activity.titleWithCount", { count: activity.count })
    : t("activity.title"),
);
const route = useRoute();
const router = useRouter();
const { isMaximized, minimize, toggleMaximize, close } = useWindowControls();
const updater = useUpdaterStore();

const showSettings = computed(() => route.name !== "settings");
const showHome = computed(() => route.name !== "home");
const updateAvailable = computed(() => updater.status === "available");
function showUpdates() {
  if (route.name === "settings") emit("showUpdates");
  else void router.push({ name: "settings", query: { section: "about" } });
}

const titleText = computed(() => {
  if (route.name === "settings") {
    return t("settings.title");
  }
  if (route.meta.configTool) {
    const tool = tools.find((item) => item.id === route.meta.configTool);
    const name = tool ? t(tool.labelKey) : "";
    return name ? `${t("settings.toolConfig")} · ${name}` : t("settings.toolConfig");
  }
  if (route.meta.tool) {
    const tool = tools.find((item) => item.id === route.meta.tool);
    if (tool) return t(tool.labelKey);
  }
  return t("app.name");
});

function preloadSettings() {
  void import("@/settings/SettingsView.vue").catch(() => undefined);
}

function goHome() {
  void router.push("/");
}

/** 齿轮常显；已经在设置页时点它回到页首 */
function goSettings() {
  if (route.name !== "settings") {
    void router.push({ name: "settings" });
    return;
  }
  emit("settingsTop");
}
</script>

<template>
  <!-- 双击最大化由 data-tauri-drag-region 的内置行为负责；这里再绑 dblclick 会切换两次 -->
  <header class="titlebar glass-bar" data-tauri-drag-region @click.capture="closeTooltip()">
    <div class="identity" data-tauri-drag-region>
      <AppButton
        v-if="showHome"
        class="action home"
        variant="ghost"
        icon
        :label="t('shell.backHome')"
        @click="goHome"
      >
        <AppIcon name="grid" :size="17" />
      </AppButton>
      <img v-else src="@/assets/tray-icon.png" class="brand" alt="" draggable="false" />
      <h1 class="title" data-tauri-drag-region>{{ titleText }}</h1>
    </div>
    <button
      type="button"
      class="launcher"
      :aria-label="t('launcher.title')"
      aria-haspopup="dialog"
      @click="emit('openLauncher')"
    >
      <AppIcon name="search" :size="16" />
      <span>{{ t("launcher.title") }}</span>
      <kbd v-if="shortcut">{{ shortcut }}</kbd>
    </button>
    <div class="actions" data-tauri-drag-region>
      <AppButton
        v-if="updateAvailable"
        class="action update"
        variant="ghost"
        icon
        :label="
          updater.version
            ? t('settings.updateBadge', { version: updater.version })
            : t('settings.aboutTitle')
        "
        @click="showUpdates"
      >
        <AppIcon name="refresh" />
      </AppButton>
      <AppButton
        class="action activity"
        :class="{ active: activityOpen, running: activity.count }"
        variant="ghost"
        icon
        :label="activityLabel"
        aria-haspopup="dialog"
        aria-controls="shell-activity"
        :aria-expanded="activityOpen"
        @click="emit('toggleActivity')"
      >
        <AppIcon name="activity" :size="17" />
        <span v-if="activity.count" class="badge">{{
          activity.count > 99 ? "99+" : activity.count
        }}</span>
      </AppButton>
      <AppButton
        class="action settings"
        :class="{ active: !showSettings }"
        variant="ghost"
        icon
        :label="showSettings ? t('settings.title') : t('shell.settingsTop')"
        @pointerenter.once="preloadSettings"
        @focus.once="preloadSettings"
        @click="goSettings"
      >
        <AppIcon name="gear" :size="17" />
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
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto minmax(0, 1fr);
  align-items: center;
  height: var(--titlebar-height);
  flex: none;
  user-select: none;
  color: var(--text);
}
.identity,
.actions,
.launcher {
  display: flex;
  align-items: center;
}
.identity {
  min-width: 0;
  height: 100%;
  padding-left: 10px;
  gap: 8px;
}
.brand {
  width: 26px;
  height: 26px;
  pointer-events: none;
  border-radius: 7px;
  margin-inline: 2px;
}
.title {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  margin: 0;
  font: 600 var(--text-md)/1.35 var(--font-display);
}
.actions {
  height: 100%;
  justify-self: end;
  gap: 3px;
}
.launcher {
  box-sizing: border-box;
  width: clamp(168px, 24vw, 300px);
  height: 29px;
  padding: 0 9px;
  gap: 8px;
  border-radius: 8px;
  border: 1px solid var(--glass-control-border);
  background: color-mix(in srgb, var(--paper) 64%, transparent);
  color: var(--text-muted);
  font-size: var(--text-sm);
  white-space: nowrap;
  cursor: pointer;
  transition:
    background-color var(--motion-fast),
    border-color var(--motion-fast),
    color var(--motion-fast);
}
.launcher:hover,
.launcher:focus-visible {
  background: var(--paper);
  color: var(--text);
  border-color: color-mix(in srgb, var(--accent) 50%, var(--glass-control-border));
}
.launcher:active {
  background: color-mix(in srgb, var(--accent) 12%, var(--paper));
}
.launcher kbd {
  margin-left: auto;
  overflow: hidden;
  text-overflow: ellipsis;
  padding: 1px 5px;
  font: 500 11px/1.4 var(--font-body);
  background: color-mix(in srgb, var(--text) 6%, transparent);
  color: var(--text-muted);
  border-radius: 4px;
}
.titlebar .action {
  min-height: 30px;
  min-width: 30px;
  border-radius: 8px;
  background: transparent;
  border-color: transparent;
  padding: 4px;
  color: var(--text-muted);
}
.titlebar .action:hover:enabled {
  color: var(--text);
  border-color: transparent;
}
.titlebar .action.active,
.titlebar .update,
.titlebar .action.active:hover:enabled {
  color: var(--accent-text);
  background: color-mix(in srgb, var(--accent) 12%, transparent);
}
.titlebar .running {
  color: var(--accent-text);
  gap: 4px;
  padding-inline: 6px;
}
.badge {
  padding: 0 4px;
  min-width: 16px;
  border-radius: 6px;
  background: var(--accent);
  color: var(--on-accent);
  font: 600 11px/16px var(--font-body);
  font-variant-numeric: tabular-nums;
}
.settings :deep(svg) {
  transition: transform var(--motion-normal);
}
:root:not([data-motion="off"]) .settings:hover :deep(svg) {
  transform: rotate(30deg);
}
@media (max-width: 850px) {
  .titlebar {
    grid-template-columns: minmax(0, 1fr) auto auto;
    gap: 12px;
  }
  .launcher {
    width: auto;
  }
  .launcher kbd {
    display: none;
  }
}
@media (max-width: 560px) {
  .launcher span {
    display: none;
  }
  .titlebar {
    gap: 4px;
  }
}
</style>
