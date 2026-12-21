/** 系统托盘：图标、提示、左键动作与右键菜单。菜单条目不多，状态一变就整份重建。
 *  菜单条目的 id 由壳定义，这里只负责把点击原样交回去。 */

import { Menu, type MenuItemOptions, PredefinedMenuItemOptions } from "@tauri-apps/api/menu";
import { TrayIcon } from "@tauri-apps/api/tray";

import activeIconUrl from "@/assets/tray-icon-active.png?inline";
import iconUrl from "@/assets/tray-icon.png?inline";

export type TrayMenuEntry =
  | { kind: "item"; id: string; text: string; accelerator?: string; enabled?: boolean }
  | { kind: "separator" };

export interface TrayHandle {
  setMenu(entries: TrayMenuEntry[]): Promise<void>;
  /** 有任务进行中时图标带状态点 */
  setBusy(busy: boolean): Promise<void>;
  setTooltip(tooltip: string): Promise<void>;
  close(): Promise<void>;
}

const icons = {
  idle: iconUrl,
  busy: activeIconUrl,
};

function pngBytes(dataUrl: string): Uint8Array {
  const binary = atob(dataUrl.slice(dataUrl.indexOf(",") + 1));
  return Uint8Array.from(binary, (char) => char.charCodeAt(0));
}

/** 托盘的登记名。托盘登记在进程里，页面重载后还在，靠这个名字找回并收走 */
export const TRAY_ID = "main";

export async function createTray(options: {
  tooltip: string;
  onClick: () => void;
  onMenuAction: (id: string) => void;
}): Promise<TrayHandle> {
  // 托盘跟着进程走，页面重载不会带走，它的点击回调却随旧页面作废了：
  // 先按登记名把旧的逐个收走再建新的，否则每重载一次任务栏多一个图标
  for (
    let stale = await TrayIcon.getById(TRAY_ID);
    stale;
    stale = await TrayIcon.getById(TRAY_ID)
  ) {
    await stale.close();
  }
  let menu = await Menu.new({ items: [] });
  let currentIcon: keyof typeof icons = "idle";
  const tray = await TrayIcon.new({
    id: TRAY_ID,
    menu,
    icon: pngBytes(icons.idle),
    tooltip: options.tooltip,
    showMenuOnLeftClick: false,
    action: (event) => {
      // Windows 上按下和抬起各来一次事件，只在抬起时算一次点击
      if (event.type === "Click" && event.button === "Left" && event.buttonState === "Up") {
        options.onClick();
      }
    },
  });

  return {
    async setMenu(entries) {
      // 点击由每个条目自己的回调交回来，新菜单建好之前旧的照常可用
      const items = entries.map((entry): MenuItemOptions | PredefinedMenuItemOptions =>
        entry.kind === "separator"
          ? { text: "Separator" }
          : {
              id: entry.id,
              text: entry.text,
              accelerator: entry.accelerator,
              enabled: entry.enabled ?? true,
              action: () => options.onMenuAction(entry.id),
            },
      );
      const next = await Menu.new({ items });
      const previous = menu;
      menu = next;
      await tray.setMenu(next);
      await previous.close();
    },
    async setBusy(busy) {
      const next: keyof typeof icons = busy ? "busy" : "idle";
      if (next === currentIcon) return;
      currentIcon = next;
      await tray.setIcon(pngBytes(icons[next]));
    },
    setTooltip: (tooltip) => tray.setTooltip(tooltip),
    close: () => tray.close(),
  };
}
