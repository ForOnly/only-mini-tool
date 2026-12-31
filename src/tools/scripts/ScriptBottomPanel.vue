<script setup lang="ts">
/** 编辑页底栏：拖高手柄 + 标签头（日志 | 历史）+ 内容区。
 *  fill（运行模式，或编辑模式里展开）时占满编辑区：不设高度、不画手柄。 */

import { computed, ref, watch } from "vue";
import { useI18n } from "vue-i18n";

import type { ScriptRunRecord } from "@/api/types";
import { getScriptRunOutput } from "@/api/scripts";
import AppButton from "@/components/common/AppButton.vue";
import AppIcon from "@/components/common/AppIcon.vue";
import AppTabs from "@/components/common/AppTabs.vue";
import { useMessageStore } from "@/composables/messageStore";
import { usePersistedRef } from "@/composables/usePersistedRef";
import ScriptLogPanel from "@/tools/scripts/ScriptLogPanel.vue";
import ScriptRunHistoryPane from "@/tools/scripts/ScriptRunHistoryPane.vue";
import { runDetailText, runStatusLabel } from "@/tools/scripts/runFormat";
import { type RunSnapshot, useScriptRunStore } from "@/tools/scripts/scriptRunStore";
import { usePanelResize } from "@/tools/scripts/usePanelResize";

const props = withDefaults(
  defineProps<{
    scriptId: number;
    running: boolean;
    /** 占满编辑区（运行模式，或编辑模式里展开） */
    fill?: boolean;
    /** 编辑模式：显示展开 / 还原按钮，撑满右列看长输出 */
    expandable?: boolean;
    /** 编辑模式下的展开态；展开时 fill 也为真 */
    expanded?: boolean;
    /** 另存输出时的默认文件名 */
    fileName?: string;
  }>(),
  {
    fill: false,
    expandable: false,
    expanded: false,
    fileName: undefined,
  },
);

const emit = defineEmits<{
  rerun: [params: Record<string, string>];
  fillParams: [params: Record<string, string>];
  "update:expanded": [value: boolean];
}>();

const { t } = useI18n();
const { report } = useMessageStore();

const STORAGE_KEY = "scripts.logPanelHeight";
const MIN_HEIGHT = 112;
const MAX_HEIGHT = 420;
/** 编辑区（Monaco）的最小保护高度——拖拽/窗口收缩均不可侵占 */
const MIN_EDITOR_AREA = 200;
const TITLEBAR_FALLBACK = 72;

const rootEl = ref<HTMLElement | null>(null);
const activeTab = usePersistedRef<string>("scripts.bottomPanel.tab", "log");
if (activeTab.value !== "log" && activeTab.value !== "history") {
  activeTab.value = "log";
}

const panelTabs = computed(() => [
  { value: "log", label: t("scripts.logTitle") },
  { value: "history", label: t("scripts.historyTitle") },
]);

const run = useScriptRunStore();

/** 日志头的状态行：运行中显示「运行中」，结束后是状态、退出码、耗时 */
const lastResult = computed(() => run.stateOf(props.scriptId).result);
const statusText = computed(() => {
  if (props.running) return t("scripts.runRunning");
  const result = lastResult.value;
  if (!result) return "";
  return [
    runStatusLabel(result.status),
    runDetailText(result.status, result.exitCode, result.durationMs),
  ].join(" · ");
});
const statusKind = computed(() => (props.running ? "running" : (lastResult.value?.status ?? "")));

/** 从历史里打开的那次输出：显示在日志页签里，新一轮运行开始时自动关掉 */
const snapshot = ref<RunSnapshot | null>(null);

async function showSnapshot(record: ScriptRunRecord) {
  if (!record.runId) return;
  try {
    const output = await getScriptRunOutput(record.runId);
    snapshot.value = { record, output };
    activeTab.value = "log";
  } catch (err) {
    report(err);
  }
}

/** 活动面板点进来：按 run id 找到那条记录并打开它的输出；记录已经删了就只看最新的 */
function showRunOutput(runId: string) {
  const record = run.history.find((row) => row.runId === runId);
  if (record) void showSnapshot(record);
}

const logPanel = ref<InstanceType<typeof ScriptLogPanel> | null>(null);
const historyPane = ref<InstanceType<typeof ScriptRunHistoryPane> | null>(null);

/** 页面级 Ctrl+F：焦点落在底栏里时，交给当前页签的搜索框 */
function focusSearch() {
  if (activeTab.value === "log") logPanel.value?.focusSearch();
  else historyPane.value?.focusSearch();
}

defineExpose({ showRunOutput, focusSearch });

watch(
  () => props.running,
  (isRunning) => {
    if (isRunning) snapshot.value = null;
  },
);

function parentHeight(): number {
  const parent = rootEl.value?.parentElement;
  if (parent && parent.clientHeight > 0) return parent.clientHeight;
  return Math.max(0, window.innerHeight - TITLEBAR_FALLBACK);
}

