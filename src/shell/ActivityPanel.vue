<script setup lang="ts">
/** 活动面板：进行中的任务（名称、已用时、取消）与最近完成（点开看结果）。贴在标题栏下方。 */

import { computed, nextTick, onBeforeUnmount, ref, watch } from "vue";
import { useI18n } from "vue-i18n";

import AppButton from "@/components/common/AppButton.vue";
import AppIcon from "@/components/common/AppIcon.vue";
import { vTip } from "@/components/common/tooltip";
import { useMessageStore } from "@/composables/messageStore";
import { useActivityStore, type ActivityRow } from "@/platform/activityStore";
import type { RunningTask } from "@/platform/toolTypes";
import { runDetailText, runStatusLabel } from "@/tools/scripts/runFormat";

const props = defineProps<{
  open: boolean;
}>();

const emit = defineEmits<{
  close: [];
}>();

const { t } = useI18n();
const { report } = useMessageStore();
const activity = useActivityStore();

const now = ref(Date.now());
let timer: ReturnType<typeof setInterval> | undefined;
const panelEl = ref<HTMLElement | null>(null);
/** 打开前焦点在哪（通常是标题栏的活动钮），关面板时还回去 */
let returnFocusTo: HTMLElement | null = null;

function dismissOutside(event: Event) {
  const target = event.target;
  if (
    !(target instanceof Element) ||
    panelEl.value?.contains(target) ||
    target.closest('[aria-controls="shell-activity"]')
  )
    return;
  emit("close");
}

watch(
  () => props.open,
  async (open, _, onCleanup) => {
    if (open) {
      document.addEventListener("pointerdown", dismissOutside, true);
      document.addEventListener("focusin", dismissOutside, true);
      onCleanup(() => {
        document.removeEventListener("pointerdown", dismissOutside, true);
        document.removeEventListener("focusin", dismissOutside, true);
      });
      now.value = Date.now();
      timer ??= setInterval(() => {
        now.value = Date.now();
      }, 1000);
      returnFocusTo = document.activeElement instanceof HTMLElement ? document.activeElement : null;
      // 焦点进面板，Esc 才有人收
      await nextTick();
      if (props.open) panelEl.value?.focus({ preventScroll: true });
    } else {
      clearInterval(timer);
      timer = undefined;
      if (panelEl.value?.contains(document.activeElement))
        returnFocusTo?.focus({ preventScroll: true });
      returnFocusTo = null;
    }
  },
  { immediate: true },
);

onBeforeUnmount(() => clearInterval(timer));

const empty = computed(() => !activity.running.length && !activity.recent.length);

function elapsedOf(row: ActivityRow<RunningTask>): number {
  const startedAt = row.task.startedAt;
  return startedAt ? Math.max(0, Math.round((now.value - startedAt) / 1000)) : 0;
}

async function cancel(row: ActivityRow<RunningTask>) {
  try {
    await activity.cancel(row);
  } catch (err) {
    report(err);
  }
}

async function openRow(row: ActivityRow) {
  emit("close");
  try {
    await activity.open(row);
  } catch (err) {
    report(err);
  }
}
</script>

