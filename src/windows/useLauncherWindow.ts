import { computed, ref, watch, onMounted, onBeforeUnmount } from "vue";
import { emit, emitTo, listen, type UnlistenFn } from "@tauri-apps/api/event";
import { currentMonitor, getCurrentWindow, LogicalSize } from "@tauri-apps/api/window";
import { LAUNCHER_WIDTH, launcherTop, launcherWidth } from "@/platform/quickLauncher";
import { onInterWindowEvent } from "@/platform/events";
import type { LauncherRow, LauncherContent } from "@/platform/launcherProtocol";
import type { LauncherCommand } from "@/api/types";

const PADDING = 8;
const INPUT_HEIGHT = 54;
const FILTER_HEIGHT = 38;
const ROW_HEIGHT = 46;
/** 标题行的高度；吸顶后盖住的高度、条目行的 scroll-margin-top 都按它算 */
const HEADER_HEIGHT = 32;
const FOOT_HEIGHT = 38;
/** 列表区之外的高度：上下留白、输入框、筛选条、页脚 */
const CHROME_HEIGHT = PADDING * 2 + INPUT_HEIGHT + FILTER_HEIGHT + FOOT_HEIGHT;
/** 列表区的高度上限：8 条加 4 行标题；屏幕不够高时再让，见 listHeight */
const LIST_MAX_HEIGHT = ROW_HEIGHT * 8 + HEADER_HEIGHT * 4;

export const launcherStyle = {
  padding: PADDING + "px",
  search: INPUT_HEIGHT + "px",
  filter: FILTER_HEIGHT + "px",
  row: ROW_HEIGHT + "px",
  group: HEADER_HEIGHT + "px",
  footer: FOOT_HEIGHT + "px",
};
export { ROW_HEIGHT, HEADER_HEIGHT };

