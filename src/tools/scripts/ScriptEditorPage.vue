<script setup lang="ts">
/** 脚本编辑页：顶栏 + 左栏（参数 / 配置 / 环境变量）+ 编辑区 + 底栏（日志 / 历史）。
 *  运行视图下底栏占满编辑区，左栏参数留着——改参数重跑不用来回切。 */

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
import { resolveScriptEnv } from "@/api/scripts";
import type { ScriptDto, ScriptParamDef, ScriptRunEnv } from "@/api/types";
import { useMessageStore } from "@/composables/messageStore";
import { usePersistedRef } from "@/composables/usePersistedRef";
import { useUnsavedLeaveGuard } from "@/composables/useUnsavedLeaveGuard";
import { openChildWindow } from "@/platform/childWindow";
import ScriptBottomPanel from "@/tools/scripts/ScriptBottomPanel.vue";
import ScriptConfigSection from "@/tools/scripts/ScriptConfigSection.vue";
import ScriptEditor from "@/tools/scripts/ScriptEditor.vue";
import ScriptEditorHeader from "@/tools/scripts/ScriptEditorHeader.vue";
import ScriptParamList from "@/tools/scripts/ScriptParamList.vue";
import ScriptSection from "@/tools/scripts/ScriptSection.vue";
import { useScriptDocStore } from "@/tools/scripts/scriptDocStore";
import { useScriptRunStore } from "@/tools/scripts/scriptRunStore";
import { useScriptsStore } from "@/tools/scripts/scriptsStore";
import { scriptTerminalLabel } from "@/tools/scripts/terminalLabel";
import { usePanelResize } from "@/tools/scripts/usePanelResize";

const { t } = useI18n();
const { success, error, report } = useMessageStore();
const router = useRouter();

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
const { paramValues, venvs, venvsLoaded } = storeToRefs(useScriptsStore());
const {
  setParamValue,
  setParamValues,
  persistParamValues,
  pruneParamValues,
  refreshList,
  refreshVenvs,
  openEditor,
} = useScriptsStore();
const { running, elapsedSecs } = storeToRefs(useScriptRunStore());
const { run, cancel, loadHistory } = useScriptRunStore();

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

/** 进入编辑页：核对路由上的脚本（与已加载的不一致就自己加载），再同步运行环境相关数据。 */
function routeScriptId(): number | null {
  const id = Number(useRoute().params.scriptId);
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

const venvLabel = computed(() =>
  effectiveEnv.value === undefined ? undefined : (effectiveEnv.value?.venvName ?? ""),
);

async function enter() {
  const id = routeScriptId();
  if (id != null && doc.draft?.id !== id) {
    try {
      await openEditor(id);
    } catch (err) {
      report(err);
      return;
    }
  }
  const loadedId = doc.draft?.id;
  if (loadedId == null) return;
  await Promise.all([refreshVenvs(), loadEffectiveEnv(loadedId), loadHistory(loadedId)]).catch(
    report,
  );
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
    // 保存可能改了 venv 绑定 / workspace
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
  window.addEventListener("keydown", onGlobalKeydown);
  void enter();
});

onBeforeUnmount(() => {
  window.removeEventListener("keydown", onGlobalKeydown);
});

/** 必填未填的参数 key：点运行时就地标红并聚焦，不发请求 */
const missingRequired = ref<Set<string>>(new Set());
const pageEl = ref<HTMLElement | null>(null);

/** 与后端同一口径：值为空但有默认值不算缺（运行时会用默认值） */
function missingKeys(): Set<string> {
  const schema = draft.value?.paramsSchema ?? [];
  return new Set(
    schema
      .filter(
        (def) =>
          def.required &&
          def.type !== "boolean" &&
          !(paramValues.value[def.key] ?? "").trim() &&
          !(def.default ?? "").trim(),
      )
      .map((def) => def.key),
  );
}

watch(paramValues, () => {
  // 只消不增：改值的过程中不给别的字段追加标红
  if (missingRequired.value.size) {
    const still = missingKeys();
    missingRequired.value = new Set([...missingRequired.value].filter((k) => still.has(k)));
  }
});

async function onRun() {
  if (!draft.value || running.value) return;
  if (hasDuplicateEnvKeys()) return;
  try {
    const missing = missingKeys();
    if (missing.size) {
      missingRequired.value = missing;
      await nextTick();
      pageEl.value
        ?.querySelector<HTMLElement>(".param-value.invalid input, .param-value.invalid button")
        ?.focus();
      return;
    }
    if (dirty.value) {
      await save();
    }
    const id = draft.value.id;
    persistParamValues(id);
    await run(id, { ...paramValues.value });
    // 运行期间返回列表打开了别的脚本：这是旧页面的续体，再回填的就是旧脚本的数据
    if (draft.value?.id !== id) return;
    // 运行会改变列表排序、新增一条历史；运行前可能保存过新的 venv 绑定，顶栏徽标随之刷新
    await Promise.all([refreshList(), loadHistory(id), loadEffectiveEnv(id)]);
  } catch (err) {
    report(err);
  }
}

