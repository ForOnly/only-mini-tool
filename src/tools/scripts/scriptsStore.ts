import { getCurrentWindow } from "@tauri-apps/api/window";
import type { UnlistenFn } from "@tauri-apps/api/event";
import { computed, onScopeDispose, ref } from "vue";
import { defineStore } from "pinia";

import type {
  LanguageDef,
  RuntimeDto,
  ScriptDto,
  ScriptParamDef,
  ScriptSummary,
} from "@/api/types";
import {
  createScript,
  deleteScript,
  duplicateScript,
  getScript,
  importScriptContent,
  importScriptFile,
  listLanguages,
  listRuntimes,
  listScripts,
  renameScript,
  setScriptPinned,
} from "@/api/scripts";
import { i18n } from "@/i18n";
import { useMessageStore } from "@/composables/messageStore";
import { onAppEvent } from "@/platform/events";
import {
  exampleFor,
  languageLabel,
  templateBody,
  type ScriptTemplate,
} from "@/tools/scripts/languages";
import { formIssues, secretKeys, withSchemaDefaults } from "@/tools/scripts/paramValues";
import { useScriptDocStore } from "@/tools/scripts/scriptDocStore";
import { useScriptRunStore } from "@/tools/scripts/scriptRunStore";
import { removeMode, saveMode } from "@/tools/scripts/viewMode";

const PARAMS_STORAGE_PREFIX = "scripts.params.";

/** 脚本库数据：列表（含搜索）、参数值、语言与运行时列表。文档（基准 / 草稿 / 保存）在 scriptDocStore；
 *  页面切换由路由负责；关闭工具时整店销毁，不逐项重置。 */
