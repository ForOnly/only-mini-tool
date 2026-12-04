import { Channel, invoke } from "@tauri-apps/api/core";

import type {
  ScriptCreate,
  ScriptDto,
  ScriptRunEnv,
  ScriptRunEvent,
  ScriptRunRecord,
  ScriptRunRequest,
  ScriptRunResult,
  ScriptSummary,
  ScriptUpdate,
  ScriptsSettingsBundle,
  ScriptsSettingsSave,
  ScriptVenvSummary,
} from "./types";

export function listScripts(): Promise<ScriptSummary[]> {
  return invoke<ScriptSummary[]>("list_scripts");
}

export function getScript(id: number): Promise<ScriptDto> {
  return invoke<ScriptDto>("get_script", { id });
}

export function createScript(payload: ScriptCreate): Promise<ScriptDto> {
  return invoke<ScriptDto>("create_script", { payload });
}

export function updateScript(id: number, payload: ScriptUpdate): Promise<ScriptDto> {
  return invoke<ScriptDto>("update_script", { id, payload });
}

export function deleteScript(id: number): Promise<void> {
  return invoke("delete_script", { id });
}

export function renameScript(id: number, name: string): Promise<ScriptDto> {
  return invoke<ScriptDto>("rename_script", { id, name });
}

/** 脚本的实际运行环境（与运行同一条 cwd/venv 解析链）。
 *  ensureCwd：开终端前置 true（PTY 不接受不存在的目录）；只为显示生效环境时保持 false。 */
export function resolveScriptEnv(scriptId: number, ensureCwd = false): Promise<ScriptRunEnv> {
  return invoke<ScriptRunEnv>("resolve_script_env", { scriptId, ensureCwd });
}

export function getScriptsSettings(): Promise<ScriptsSettingsBundle> {
  return invoke<ScriptsSettingsBundle>("get_scripts_settings");
}

export function saveScriptsSettings(payload: ScriptsSettingsSave): Promise<void> {
  return invoke("save_scripts_settings", { payload });
}

/** 运行脚本：过程输出经 Channel 实时推给 onEvent，resolve 值是完整结果。 */
export function runScript(
  payload: ScriptRunRequest,
  onEvent: Channel<ScriptRunEvent>,
): Promise<ScriptRunResult> {
  return invoke<ScriptRunResult>("run_script", { payload, onEvent });
}

export function cancelScriptRun(): Promise<void> {
  return invoke("cancel_script_run");
}

/** 某脚本的运行历史，新的在前。 */
export function listScriptRuns(scriptId: number): Promise<ScriptRunRecord[]> {
  return invoke<ScriptRunRecord[]>("list_script_runs", { scriptId });
}

export function deleteScriptRun(id: number): Promise<void> {
  return invoke("delete_script_run", { id });
}

export function clearScriptRuns(scriptId: number): Promise<void> {
  return invoke("clear_script_runs", { scriptId });
}

export function createScriptsVenv(): Promise<void> {
  return invoke("create_scripts_venv");
}

export function createScriptVenv(name: string): Promise<void> {
  return invoke("create_script_venv", { name });
}

export function listScriptVenvs(): Promise<ScriptVenvSummary[]> {
  return invoke<ScriptVenvSummary[]>("list_script_venvs");
}

export function deleteScriptVenv(name: string): Promise<void> {
  return invoke("delete_script_venv", { name });
}

export function formatScriptCode(code: string): Promise<string> {
  return invoke<string>("format_script_code", { code });
}
