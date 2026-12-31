<script setup lang="ts">
/** 脚本详情页，一页两模式：顶栏 + 左栏 + 底栏（日志 / 历史）。
 *  运行模式（默认）左栏只有参数表单，输出占满右侧——改参数重跑不用来回切；
 *  编辑模式是原来的布局：左栏（参数 / 配置 / 环境变量）+ 编辑器 + 底栏。 */

import { storeToRefs } from "pinia";
import {
  computed,
  nextTick,
  onActivated,
  onBeforeUnmount,
  onDeactivated,
  onMounted,
  ref,
  watch,
} from "vue";
import { useI18n } from "vue-i18n";
import { useRoute, useRouter } from "vue-router";
import { WebviewWindow } from "@tauri-apps/api/webviewWindow";

import AppConfirm from "@/components/common/AppConfirm.vue";
import EnvRowsEditor, { type EnvRow } from "@/components/common/EnvRowsEditor.vue";
import { terminalCreate, terminalDispose } from "@/api/terminal";
import { getScriptsSettings, resolveScriptEnv } from "@/api/scripts";
import type { ScriptDto, ScriptParamDef, ScriptRunEnv } from "@/api/types";
import { useMessageStore } from "@/composables/messageStore";
import { usePersistedRef } from "@/composables/usePersistedRef";
import { useUnsavedLeaveGuard } from "@/composables/useUnsavedLeaveGuard";
import AppButton from "@/components/common/AppButton.vue";
import { openChildWindow } from "@/platform/childWindow";
import ScriptBottomPanel from "@/tools/scripts/ScriptBottomPanel.vue";
import ScriptConfigSection from "@/tools/scripts/ScriptConfigSection.vue";
import ScriptEditor from "@/tools/scripts/ScriptEditor.vue";
import ScriptEditorHeader from "@/tools/scripts/ScriptEditorHeader.vue";
import ScriptParamList from "@/tools/scripts/ScriptParamList.vue";
import ScriptSection from "@/tools/scripts/ScriptSection.vue";
import { editorLanguageOf } from "@/tools/scripts/languages";
import { formIssues, keyIssues } from "@/tools/scripts/paramValues";
import { paramRef } from "@/tools/scripts/paramRef";
import { useScriptDocStore } from "@/tools/scripts/scriptDocStore";
import { useScriptRunStore } from "@/tools/scripts/scriptRunStore";
import { useScriptsStore } from "@/tools/scripts/scriptsStore";
import { scriptTerminalLabel } from "@/tools/scripts/terminalLabel";
import { type DetailMode, loadMode, saveMode } from "@/tools/scripts/viewMode";
import { usePanelResize } from "@/tools/scripts/usePanelResize";

const { t } = useI18n();
const { success, error, info, report } = useMessageStore();
const router = useRouter();
const headerEl = ref<InstanceType<typeof ScriptEditorHeader> | null>(null);
const editorEl = ref<InstanceType<typeof ScriptEditor> | null>(null);

/** 左栏宽度：窄窗安全 clamp（min 不大于 max，避免挤爆 Monaco） */
const LEFT_STORAGE_KEY = "scripts.leftPanelWidth";
const LEFT_HARD_MIN = 260;
const LEFT_HARD_MAX = 560;
const LEFT_SPLITTER_PX = 6;
const mainEl = ref<HTMLElement | null>(null);

function mainWidth(): number {
  return mainEl.value?.clientWidth ?? window.innerWidth;
}

function leftMax(): number {
  const usable = Math.max(0, mainWidth() - LEFT_SPLITTER_PX);
  return Math.max(0, Math.min(LEFT_HARD_MAX, Math.floor(usable * 0.45)));
}

function leftMin(): number {
  return Math.min(LEFT_HARD_MIN, leftMax());
}

const {
  value: leftWidth,
  dragging: leftDragging,
  atMax: leftAtMax,
  onPointerDown: onLeftResizePointerDown,
  onKeydown: onLeftResizeKeydown,
  reclamp: reclampLeft,
  reset: resetLeft,
} = usePanelResize({
  storageKey: LEFT_STORAGE_KEY,
  axis: "x",
  getMin: leftMin,
  getMax: leftMax,
  defaultValue: () => {
    const usable = Math.max(0, mainWidth() - LEFT_SPLITTER_PX);
    return Math.min(340, Math.floor(usable * 0.38));
  },
});

