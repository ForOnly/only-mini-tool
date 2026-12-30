import { Channel, invoke } from "@tauri-apps/api/core";

import type {
  DetectedProgram,
  DetectedSave,
  LanguageDef,
  RuntimeDto,
  RuntimeSave,
  ScriptCreate,
  ScriptDto,
  ScriptRunEnv,
  ScriptRunEvent,
  ScriptRunOutput,
  ScriptRunRecord,
  ScriptRunRequest,
  ScriptRunResult,
  ScriptSummary,
  ScriptUpdate,
  ScriptsSettingsBundle,
  ScriptsSettingsSave,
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

/** 固定到列表最前 / 取消固定。不算一次修改，不改变最近活动排序。 */
export function setScriptPinned(id: number, pinned: boolean): Promise<ScriptDto> {
  return invoke<ScriptDto>("set_script_pinned", { id, pinned });
}

/** 复制副本：名称自动取不重名的，固定状态与运行历史不带。 */
export function duplicateScript(id: number): Promise<ScriptDto> {
  return invoke<ScriptDto>("duplicate_script", { id });
}

/** 导出为脚本包。includeEnv 为 false 时不带环境变量（里面可能有密钥）。 */
export function exportScript(id: number, path: string, includeEnv: boolean): Promise<void> {
  return invoke("export_script", { id, path, includeEnv });
}

/** 从文件导入脚本：`.json` 当脚本包，其余按扩展名认语言，当作单个代码文件。
 *  扩展名认不出语言时由用户选好，再带 `languageId` 导一次。 */
export function importScriptFile(path: string, languageId?: string): Promise<ScriptDto> {
  return invoke<ScriptDto>("import_script_file", { path, languageId: languageId ?? null });
}

/** 粘贴导入：正文就是脚本包 JSON，校验与 `.json` 文件导入同一条路。 */
export function importScriptContent(content: string): Promise<ScriptDto> {
  return invoke<ScriptDto>("import_script_content", { content });
}

/** 脚本的实际运行环境（与运行同一条 cwd / 运行时解析链）。没有可用运行时不报错，
 *  runtimeId 为空，点运行才报。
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

/** 取消某脚本的活动运行（没有在跑为无害空操作）。 */
export function cancelScriptRun(scriptId: number): Promise<void> {
  return invoke("cancel_script_run", { scriptId });
}

/** 某脚本的运行历史，新的在前；hasOutput 表示那次的输出快照还在。 */
export function listScriptRuns(scriptId: number): Promise<ScriptRunRecord[]> {
  return invoke<ScriptRunRecord[]>("list_script_runs", { scriptId });
}

/** 历史里某次运行保存下来的输出。 */
export function getScriptRunOutput(runId: string): Promise<ScriptRunOutput> {
  return invoke<ScriptRunOutput>("get_script_run_output", { runId });
}

export function deleteScriptRun(id: number): Promise<void> {
  return invoke("delete_script_run", { id });
}

export function clearScriptRuns(scriptId: number): Promise<void> {
  return invoke("clear_script_runs", { scriptId });
}

/** 格式化编辑器里的未保存代码：后端用这个脚本实际生效的运行时跑格式化器。 */
export function formatScriptCode(scriptId: number, code: string): Promise<string> {
  return invoke<string>("format_script_code", { scriptId, code });
}

export function listLanguages(): Promise<LanguageDef[]> {
  return invoke<LanguageDef[]>("list_languages");
}

export function createLanguage(payload: LanguageDef): Promise<LanguageDef> {
  return invoke<LanguageDef>("create_language", { payload });
}

export function updateLanguage(id: string, payload: LanguageDef): Promise<LanguageDef> {
  return invoke<LanguageDef>("update_language", { id, payload });
}

export function deleteLanguage(id: string): Promise<void> {
  return invoke("delete_language", { id });
}

/** 把一条内置语言恢复成默认定义。 */
export function resetLanguage(id: string): Promise<LanguageDef> {
  return invoke<LanguageDef>("reset_language", { id });
}

/** 导出语言定义文件（JSON）。不带本机的绝对路径。 */
export function exportLanguage(id: string, path: string): Promise<void> {
  return invoke("export_language", { id, path });
}

/** 从语言定义文件导入。标识已存在时默认拒绝（`scripts.language_id_exists`），`overwrite` 才覆盖。 */
export function importLanguageFile(path: string, overwrite: boolean): Promise<LanguageDef> {
  return invoke<LanguageDef>("import_language_file", { path, overwrite });
}

export function listRuntimes(): Promise<RuntimeDto[]> {
  return invoke<RuntimeDto[]>("list_runtimes");
}

export function createRuntime(payload: RuntimeSave): Promise<RuntimeDto> {
  return invoke<RuntimeDto>("create_runtime", { payload });
}

export function updateRuntime(id: number, payload: RuntimeSave): Promise<RuntimeDto> {
  return invoke<RuntimeDto>("update_runtime", { id, payload });
}

export function setDefaultRuntime(id: number): Promise<RuntimeDto> {
  return invoke<RuntimeDto>("set_default_runtime", { id });
}

export function deleteRuntime(id: number): Promise<void> {
  return invoke("delete_runtime", { id });
}

/** 测试运行时：用语言的探测脚本真跑一次，返回版本文字。表单没保存也能测；
 *  `runtimeId` 有值时（列表里的「测试」）结果记在那条运行时上。 */
export function probeRuntime(
  languageId: string,
  program: string,
  args: string,
  runtimeId?: number | null,
): Promise<string> {
  return invoke<string>("probe_runtime", {
    languageId,
    program,
    args,
    runtimeId: runtimeId ?? null,
  });
}

/** 在这台机器上找各语言的可执行文件，逐个用探测脚本试一遍。 */
export function detectRuntimes(): Promise<DetectedProgram[]> {
  return invoke<DetectedProgram[]>("detect_runtimes");
}

/** 把检测到的程序登记成运行时。名称、前缀参数与是否设为默认由后端定。 */
export function registerDetectedRuntimes(items: DetectedSave[]): Promise<RuntimeDto[]> {
  return invoke<RuntimeDto[]>("register_detected_runtimes", { items });
}
