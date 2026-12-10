import { getCurrentWindow } from "@tauri-apps/api/window";
import type { UnlistenFn } from "@tauri-apps/api/event";
import { onScopeDispose, ref } from "vue";
import { defineStore } from "pinia";

import type { ScriptDto, ScriptParamDef, ScriptSummary, ScriptVenvSummary } from "@/api/types";
import {
  createScript,
  createScriptVenv,
  deleteScript,
  listScripts,
  listScriptVenvs,
  renameScript,
} from "@/api/scripts";
import { i18n } from "@/i18n";
import { useMessageStore } from "@/composables/messageStore";
import { onAppEvent } from "@/platform/events";
import { useScriptDocStore } from "@/tools/scripts/scriptDocStore";

/** 新建脚本模板：body 内注释即脚本作者契约（传参方式速查）。 */
export type ScriptTemplate = "argparse" | "env" | "stdin" | "paramsModule" | "blank";

export const SCRIPT_TEMPLATES: Record<ScriptTemplate, string> = {
  argparse: `import argparse

# 参数经命令行传入：工具按参数定义拼装 --key value（boolean 仅 true 时传 --key）
parser = argparse.ArgumentParser()
parser.add_argument("--limit", type=int, default=10, help="示例参数")
parser.add_argument("--debug", action="store_true", help="布尔参数示例")
args = parser.parse_args()

print("limit =", args.limit, "debug =", args.debug)
`,
  env: `import os

# 参数经环境变量传入：工具注入 PARAM_<KEY 大写>（boolean 为 "1"/"0"）
limit = int(os.environ.get("PARAM_LIMIT", "10"))
debug = os.environ.get("PARAM_DEBUG", "0") == "1"

print("limit =", limit, "debug =", debug)
`,
  stdin: `import json
import sys

# 参数经 stdin 传入：JSON 原生类型（int/float/bool/str），无参数时为 {}
params = json.load(sys.stdin)
limit = params.get("limit", 10)
debug = params.get("flag", False)

print("limit =", limit, "debug =", debug)
`,
  paramsModule: `from onlytool_params import params

# 参数模块（推荐）：工具按 schema 生成 dataclass 实例，import 即用——
# 类型原生（int/float/bool/Path/Literal），免手动取参。
print("name =", params.name)
print("types:", type(params.limit), type(params.debug))
`,
  blank: 'print("hello from only-mini-tool")\n',
};

const PARAMS_STORAGE_PREFIX = "scripts.params.";

/** 脚本库数据：列表、参数值、venv 列表。文档（基准 / 草稿 / 保存）在 scriptDocStore；
 *  页面切换由路由负责；关闭工具时整店销毁，不逐项重置。 */