/** draft 就绪后 .main 才入 DOM，需按实测宽度再 clamp */
watch(mainEl, (el) => {
  if (el) void nextTick(() => reclampLeft());
});

const doc = useScriptDocStore();
const { save, discard, useRemote, keepLocal, dismissRemote } = doc;
const { draft, dirty, saving, pendingRemote } = storeToRefs(doc);
const { paramValues, languages, runtimes, requestSeq } = storeToRefs(useScriptsStore());
const {
  setParamValue,
  setParamValues,
  persistParamValues,
  pruneParamValues,
  refreshList,
  refreshLanguages,
  refreshRuntimes,
  languageOf,
  openEditor,
  takeRunRequest,
  takeFocusRequest,
} = useScriptsStore();
// 运行状态按脚本取：别的脚本在跑不影响这一页
const runStore = useScriptRunStore();
const { run, cancel, loadHistory } = runStore;
const scriptId = computed(() => draft.value?.id ?? null);
const running = computed(() =>
  scriptId.value == null ? false : runStore.isRunning(scriptId.value),
);
const elapsedSecs = computed(() =>
  scriptId.value == null ? null : runStore.elapsedOf(scriptId.value),
);

const leftDraft = computed({
  get: () => draft.value!,
  set: (value) => {
    draft.value = value;
  },
});

function patch(partial: Partial<ScriptDto>) {
  if (draft.value) {
    draft.value = { ...draft.value, ...partial };
  }
}

/** 进入编辑页：核对路由上的脚本（与已加载的不一致就自己加载），再同步运行环境相关数据。
 *  路由在 setup 里取好：这个函数会在 watcher 的回调和 getter 里被调，那里没有当前实例，inject 拿不到 */
const route = useRoute();

function routeScriptId(): number | null {
  const id = Number(route.params.scriptId);
  return Number.isInteger(id) && id > 0 ? id : null;
}

/** 运行会用的环境：顶栏徽标与「终端」共用。undefined = 尚未解析出来（徽标先不显示） */
const effectiveEnv = ref<ScriptRunEnv | null | undefined>(undefined);
let envSeq = 0;

async function loadEffectiveEnv(id: number) {
  const seq = ++envSeq;
  try {
    const conf = await resolveScriptEnv(id);
    if (seq === envSeq) effectiveEnv.value = conf;
  } catch (err) {
    if (seq === envSeq) effectiveEnv.value = undefined;
    report(err);
  }
}

/** 顶栏徽标：生效的运行时名；语言没有默认运行时也没绑时为空串 */
const runtimeLabel = computed(() =>
  effectiveEnv.value === undefined ? undefined : (effectiveEnv.value?.runtimeName ?? ""),
);

/** 编辑器高亮语言：取语言定义的 editorLanguage */
const editorLanguage = computed(() => editorLanguageOf(languageOf(draft.value?.languageId ?? "")));

async function enter() {
  const id = routeScriptId();
  if (id != null && doc.draft?.id !== id) {
    try {
      // 别的脚本还压着未保存的改动：地址跟着换到那一稿，页面显示的和地址一致
      const landed = await openEditor(id);
      if (landed !== id) {
        await router.replace({ name: "page:scripts.editor", params: { scriptId: landed } });
        return;
      }
    } catch (err) {
      report(err);
      return;
    }
  }
  const loadedId = doc.draft?.id;
  if (loadedId == null) return;
  await Promise.all([
    refreshLanguages(),
    refreshRuntimes(),
    loadEffectiveEnv(loadedId),
    loadHistory(loadedId),
  ]).catch(report);
  consumeRequests();
}

/** 取走进页前登记的请求，都先落到运行模式：
 *  从列表 / 启动器的「运行」进来，带上次参数开跑（必填没填就只标红聚焦）；
 *  从活动面板进来，点的那次运行有输出就打开它；
 *  后台没跑起来被叫回来，不重跑，必填没填就标红聚焦 */