export function useLauncherWindow(options: {
  rows: () => LauncherRow[];
  receive: (content: LauncherContent) => void;
  focus: () => void;
  reset: () => void;
  error: (reason: "deliveryFailed" | "unconfirmed") => void;
}) {
  const win = getCurrentWindow();
  const rows = computed(options.rows);
  const room = ref<number | null>(null);
  let windowWidth = LAUNCHER_WIDTH;
  let loaded = false;
  let disposed = false;
  let focused = false;
  let focusObserved = false;
  let session = 0;
  let pending:
    | {
        requestId: string;
        session: number;
        timer: ReturnType<typeof setTimeout>;
        accepted: () => void;
      }
    | undefined;
  let unlisten: UnlistenFn[] = [];

  /** 列表区多高：按行累加、封顶；屏幕不够高时让到工作区底边之上，窗口不压任务栏。没有行时给空态留一行 */
  const listHeight = computed(() => {
    const cap = Math.max(
      ROW_HEIGHT,
      Math.min(LIST_MAX_HEIGHT, (room.value ?? Infinity) - CHROME_HEIGHT),
    );
    let height = 0;
    let complete = 0;
    for (const row of rows.value) {
      height += row.kind === "header" ? HEADER_HEIGHT : ROW_HEIGHT;
      if (height > cap) break;
      if (row.kind === "item") complete = height;
    }
    return complete || Math.min(cap, rows.value.length ? HEADER_HEIGHT + ROW_HEIGHT : ROW_HEIGHT);
  });

  /** 原生窗口调整进行中时，只保留最新高度。 */
  let resizing = false;
  let pendingHeight: number | null = null;
  let appliedHeight: number | null = null;

  async function resize() {
    pendingHeight = CHROME_HEIGHT + listHeight.value;
    if (resizing) return;
    resizing = true;
    try {
      while (!disposed && pendingHeight !== null) {
        const height: number = pendingHeight;
        pendingHeight = null;
        if (appliedHeight === height) continue;
        try {
          await win.setSize(new LogicalSize(windowWidth, height));
          appliedHeight = height;
        } catch (err) {
          appliedHeight = null;
          console.error("[launcher] resize failed:", err);
        }
      }
    } finally {
      resizing = false;
    }
  }

  /** 屏幕还给窗口留了多少：工作区底边到小窗顶边，扣掉下面的留白。读不到就报出来、保持原值 */
  async function refreshRoom(epoch: number): Promise<void> {
    try {
      const monitor = await currentMonitor();
      if (disposed || epoch !== session) return;
      if (!monitor) throw new Error("current monitor unavailable");
      const { workArea, scaleFactor } = monitor;
      windowWidth = launcherWidth(monitor);
      room.value =
        Math.floor(
          (workArea.position.y + workArea.size.height - launcherTop(monitor)) / scaleFactor,
        ) - PADDING;
    } catch (err) {
      console.error("[launcher] screen room not read:", err);
    }
  }

  watch(
    listHeight,
    () => {
      if (loaded) void resize();
    },
    { flush: "post" },
  );

  function collapse() {
    if (!focused) return;
    focused = false;
    options.reset();
    void win.hide().catch((err: unknown) => {
      console.error("[launcher] hide failed:", err);
      if (!disposed && !focused) {
        focused = true;
        options.error("deliveryFailed");
      }
    });
  }

  function focusInput() {
    if (focused || disposed) return;
    focused = true;
    const epoch = ++session;
    options.focus();
    void refreshRoom(epoch).then(() => {
      if (disposed || epoch !== session) return;
      appliedHeight = null;
      if (loaded) void resize();
    });
  }

  function submit(command: LauncherCommand, accepted: () => void) {
    if (pending || disposed) return;
    const requestId = crypto.randomUUID();
    const timer = setTimeout(() => {
      if (pending?.requestId !== requestId) return;
      pending = undefined;
      options.error("unconfirmed");
    }, 3000);
    pending = { requestId, session, timer, accepted };
    void emitTo("main", "launcher-command", { ...command, requestId }).catch((err: unknown) => {
      if (pending?.requestId !== requestId) return;
      clearTimeout(timer);
      pending = undefined;
      console.error("[launcher] command not delivered:", err);
      options.error("deliveryFailed");
    });
  }

  onMounted(async () => {
    const stops: UnlistenFn[] = [];
    try {
      stops.push(
        await onInterWindowEvent("launcher-items", (event) => {
          loaded = true;
          options.receive(event.payload);
          void resize();
        }),
      );
      stops.push(
        await listen<string>("launcher-accepted", ({ payload }) => {
          if (!pending || pending.requestId !== payload) return;
          const sent = pending;
          pending = undefined;
          clearTimeout(sent.timer);
          sent.accepted();
          if (session === sent.session) collapse();
        }),
      );
      stops.push(
        await win.onFocusChanged(({ payload }) => {
          focusObserved = true;
          if (payload) focusInput();
          else collapse();
        }),
      );
    } catch (err) {
      for (const stop of stops) stop();
      options.error("deliveryFailed");
      console.error("[launcher] listeners not attached:", err);
      return;
    }
    if (disposed) {
      for (const stop of stops) stop();
      return;
    }
    unlisten = stops;
    await emit("launcher-ready").catch((err: unknown) => {
      options.error("deliveryFailed");
      console.error("[launcher] ready not delivered:", err);
    });
    // 窗口可能先于页面拿到焦点（按需建窗、启动后立刻呼出），那次焦点事件接不到，这里补上
    if (focusObserved || disposed) return;
    await win.isFocused().then(
      (focused) => {
        if (focused && !focusObserved) focusInput();
      },
      (err: unknown) => console.error("[launcher] focus state not read:", err),
    );
  });

  onBeforeUnmount(() => {
    disposed = true;
    clearTimeout(pending?.timer);
    pending = undefined;
    for (const stop of unlisten) stop();
  });

  return { collapse, submit };
}
