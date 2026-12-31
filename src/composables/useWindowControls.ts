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

  let disposed = false;
  let frame = 0;
  let refreshing = false;
  let pending = false;

  async function refreshMaximized() {
    if (disposed || !isTauri()) return;
    if (refreshing) {
      pending = true;
      return;
    }
    refreshing = true;
    try {
      isMaximized.value = await getCurrentWindow().isMaximized();
    } catch {
      /* 窗口已关闭 */
    } finally {
      refreshing = false;
      if (pending && !disposed) {
        pending = false;
        scheduleRefresh();
      }
    }
  }

  function scheduleRefresh() {
    if (disposed || frame) return;
    frame = requestAnimationFrame(() => {
      frame = 0;
      void refreshMaximized();
    });
  }

  function reportFailure(err: unknown) {
    // 浏览器预览下本就没有窗口可控，不算失败
    if (isTauri()) {
      error(formatAppError(err, t));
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
    if (!isTauri()) return;
    void refreshMaximized();
    try {
      const stop = await getCurrentWindow().onResized(scheduleRefresh);
      if (disposed) stop();
      else unlisten = stop;
    } catch {
      /* 关闭窗口时可能来不及完成订阅 */
    }
  });

  onUnmounted(() => {
    disposed = true;
    cancelAnimationFrame(frame);
    unlisten?.();
  });

  return {
    isMaximized,
    minimize,
    toggleMaximize,
    close,
  };
}