export const useScriptsStore = defineStore("scripts", () => {
  const list = ref<ScriptSummary[]>([]);
  const listLoaded = ref(false);
  const paramValues = ref<Record<string, string>>({});
  const venvs = ref<ScriptVenvSummary[]>([]);
  const venvsLoaded = ref(false);
  const creatingVenv = ref(false);

  function loadParamValues(id: number) {
    let raw: string | null = null;
    try {
      raw = localStorage.getItem(PARAMS_STORAGE_PREFIX + id);
    } catch {
      /* 存储不可用：按没保存过处理 */
    }
    if (!raw) {
      paramValues.value = {};
      return;
    }
    try {
      const parsed: unknown = JSON.parse(raw);
      if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) {
        throw new Error("not an object");
      }
      paramValues.value = parsed as Record<string, string>;
    } catch {
      paramValues.value = {};
      useMessageStore().warning(i18n.global.t("scripts.paramValuesCorrupted"));
    }
  }

  function persistParamValues(id: number) {
    try {
      localStorage.setItem(PARAMS_STORAGE_PREFIX + id, JSON.stringify(paramValues.value));
    } catch {
      /* 存储不可用或配额满：本次会话内仍生效 */
    }
  }

  function applyDefaultsFromSchema(schema: ScriptParamDef[]) {
    const next = { ...paramValues.value };
    for (const def of schema) {
      if (next[def.key] === undefined || next[def.key] === "") {
        if (def.default !== undefined && def.default !== null) {
          next[def.key] = String(def.default);
        } else if (def.type === "boolean") {
          next[def.key] = "false";
        } else {
          next[def.key] = next[def.key] ?? "";
        }
      }
    }
    paramValues.value = next;
  }

  /** schema 改了就清掉已删参数留下的值，免得日后再加同名参数时带着旧值 */
  function pruneParamValues(schema: ScriptParamDef[]) {
    const keys = new Set(schema.map((def) => def.key));
    if (Object.keys(paramValues.value).every((key) => keys.has(key))) return;
    paramValues.value = Object.fromEntries(
      Object.entries(paramValues.value).filter(([key]) => keys.has(key)),
    );
    const doc = useScriptDocStore();
    if (doc.draft) {
      persistParamValues(doc.draft.id);
    }
  }

  /** 订阅别的窗口的增删改，首次刷新时建立、随 store 销毁：列表页被缓存，
   *  只靠页面挂载时刷新看不到别处的改动。 */
  let unlistenList: UnlistenFn | undefined;
  let listWatchStarted = false;
  let scopeDisposed = false;
  onScopeDispose(() => {
    scopeDisposed = true;
    unlistenList?.();
  });

  function watchRemote() {
    if (listWatchStarted) return;
    listWatchStarted = true;
    const ownLabel = getCurrentWindow().label;
    void onAppEvent("script-changed", ({ origin }) => {
      if (origin === ownLabel) return;
      void refreshList().catch((err: unknown) => useMessageStore().report(err));
    }).then((un) => {
      if (scopeDisposed) {
        un();
      } else {
        unlistenList = un;
      }
    });
  }

  async function refreshList() {
    watchRemote();
    list.value = await listScripts();
    listLoaded.value = true;
  }

  async function refreshVenvs() {
    venvs.value = await listScriptVenvs();
    venvsLoaded.value = true;
  }

  /** 创建命名 venv 并刷新列表 */
  async function createVenv(name: string) {
    creatingVenv.value = true;
    try {
      await createScriptVenv(name);
      await refreshVenvs();
    } finally {
      creatingVenv.value = false;
    }
  }

  async function openEditor(id: number) {
    const dto = await useScriptDocStore().load(id);
    loadParamValues(dto.id);
    applyDefaultsFromSchema(dto.paramsSchema);
  }

  async function createNew(name: string, template: ScriptTemplate = "blank"): Promise<ScriptDto> {
    const dto = await createScript({
      name,
      description: "",
      body: SCRIPT_TEMPLATES[template],
    });
    await refreshList();
    await openEditor(dto.id);
    return dto;
  }

  async function rename(id: number, name: string) {
    await renameScript(id, name);
    await refreshList();
    const doc = useScriptDocStore();
    if (doc.draft?.id === id) {
      doc.rename(name);
    }
  }

  async function remove(id: number) {
    await deleteScript(id);
    try {
      localStorage.removeItem(PARAMS_STORAGE_PREFIX + id);
    } catch {
      /* 存储不可用 */
    }
    const doc = useScriptDocStore();
    if (doc.draft?.id === id) {
      doc.clear();
    }
    await refreshList();
  }

  function setParamValue(key: string, value: string) {
    paramValues.value = { ...paramValues.value, [key]: value };
    const doc = useScriptDocStore();
    if (doc.draft) {
      persistParamValues(doc.draft.id);
    }
  }

  /** 整体回填（历史记录的参数） */
  function setParamValues(values: Record<string, string>) {
    paramValues.value = { ...values };
    const doc = useScriptDocStore();
    if (doc.draft) {
      persistParamValues(doc.draft.id);
    }
  }

  return {
    list,
    listLoaded,
    paramValues,
    venvs,
    venvsLoaded,
    creatingVenv,
    refreshList,
    refreshVenvs,
    createVenv,
    loadParamValues,
    persistParamValues,
    pruneParamValues,
    setParamValue,
    setParamValues,
    openEditor,
    createNew,
    rename,
    remove,
  };
});