function consumeRequests() {
  const loadedId = draft.value?.id;
  if (loadedId == null) return;
  if (takeRunRequest(loadedId)) {
    // 编辑模式下带着未保存的改动切过去，照页面自己的规矩先问怎么处理：问完由人点运行，不替他存。
    // 已经在运行模式时，和页面上点运行一样，先存再跑
    const asksFirst = dirty.value && mode.value !== "run";
    onModeChange("run");
    // 远端改动还等着裁决时不自动跑：那会绕过确认框把它盖掉
    if (!asksFirst && !pendingRemote.value) void onRun();
    return;
  }
  const focus = takeFocusRequest(loadedId);
  if (!focus) return;
  onModeChange("run");
  if (focus.runId !== null) {
    bottomPanel.value?.showRunOutput(focus.runId);
  } else {
    markParamIssues();
  }
}

/** 环境变量编辑器里重复的 KEY：这些行没进草稿，存下去会悄悄少一行 */
const envDuplicateKeys = ref<string[]>([]);

function hasDuplicateEnvKeys(): boolean {
  const keys = envDuplicateKeys.value;
  if (!keys.length) return false;
  error(t("scripts.envDuplicateKeys", { keys: keys.join(", ") }));
  return true;
}

async function onSave(): Promise<boolean> {
  if (hasDuplicateEnvKeys()) return false;
  try {
    const updated = await save();
    persistParamValues(updated.id);
    await refreshList();
    // 保存可能改了运行时绑定 / workspace / 语言
    await loadEffectiveEnv(updated.id);
    success(t("scripts.saved"));
    return true;
  } catch (err) {
    report(err);
    return false;
  }
}

function requestBack() {
  void router.push({ name: "page:scripts.list" });
}

// 回桌面、去设置时草稿随工具保活，不拦；只有离开编辑页才确认未保存
const leave = useUnsavedLeaveGuard({
  isDirty: () => dirty.value,
  save: onSave,
  discard,
  shouldConfirm: (to) => to.meta.tool === "scripts",
});

/** 确认框要去的是另一个脚本（地址以脚本 id 结尾）而不是列表：文案换成「切换脚本」 */
const leaveIsSwitch = computed(
  () => leave.target.value != null && /\/\d+$/.test(leave.target.value),
);

/** 脚本名下拉里选了别的脚本。同一路由换参数，离开守卫拦不到，有未保存改动时要自己问：
 *  不问的话 openEditor 会拒绝切换、只弹一条提示，人还得再来一遍 */
async function switchScript(id: number) {
  if (id === draft.value?.id) return;
  const to = router.resolve({ name: "page:scripts.editor", params: { scriptId: id } }).fullPath;
  if (!dirty.value) {
    await router.push(to);
    return;
  }
  leave.confirmTo(to);
}

/** 舞台停用期间（回桌面、去设置）到达的远端改动先挂起，回到编辑页再弹确认，
 *  避免弹窗盖在别的视图上。 */
const pageActive = ref(true);
// KeepAlive 下首次挂载 mounted 与 activated 各来一次：环境同步只在 mounted 做，
// activated 只处理「出去又回来」（设置页里可能改过全局配置）
let reactivating = false;

// 弹窗 Teleport 到 body：舞台停用时关闭未保存确认，避免残留在别的视图上方
onDeactivated(() => {
  pageActive.value = false;
  leave.close();
  reactivating = true;
});

onActivated(() => {
  pageActive.value = true;
  if (!reactivating) return;
  reactivating = false;
  void enter();
});

onMounted(() => {
  window.addEventListener("keydown", onPageKeydown);
  void enter();
});

onBeforeUnmount(() => {
  window.removeEventListener("keydown", onPageKeydown);
});

// 页面开着的时候启动器、托盘、活动面板又叫了这个脚本：路由不动、enter 不会再跑，靠序号接到请求。
// 叫的是别的脚本时不在这里接：等路由换过去，由下面按路由参数的那次 enter 处理
watch(requestSeq, () => {
  if (pageActive.value && draft.value?.id === routeScriptId()) consumeRequests();
});

