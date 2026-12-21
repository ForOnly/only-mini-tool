import { listen, type EventCallback, type UnlistenFn } from "@tauri-apps/api/event";

import type {
  AppearanceDto,
  AppEvent,
  EditorDirty,
  InterWindowEvent,
  LauncherCommand,
  OcrPopoverAction,
  OcrPopoverContent,
  ScreenRegion,
  ScriptChanged,
} from "@/api/types";
import type { LauncherItem } from "@/platform/launcherProtocol";

type AppEventPayload = {
  "appearance-changed": AppearanceDto;
  "script-changed": ScriptChanged;
};

/** 订阅后端广播的应用事件，返回取消订阅函数。 */
export function onAppEvent<E extends AppEvent>(
  event: E,
  handler: (payload: AppEventPayload[E]) => void,
): Promise<UnlistenFn> {
  return listen<AppEventPayload[E]>(event, (e) => handler(e.payload));
}

type InterWindowPayload = {
  "launcher-ready": null;
  "launcher-items": LauncherItem[];
  "launcher-command": LauncherCommand;
  "editor-dirty": EditorDirty;
  "screenshot-select": ScreenRegion;
  "screenshot-cancel": null;
  "screenshot-ready": null;
  "ocr-popover-ready": null;
  "ocr-popover-show": OcrPopoverContent;
  "ocr-popover-action": OcrPopoverAction;
};

/** 订阅别的窗口发来的事件。事件名受 domain 导出的联合类型约束，载荷跟着事件名走。 */
export function onInterWindowEvent<E extends InterWindowEvent>(
  event: E,
  handler: EventCallback<InterWindowPayload[E]>,
): Promise<UnlistenFn> {
  return listen<InterWindowPayload[E]>(event, handler);
}