function getMax() {
  return Math.max(MIN_HEIGHT, Math.min(MAX_HEIGHT, parentHeight() - MIN_EDITOR_AREA));
}

const {
  value: height,
  dragging,
  atMax,
  onPointerDown,
  onKeydown,
  reset,
} = usePanelResize({
  storageKey: STORAGE_KEY,
  axis: "y",
  getMin: () => MIN_HEIGHT,
  getMax,
  defaultValue: () => 160,
});
</script>

<template>
  <aside
    ref="rootEl"
    class="bottom-panel glass"
    :class="{ fill }"
    :style="fill ? undefined : { height: `${height}px` }"
  >
    <div
      v-if="!fill"
      class="handle"
      :class="{ dragging, atMax }"
      role="separator"
      aria-orientation="horizontal"
      tabindex="0"
      :aria-label="t('scripts.logResize')"
      :aria-valuenow="height"
      :aria-valuemin="MIN_HEIGHT"
      :aria-valuemax="getMax()"
      @pointerdown="onPointerDown"
      @keydown="onKeydown"
      @dblclick="reset"
    />
    <header class="head">
      <AppTabs
        v-model="activeTab"
        class="tabs"
        :items="panelTabs"
        :label="t('scripts.panelTabs')"
      />
      <span v-if="statusText" class="status" :class="statusKind">{{ statusText }}</span>
      <div class="tools">
        <AppButton
          v-if="activeTab === 'log' && !snapshot"
          variant="ghost"
          :disabled="running || !lastResult"
          @click="run.clearLog(scriptId)"
        >
          {{ t("scripts.logClear") }}
        </AppButton>
        <AppButton
          v-if="expandable"
          variant="ghost"
          icon
          :label="expanded ? t('scripts.panelRestore') : t('scripts.panelExpand')"
          @click="emit('update:expanded', !expanded)"
        >
          <AppIcon :name="expanded ? 'restore' : 'maximize'" :size="14" />
        </AppButton>
      </div>
    </header>
    <div class="content">
      <ScriptLogPanel
        v-show="activeTab === 'log'"
        ref="logPanel"
        :script-id="scriptId"
        :running="running"
        :file-name="fileName"
        :snapshot="snapshot"
        @close-snapshot="snapshot = null"
      />
      <ScriptRunHistoryPane
        v-show="activeTab === 'history'"
        ref="historyPane"
        :script-id="scriptId"
        :script-name="fileName"
        :running="running"
        @rerun="(params) => emit('rerun', params)"
        @fill="(params) => emit('fillParams', params)"
        @show-output="showSnapshot"
      />
    </div>
  </aside>
</template>

<style scoped>
.bottom-panel {
  display: flex;
  flex-direction: column;
  flex-shrink: 0;
  min-height: 112px;
  min-width: 0;
  border-top: 1px solid var(--glass-control-border);
}

/* 玻璃自带的左上高光描边在整宽面板上与顶栏分隔线打架 */
.bottom-panel::after {
  display: none;
}

.bottom-panel.fill {
  border-top: 0;
}

.handle {
  height: 6px;
  flex-shrink: 0;
  cursor: ns-resize;
  touch-action: none;
  user-select: none;
  outline: none;
  background: color-mix(in srgb, var(--border) 70%, transparent);
  transition: background-color var(--motion-fast);
}

.handle:hover,
.handle:focus-visible,
.handle.dragging {
  background: color-mix(in srgb, var(--accent) 55%, transparent);
}

/* 已到可拖上限——与 hover 区分，提示「到顶」而非失灵 */
.handle.atMax {
  background: color-mix(in srgb, var(--accent) 70%, transparent);
}

.head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-2);
  padding: 0 var(--space-2) 0 var(--space-3);
  border-bottom: 1px solid var(--glass-control-border);
  min-height: 38px;
  flex-shrink: 0;
}

.tabs {
  display: flex;
  align-items: center;
  gap: var(--space-1);
  flex-shrink: 0;
}

/* 定宽数字防计时位数增长回流 */
.status {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  text-align: right;
  font-size: var(--text-sm);
  color: var(--text-muted);
  font-variant-numeric: tabular-nums;
}

.status.completed {
  color: var(--success);
}

.status.failed {
  color: var(--danger);
}

.status.timedOut {
  color: var(--warning);
}

.tools {
  display: flex;
  align-items: center;
  gap: var(--space-1);
  flex-shrink: 0;
}

.tools :deep(.btn:not(.icon)) {
  min-height: 28px;
  padding: var(--space-1) var(--space-2);
  font-size: var(--text-sm);
}

.content {
  flex: 1;
  min-height: 0;
  display: flex;
}

.content > * {
  flex: 1;
  min-width: 0;
}
</style>