// 页面开着时切到了另一个脚本（启动器、托盘又叫了别的脚本）：实例复用、enter 不会再跑，按路由参数重进一次
watch(routeScriptId, () => {
  if (pageActive.value && routeScriptId() != null) void enter();
});

/** 点运行时没过校验的参数：key → 就地提示，不发请求 */
const paramIssues = ref<Map<string, string>>(new Map());
const pageEl = ref<HTMLElement | null>(null);
const bottomPanel = ref<InstanceType<typeof ScriptBottomPanel> | null>(null);

/** 必填没填与后端同一口径；数值范围只在表单侧校验 */
function collectIssues(): Map<string, string> {
  return formIssues(draft.value?.paramsSchema ?? [], paramValues.value, (key, params) =>
    t(key, params),
  );
}

watch(paramValues, () => {
  // 只消不增：改值的过程中不给别的字段追加标红
  if (paramIssues.value.size) {
    const still = collectIssues();
    paramIssues.value = new Map([...paramIssues.value].filter(([key]) => still.has(key)));
  }
});

/** 必填没填就标红并聚焦到第一个，返回有没有问题 */
function markParamIssues(): boolean {
  const issues = collectIssues();
  if (!issues.size) return false;
  paramIssues.value = issues;
  void nextTick(() =>
    pageEl.value
      ?.querySelector<HTMLElement>(
        ".param-value.invalid input, .param-value.invalid textarea, .param-value.invalid button",
      )
      ?.focus(),
  );
  return true;
}

async function onRun() {
  if (!draft.value) return;
  // 顶栏按钮运行中已经是「取消」，但编辑器里的 Ctrl+Enter、F5 还会触发：说一声，别让人以为没反应
  if (running.value) {
    info(t("scripts.runAlreadyRunning"));
    return;
  }
  if (hasDuplicateEnvKeys()) return;
  try {
    if (markParamIssues()) return;
    if (dirty.value) {
      await save();
    }
    const id = draft.value.id;
    persistParamValues(id);
    await run(id, { ...paramValues.value });
    // 运行期间返回列表打开了别的脚本：这是旧页面的续体，再回填的就是旧脚本的数据
    if (draft.value?.id !== id) return;
    // 运行会改变列表排序、新增一条历史；运行前可能保存过新的运行时绑定，顶栏徽标随之刷新
    await Promise.all([refreshList(), loadHistory(id), loadEffectiveEnv(id)]);
  } catch (err) {
    report(err);
  }
}

async function onCancel() {
  if (!draft.value) return;
  try {
    await cancel(draft.value.id);
  } catch (err) {
    report(err);
  }
}

/** 页面级快捷键：焦点落在参数表单、底栏，或者哪儿都不在（刚进页面）时也管用，所以挂在 window 上。
 *  编辑器里 Monaco 命中自己的键位（Ctrl+S、Ctrl+Enter）会阻止冒泡，到不了这里，不会触发两次。
 *  对话框、下拉这些弹层挂在 body 下，那里面的按键不归页面管；舞台停用期间（回桌面、去设置）也不管。 */
function onPageKeydown(event: KeyboardEvent) {
  if (event.defaultPrevented || !pageActive.value || !draft.value) return;
  const target = event.target;
  if (target instanceof Node && target !== document.body && !pageEl.value?.contains(target)) return;
  const ctrl = event.ctrlKey || event.metaKey;
  const plain = ctrl && !event.shiftKey && !event.altKey;
  if (plain && event.key.toLowerCase() === "s") {
    event.preventDefault();
    if (dirty.value && !saving.value) void onSave();
  } else if (event.key === "F5") {
    event.preventDefault();
    if (event.shiftKey) {
      if (running.value) void onCancel();
    } else {
      void onRun();
    }
  } else if (ctrl && event.key === "Enter") {
    event.preventDefault();
    void onRun();
  } else if (plain && event.key.toLowerCase() === "p") {
    event.preventDefault();
    headerEl.value?.openSwitcher();
  } else if (
    plain &&
    event.key.toLowerCase() === "f" &&
    event.target instanceof Node &&
    bottomPanel.value?.$el.contains(event.target)
  ) {
    // 焦点在底栏里才接管：交给当前页签的搜索框（编辑器里的 Ctrl+F 是 Monaco 自己的查找）
    event.preventDefault();
    bottomPanel.value.focusSearch();
  }
}

