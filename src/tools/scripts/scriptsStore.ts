import { ref } from "vue";
import { defineStore } from "pinia";

import type { ScriptDto, ScriptParamDef, ScriptSummary } from "@/api/types";
import { createScript, deleteScript, listScripts, renameScript } from "@/api/scripts";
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

/** 脚本库数据：列表与参数值。文档（基准 / 草稿 / 保存）在 scriptDocStore；
 *  页面切换由路由负责；关闭工具时整店销毁，不逐项重置。 */
export const useScriptsStore = defineStore("scripts", () => {
  const list = ref<ScriptSummary[]>([]);
  const paramValues = ref<Record<string, string>>({});
  const listLoaded = ref(false);

  function loadParamValues(id: number) {
    try {
      const raw = localStorage.getItem(PARAMS_STORAGE_PREFIX + id);
      if (!raw) {
        paramValues.value = {};
        return;
      }
      paramValues.value = JSON.parse(raw) as Record<string, string>;
    } catch {
      paramValues.value = {};
    }
  }

  function persistParamValues(id: number) {
    localStorage.setItem(PARAMS_STORAGE_PREFIX + id, JSON.stringify(paramValues.value));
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

  async function refreshList() {
    list.value = await listScripts();
    listLoaded.value = true;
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
    localStorage.removeItem(PARAMS_STORAGE_PREFIX + id);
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

  return {
    list,
    paramValues,
    listLoaded,
    refreshList,
    openEditor,
    createNew,
    rename,
    remove,
    setParamValue,
    persistParamValues,
  };
});
