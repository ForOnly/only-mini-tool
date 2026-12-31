<script setup lang="ts">
/** 运行历史：每次运行一条（时间、状态、退出码、耗时、生效运行时），展开看命令与参数。
 *  保存过输出的可以回看那次的输出。重跑 / 填入参数要经页面（涉及保存与运行）；
 *  搜索、筛选、删除、清空、复制、导出在本组件内完成，删除与清空都要确认。 */

import { computed, nextTick, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { save } from "@tauri-apps/plugin-dialog";

import AppButton from "@/components/common/AppButton.vue";
import AppConfirm from "@/components/common/AppConfirm.vue";
import AppIcon from "@/components/common/AppIcon.vue";
import AppInput from "@/components/common/AppInput.vue";
import AppSegmented from "@/components/common/AppSegmented.vue";
import type { ScriptRunRecord } from "@/api/types";
import { copyTextToClipboard } from "@/api/clipboard";
import { writeTextFile } from "@/api/files";
import { useMessageStore } from "@/composables/messageStore";
import { scriptFileStem } from "@/tools/scripts/fileNames";
import { historyExportPayload, paramsOf } from "@/tools/scripts/runHistory";
import { formatRunTime, runDetailText, runStatusLabel } from "@/tools/scripts/runFormat";
import { useScriptRunStore } from "@/tools/scripts/scriptRunStore";
import { keyHint } from "@/utils/keyHint";
import { vTip } from "@/components/common/tooltip";

const props = withDefaults(
  defineProps<{
    scriptId: number;
    running: boolean;
    /** 导出历史时的默认文件名用 */
    scriptName?: string;
  }>(),
  { scriptName: undefined },
);

const emit = defineEmits<{
  rerun: [params: Record<string, string>];
  fill: [params: Record<string, string>];
  showOutput: [record: ScriptRunRecord];
}>();

const { t } = useI18n();
const { success, report } = useMessageStore();
const run = useScriptRunStore();

const records = computed(() => (run.historyScriptId === props.scriptId ? run.history : []));
/** 换脚本到列表到的这一小段；加载失败也置位，不会一直转圈 */
const loading = computed(() => !run.historyLoaded && run.historyScriptId === props.scriptId);

type StatusFilter = "all" | "completed" | "failed";
/** 失败 = 没正常跑完：失败和超时；取消是人自己按的，不算 */
const statusFilter = ref<StatusFilter>("all");
const filterOptions = computed<{ value: StatusFilter; label: string }[]>(() => [
  { value: "all", label: t("scripts.historyFilterAll") },
  { value: "completed", label: t("scripts.historyFilterCompleted") },
  { value: "failed", label: t("scripts.historyFilterFailed") },
]);
const query = ref("");

const filtered = computed(() => {
  const q = query.value.trim().toLowerCase();
  return records.value.filter((record) => {
    if (statusFilter.value === "completed" && record.status !== "completed") return false;
    if (
      statusFilter.value === "failed" &&
      record.status !== "failed" &&
      record.status !== "timedOut"
    ) {
      return false;
    }
    return (
      !q || record.command.toLowerCase().includes(q) || paramText(record).toLowerCase().includes(q)
    );
  });
});

const expanded = ref<Set<number>>(new Set());
const confirmOpen = ref(false);
/** 等着确认删除的那一条 */
const pendingDelete = ref<ScriptRunRecord | null>(null);
const clearing = ref(false);

// 面板常驻（v-show）：换个脚本就把搜索、筛选和展开态清掉，不然旧筛选直接套到新脚本的历史上
watch(
  () => props.scriptId,
  () => {
    query.value = "";
    statusFilter.value = "all";
    expanded.value = new Set();
  },
);

function toggle(id: number) {
  const next = new Set(expanded.value);
  if (next.has(id)) {
    next.delete(id);
  } else {
    next.add(id);
  }
  expanded.value = next;
}

function paramText(record: ScriptRunRecord): string {
  return Object.entries(paramsOf(record))
    .map(([key, value]) => `${key}=${value}`)
    .join(", ");
}

async function copyCommand(record: ScriptRunRecord) {
  try {
    await copyTextToClipboard(record.command);
    success(t("scripts.commandCopied"));
  } catch (err) {
    report(err);
  }
}

const exporting = ref(false);

/** 导出这个脚本的全部运行记录，不看当前的搜索 / 筛选 */
async function exportAll() {
  const payload = historyExportPayload(props.scriptId, props.scriptName ?? "", records.value);
  exporting.value = true;
  try {
    const path = await save({
      defaultPath: `${scriptFileStem(props.scriptName ?? "script")}-history.json`,
      filters: [{ name: t("scripts.historyExportFilter"), extensions: ["json"] }],
    });
    if (typeof path !== "string") return;
    await writeTextFile(path, JSON.stringify(payload, null, 2));
    success(t("scripts.historyExported", { path }));
  } catch (err) {
    report(err);
  } finally {
    exporting.value = false;
  }
}

async function confirmRemove() {
  const record = pendingDelete.value;
  pendingDelete.value = null;
  if (!record) return;
  try {
    await run.removeHistory(record.id);
  } catch (err) {
    report(err);
  }
}

async function clearAll() {
  confirmOpen.value = false;
  clearing.value = true;
  try {
    await run.clearHistory();
  } catch (err) {
    report(err);
  } finally {
    clearing.value = false;
  }
}

const searchEl = ref<{ $el?: HTMLInputElement } | null>(null);

/** 页面级 Ctrl+F：把焦点交给搜索框 */
async function focusSearch() {
  await nextTick();
  searchEl.value?.$el?.focus();
}

function clearSearch() {
  query.value = "";
  searchEl.value?.$el?.focus();
}

defineExpose({ focusSearch });
</script>

<template>
  <div class="history">
    <div v-if="records.length" class="toolbar">
      <div class="search-wrap">
        <AppInput
          ref="searchEl"
          v-model="query"
          class="search"
          type="text"
          :placeholder="t('scripts.historySearch')"
          :aria-label="keyHint(t('scripts.historySearch'), 'Ctrl+F')"
          autocomplete="off"
          @keydown.esc.prevent="clearSearch"
        />
        <Transition name="fade">
          <button
            v-if="query"
            type="button"
            class="clear"
            :aria-label="t('scripts.clearSearch')"
            v-tip="t('scripts.clearSearch')"
            @click="clearSearch"
          >
            <AppIcon name="close" :size="14" />
          </button>
        </Transition>
      </div>
      <AppSegmented
        v-model="statusFilter"
        :options="filterOptions"
        :label="t('scripts.historyFilter')"
      />
    </div>
    <div class="scroll" data-scrollbar="thin">
      <p v-if="loading" class="empty">{{ t("scripts.historyLoading") }}</p>
      <p v-else-if="!records.length" class="empty">{{ t("scripts.historyEmpty") }}</p>
      <p v-else-if="!filtered.length" class="empty">{{ t("scripts.historyNoMatch") }}</p>
      <ul v-else class="list">
        <li
          v-for="record in filtered"
          :key="record.id"
          class="item"
          :class="{ expanded: expanded.has(record.id) }"
        >
          <div class="row">
            <button
              type="button"
              class="main"
              :aria-expanded="expanded.has(record.id)"
              :aria-label="t('scripts.historyDetail')"
              @click="toggle(record.id)"
            >
              <AppIcon
                name="chevronRight"
                :size="14"
                class="chevron"
                :class="{ open: expanded.has(record.id) }"
              />
              <span class="time">{{ formatRunTime(record.startedAt) }}</span>
              <span class="status" :class="record.status">
                {{ runStatusLabel(record.status) }}
              </span>
              <span class="meta">
                {{ runDetailText(record.status, record.exitCode, record.durationMs) }}
              </span>
              <span v-if="record.runtimeRef" class="runtime" v-tip="record.runtimeRef">
                {{ record.runtimeRef }}
              </span>
            </button>
            <!-- 五个操作都是图标（提示走 v-tip），重跑排第一、用与「运行」同款的 play；整组悬浮 / 聚焦时才清晰 -->
            <div class="actions">
              <AppButton
                variant="ghost"
                icon
                :label="t('scripts.rerun')"
                :disabled="running"
                @click="emit('rerun', paramsOf(record))"
              >
                <AppIcon name="play" :size="14" />
              </AppButton>
              <AppButton
                v-if="record.hasOutput && record.runId"
                variant="ghost"
                icon
                :label="t('scripts.showOutput')"
                @click="emit('showOutput', record)"
              >
                <AppIcon name="eye" :size="14" />
              </AppButton>
              <AppButton
                variant="ghost"
                icon
                :label="t('scripts.fillParams')"
                @click="emit('fill', paramsOf(record))"
              >
                <AppIcon name="import" :size="14" />
              </AppButton>
              <AppButton
                variant="ghost"
                icon
                :label="t('scripts.copyCommand')"
                @click="copyCommand(record)"
              >
                <AppIcon name="copy" :size="14" />
              </AppButton>
              <AppButton
                variant="ghost"
                icon
                class="danger"
                :label="t('scripts.delete')"
                @click="pendingDelete = record"
              >
                <AppIcon name="trash" :size="14" />
              </AppButton>
            </div>
          </div>
          <dl v-if="expanded.has(record.id)" class="detail">
            <dt>{{ t("scripts.commandLabel") }}</dt>
            <dd>
              <code>{{ record.command }}</code>
            </dd>
            <dt>{{ t("scripts.historyParams") }}</dt>
            <dd>{{ paramText(record) || "—" }}</dd>
          </dl>
        </li>
      </ul>
    </div>
    <footer class="foot">
      <AppButton variant="ghost" :disabled="!records.length || exporting" @click="exportAll">
        {{ t("scripts.exportHistory") }}
      </AppButton>
      <AppButton
        variant="ghost"
        :disabled="!records.length || clearing"
        @click="confirmOpen = true"
      >
        {{ t("scripts.clearHistory") }}
      </AppButton>
    </footer>

    <AppConfirm
      :open="confirmOpen"
      :title="t('scripts.clearHistoryTitle')"
      :message="t('scripts.clearHistoryMessage')"
      :confirm-label="t('scripts.clearHistory')"
      :cancel-label="t('common.cancel')"
      danger
      @confirm="clearAll"
      @cancel="confirmOpen = false"
    />

    <AppConfirm
      :open="pendingDelete !== null"
      :title="t('scripts.historyDeleteTitle')"
      :message="t('scripts.historyDeleteMessage')"
      :confirm-label="t('scripts.delete')"
      :cancel-label="t('common.cancel')"
      danger
      @confirm="confirmRemove"
      @cancel="pendingDelete = null"
    />
  </div>
</template>

<style scoped>
.history {
  display: flex;
  flex-direction: column;
  width: 100%;
  height: 100%;
  min-height: 0;
  background: var(--paper);
}

.toolbar {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  padding: var(--space-1) var(--space-2);
  border-bottom: 1px solid var(--glass-control-border);
}

.search-wrap {
  position: relative;
  flex: 1;
  min-width: 0;
  display: flex;
}

.search {
  flex: 1;
  min-width: 0;
}

.toolbar :deep(.app-input) {
  min-height: 26px;
  font-size: var(--text-xs, 12px);
  padding-right: calc(var(--space-2) + 24px);
}

/* 清空钮浮在输入框右端 */
.search-wrap .clear {
  position: absolute;
  right: var(--space-1);
  top: 50%;
  transform: translateY(-50%);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 22px;
  height: 22px;
  border: 0;
  border-radius: calc(var(--radius) - 4px);
  background: transparent;
  color: var(--text-muted);
  cursor: pointer;
  transition:
    background-color var(--motion-fast),
    color var(--motion-fast);
}

.search-wrap .clear:hover {
  color: var(--text);
  background: color-mix(in srgb, var(--text) 8%, transparent);
}

.search-wrap .clear:focus-visible {
  outline: 2px solid var(--focus-ring);
  outline-offset: 1px;
}

.scroll {
  flex: 1;
  min-height: 0;
  overflow: auto;
}

.empty {
  margin: 0;
  padding: var(--space-3);
  color: var(--text-muted);
  font-size: var(--text-sm);
}

.list {
  list-style: none;
  margin: 0;
  padding: var(--space-1) 0;
}

.item {
  border-bottom: 1px solid var(--glass-control-border);
}

.item:last-child {
  border-bottom: 0;
}

.row {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: var(--space-1) var(--space-2);
  padding: 0 var(--space-2) 0 var(--space-1);
  min-width: 0;
}

.main {
  appearance: none;
  display: flex;
  align-items: center;
  gap: var(--space-2);
  flex: 1 1 14rem;
  min-width: 0;
  min-height: 32px;
  padding: var(--space-1);
  border: 0;
  border-radius: var(--radius);
  background: transparent;
  color: var(--text);
  font-size: var(--text-sm);
  text-align: left;
  cursor: pointer;
  transition: background-color var(--motion-fast);
}

.main:hover {
  background: color-mix(in srgb, var(--text) 6%, transparent);
}

.main:focus-visible {
  outline: 2px solid var(--focus-ring);
  outline-offset: -2px;
}

.chevron {
  color: var(--text-muted);
  transition: transform var(--motion-fast);
}

.chevron.open {
  transform: rotate(90deg);
}

.time {
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
}

.status {
  min-width: 3em;
  font-weight: 600;
  white-space: nowrap;
}

.status.completed {
  color: var(--success, #2f8f4e);
}

.status.failed {
  color: var(--danger);
}

.status.cancelled {
  color: var(--text-muted);
}

.status.timedOut {
  color: var(--warning, #c47f17);
}

.meta {
  color: var(--text-muted);
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
}

.runtime {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  color: var(--accent-text);
  font-size: var(--text-xs, 12px);
}

/* 窄面板里一行放不下时整体换到下一行、靠右 */
.actions {
  display: flex;
  gap: 2px;
  margin-left: auto;
  /* 平时淡化，鼠标悬浮、键盘聚焦或这一行展开时才清晰 */
  opacity: 0.55;
  transition: opacity var(--motion-fast);
}

.row:hover .actions,
.row:focus-within .actions,
.item.expanded .actions {
  opacity: 1;
}

.actions :deep(.btn) {
  min-height: 26px;
  padding: 2px var(--space-2);
  font-size: var(--text-sm);
}

/* 删除钮悬浮红底白字，和主窗口窗控一致 */
.actions :deep(.btn.danger:hover) {
  background: var(--danger-solid);
  border-color: var(--danger-solid);
  color: var(--on-danger);
}

.detail {
  display: grid;
  grid-template-columns: auto minmax(0, 1fr);
  gap: var(--space-1) var(--space-3);
  margin: 0;
  padding: var(--space-2) var(--space-3);
  border-top: 1px dashed var(--glass-control-border);
  font-size: var(--text-sm);
}

.detail dt {
  color: var(--text-muted);
}

.detail dd {
  margin: 0;
  min-width: 0;
  overflow-wrap: anywhere;
}

.detail code {
  font-family: var(--font-mono);
  font-size: 12px;
}

.foot {
  display: flex;
  justify-content: flex-end;
  gap: var(--space-1);
  padding: var(--space-1) var(--space-2);
  border-top: 1px solid var(--glass-control-border);
}

.foot :deep(.btn) {
  min-height: 26px;
  padding: 2px var(--space-2);
  font-size: var(--text-sm);
}
</style>
