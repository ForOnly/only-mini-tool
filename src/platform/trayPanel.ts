import { emitTo, listen, type UnlistenFn } from "@tauri-apps/api/event";
import { WebviewWindow } from "@tauri-apps/api/webviewWindow";
import {
  monitorFromPoint,
  PhysicalPosition,
  PhysicalSize,
  type Monitor,
} from "@tauri-apps/api/window";
import type { TrayMenuEntry } from "./tray";

const LABEL = "tray-panel";
type Point = { x: number; y: number };
export type TrayAction = Extract<TrayMenuEntry, { kind: "item" }>;
export interface TrayContent {
  actions: TrayAction[];
  session: string;
}

export function panelBounds(
  { workArea, scaleFactor: scale }: Monitor,
  point: Point,
  height: number,
) {
  const gap = Math.round(8 * scale);
  const left = workArea.position.x + gap;
  const top = workArea.position.y + gap;
  const right = left + workArea.size.width - 2 * gap;
  const bottom = top + workArea.size.height - 2 * gap;
  const w = Math.min(right - left, Math.ceil(316 * scale));
  const h = Math.min(bottom - top, Math.ceil(height * scale));
  const y = point.y - gap - h >= top ? point.y - gap - h : point.y + gap;
  return {
    width: w,
    height: h,
    x: Math.max(left, Math.min(point.x - Math.round(w / 2), right - w)),
    y: Math.max(top, Math.min(y, bottom - h)),
  };
}

export function createPanel(onAction: (id: string) => void) {
  let panel: WebviewWindow | undefined;
  let ready: Promise<void> | undefined;
  let active: TrayContent | undefined;
  const stops: UnlistenFn[] = [];

  async function prepare() {
    const stale = await WebviewWindow.getByLabel(LABEL);
    await stale?.destroy();
    let signal!: () => void;
    const mounted = new Promise<void>((resolve) => {
      signal = resolve;
    });
    stops.push(await listen("tray-mounted", () => signal()));
    stops.push(
      await listen<{ session: string; id?: string; run?: boolean }>(
        "tray-select",
        async ({ payload }) => {
          if (!active || active.session !== payload.session) return;

          const entry = active.actions.find(
            (item) => item.id === payload.id && item.enabled !== false,
          );
          active = undefined;
          if (!entry) return;
          // 截图等操作需要等浮层收起后再开始。
          await panel?.hide().catch((err: unknown) => console.warn("[tray] hide failed", err));
          onAction(
            payload.run === true && entry.id.startsWith("script:") ? "run:" + entry.id : entry.id,
          );
        },
      ),
    );
    panel = new WebviewWindow(LABEL, {
      url: new URL("?win=tray", window.location.href).href,
      title: "only-mini-tool",
      width: 316,
      height: 380,
      decorations: false,
      shadow: true,
      resizable: false,
      alwaysOnTop: true,
      skipTaskbar: true,
      visible: false,
      focus: false,
    });
    let timer: ReturnType<typeof setTimeout> | undefined;
    try {
      await Promise.race([
        mounted,
        new Promise<never>((_, reject) => {
          timer = setTimeout(() => reject(new Error("Tray startup timed out")), 3000);
        }),
      ]);
    } finally {
      clearTimeout(timer);
    }
  }

  return {
    warm() {
      return (ready ??= prepare());
    },
    async show(point: Point, entries: TrayMenuEntry[]) {
      await this.warm();
      const win = panel;
      if (!win) throw new Error("Tray unavailable");
      const monitor = await monitorFromPoint(point.x, point.y);
      if (!monitor) throw new Error("Tray monitor unavailable");
      const content = {
        actions: entries.filter((e): e is TrayAction => e.kind === "item"),
        session: crypto.randomUUID(),
      };
      let resolveHeight!: (height: number) => void;
      const measured = new Promise<number>((resolve) => {
        resolveHeight = resolve;
      });
      const stop = await listen<{ session: string; height: number }>(
        "tray-measured",
        ({ payload }) => {
          if (payload.session === content.session) resolveHeight(payload.height);
        },
      );
      let timer: ReturnType<typeof setTimeout> | undefined;
      try {
        await emitTo(LABEL, "tray-content", content);
        const height = await Promise.race([
          measured,
          new Promise<never>((_, reject) => {
            timer = setTimeout(() => reject(new Error("Tray not ready")), 1000);
          }),
        ]);
        const bounds = panelBounds(monitor, point, height);
        await win.setPosition(new PhysicalPosition(bounds.x, bounds.y));
        await win.setSize(new PhysicalSize(bounds.width, bounds.height));
        active = content;
        await win.show();
        await win.setFocus();
      } finally {
        clearTimeout(timer);
        stop();
      }
    },
    async close() {
      active = undefined;
      await ready?.catch(() => undefined);
      for (const stop of stops.splice(0)) stop();
      await panel?.destroy();
      panel = undefined;
    },
  };
}
