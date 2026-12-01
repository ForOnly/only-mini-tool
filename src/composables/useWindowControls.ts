import { onMounted, onUnmounted, ref } from "vue";
import { useI18n } from "vue-i18n";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { isTauri } from "@tauri-apps/api/core";

import { useMessageStore } from "@/composables/messageStore";
import { formatAppError } from "@/utils/error";

/** 无边框窗口：最小化 / 最大化 / 关闭与最大化态。 */
export function useWindowControls() {
  const { t } = useI18n();
  const { error } = useMessageStore();
  const isMaximized = ref(false);
  let unlisten: (() => void) | null = null;

  async function refreshMaximized() {
    try {
      isMaximized.value = await getCurrentWindow().isMaximized();
    } catch {
      /* web / 非 Tauri */
    }
  }

  function reportFailure(err: unknown) {
    // 浏览器预览下本就没有窗口可控，不算失败
    if (isTauri()) {
      error(formatAppError(err, (key) => t(key)));
    }
  }

  async function minimize() {
    try {
      await getCurrentWindow().minimize();
    } catch (err) {
      reportFailure(err);
    }
  }

  async function toggleMaximize() {
    try {
      await getCurrentWindow().toggleMaximize();
      await refreshMaximized();
    } catch (err) {
      reportFailure(err);
    }
  }

  async function close() {
    try {
      await getCurrentWindow().close();
    } catch (err) {
      reportFailure(err);
    }
  }

  onMounted(async () => {
    await refreshMaximized();
    try {
      unlisten = await getCurrentWindow().onResized(() => {
        void refreshMaximized();
      });
    } catch {
      /* ignore */
    }
  });

  onUnmounted(() => {
    unlisten?.();
  });

  return {
    isMaximized,
    minimize,
    toggleMaximize,
    close,
  };
}
