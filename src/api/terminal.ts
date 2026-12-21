import { Channel, invoke } from "@tauri-apps/api/core";

import type { TerminalCreatePayload, TerminalEvent, TerminalInfo } from "./types";

export function terminalCreate(payload: TerminalCreatePayload): Promise<TerminalInfo> {
  return invoke<TerminalInfo>("terminal_create", { payload });
}

/** 附着会话：Channel 首条为 Replay（scrollback 快照），返回 attachId 供卸载时 detach。 */
export function terminalAttach(id: string, onEvent: Channel<TerminalEvent>): Promise<string> {
  return invoke<string>("terminal_attach", { id, onEvent });
}

export function terminalDetach(id: string, attachId: string): Promise<void> {
  return invoke("terminal_detach", { id, attachId });
}

export function terminalWrite(id: string, data: string): Promise<void> {
  return invoke("terminal_write", { id, data });
}

export function terminalResize(id: string, cols: number, rows: number): Promise<void> {
  return invoke("terminal_resize", { id, cols, rows });
}

/** 幂等销毁。 */
export function terminalDispose(id: string): Promise<void> {
  return invoke("terminal_dispose", { id });
}

export function terminalList(): Promise<TerminalInfo[]> {
  return invoke<TerminalInfo[]>("terminal_list");
}

/** 结束后端登记的全部会话，弹出窗口里的也算上：退出应用、安装更新前的收尾。 */
export async function disposeAllTerminals(): Promise<void> {
  for (const info of await terminalList()) {
    await terminalDispose(info.id);
  }
}
