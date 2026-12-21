import { computed, ref, watch } from "vue";
import { defineStore } from "pinia";

import { toggleMainWindow } from "@/api/system";
import { i18n } from "@/i18n";
import { useAppSettingsStore } from "@/composables/appSettingsStore";
import { useMessageStore } from "@/composables/messageStore";
import { useActivityStore } from "@/platform/activityStore";
import { hotkeyLabel } from "@/platform/hotkeys";
import { useLauncherStore } from "@/platform/launcherStore";
import { createTray, type TrayHandle, type TrayMenuEntry } from "@/platform/tray";
import { useScriptDirectoryStore } from "@/platform/scriptDirectoryStore";
import { revealMainWindow } from "@/platform/mainWindow";
import { useExitStore } from "@/shell/exitStore";

const { t } = i18n.global;

/** 托盘菜单里最多列几个固定脚本 */
const PINNED_LIMIT = 5;

/** 系统托盘：图标、提示与右键菜单。条目随状态整份重建（条目少，这样最简单）。 */
export const useTrayStore = defineStore("tray", () => {
  const activity = useActivityStore();
  const settings = useAppSettingsStore();
  const directory = useScriptDirectoryStore();
  const launcher = useLauncherStore();
  const exit = useExitStore();

  let tray: TrayHandle | null = null;
  let booting: Promise<void> | null = null;
  /** 托盘建不出来（或已被收掉）时为 false：关闭行为退回直接退出 */
  const available = ref(false);

  const entries = computed<TrayMenuEntry[]>(() => {
    const accelerator = settings.launcherHotkey ? hotkeyLabel(settings.launcherHotkey) : undefined;
    const out: TrayMenuEntry[] = [
      { kind: "item", id: "launcher", text: t("launcher.title"), accelerator },
      { kind: "item", id: "main", text: t("tray.openMain") },
    ];
    out.push(
      {
        kind: "item",
        id: "ocr:screenshot",
        text: t("launcher.ocrScreenshot"),
        accelerator: settings.screenshotHotkey ? hotkeyLabel(settings.screenshotHotkey) : undefined,
      },
      { kind: "item", id: "ocr:recognize-files", text: t("launcher.ocrRecognizeFiles") },
      { kind: "item", id: "ocr:recognize-clipboard", text: t("launcher.ocrRecognizeClipboard") },
    );
    const pinned = directory.pinned(PINNED_LIMIT);
    if (pinned.length) {
      out.push({ kind: "separator" });
      for (const script of pinned) {
        out.push({
          kind: "item",
          id: `script:${script.id}`,
          text: script.name,
          accelerator: script.hotkey ? hotkeyLabel(script.hotkey) : undefined,
        });
      }
    }
    out.push(
      { kind: "separator" },
      { kind: "item", id: "check-update", text: t("launcher.checkUpdate") },
      { kind: "item", id: "settings", text: t("settings.title") },
      { kind: "separator" },
      { kind: "item", id: "quit", text: t("tray.quit") },
    );
    return out;
  });

  /** 托盘菜单刷新失败的提示：同一种失败只留一条，下一次刷新成功就撤掉 */
  const renderErrorKey = "tray-render";

  async function render(): Promise<void> {
    if (!tray) return;
    await Promise.all([
      tray.setMenu(entries.value),
      tray.setBusy(activity.count > 0),
      tray.setTooltip(activity.trayTooltip),
    ]);
    useMessageStore().dismissByKey(renderErrorKey);
  }

  watch([entries, () => activity.count, () => activity.trayTooltip], () => {
    // 菜单随时可能变，主窗口未必开着：失败常驻
    void render().catch((err: unknown) =>
      useMessageStore().report(err, { duration: 0, key: renderErrorKey }),
    );
  });

  /** 建托盘并挂上菜单，同一页面里只做一次。失败只报一条提示，不挡启动：关闭行为会退回直接退出 */
  function init(): Promise<void> {
    booting ??= setup();
    return booting;
  }

  async function setup(): Promise<void> {
    try {
      tray = await createTray({
        tooltip: activity.trayTooltip,
        // 点图标叫不出主窗口时窗口多半收着：常驻
        onClick: () =>
          void toggleMainWindow().catch((err: unknown) =>
            useMessageStore().report(err, { duration: 0 }),
          ),
        onMenuAction: (id) => void onAction(id),
      });
      await render();
      available.value = true;
    } catch (err) {
      // 没挂上菜单的托盘不留：留着也退不出去
      await tray?.close().catch(() => undefined);
      tray = null;
      booting = null;
      // 常驻：静默启动时主窗口收着，退回直接退出这件事要留到人看见
      useMessageStore().report(err, { duration: 0 });
    }
  }

  async function onAction(id: string): Promise<void> {
    try {
      if (id === "launcher") {
        await launcher.dispatch({ kind: "command", toolId: null, commandId: "launcher" });
      } else if (id === "main") {
        await revealMainWindow();
      } else if (id.startsWith("ocr:")) {
        await launcher.dispatch({ kind: "command", toolId: "ocr", commandId: id.slice(4) });
      } else if (id.startsWith("script:")) {
        await launcher.dispatch({ kind: "runScript", scriptId: Number(id.slice(7)) });
      } else if (id === "check-update") {
        await launcher.dispatch({ kind: "command", toolId: null, commandId: "check-update" });
      } else if (id === "settings") {
        await launcher.openSettings(null);
      } else if (id === "quit") {
        await exit.request();
      }
    } catch (err) {
      // 点托盘菜单时主窗口多半收着：常驻
      useMessageStore().report(err, { duration: 0 });
    }
  }

  async function close(): Promise<void> {
    await tray?.close();
    tray = null;
    booting = null;
    available.value = false;
  }

  return { available, init, close };
});
