<script setup lang="ts">
/** 终端子窗口：TerminalTabs 宿主（多会话标签 + 「+」新建）。
 *  会话归属（D3）：本窗名下全部会话随关窗销毁；全部标签关闭即自动关窗。
 *  还有没退出的 shell 时关窗先确认（关窗等于终止它们）。
 *  主题跟随由入口注册的 appearance-changed 事件统一处理。 */

import { computed, onMounted, onUnmounted, ref } from "vue";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useI18n } from "vue-i18n";

import AppConfirm from "@/components/common/AppConfirm.vue";
import TerminalTabs from "@/components/terminal/TerminalTabs.vue";
import { useTerminalSessionsStore } from "@/components/terminal/terminalSessionsStore";
import ChildWindowTitleBar from "@/windows/ChildWindowTitleBar.vue";

const props = defineProps<{
  sessionIds: string[];
  titles?: string[];
}>();

const { t } = useI18n();
const { disposeById } = useTerminalSessionsStore();

const tabs = ref<InstanceType<typeof TerminalTabs> | null>(null);
let unlistenClose: (() => void) | null = null;
let emptyTimer: number | undefined;

/** 用户已在确认框里选择关闭：随后的 close 不再拦 */
let closeApproved = false;
const closeConfirm = ref(false);

const title = computed(() => {
  const first = props.titles?.[0];
  return first ? t("terminal.windowTitle", { name: first }) : t("terminal.tabTitle");
});

/** 销毁本窗名下全部会话（attachOnly + 「+」新建的），再强制关窗 */
async function disposeAllAndDestroy() {
  const win = getCurrentWindow();
  const payload = tabs.value?.sessionsPayload();
  for (const id of payload?.ids ?? props.sessionIds) {
    await disposeById(id);
  }
  await win.destroy();
}

onMounted(async () => {
  const win = getCurrentWindow();
  unlistenClose = await win.onCloseRequested(async (event) => {
    await event.preventDefault();
    if (!closeApproved && tabs.value?.hasLiveSessions()) {
      closeConfirm.value = true;
      return;
    }
    await disposeAllAndDestroy();
  });
});

onUnmounted(() => {
  unlistenClose?.();
  if (emptyTimer != undefined) window.clearTimeout(emptyTimer);
});

async function confirmClose() {
  closeConfirm.value = false;
  closeApproved = true;
  await disposeAllAndDestroy();
}

function cancelClose() {
  closeConfirm.value = false;
}

/** 全部标签关闭 → 自动关窗（destroy 不触发 close-requested，无重入）。
 *  延迟窗内复查：用户点「+」新建了标签则不关（否则新会话漏 dispose）。 */
function onEmptied() {
  if (emptyTimer != undefined) window.clearTimeout(emptyTimer);
  emptyTimer = window.setTimeout(() => {
    if (tabs.value?.isEmpty) {
      void getCurrentWindow().destroy();
    }
  }, 300);
}
</script>

<template>
  <div class="terminal-window">
    <ChildWindowTitleBar :title="title" />
    <main class="body">
      <TerminalTabs
        ref="tabs"
        :attach-only-ids="sessionIds"
        :attach-only-titles="titles"
        @emptied="onEmptied"
      />
    </main>

    <AppConfirm
      :open="closeConfirm"
      :title="t('terminal.closeConfirmTitle')"
      :message="t('terminal.closeConfirmMessage')"
      :confirm-label="t('terminal.closeConfirmAction')"
      :cancel-label="t('common.cancel')"
      danger
      @confirm="confirmClose"
      @cancel="cancelClose"
    />
  </div>
</template>

<style scoped>
.terminal-window {
  display: flex;
  flex-direction: column;
  width: 100vw;
  height: 100vh;
  background: transparent;
}

.body {
  flex: 1;
  min-height: 0;
}
</style>