<template>
  <Transition name="pop">
    <section
      v-if="open"
      id="shell-activity"
      ref="panelEl"
      class="activity glass glass-strong"
      role="dialog"
      tabindex="-1"
      :aria-label="t('activity.title')"
      @keydown.esc.stop="emit('close')"
    >
      <header class="head">
        <h2>{{ t("activity.title") }}</h2>
        <AppButton variant="ghost" icon :label="t('common.close')" @click="emit('close')">
          <AppIcon name="close" />
        </AppButton>
      </header>

      <div class="scroll" data-scrollbar="thin">
        <p v-if="empty" class="empty">{{ t("activity.empty") }}</p>

        <template v-if="activity.running.length">
          <h3>{{ t("activity.running") }}</h3>
          <ul class="list">
            <li v-for="row in activity.running" :key="`${row.toolId}:${row.task.id}`" class="row">
              <span class="title" v-tip="row.task.title">{{ row.task.title }}</span>
              <span class="meta live">
                {{ t("scripts.runTimer", { secs: elapsedOf(row) }) }}
              </span>
              <AppButton variant="ghost" @click="cancel(row)">{{ t("common.cancel") }}</AppButton>
            </li>
          </ul>
        </template>

        <template v-if="activity.recent.length">
          <h3>{{ t("activity.recent") }}</h3>
          <ul class="list">
            <li v-for="row in activity.recent" :key="`${row.toolId}:${row.task.id}`">
              <button type="button" class="row main" @click="openRow(row)">
                <span class="status" :class="row.task.status">
                  {{ runStatusLabel(row.task.status) }}
                </span>
                <span class="title" v-tip="row.task.title">{{ row.task.title }}</span>
                <span class="meta">
                  <!-- 有结束语的任务（识别出多少字）显示它，没有的显示退出码与耗时 -->
                  <template v-if="row.task.note">{{ row.task.note }}</template>
                  <template v-else>
                    {{
                      runDetailText(
                        row.task.status,
                        row.task.exitCode ?? null,
                        row.task.durationMs ?? 0,
                      )
                    }}
                  </template>
                </span>
              </button>
            </li>
          </ul>
        </template>
      </div>
    </section>
  </Transition>
</template>

<style scoped>
.activity {
  position: absolute;
  top: calc(var(--titlebar-height) + 4px);
  right: var(--space-2);
  z-index: 20;
  display: flex;
  flex-direction: column;
  width: min(360px, calc(100% - var(--space-4)));
  max-height: min(420px, calc(100% - var(--titlebar-height) - var(--space-4)));
  border: 1px solid var(--glass-control-border);
  border-radius: var(--radius);
  box-shadow: var(--shadow-panel, 0 8px 24px rgb(0 0 0 / 18%));
  overflow: hidden;
}

.head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-2);
  padding: var(--space-2) var(--space-2) var(--space-1) var(--space-3);
}

/* 焦点进面板只是为了让 Esc 生效；容器不画焦点环，免得鼠标打开时整个面板被圈住 */
.activity:focus {
  outline: none;
}

.pop-enter-active {
  transition:
    opacity var(--motion-enter),
    transform var(--motion-enter);
}

/* 离场时面板还在文档里，别让它挡住下面的点击 */
.pop-leave-active {
  transition: opacity var(--motion-exit);
  pointer-events: none;
}

.pop-enter-from {
  opacity: 0;
  transform: translateY(-4px);
}

.pop-leave-to {
  opacity: 0;
}

h2 {
  margin: 0;
  font-family: var(--font-display);
  font-size: var(--text-md);
  font-weight: var(--font-weight-title);
}

.scroll {
  min-height: 0;
  overflow: auto;
  padding: 0 var(--space-2) var(--space-2);
}

.empty {
  margin: 0;
  padding: var(--space-3);
  color: var(--text-muted);
  font-size: var(--text-sm);
}

h3 {
  margin: var(--space-2) 0 var(--space-1);
  padding-left: var(--space-2);
  color: var(--text-muted);
  font-size: var(--text-xs, 12px);
  font-weight: var(--font-weight-title);
}

.list {
  list-style: none;
  margin: 0;
  padding: 0;
}

.row {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  width: 100%;
  min-height: 32px;
  padding: var(--space-1) var(--space-2);
  border: 0;
  border-radius: var(--radius);
  background: transparent;
  color: var(--text);
  font: inherit;
  font-size: var(--text-sm);
  text-align: left;
  transition: background-color var(--motion-fast);
}

button.row {
  cursor: pointer;
}

button.row:hover {
  background: color-mix(in srgb, var(--text) 6%, transparent);
}

button.row:focus-visible {
  outline: 2px solid var(--focus-ring);
  outline-offset: -2px;
}

.title {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.meta {
  flex-shrink: 0;
  color: var(--text-muted);
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
}

.meta.live {
  color: var(--accent-text);
}

.status {
  flex-shrink: 0;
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

.status.timedOut {
  color: var(--warning, #c47f17);
}

.status.cancelled {
  color: var(--text-muted);
}
</style>
