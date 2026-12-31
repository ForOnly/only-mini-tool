/** 快速启动器小窗：无边框、置顶、不进任务栏，出现在鼠标所在屏幕偏上。
 *  窗口只管输入与选择：条目由主窗口发过去，选定的指令也交回主窗口执行。 */

import { WebviewWindow } from "@tauri-apps/api/webviewWindow";
import {
  cursorPosition,
  monitorFromPoint,
  type Monitor,
  PhysicalPosition,
  primaryMonitor,
} from "@tauri-apps/api/window";

import { useMessageStore } from "@/composables/messageStore";
import { i18n } from "@/i18n";

export const LAUNCHER_LABEL = "quick-launcher";
export const LAUNCHER_WIDTH = 720;
/** 条目到达前的高度：一行输入框加筛选条加一点余量；之后由小窗按结果数自己调 */
const INITIAL_HEIGHT = 100;
/** 垂直位置：屏幕上方约 1/6 处 */
const TOP_RATIO = 0.16;

/** 小窗顶边在哪（物理像素，和显示器同一套坐标）。小窗自己算能长多高时也按它算 */
export function launcherTop(monitor: Monitor): number {
  return monitor.workArea.position.y + Math.round(monitor.workArea.size.height * TOP_RATIO);
}

export function launcherWidth(monitor: Monitor): number {
  return Math.min(
    LAUNCHER_WIDTH,
    Math.max(1, Math.floor(monitor.workArea.size.width / monitor.scaleFactor) - 24),
  );
}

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

/** 建窗、呼出、收起排队执行：快速连按快捷键时，后一次看到的是前一次做完之后的状态，并发呼出也不会建出两个窗口。
 *  排的是这边的调用；建窗不等窗口真的建出来，队列也没有超时。 */
let pending: Promise<unknown> = Promise.resolve();

function exclusive(task: () => Promise<void>): Promise<void> {
  const next = pending
    // 上一次失败不卡住后面的
    .catch(() => undefined)
    .then(task);
  pending = next;
  return next;
}

/** 提前建好并留在后台加载：第一次呼出不用等页面。 */
export function ensureLauncher(): Promise<void> {
  return exclusive(async () => {
    if (!(await getLauncher())) await createLauncher();
  });
}

/** 呼出：每次都挪到鼠标所在屏幕。 */
async function reveal(launcher: WebviewWindow): Promise<void> {
  const cursor = await cursorPosition();
  const monitor = (await monitorFromPoint(cursor.x, cursor.y)) ?? (await primaryMonitor());
  if (monitor) {
    const width = Math.round(launcherWidth(monitor) * monitor.scaleFactor);
    const x = monitor.workArea.position.x + Math.round((monitor.workArea.size.width - width) / 2);
    await launcher.setPosition(new PhysicalPosition(x, launcherTop(monitor)));
  }
  await launcher.show();
  await launcher.setFocus();
}

/** 呼出或收起，返回现在是否开着。收起后再呼出，输入框是空的。 */
export async function toggleLauncher(): Promise<boolean> {
  let shown = false;
  await exclusive(async () => {
    const launcher = await getLauncher();
    if (launcher && (await launcher.isVisible())) {
      await launcher.hide();
      return;
    }
    await reveal(launcher ?? (await createLauncher()));
    shown = true;
  });
  return shown;
}