export const useScriptsStore = defineStore("scripts", () => {
  const list = ref<ScriptSummary[]>([]);
  const listLoaded = ref(false);
  const query = ref("");
  const paramValues = ref<Record<string, string>>({});
  const languages = ref<LanguageDef[]>([]);
  const languagesLoaded = ref(false);
  const runtimes = ref<RuntimeDto[]>([]);
  const runtimesLoaded = ref(false);

  /** 上次用的参数值；没存过或读不出来返回 null（读不出来的情况已提示过） */
  function readStoredParamValues(id: number): Record<string, string> | null {
    let raw: string | null = null;
    try {
      raw = localStorage.getItem(PARAMS_STORAGE_PREFIX + id);
    } catch {
      /* 存储不可用：按没保存过处理 */
    }
    if (!raw) {
      return null;
    }
    try {
      const parsed: unknown = JSON.parse(raw);
      if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) {
        throw new Error("not an object");
      }
      return parsed as Record<string, string>;
    } catch {
      useMessageStore().warning(i18n.global.t("scripts.paramValuesCorrupted"));
      return null;
    }
  }

  function loadParamValues(id: number) {
    paramValues.value = readStoredParamValues(id) ?? {};
  }

  /** secret 的值只留在内存里，不落盘：重启后要重新填 */
  function persistParamValues(id: number) {
    const secrets = secretKeys(useScriptDocStore().draft?.paramsSchema ?? []);
    const stored = Object.fromEntries(
      Object.entries(paramValues.value).filter(([key]) => !secrets.has(key)),
    );
    try {
      localStorage.setItem(PARAMS_STORAGE_PREFIX + id, JSON.stringify(stored));
    } catch {
      /* 存储不可用或配额满：本次会话内仍生效 */
    }
  }

  /** schema 改了就清掉已删参数留下的值，免得日后再加同名参数时带着旧值；存储也跟着同步一遍
   *  （参数改成 secret 后，之前存下的值从这里去掉） */
  function pruneParamValues(schema: ScriptParamDef[]) {
    const keys = new Set(schema.map((def) => def.key));
    if (Object.keys(paramValues.value).some((key) => !keys.has(key))) {
      paramValues.value = Object.fromEntries(
        Object.entries(paramValues.value).filter(([key]) => keys.has(key)),
      );
    }
    const doc = useScriptDocStore();
    if (doc.draft) {
      persistParamValues(doc.draft.id);
    }
  }

  /** 订阅别的窗口的增删改，首次刷新时建立、随 store 销毁：列表页被缓存，
   *  只靠页面挂载时刷新看不到别处的改动。 */
  let unlistenList: UnlistenFn | undefined;
  let listWatchStarted = false;
  /** 运行时健康记录变化（后端启动补测后广播）的订阅，同样只建一次 */
  let unlistenRuntimes: UnlistenFn | undefined;
  let runtimesWatchStarted = false;
  let scopeDisposed = false;
  onScopeDispose(() => {
    scopeDisposed = true;
    unlistenList?.();
    unlistenRuntimes?.();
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

  function watchRuntimeHealth() {
    if (runtimesWatchStarted) return;
    runtimesWatchStarted = true;
    void onAppEvent("runtimes-changed", () => {
      void refreshRuntimes().catch((err: unknown) => useMessageStore().report(err));
    }).then((un) => {
      if (scopeDisposed) {
        un();
      } else {
        unlistenRuntimes = un;
      }
    });
  }

  async function refreshList() {
    watchRemote();
    list.value = await listScripts();
    listLoaded.value = true;
  }

  async function refreshLanguages() {
    languages.value = await listLanguages();
    languagesLoaded.value = true;
  }

  async function refreshRuntimes() {
    watchRuntimeHealth();
    runtimes.value = await listRuntimes();
    runtimesLoaded.value = true;
  }

  function languageOf(id: string): LanguageDef | undefined {
    return languages.value.find((def) => def.id === id);
  }

  /** 搜索命中名称、描述或语言（显示名 / 标识 / 扩展名），不区分大小写；列表页与编辑页的切换器共用 */
  function matches(item: ScriptSummary, needle: string): boolean {
    const q = needle.trim().toLowerCase();
    if (!q) return true;
    const def = languageOf(item.languageId);
    const texts = [item.name, item.description];
    if (def) texts.push(def.id, def.extension, languageLabel(def, i18n.global.t));
    return texts.some((text) => text.toLowerCase().includes(q));
  }

  const filteredList = computed(() =>
    query.value.trim() ? list.value.filter((item) => matches(item, query.value)) : list.value,
  );

  /** 打开请求排队处理，后一个等前一个加载完再开始：两次加载交错时先发的响应后到，
   *  会把文档换回前一个脚本，登记的请求也跟着错位。
   *  没有超时：一次加载不返回，后面的打开会一直等着（快捷键登记的队列同样如此） */
  let opening: Promise<unknown> = Promise.resolve();

  /** 打开脚本到编辑页，返回编辑页现在停着的脚本。编辑页里压着别的脚本的未保存改动时不换过去：
   *  提示一句、返回那一稿的 id，调用方按它导航。 */
  function openEditor(id: number): Promise<number> {
    const next = opening
      // 上一个加载失败不卡住后面的
      .catch(() => undefined)
      .then(async () => {
        const doc = useScriptDocStore();
        const same = doc.draft?.id === id;
        // 正在编辑的就是它、还有没保存的改动：不重新加载，改动留着（丢弃离开时草稿已经还原，不走这里）
        if (same && doc.dirty) return id;
        // 别的脚本还压着未保存的改动：不能让它被悄悄换掉
        if (doc.dirty && doc.draft) {
          useMessageStore().warning(
            i18n.global.t("launcher.unsavedBlocksOpen", { name: doc.draft.name }),
          );
          return doc.draft.id;
        }
        const dto = await doc.load(id);
        // 同一个脚本的参数值不重读：secret 不落盘、只在页面里，重读会把它清掉
        if (!same) loadParamValues(dto.id);
        paramValues.value = withSchemaDefaults(paramValues.value, dto.paramsSchema);
        return id;
      });
    opening = next;
    return next;
  }

  /** 新建脚本并打开它的编辑页。被别的脚本的未保存改动拦下时脚本照常建出来、只是不打开：
   *  调用方按 `landed`（编辑页实际停着的脚本）导航。 */
  async function createNew(
    name: string,
    languageId: string,
    template: ScriptTemplate = "blank",
    description?: string,
  ): Promise<{ dto: ScriptDto; landed: number }> {
    // 示例是带着参数定义的小工具：描述默认照抄示例的，新建时自己填了就用自己填的
    const example = template === "example" ? exampleFor(languageId, i18n.global.t) : undefined;
    const dto = await createScript({
      name,
      description:
        description?.trim() ||
        (example ? i18n.global.t(`scripts.example.${example.id}.description`) : ""),
      body: templateBody(languageId, template),
      languageId,
      paramsSchema: example?.paramsSchema ?? [],
    });
    saveMode(dto.id, "edit");
    await refreshList();
    const landed = await openEditor(dto.id);
    return { dto, landed };
  }

  async function togglePin(id: number) {
    const pinned = list.value.find((item) => item.id === id)?.pinned ?? false;
    await setScriptPinned(id, !pinned);
    await refreshList();
  }

  async function duplicate(id: number) {
    const dto = await duplicateScript(id);
    await refreshList();
    return dto;
  }

  /** `.json` 当脚本包；代码文件按扩展名认语言，认不出时由调用方选好再传 `languageId` */
  async function importFile(path: string, languageId?: string) {
    const dto = await importScriptFile(path, languageId);
    await refreshList();
    return dto;
  }

  /** 粘贴的脚本包 JSON（导入对话框的「粘贴导入」） */
  async function importContent(content: string) {
    const dto = await importScriptContent(content);
    await refreshList();
    return dto;
  }

  /** 列表上的「运行」：先加载文档；进编辑页后由那一页取走，带上次参数开跑 */
  const pendingRunId = ref<number | null>(null);
  /** 「落到运行模式」请求的序号。编辑页已经开着时路由不动、enter 不会再跑，页面靠它知道又来了请求 */
  const requestSeq = ref(0);

  async function requestRun(id: number): Promise<number> {
    const landed = await openEditor(id);
    if (landed !== id) return landed;
    pendingRunId.value = id;
    requestSeq.value++;
    return landed;
  }

  function takeRunRequest(id: number): boolean {
    if (pendingRunId.value !== id) return false;
    pendingRunId.value = null;
    return true;
  }

  /** 启动器、托盘菜单、脚本快捷键发起的运行：带着上次参数在后台跑，不等它结束。
   *  返回 false 表示没开跑，调用方去显示主窗口并进入它的运行模式（参数没过校验，或它已经在跑）。
   *  开跑后才失败（比如运行时不可用）走 `onFailure`，带着失败的原因，由调用方报出来并把主窗口叫回来。 */
  async function startInBackground(
    id: number,
    onFailure: (err: unknown) => void,
  ): Promise<boolean> {
    const run = useScriptRunStore();
    if (!listLoaded.value) await refreshList();
    if (run.isRunning(id)) return false;
    const script = await getScript(id);
    const values = withSchemaDefaults(readStoredParamValues(id) ?? {}, script.paramsSchema);
    // secret 不落盘，后台带不上：必填的 secret 只能在页面里填了再跑
    if (formIssues(script.paramsSchema, values, i18n.global.t).size) return false;
    void run.run(id, values, script.name).catch(onFailure);
    return true;
  }

  /** 活动面板、后台没跑起来被叫回来：进编辑页后落到运行模式，不新开一次运行 */
  const focusRequest = ref<{ id: number; runId: string | null } | null>(null);

  async function requestFocus(id: number, runId: string | null = null): Promise<number> {
    const landed = await openEditor(id);
    if (landed !== id) return landed;
    focusRequest.value = { id, runId };
    requestSeq.value++;
    return landed;
  }

  /** 取走这个脚本的聚焦请求，没有返回 null；`runId` 为 null 表示只落到运行模式 */
  function takeFocusRequest(id: number): { runId: string | null } | null {
    const request = focusRequest.value;
    if (!request || request.id !== id) return null;
    focusRequest.value = null;
    return request;
  }

  /** 列表页打开后要做的一次性动作（启动器命令「新建脚本」「导入脚本」） */
  const pendingListAction = ref<"create" | "import" | null>(null);

  function takeListAction() {
    const action = pendingListAction.value;
    pendingListAction.value = null;
    return action;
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
    removeMode(id);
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

  /** 整体回填（历史记录的参数）。运行历史不带 secret，输入框里已有的原样留着 */
  function setParamValues(values: Record<string, string>) {
    const secrets = secretKeys(useScriptDocStore().draft?.paramsSchema ?? []);
    const kept = Object.fromEntries(
      Object.entries(paramValues.value).filter(([key]) => secrets.has(key)),
    );
    paramValues.value = { ...values, ...kept };
    const doc = useScriptDocStore();
    if (doc.draft) {
      persistParamValues(doc.draft.id);
    }
  }

  return {
    list,
    listLoaded,
    query,
    filteredList,
    paramValues,
    languages,
    languagesLoaded,
    runtimes,
    runtimesLoaded,
    refreshList,
    refreshLanguages,
    refreshRuntimes,
    languageOf,
    matches,
    loadParamValues,
    readStoredParamValues,
    persistParamValues,
    pruneParamValues,
    setParamValue,
    setParamValues,
    openEditor,
    createNew,
    requestRun,
    takeRunRequest,
    requestSeq,
    startInBackground,
    requestFocus,
    takeFocusRequest,
    pendingListAction,
    takeListAction,
    togglePin,
    duplicate,
    importFile,
    importContent,
    rename,
    remove,
  };
});
