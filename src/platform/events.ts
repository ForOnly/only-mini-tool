import { listen, type UnlistenFn } from "@tauri-apps/api/event";

import type { AppearanceDto, AppEvent, ScriptChanged } from "@/api/types";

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
