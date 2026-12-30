<script setup lang="ts">
import { computed } from "vue";
import { useI18n } from "vue-i18n";
import { useRoute, useRouter } from "vue-router";

import AppButton from "@/components/common/AppButton.vue";
import AppIcon from "@/components/common/AppIcon.vue";
import { useUpdaterStore } from "@/composables/updaterStore";
import { useWindowControls } from "@/composables/useWindowControls";
import { useActivityStore } from "@/platform/activityStore";
import { tools } from "@/tools/registry";
import WindowControls from "@/shell/WindowControls.vue";

const props = defineProps<{
  activityOpen: boolean;
}>();

const emit = defineEmits<{
  toggleActivity: [];
  openLauncher: [];
}>();

const { t } = useI18n();
const activity = useActivityStore();
/** 有任务在跑、本次运行期间有刚结束的、或面板开着，就留着入口；数字徽标只在进行中时显示 */
const showActivity = computed(
  () => activity.count > 0 || activity.recent.length > 0 || props.activityOpen,
);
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
const settingsLabel = computed(() =>
  updateAvailable.value
    ? t("settings.updateBadge", { version: updater.version })
    : t("settings.title"),
);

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

/** 回桌面。「上一级」交给工具自己的头部：脚本编辑页的「返回列表」、工具配置页的「返回 {工具}」 */
function goHome() {
  void router.push("/");
}

/** 齿轮常显；已经在设置页时点它回到页首 */
function goSettings() {
  if (route.name !== "settings") {
    void router.push({ name: "settings" });
    return;
  }
  document.querySelector(".settings")?.scrollTo({ top: 0 });
}
</script>

<template>
  <!-- 双击最大化由 data-tauri-drag-region 的内置行为负责；这里再绑 dblclick 会切换两次 -->
  <header class="titlebar glass-bar">
    <div class="leading">
      <AppButton
        v-if="showHome"
        class="icon-btn"
        variant="ghost"
        icon
        :label="t('shell.backHome')"
        @click="goHome"
      >
        <AppIcon name="home" />
      </AppButton>
    </div>

    <div class="drag" data-tauri-drag-region />

    <h1 class="title" data-tauri-drag-region>{{ titleText }}</h1>

    <div class="trailing">
      <AppButton
        v-if="showActivity"
        class="icon-btn activity"
        :class="{ active: activityOpen }"
        variant="ghost"
        icon
        :label="activityLabel"
        aria-haspopup="dialog"
        :aria-expanded="activityOpen"
        @click="emit('toggleActivity')"
      >
        <AppIcon name="play" />
        <span v-if="activity.count > 0" class="badge">{{ activity.count }}</span>
      </AppButton>

      <AppButton
        class="icon-btn"
        variant="ghost"
        icon
        :label="t('launcher.title')"
        @click="emit('openLauncher')"
      >
        <AppIcon name="search" />
      </AppButton>

      <AppButton
        class="icon-btn"
        :class="{ 'has-update': updateAvailable, active: !showSettings }"
        variant="ghost"
        icon
        :label="settingsLabel"
        @click="goSettings"
      >
        <AppIcon name="gear" />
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

/* 提高一级特异性：标题栏的 28px 密度与常态透明要盖过 AppButton 自带的样式 */
.titlebar .icon-btn {
  position: relative;
  align-self: center;
  min-height: 28px;
  min-width: 28px;
  padding: var(--space-1);
  background: transparent;
  border-color: transparent;
  margin-right: var(--space-1);
}

.titlebar .icon-btn:hover {
  background: color-mix(in srgb, var(--text) 8%, transparent);
}

/* 有新版本时在齿轮右上角挂一个点，点进设置页才看到细节 */
.titlebar .icon-btn.has-update::after {
  content: "";
  position: absolute;
  top: 4px;
  right: 4px;
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--accent);
}

/* 运行徽标 / 设置页上的齿轮：数字挂在按钮右上角，所在视图的按钮高亮 */
.titlebar .icon-btn.activity.active,
.titlebar .icon-btn.active {
  background: color-mix(in srgb, var(--text) 8%, transparent);
}

.titlebar .badge {
  position: absolute;
  top: 0;
  right: 0;
  min-width: 14px;
  height: 14px;
  padding-inline: 3px;
  box-sizing: border-box;
  border-radius: 7px;
  background: var(--accent);
  color: var(--on-accent);
  font-size: 10px;
  font-weight: 600;
  line-height: 14px;
  text-align: center;
  font-variant-numeric: tabular-nums;
}

.leading .icon-btn {
  margin-right: 0;
}
</style>
