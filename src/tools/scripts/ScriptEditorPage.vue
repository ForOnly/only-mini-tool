<script setup lang="ts">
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
import { onBeforeRouteLeave, useRouter } from "vue-router";

import AppConfirm from "@/components/common/AppConfirm.vue";
import ScriptBottomPanel from "@/tools/scripts/ScriptBottomPanel.vue";
import ScriptEditor from "@/tools/scripts/ScriptEditor.vue";
import ScriptMetaPanel from "@/tools/scripts/ScriptMetaPanel.vue";
import ScriptParamForm from "@/tools/scripts/ScriptParamForm.vue";
import ScriptRunBar from "@/tools/scripts/ScriptRunBar.vue";
import { listScriptVenvs } from "@/api/scripts";
import type { ScriptVenvSummary } from "@/api/types";
import { useMessageStore } from "@/composables/messageStore";
import { openChildWindow } from "@/platform/childWindow";
import { usePanelResize } from "@/tools/scripts/usePanelResize";
import { useScriptDocStore } from "@/tools/scripts/scriptDocStore";
import { useScriptRunStore } from "@/tools/scripts/scriptRunStore";
import { useScriptsStore } from "@/tools/scripts/scriptsStore";
import { formatAppError } from "@/utils/error";

const { t } = useI18n();
const { success, error } = useMessageStore();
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

/** 可绑定 venv 列表（命名 venv，供脚本级下拉） */
const venvs = ref<ScriptVenvSummary[]>([]);

async function loadVenvs() {
  try {
    venvs.value = (await listScriptVenvs()).filter((v) => !v.workspace);
  } catch (err) {
    error(formatAppError(err, (key) => t(key)));
  }
}

onMounted(() => {
  void loadVenvs();
});
const { current, draft, dirty, saving, pendingRemote } = storeToRefs(useScriptDocStore());
const { save, discard, useRemote, keepLocal, dismissRemote, watchRemote } = useScriptDocStore();
const { paramValues } = storeToRefs(useScriptsStore());
const { setParamValue, persistParamValues, refreshList } = useScriptsStore();
const { running, startedAt, lastResult } = storeToRefs(useScriptRunStore());
const { run, cancel } = useScriptRunStore();

const leaveOpen = ref(false);
const leaveTarget = ref<string | null>(null);

const leftDraft = computed({
  get: () => draft.value!,
  set: (value) => {
    draft.value = value;
  },
});

function report(err: unknown) {
  error(formatAppError(err, (key) => t(key)));
}

