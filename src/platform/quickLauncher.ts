/** 快速启动器小窗：无边框、置顶、不进任务栏，出现在鼠标所在屏幕偏上。
 *  窗口只管输入与选择：条目由主窗口发过去，选定的指令也交回主窗口执行。 */

import { WebviewWindow } from "@tauri-apps/api/webviewWindow";
import {
  cursorPosition,
  monitorFromPoint,
  PhysicalPosition,
  primaryMonitor,
} from "@tauri-apps/api/window";

import { useMessageStore } from "@/composables/messageStore";
import { i18n } from "@/i18n";

export const LAUNCHER_LABEL = "quick-launcher";
export const LAUNCHER_WIDTH = 720;
/** 条目到达前的高度：一行输入框加一点余量；之后由小窗按结果数自己调 */
const INITIAL_HEIGHT = 64;
/** 垂直位置：屏幕上方约 1/6 处 */
const TOP_RATIO = 0.16;

export function getLauncher(): Promise<WebviewWindow | null> {
  return WebviewWindow.getByLabel(LAUNCHER_LABEL);
}

async function createLauncher(): Promise<WebviewWindow> {
  const url = new URL("?win=launcher", window.location.href).href;
  const created = new WebviewWindow(LAUNCHER_LABEL, {
    url,
    title: i18n.global.t("launcher.title"),
    width: LAUNCHER_WIDTH,
    height: INITIAL_HEIGHT,
    decorations: false,
    resizable: false,
    alwaysOnTop: true,
    skipTaskbar: true,
    shadow: true,
    visible: false,
  });
  created.once("tauri://error", (event) => {
    console.error("[launcher] create failed:", event.payload);
    // 常驻：快捷键呼不出小窗时主窗口可能收着，人只看得到「没反应」
    useMessageStore().error(i18n.global.t("errors.childWindowCreate"), { duration: 0 });
  });
  return created;
}

/** 提前建好并留在后台加载：第一次呼出不用等页面。 */
export async function ensureLauncher(): Promise<void> {
  if (!(await getLauncher())) await createLauncher();
}

/** 呼出：每次都挪到鼠标所在屏幕。 */
export async function showLauncher(): Promise<void> {
  const launcher = (await getLauncher()) ?? (await createLauncher());
  const cursor = await cursorPosition();
  const monitor = (await monitorFromPoint(cursor.x, cursor.y)) ?? (await primaryMonitor());
  if (monitor) {
    const width = Math.round(LAUNCHER_WIDTH * monitor.scaleFactor);
    const x = monitor.position.x + Math.max(0, Math.round((monitor.size.width - width) / 2));
    const y = monitor.position.y + Math.round(monitor.size.height * TOP_RATIO);
    await launcher.setPosition(new PhysicalPosition(x, y));
  }
  await launcher.show();
  await launcher.setFocus();
}