function onFillParams(params: Record<string, string>) {
  setParamValues(params);
  paramIssues.value = new Map();
}

async function onRerun(params: Record<string, string>) {
  onFillParams(params);
  await onRun();
}

/** 拖出编辑器子窗口：不强制保存（强制保存制造「主窗干净」假象，回补几字
 *  保存即覆盖子窗成果）；子窗加载已存版本，跨窗冲突由 script-changed 同步守卫。 */
async function onPopOutEditor() {
  if (!draft.value) return;
  try {
    const id = draft.value.id;
    await openChildWindow({
      kind: "editor",
      label: `editor-script-${id}`,
      title: draft.value.name,
      params: { scriptId: String(id) },
    });
  } catch (err) {
    report(err);
  }
}

/** 顶栏「终端」：在脚本的实际运行环境（cwd + 运行时）里开一个独立终端窗口。
 *  会话直接交给子窗口（关窗即销毁），不进本窗口的登记表——否则窗口关掉后这里会留一个死键。
 *  同一脚本同一运行时只开一个窗口，已开着就聚焦。 */
const terminalOpening = ref(false);

async function onOpenTerminal() {
  const d = draft.value;
  if (!d || terminalOpening.value) return;
  terminalOpening.value = true;
  try {
    const conf = await resolveScriptEnv(d.id, true);
    const label = scriptTerminalLabel(d.id, conf.runtimeId ?? null);
    const existing = await WebviewWindow.getByLabel(label);
    if (existing) {
      await existing.setFocus();
      return;
    }
    effectiveEnv.value = conf;
    const name = conf.runtimeName ?? t("scripts.runtimeMissing");
    const info = await terminalCreate({
      cwd: conf.cwd,
      runtimeId: conf.runtimeId,
      title: `script:${d.id}`,
    });
    const win = await openChildWindow({
      kind: "terminal",
      label,
      title: t("terminal.windowTitle", { name }),
      params: { sessionIds: info.id, titles: name },
    });
    // 窗口没开起来：会话没人接管，立即回收
    void win.once("tauri://error", () => {
      void terminalDispose(info.id).catch(() => {
        /* 会话可能已不在 */
      });
    });
  } catch (err) {
    report(err);
  } finally {
    terminalOpening.value = false;
  }
}

const remoteConfirmOpen = computed(() => pageActive.value && pendingRemote.value !== null);

/** 「未保存 · 已运行 Ns」——顶栏唯一持久状态位 */
const statusText = computed(() => {
  const parts: string[] = [];
  if (dirty.value) parts.push(t("scripts.dirty"));
  if (elapsedSecs.value != null) parts.push(t("scripts.runTimer", { secs: elapsedSecs.value }));
  return parts.join(" · ");
});

/** 左栏的配置 / 环境变量默认折叠，展开状态记在本机 */
const configOpen = usePersistedRef<boolean>("scripts.section.config", false);
const envOpen = usePersistedRef<boolean>("scripts.section.env", false);
const configSection = ref<InstanceType<typeof ScriptSection> | null>(null);

/** 脚本实际会用的运行时：绑了用绑的，没绑用语言默认；都没有就没有 */
const effectiveRuntime = computed(() => {
  const bound = draft.value?.runtimeId;
  const languageId = draft.value?.languageId;
  return bound != null
    ? runtimes.value.find((rt) => rt.id === bound)
    : runtimes.value.find((rt) => rt.languageId === languageId && rt.isDefault);
});

/** 它最近一次检测是坏的：跑起来只会拿到原始报错。运行模式在参数表单上面说，编辑模式在配置里说 */
const unusableRuntime = computed(() => {
  const rt = effectiveRuntime.value;
  return rt != null && rt.lastCheckOk === false ? rt : null;
});

