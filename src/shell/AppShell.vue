<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from "vue";
import { useRoute, useRouter } from "vue-router";

import AppConfirm from "@/components/common/AppConfirm.vue";
import GlassBackdrop from "@/components/common/GlassBackdrop.vue";
import AppMessageHost from "@/components/common/AppMessageHost.vue";
import AppTooltipHost from "@/components/common/AppTooltipHost.vue";
import { useMessageStore } from "@/composables/messageStore";
import { useMainCloseGuard } from "@/composables/useMainCloseGuard";
import { useUpdaterStore } from "@/composables/updaterStore";
import { i18n } from "@/i18n";
import { useHotkeyStore } from "@/platform/hotkeyStore";
import { useLauncherStore } from "@/platform/launcherStore";
import { useNotificationStore } from "@/platform/notificationStore";
import { useTrayStore } from "@/platform/trayStore";
import ActivityPanel from "@/shell/ActivityPanel.vue";
import AppTitleBar from "@/shell/AppTitleBar.vue";
import { useExitStore } from "@/shell/exitStore";

const UPDATE_NOTIFIED_KEY = "app.updateNotifiedVersion";
const { t } = i18n.global;

const route = useRoute();
const router = useRouter();
const updater = useUpdaterStore();
const tray = useTrayStore();
const launcher = useLauncherStore();
const hotkeys = useHotkeyStore();
const exit = useExitStore();
const notifications = useNotificationStore();
const { report } = useMessageStore();

useMainCloseGuard();

const activityOpen = ref(false);

// 启动后查一次更新：结果只落在齿轮角标和设置页，检查失败不弹提示
onMounted(() => {
  void updater.check();
  // 常驻相关的装配各自失败各自提示，不让一项拖住其余。
  // 提示常驻：静默启动时主窗口收着，默认时长会在人看见之前走完
  for (const init of [
    () => exit.watchEditors(),
    () => tray.init(),
    () => launcher.init(),
    () => hotkeys.init(),
  ]) {
    void init().catch((err: unknown) => report(err, { duration: 0 }));
  }
});

// 启动检查到新版本：人不在应用里时发一条通知，每个版本只提醒一次
watch(
  () => (updater.status === "available" ? updater.version : ""),
  async (version) => {
    if (!version) return;
    let notified = "";
    try {
      notified = localStorage.getItem(UPDATE_NOTIFIED_KEY) ?? "";
      localStorage.setItem(UPDATE_NOTIFIED_KEY, version);
    } catch {
      /* 存储不可用：这次照样提醒 */
    }
    if (notified !== version) {
      try {
        await notifications.background(
          "update",
          t("settings.updateNotifyTitle", { version }),
          t("settings.updateNotifyBody"),
        );
      } catch (err) {
        report(err);
      }
    }
  },
);

function openLauncher() {
  void launcher.dispatch({ kind: "command", toolId: null, commandId: "launcher" });
}

// 进出工具舞台都即时切换：终端、编辑器不做淡入淡出，且保持 out-in（并行时旧视图会在流内多停一帧）。
// Transition 的离场沿用新一次渲染的 name，所以要同时看来源和目标
const toolInvolved = ref(!!route.meta.tool);
const removeAfterEach = router.afterEach((to, from, failure) => {
  if (!failure) {
    toolInvolved.value = !!(to.meta.tool || from.meta.tool);
  }
});
onUnmounted(removeAfterEach);

const transitionName = computed(() => (toolInvolved.value ? "none" : "view-fade"));
// 工具舞台按工具各留一份缓存，其余视图按路径
const viewKey = computed(() => (route.meta.tool ? `tool:${route.meta.tool}` : route.path));
</script>

<template>
  <div class="shell">
    <GlassBackdrop />

    <div class="content">
      <AppTitleBar
        :activity-open="activityOpen"
        @toggle-activity="activityOpen = !activityOpen"
        @open-launcher="openLauncher"
      />

      <ActivityPanel :open="activityOpen" @close="activityOpen = false" />

      <div class="body">
        <RouterView v-slot="{ Component }">
          <Transition :name="transitionName" :mode="toolInvolved ? 'out-in' : undefined">
            <KeepAlive :include="['ToolStageView']">
              <component :is="Component" :key="viewKey" />
            </KeepAlive>
          </Transition>
        </RouterView>
      </div>
    </div>

    <AppMessageHost />
    <AppTooltipHost />

    <AppConfirm
      :open="exit.open"
      :title="$t('shell.exitConfirmTitle')"
      :message="exit.message"
      :confirm-label="$t('shell.exitConfirmAction')"
      :cancel-label="$t('common.cancel')"
      danger
      @confirm="exit.confirmExit"
      @cancel="exit.cancel"
    />
  </div>
</template>

<style scoped>
.shell {
  height: 100%;
  overflow: hidden;
  position: relative;
}

/* 浮在流光底层之上 */
.content {
  position: relative;
  z-index: 1;
  height: 100%;
  display: flex;
  flex-direction: column;
}

.body {
  flex: 1;
  min-height: 0;
  position: relative;
}

/* 普通视图之间交叉淡入：离场的视图脱离文档流盖在上面，新视图紧接着进场，总时长只有一段进场 */
.view-fade-enter-active {
  transition: opacity var(--motion-normal);
}

.view-fade-leave-active {
  position: absolute;
  inset: 0;
  transition: opacity var(--motion-fast);
}

.view-fade-enter-from,
.view-fade-leave-to {
  opacity: 0;
}

:root[data-motion="off"] .view-fade-enter-active,
:root[data-motion="off"] .view-fade-leave-active {
  transition: none;
}
</style>
