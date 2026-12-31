import type { ShortcutHandler } from "@tauri-apps/plugin-global-shortcut";
import { computed, shallowReactive, watch } from "vue";
import { defineStore } from "pinia";

import { i18n } from "@/i18n";
import { useAppSettingsStore } from "@/composables/appSettingsStore";
import { useMessageStore } from "@/composables/messageStore";
import {
  hotkeyLabel,
  registerHotkey,
  unregisterHotkey,
  unregisterAllHotkeys,
} from "@/platform/hotkeys";
import { useLauncherStore } from "@/platform/launcherStore";
import { useScriptDirectoryStore } from "@/platform/scriptDirectoryStore";

const { t } = i18n.global;

/** 全局快捷键登记：启动器的、截图识别的，加各脚本绑定的。状态一变就对齐一次。
 *  与自己重复由后端在保存时拒绝；被系统或别的软件占用的，注册时才知道，这里只提示不改设置。 */
export const useHotkeyStore = defineStore("hotkeys", () => {
  const settings = useAppSettingsStore();
  const directory = useScriptDirectoryStore();
  const launcher = useLauncherStore();

  /** 已登记的：登记名 → 规范写法 */
  const registered = shallowReactive(new Map<string, string>());
  /** 有失败提示留着的登记名：重新登记成功、或不再需要这个键时撤掉 */
  const failed = new Set<string>();
  /** 登记失败提示的 key：同一个登记名只留一条 */
  const failureKey = (id: string) => `hotkey:${id}`;
  let queue: Promise<unknown> = Promise.resolve();

  /** 应该登记的全集 */
  const desired = computed(() => {
    const out = new Map<string, string>();
    if (settings.launcherHotkey) out.set("app:launcher", settings.launcherHotkey);
    if (settings.screenshotHotkey) out.set("app:screenshot", settings.screenshotHotkey);
    for (const script of directory.list) {
      if (script.hotkey) out.set(`script:${script.id}`, script.hotkey);
    }
    return out;
  });

  function handler(id: string): ShortcutHandler {
    return (event) => {
      if (event.state !== "Pressed") return;
      if (id === "app:launcher") {
        void launcher.dispatch({ kind: "command", toolId: null, commandId: "launcher" });
      } else if (id === "app:screenshot") {
        void launcher.dispatch({ kind: "command", toolId: "ocr", commandId: "screenshot" });
      } else if (id.startsWith("script:")) {
        void launcher.dispatch({ kind: "runScript", scriptId: Number(id.slice(7)) });
      }
    };
  }

  /** 对齐到应有全集。串行执行：先注销不再用或变了的，再登记新的 */
  function sync(): Promise<void> {
    // 先接住上一轮的失败：链在已 reject 的 promise 上，后面的回调一个都不会跑
    queue = queue
      .catch(() => undefined)
      .then(async () => {
        for (const id of [...failed]) {
          if (desired.value.has(id)) continue;
          // 这个键不要了，之前「被占用」的提示跟着撤
          failed.delete(id);
          useMessageStore().dismissByKey(failureKey(id));
        }
        for (const [id, hotkey] of registered) {
          if (desired.value.get(id) === hotkey) continue;
          try {
            await unregisterHotkey(hotkey);
          } catch (err) {
            // 多半是放掉全部时中途失败、键其实已经不在了：照样记成已注销，别让后面的登记卡在这一步
            useMessageStore().report(err);
          }
          registered.delete(id);
        }
        for (const [id, hotkey] of desired.value) {
          if (registered.has(id)) continue;
          try {
            await registerHotkey(hotkey, handler(id));
            registered.set(id, hotkey);
            failed.delete(id);
            useMessageStore().dismissByKey(failureKey(id));
          } catch {
            // 常驻：登记失败多半发生在启动时，主窗口可能还收着
            failed.add(id);
            useMessageStore().error(t("hotkeys.registerFailed", { hotkey: hotkeyLabel(hotkey) }), {
              duration: 0,
              key: failureKey(id),
            });
          }
        }
      });
    return queue.then(
      () => undefined,
      () => undefined,
    );
  }

  watch(
    [
      () => settings.launcherHotkey,
      () => settings.screenshotHotkey,
      () => directory.list.map((script) => script.hotkey).join("|"),
    ],
    () => void sync(),
  );

  /** 启动：先放掉进程里残留的登记，清单到位后再登记一次。
   *  登记跟着进程走，页面重载不会带走，回调却随旧页面作废了——不清掉，同一个键再登记会失败 */
  async function init(): Promise<void> {
    await releaseAll();
    await directory.refresh();
    await sync();
  }

  /** 设置页改应用级快捷键（启动器、截图识别）。写法和与别的热键的冲突由后端在保存时拒绝；
   *  被系统或别的软件占用的，注册时才失败——这时把设置换回原值，原因留在消息条里。 */
  async function changeAppHotkey(kind: "launcher" | "screenshot", next: string): Promise<boolean> {
    const read = kind === "launcher" ? settings.launcherHotkey : settings.screenshotHotkey;
    const save =
      kind === "launcher"
        ? (value: string) => settings.setLauncherHotkey(value)
        : (value: string) => settings.setScreenshotHotkey(value);
    if (next === read) return true;
    await save(next);
    await sync();
    if (!next || registered.get(`app:${kind}`) === next) return true;
    await save(read);
    await sync();
    // 换回去时旧键登记成功，上面失败的那条提示跟着撤了。把原因挂回去，仍以登记名为 key：
    // 用户换一个能用的键、或者干脆清空时，对齐会把它撤掉
    const id = `app:${kind}`;
    failed.add(id);
    useMessageStore().error(t("hotkeys.registerFailed", { hotkey: hotkeyLabel(next) }), {
      duration: 0,
      key: failureKey(id),
    });
    return false;
  }

  async function releaseAll(): Promise<void> {
    await queue.then(
      () => undefined,
      () => undefined,
    );
    try {
      await unregisterAllHotkeys();
    } finally {
      // 放掉一半就失败时登记表也要清：插件那边的表已经空了，留着会让之后的对齐以为还登记着
      registered.clear();
    }
  }

  return { registered, init, sync, changeAppHotkey, releaseAll };
});