/** 到工具配置页修运行时，带着 id 过去，那边滚到这一行 */
function goConfigureRuntime() {
  const rt = unusableRuntime.value;
  if (rt) void router.push({ path: "/tool-config/scripts", query: { runtime: String(rt.id) } });
}

/** 折叠时的配置摘要：绑定的运行时名，没绑就是「跟随语言默认」；不可用时带出来，
 *  不然提示藏在折叠的配置里，不看一眼根本不知道脚本为什么跑不起来 */
const configSummaryWarn = computed(() => unusableRuntime.value !== null);
const configSummary = computed(() => {
  const bound = draft.value?.runtimeId;
  const base =
    bound == null
      ? t("scripts.runtimeFollowDefault")
      : (runtimes.value.find((rt) => rt.id === bound)?.name ?? "");
  return configSummaryWarn.value ? `${base} · ${t("scripts.runtimeUnusableShort")}` : base;
});
const envRows = computed<EnvRow[]>(() =>
  Object.entries(draft.value?.env ?? {}).map(([key, value]) => ({ key, value: value ?? "" })),
);
const envSummary = computed(() =>
  envRows.value.length ? t("scripts.envCount", { count: envRows.value.length }) : "",
);

function onEnvRows(rows: EnvRow[]) {
  const env: { [key in string]?: string } = {};
  for (const row of rows) {
    env[row.key.trim()] = row.value;
  }
  patch({ env });
}

function onSchemaUpdate(schema: ScriptParamDef[]) {
  patch({ paramsSchema: schema });
  pruneParamValues(schema);
}

/** 参数 key 的即时校验，规则与后端保存校验同一口径 */
const paramKeyIssues = computed(() =>
  keyIssues(
    draft.value?.paramsSchema ?? [],
    languageOf(draft.value?.languageId ?? "")?.paramsModule === "python",
    t,
  ),
);

/** 语言的参数模块能给取值写法时，参数卡上才有「插入到正文」 */
const paramInsertable = computed(() => {
  const kind = languageOf(draft.value?.languageId ?? "")?.paramsModule;
  return kind != null && kind !== "none";
});

/** 参数卡「插入到正文」：按语言参数模块的写法插到编辑器光标处。批处理取值要带设置里的环境变量前缀 */
async function insertParamRef(def: ScriptParamDef) {
  const kind = languageOf(draft.value?.languageId ?? "")?.paramsModule ?? "none";
  let envPrefix = "PARAM_";
  if (kind === "batch") {
    try {
      envPrefix = (await getScriptsSettings()).envPrefix || "PARAM_";
    } catch (err) {
      report(err);
      return;
    }
  }
  const ref = paramRef(kind, def, envPrefix);
  if (ref) editorEl.value?.insertAtCursor(ref);
}

/** 顶栏齿轮：展开配置段并滚到可见处 */
function openConfig() {
  configOpen.value = true;
  void nextTick(() => configSection.value?.$el?.scrollIntoView({ block: "nearest" }));
}

/** 一页两模式：每个脚本记住上次用的模式，没记过进运行模式 */
const mode = ref<DetailMode>("run");
const modeConfirmOpen = ref(false);
/** 编辑模式里把日志 / 历史面板撑满右列看长输出；只记在本次会话，换脚本或重开页面回到拖出来的高度 */
const panelExpanded = ref(false);

watch(
  () => draft.value?.id,
  (id) => {
    modeConfirmOpen.value = false;
    mode.value = id == null ? "run" : loadMode(id);
    panelExpanded.value = false;
  },
  { immediate: true },
);

function applyMode(next: DetailMode) {
  if (!draft.value) return;
  mode.value = next;
  saveMode(draft.value.id, next);
}

function onModeChange(next: DetailMode) {
  if (next === mode.value || !draft.value) return;
  // 运行模式里看不到编辑器：带着未保存的改动切过去，先问清怎么处理
  if (next === "run" && dirty.value) {
    modeConfirmOpen.value = true;
    return;
  }
  applyMode(next);
}

async function saveAndSwitchMode() {
  modeConfirmOpen.value = false;
  if (await onSave()) applyMode("run");
}

function discardAndSwitchMode() {
  modeConfirmOpen.value = false;
  discard();
  applyMode("run");
}
</script>