async function onCancel() {
  try {
    await cancel();
  } catch (err) {
    report(err);
  }
}

function onFillParams(params: Record<string, string>) {
  setParamValues(params);
  missingRequired.value = new Set();
}

async function onRerun(params: Record<string, string>) {
  onFillParams(params);
  await onRun();
}

/** 配置里新建 venv：建好即写进草稿的绑定（未保存），保存或下次运行时落库 */
function onVenvCreated(name: string) {
  patch({ venvName: name });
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

/** 顶栏「终端」：在脚本的实际运行环境（cwd + venv）里开一个独立终端窗口。
 *  会话直接交给子窗口（关窗即销毁），不进本窗口的登记表——否则窗口关掉后这里会留一个死键。
 *  同一脚本同一环境只开一个窗口，已开着就聚焦。 */
const terminalOpening = ref(false);

async function onOpenTerminal() {
  const d = draft.value;
  if (!d || terminalOpening.value) return;
  terminalOpening.value = true;
  try {
    const conf = await resolveScriptEnv(d.id, true);
    const label = scriptTerminalLabel(d.id, conf.venvName ?? null);
    const existing = await WebviewWindow.getByLabel(label);
    if (existing) {
      await existing.setFocus();
      return;
    }
    effectiveEnv.value = conf;
    const name = conf.venvName ?? t("scripts.venvGlobal");
    const info = await terminalCreate({
      cwd: conf.cwd,
      venv: conf.venvName ?? undefined,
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

const configSummary = computed(() => draft.value?.venvName || t("scripts.venvFollowGlobal"));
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

/** 顶栏齿轮：展开配置段并滚到可见处 */
function openConfig() {
  configOpen.value = true;
  void nextTick(() => configSection.value?.$el?.scrollIntoView({ block: "nearest" }));
}

/** 运行视图：输出占满编辑区。Esc 还原（弹层自己消费掉的 Esc 不算） */
const runView = ref(false);

function onGlobalKeydown(event: KeyboardEvent) {
  if (event.key === "Escape" && runView.value && pageActive.value && !event.defaultPrevented) {
    runView.value = false;
  }
}
</script>

<template>
  <div v-if="draft" ref="pageEl" class="editor-page">
    <ScriptEditorHeader
      :name="draft.name"
      :dirty="dirty"
      :saving="saving"
      :running="running"
      :venv-label="venvLabel"
      :status-text="statusText"
      @back="requestBack"
      @popout="onPopOutEditor"
      @terminal="onOpenTerminal"
      @config="openConfig"
      @save="onSave"
      @run="onRun"
      @cancel="onCancel"
    />
    <div ref="mainEl" class="main" :class="{ 'run-view': runView }">
      <aside class="left glass" :style="{ width: `${leftWidth}px` }">
        <div class="left-scroll" data-scrollbar="thin">
          <ScriptParamList
            :schema="draft.paramsSchema"
            :values="paramValues"
            :invalid-keys="missingRequired"
            @update:schema="onSchemaUpdate"
            @change="setParamValue"
          />
          <ScriptSection
            ref="configSection"
            v-model:open="configOpen"
            :title="t('scripts.configSection')"
            :summary="configSummary"
          >
            <ScriptConfigSection
              v-model:draft="leftDraft"
              :venvs="venvs"
              :venvs-loaded="venvsLoaded"
              @created="onVenvCreated"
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
      />
      <section class="center">
        <ScriptEditor
          :model-value="draft.body"
          :params-schema="draft.paramsSchema"
          run-shortcut
          @update:model-value="draft.body = $event"
          @save="onSave"
          @run="onRun"
        />
      </section>
      <ScriptBottomPanel
        v-model:fill="runView"
        class="bottom"
        :script-id="draft.id"
        :running="running"
        @rerun="onRerun"
        @fill-params="onFillParams"
      />
    </div>

    <AppConfirm
      :open="leave.open.value"
      :title="t('scripts.unsavedTitle')"
      :message="t('scripts.unsavedMessage')"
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

/* 运行视图：编辑区让位，底栏占满右列 */
.main.run-view .center {
  display: none;
}

.main.run-view .bottom {
  grid-row: 1 / 3;
}

.state {
  align-items: center;
  justify-content: center;
  color: var(--text-muted);
  font-size: var(--text-sm);
}
</style>
