<script setup lang="ts">
/** 运行历史：每次运行一条（时间、状态、退出码、耗时、生效运行时），展开看命令与参数。
 *  保存过输出的可以回看那次的输出。重跑 / 填入参数要经页面（涉及保存与运行）；
 *  删除、清空、复制在本组件内完成。 */

import { computed, ref } from "vue";
import { useI18n } from "vue-i18n";

import AppButton from "@/components/common/AppButton.vue";
import AppConfirm from "@/components/common/AppConfirm.vue";
import AppIcon from "@/components/common/AppIcon.vue";
import type { ScriptRunRecord } from "@/api/types";
import { useMessageStore } from "@/composables/messageStore";
import { formatRunTime, runDetailText, runStatusLabel } from "@/tools/scripts/runFormat";
import { useScriptRunStore } from "@/tools/scripts/scriptRunStore";

const props = defineProps<{
  scriptId: number;
  running: boolean;
}>();

const emit = defineEmits<{
  rerun: [params: Record<string, string>];
  fill: [params: Record<string, string>];
  showOutput: [record: ScriptRunRecord];
}>();

const { t } = useI18n();
const { success, report } = useMessageStore();
const run = useScriptRunStore();

const records = computed(() => (run.historyScriptId === props.scriptId ? run.history : []));

const expanded = ref<Set<number>>(new Set());
const confirmOpen = ref(false);
const clearing = ref(false);

function toggle(id: number) {
  const next = new Set(expanded.value);
  if (next.has(id)) {
    next.delete(id);
  } else {
    next.add(id);
  }
  expanded.value = next;
}

/** 契约里值可能缺省（ts-rs 对 HashMap 的宽松写法）；后端实际只写字符串，缺的丢掉 */
function paramsOf(record: ScriptRunRecord): Record<string, string> {
  return Object.fromEntries(
    Object.entries(record.params).filter((entry): entry is [string, string] => entry[1] != null),
  );
}

function paramText(record: ScriptRunRecord): string {
  return Object.entries(paramsOf(record))
    .map(([key, value]) => `${key}=${value}`)
    .join(", ");
}

async function copyCommand(record: ScriptRunRecord) {
  try {
    await navigator.clipboard.writeText(record.command);
    success(t("scripts.commandCopied"));
  } catch {
    /* 剪贴板不可用时静默 */
  }
}

async function remove(record: ScriptRunRecord) {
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
</script>

<template>
  <div class="history">
    <div class="scroll" data-scrollbar="thin">
      <p v-if="!records.length" class="empty">{{ t("scripts.historyEmpty") }}</p>
      <ul v-else class="list">
        <li
          v-for="record in records"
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
              <span v-if="record.runtimeRef" class="runtime">{{ record.runtimeRef }}</span>
            </button>
            <!-- 重跑是主操作留文字，其余是图标（提示在 title 里）；整组悬浮 / 聚焦时才清晰 -->
            <div class="actions">
              <AppButton
                variant="ghost"
                :disabled="running"
                @click="emit('rerun', paramsOf(record))"
              >
                {{ t("scripts.rerun") }}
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
                @click="remove(record)"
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
  color: #fff;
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
  padding: var(--space-1) var(--space-2);
  border-top: 1px solid var(--glass-control-border);
}

.foot :deep(.btn) {
  min-height: 26px;
  padding: 2px var(--space-2);
  font-size: var(--text-sm);
}
</style>