<template>
  <div v-if="draft" ref="pageEl" class="editor-page">
    <ScriptEditorHeader
      ref="headerEl"
      :script-id="draft.id"
      :name="draft.name"
      :mode="mode"
      :dirty="dirty"
      :saving="saving"
      :running="running"
      :runtime-label="runtimeLabel"
      :status-text="statusText"
      @back="requestBack"
      @update:mode="onModeChange"
      @switch="switchScript"
      @popout="onPopOutEditor"
      @terminal="onOpenTerminal"
      @config="openConfig"
      @save="onSave"
      @run="onRun"
      @cancel="onCancel"
    />
    <div
      ref="mainEl"
      class="main"
      :class="{ 'run-mode': mode === 'run', 'panel-expanded': panelExpanded }"
    >
      <aside class="left glass" :style="{ width: `${leftWidth}px` }">
        <div class="left-scroll" data-scrollbar="thin">
          <!-- 运行模式没有配置分区：实际会用的运行时坏了，在这里直接说 -->
          <div v-if="mode !== 'edit' && unusableRuntime" class="runtime-warning">
            <p class="warning">
              {{
                t("scripts.runtimeUnusableHint", {
                  name: unusableRuntime.name,
                  detail: unusableRuntime.lastCheckDetail ?? "",
                })
              }}
            </p>
            <AppButton variant="ghost" @click="goConfigureRuntime">
              {{ t("scripts.runtimeUnusableGo") }}
            </AppButton>
          </div>
          <!-- 运行模式只填值：加参数、改定义去编辑模式 -->
          <ScriptParamList
            :schema="draft.paramsSchema"
            :values="paramValues"
            :issues="paramIssues"
            :editable="mode === 'edit'"
            :key-issues="paramKeyIssues"
            :insertable="paramInsertable"
            @update:schema="onSchemaUpdate"
            @change="setParamValue"
            @insert="insertParamRef"
          />
          <!-- 配置与环境变量是写脚本时才动的：运行模式只留参数表单 -->
          <template v-if="mode === 'edit'">
            <ScriptSection
              ref="configSection"
              v-model:open="configOpen"
              :title="t('scripts.configSection')"
              :summary="configSummary"
              :summary-warn="configSummaryWarn"
            >
              <ScriptConfigSection
                v-model:draft="leftDraft"
                :languages="languages"
                :runtimes="runtimes"
                :unusable-runtime="unusableRuntime"
              />
            </ScriptSection>
            <ScriptSection
              v-model:open="envOpen"
              :title="t('scripts.envSection')"
              :summary="envSummary"
            >
              <EnvRowsEditor
                :model-value="envRows"
                :add-label="t('scripts.addEnv')"
                :remove-label="t('scripts.remove')"
                :key-placeholder="t('scripts.envKey')"
                :value-placeholder="t('scripts.envValue')"
                @update:model-value="onEnvRows"
                @update:duplicates="(keys) => (envDuplicateKeys = keys)"
              />
            </ScriptSection>
          </template>
        </div>
      </aside>
      <div
        class="left-splitter"
        :class="{ dragging: leftDragging, atMax: leftAtMax }"
        role="separator"
        aria-orientation="vertical"
        tabindex="0"
        :aria-label="t('scripts.leftResize')"
        :aria-valuenow="leftWidth"
        :aria-valuemin="leftMin()"
        :aria-valuemax="leftMax()"
        @pointerdown="onLeftResizePointerDown"
        @keydown="onLeftResizeKeydown"
        @dblclick="resetLeft"
      />
      <section class="center">
        <ScriptEditor
          ref="editorEl"
          :model-value="draft.body"
          :language="editorLanguage"
          :script-id="draft.id"
          :params-schema="draft.paramsSchema"
          run-shortcut
          @update:model-value="draft.body = $event"
          @save="onSave"
          @run="onRun"
        />
      </section>
      <ScriptBottomPanel
        ref="bottomPanel"
        class="bottom"
        :script-id="draft.id"
        :running="running"
        :fill="mode === 'run' || panelExpanded"
        :expandable="mode === 'edit'"
        :expanded="panelExpanded"
        :file-name="draft.name"
        @update:expanded="panelExpanded = $event"
        @rerun="onRerun"
        @fill-params="onFillParams"
      />
    </div>

    <AppConfirm
      :open="modeConfirmOpen"
      :title="t('scripts.unsavedTitle')"
      :message="t('scripts.unsavedBeforeRunMode')"
      :confirm-label="t('scripts.save')"
      :cancel-label="t('common.cancel')"
      :neutral-label="t('scripts.discard')"
      @confirm="saveAndSwitchMode"
      @neutral="discardAndSwitchMode"
      @cancel="modeConfirmOpen = false"
    />

    <AppConfirm
      :open="leave.open.value"
      :title="t('scripts.unsavedTitle')"
      :message="t(leaveIsSwitch ? 'scripts.unsavedBeforeSwitch' : 'scripts.unsavedMessage')"
      :confirm-label="t('scripts.save')"
      :cancel-label="t('common.cancel')"
      :neutral-label="t('scripts.discard')"
      @confirm="leave.saveAndLeave"
      @neutral="leave.discardAndLeave"
      @cancel="leave.close"
    />

    <AppConfirm
      :open="remoteConfirmOpen"
      :title="t('scripts.remoteUpdated')"
      :message="t('scripts.remoteUpdatedMessage')"
      :confirm-label="t('scripts.useRemote')"
      :cancel-label="t('common.cancel')"
      :neutral-label="t('scripts.keepLocal')"
      initial-focus="neutral"
      @confirm="useRemote"
      @neutral="keepLocal"
      @cancel="dismissRemote"
    />
  </div>
  <div v-else class="editor-page state" data-scrollbar="thin">{{ t("scripts.loading") }}</div>