async function onSave(): Promise<boolean> {
  try {
    const updated = await save();
    persistParamValues(updated.id);
    await refreshList();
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
onBeforeRouteLeave((to) => {
  if (!dirty.value || to.meta.tool !== "scripts") {
    return true;
  }
  leaveTarget.value = to.fullPath;
  leaveOpen.value = true;
  return false;
});

async function confirmLeaveSave() {
  const target = leaveTarget.value;
  leaveOpen.value = false;
  leaveTarget.value = null;
  const ok = await onSave();
  if (ok && target) await router.push(target);
}

function confirmLeaveDiscard() {
  const target = leaveTarget.value;
  leaveOpen.value = false;
  leaveTarget.value = null;
  discard();
  if (target) void router.push(target);
}

/** 舞台停用期间（回桌面、去设置）到达的远端改动先挂起，回到编辑页再弹确认，
 *  避免弹窗盖在别的视图上。 */
const pageActive = ref(true);

// 弹窗 Teleport 到 body：舞台停用时关闭未保存确认，避免残留在别的视图上方
onDeactivated(() => {
  pageActive.value = false;
  leaveOpen.value = false;
  leaveTarget.value = null;
});
onActivated(() => {
  pageActive.value = true;
});

async function onRun() {
  if (!draft.value) return;
  try {
    if (dirty.value) {
      await save();
    }
    const id = draft.value.id;
    persistParamValues(id);
    await run(id, { ...paramValues.value });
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

const remoteConfirmOpen = computed(() => pageActive.value && pendingRemote.value !== null);
let stopWatchRemote: (() => void) | undefined;

onMounted(() => {
  // 脚本运行中不同步：编辑区内容应与正在运行的版本一致
  stopWatchRemote = watchRemote(() => !running.value);
});

onBeforeUnmount(() => stopWatchRemote?.());

/** 状态文字（未保存 · 计时器）——LogPanel 头部唯一持久状态位 */
const now = ref(Date.now());
let statusTimer: number | undefined;
watch(
  running,
  (isRunning) => {
    if (isRunning && statusTimer == undefined) {
      statusTimer = window.setInterval(() => {
        now.value = Date.now();
      }, 1000);
    } else if (!isRunning && statusTimer != undefined) {
      window.clearInterval(statusTimer);
      statusTimer = undefined;
    }
  },
  { immediate: true },
);
onBeforeUnmount(() => {
  if (statusTimer != undefined) window.clearInterval(statusTimer);
});

const elapsed = computed(() => {
  if (!running.value || startedAt.value == null) return null;
  return Math.max(0, Math.floor((now.value - startedAt.value) / 1000));
});

const statusText = computed(() => {
  const parts: string[] = [];
  if (dirty.value) parts.push(t("scripts.dirty"));
  if (elapsed.value != null) parts.push(t("scripts.runTimer", { secs: elapsed.value }));
  return parts.join(" · ");
});
</script>

<template>
  <div v-if="draft" class="editor-page">
    <div ref="mainEl" class="main">
      <aside class="left" :style="{ width: `${leftWidth}px` }">
        <ScriptRunBar
          :dirty="dirty"
          :running="running"
          :saving="saving"
          @back="requestBack"
          @save="onSave"
          @run="onRun"
          @cancel="onCancel"
          @popout="onPopOutEditor"
        />
        <div class="left-scroll" data-scrollbar="thin">
          <ScriptMetaPanel v-model:draft="leftDraft" :venvs="venvs" />
          <ScriptParamForm
            :schema="draft.paramsSchema"
            :values="paramValues"
            @change="setParamValue"
          />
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
          @update:model-value="draft.body = $event"
          @save="onSave"
        />
      </section>
    </div>
    <ScriptBottomPanel
      :result="lastResult"
      :running="running"
      :status-text="statusText"
      :status-dirty="dirty"
      :script-id="draft.id"
      :venv-binding="current?.venvName ?? ''"
    />

    <AppConfirm
      :open="leaveOpen"
      :title="t('scripts.unsavedTitle')"
      :message="t('scripts.unsavedMessage')"
      :confirm-label="t('scripts.save')"
      :cancel-label="t('common.cancel')"
      :neutral-label="t('scripts.discard')"
      @confirm="confirmLeaveSave"
      @neutral="confirmLeaveDiscard"
      @cancel="
        leaveOpen = false;
        leaveTarget = null;
      "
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
</template>

<style scoped>
.editor-page {
  display: flex;
  flex-direction: column;
  height: 100%;
  min-height: 0;
}

.main {
  flex: 1;
  min-height: 0;
  display: flex;
  /* LogPanel 拖高钳制的兜底：编辑区内容溢出时裁剪而非压盖日志面板 */
  overflow: hidden;
}

.left {
  flex-shrink: 0;
  display: flex;
  flex-direction: column;
  min-height: 0;
  min-width: 0;
  background: var(--surface);
}

/* 竖向分隔条：承担原 .left border-right，避免双线 */
.left-splitter {
  flex-shrink: 0;
  width: 6px;
  margin: 0;
  padding: 0;
  border: 0;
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
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: var(--space-3);
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
}

.left :deep(.run-bar) {
  padding: var(--space-2) var(--space-3);
  border-top: 0;
  border-bottom: 1px solid var(--border);
}

.center {
  flex: 1;
  min-width: 0;
  min-height: 0;
}
</style>