</template>

<style scoped>
.editor-page {
  display: flex;
  flex-direction: column;
  height: 100%;
  min-height: 0;
}

/* 两行两列：左栏纵贯，右列上是编辑区、下是底栏 */
.main {
  flex: 1;
  min-height: 0;
  min-width: 0;
  display: grid;
  grid-template-columns: auto 6px minmax(0, 1fr);
  grid-template-rows: minmax(0, 1fr) auto;
  /* 底栏拖高钳制的兜底：编辑区内容溢出时裁剪而非压盖底栏 */
  overflow: hidden;
}

.left {
  grid-column: 1;
  grid-row: 1 / 3;
  min-height: 0;
  min-width: 0;
}

.left::after {
  display: none;
}

/* 竖向分隔条：承担原 .left border-right，避免双线 */
.left-splitter {
  grid-column: 2;
  grid-row: 1 / 3;
  cursor: col-resize;
  touch-action: none;
  user-select: none;
  outline: none;
  background: color-mix(in srgb, var(--border) 70%, transparent);
  transition: background-color var(--motion-fast);
}

.left-splitter:hover,
.left-splitter:focus-visible,
.left-splitter.dragging {
  background: color-mix(in srgb, var(--accent) 55%, transparent);
}

.left-splitter.atMax {
  background: color-mix(in srgb, var(--accent) 70%, transparent);
}

.left-scroll {
  height: 100%;
  overflow: auto;
  padding: var(--space-3);
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
}

/* 文字占满、按钮靠右 */
.runtime-warning {
  display: flex;
  align-items: baseline;
  gap: var(--space-2);
}

.runtime-warning .warning {
  flex: 1;
  min-width: 0;
  margin: 0;
  font-size: var(--text-sm);
  color: var(--warning);
}

.center {
  grid-column: 3;
  grid-row: 1;
  min-width: 0;
  min-height: 0;
}

.bottom {
  grid-column: 3;
  grid-row: 2;
}

/* 运行模式、或编辑模式里把面板撑满：编辑区让位，底栏占满右列 */
.main.run-mode .center,
.main.panel-expanded .center {
  display: none;
}

.main.run-mode .bottom,
.main.panel-expanded .bottom {
  grid-row: 1 / 3;
}

.state {
  align-items: center;
  justify-content: center;
  color: var(--text-muted);
  font-size: var(--text-sm);
}
</style>
