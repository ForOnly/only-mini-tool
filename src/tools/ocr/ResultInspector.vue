<script setup lang="ts">
import { storeToRefs } from "pinia";
import { computed, nextTick, ref, watch } from "vue";
import { useI18n } from "vue-i18n";

import AppButton from "@/components/common/AppButton.vue";
import AppContextMenu from "@/components/common/AppContextMenu.vue";
import AppPanel from "@/components/common/AppPanel.vue";
import AppTabs from "@/components/common/AppTabs.vue";
import type { ContextMenuItem } from "@/components/common/contextMenuTypes";
import { useAppearanceStore } from "@/composables/appearanceStore";
import { useMessageStore } from "@/composables/messageStore";
import { formatElapsed } from "@/tools/ocr/format";
import { useInspectorPrefsStore } from "@/tools/ocr/inspectorPrefsStore";
import { useOcrStore } from "@/tools/ocr/ocrStore";
import { useOcrSettingsStore } from "@/tools/ocr/ocrSettingsStore";
import { vTip } from "@/components/common/tooltip";

defineOptions({ name: "ResultInspector" });

const { t } = useI18n();
const { success, error } = useMessageStore();
const {
  words,
  fullText,
  highlightIndex,
  hasImage,
  busy,
  elapsedMs,
  lastError,
  cancelled,
  revealSeq,
  revealIndex,
  copyLog,
} = storeToRefs(useOcrStore());
const {
  setHighlight,
  runRecognize,
  cancelInFlight,
  copyText: copyAndLog,
  exportResult,
} = useOcrStore();
const { inspectorPlacement } = storeToRefs(useOcrSettingsStore());
const { widthPx, heightPx, collapsed, tab: resultTab } = storeToRefs(useInspectorPrefsStore());
const { setWidth, setHeight, resetSize } = useInspectorPrefsStore();
const { motionReduced } = storeToRefs(useAppearanceStore());

/** 导出菜单锚在「保存」按钮左下 */
const saveMenuOpen = ref(false);
const saveMenuX = ref(0);
const saveMenuY = ref(0);
const saveMenuItems = computed<ContextMenuItem[]>(() => [
  { id: "txt", label: t("ocr.exportTxt"), disabled: !fullText.value },
  { id: "md", label: t("ocr.exportMd"), disabled: !fullText.value },
]);

function openSaveMenu(event: MouseEvent) {
  const rect = (event.currentTarget as HTMLElement).getBoundingClientRect();
  saveMenuX.value = rect.left;
  saveMenuY.value = rect.bottom + 4;
  saveMenuOpen.value = true;
}

async function onExport(id: string) {
  saveMenuOpen.value = false;
  await exportResult(id as "txt" | "md");
}

/** 复制日志里 ↑↓ 在条目之间挪焦点，回车复制 */
function onLogKeydown(event: KeyboardEvent) {
  if (event.key !== "ArrowDown" && event.key !== "ArrowUp") {
    return;
  }
  event.preventDefault();
  const target = (event.currentTarget as HTMLElement).closest("li");
  const next =
    event.key === "ArrowDown" ? target?.nextElementSibling : target?.previousElementSibling;
  (
    next?.querySelector<HTMLElement>(".log-main button") ??
    target?.querySelector<HTMLElement>(".log-main button")
  )?.focus();
}

async function copyLogEntry(entry: { text: string }, announce = true) {
  try {
    await copyAndLog(entry.text);
    if (announce) {
      success(t("ocr.copied"));
    }
  } catch {
    error(t("ocr.copyFailed"));
  }
}

/** 展开态只是折叠偏好的反面，工作区布局直接读同一个 store */
const open = computed({
  get: () => !collapsed.value,
  set: (value) => {
    collapsed.value = !value;
  },
});

const resultTabs = computed(() => [
  { value: "words", label: t("ocr.wordList") },
  { value: "full", label: t("ocr.fullText") },
  { value: "log", label: t("ocr.copyLog") },
]);
const listEl = ref<HTMLElement | null>(null);
const rootEl = ref<HTMLElement | null>(null);

const statusText = computed(() => {
  if (busy.value) {
    return `${t("ocr.statusBusy")} · ${formatElapsed(elapsedMs.value)}`;
  }
  if (lastError.value) {
    return t("ocr.statusError");
  }
  if (cancelled.value) {
    return t("ocr.statusCancelled");
  }
  if (hasImage.value) {
    return t("ocr.statusReady");
  }
  return t("ocr.statusIdle");
});

const emptyHint = computed(() => {
  if (!hasImage.value) {
    return t("ocr.inspectorEmpty");
  }
  if (busy.value) {
    return t("ocr.inspectorBusy");
  }
  if (lastError.value) {
    return t("ocr.inspectorFailed");
  }
  if (cancelled.value) {
    return t("ocr.inspectorCancelled");
  }
  return t("ocr.inspectorNoWords");
});

const showRetry = computed(
  () => !!(lastError.value || cancelled.value) && hasImage.value && !busy.value,
);
const showCancel = computed(() => busy.value);

const expandGlyph = computed(() => {
  switch (inspectorPlacement.value) {
    case "left":
      return "›";
    case "bottom":
      return "˄";
    default:
      return "‹";
  }
});

const resizeCursor = computed(() =>
  inspectorPlacement.value === "bottom" ? "row-resize" : "col-resize",
);

function formatLogTime(at: number): string {
  try {
    return new Date(at).toLocaleTimeString(undefined, {
      hour: "2-digit",
      minute: "2-digit",
      second: "2-digit",
    });
  } catch {
    return "";
  }
}

function toggle() {
  open.value = !open.value;
}

async function copyText(text: string) {
  if (!text) {
    return;
  }
  try {
    await copyAndLog(text);
    success(t("ocr.copied"));
  } catch {
    error(t("ocr.copyFailed"));
  }
}

watch(revealSeq, async () => {
  if (!open.value) {
    return;
  }
  const index = revealIndex.value;
  if (index === null) {
    return;
  }
  if (resultTab.value !== "words") {
    resultTab.value = "words";
  }
  await nextTick();
  const root = listEl.value;
  if (!root) {
    return;
  }
  const item = root.querySelector<HTMLElement>(`[data-word-index="${index}"]`);
  item?.scrollIntoView({
    block: "nearest",
    behavior: motionReduced.value ? "auto" : "smooth",
  });
});

function workspaceHeight(): number {
  const ws = rootEl.value?.closest(".workspace") as HTMLElement | null;
  return ws?.clientHeight ?? 0;
}

function onResizePointerDown(event: PointerEvent) {
  if (!open.value || event.button !== 0) {
    return;
  }
  event.preventDefault();
  event.stopPropagation();
  const target = event.currentTarget as HTMLElement;
  const placement = inspectorPlacement.value;
  const startX = event.clientX;
  const startY = event.clientY;
  const startW = widthPx.value;
  const startH = heightPx.value ?? Math.round(workspaceHeight() * 0.4);

  target.setPointerCapture(event.pointerId);

  // pointermove 一帧能来好几次，而 setWidth / setHeight 每次都写存储：只记最新值，每帧落一次
  let frame = 0;
  let pendingW: number | null = null;
  let pendingH: number | null = null;
  const applyPending = () => {
    frame = 0;
    if (pendingH !== null) {
      setHeight(pendingH, workspaceHeight());
      pendingH = null;
    }
    if (pendingW !== null) {
      setWidth(pendingW);
      pendingW = null;
    }
  };

  const onMove = (e: PointerEvent) => {
    if (placement === "bottom") {
      pendingH = startH + (startY - e.clientY);
    } else if (placement === "left") {
      pendingW = startW + (e.clientX - startX);
    } else {
      pendingW = startW + (startX - e.clientX);
    }
    frame ||= requestAnimationFrame(applyPending);
  };

  const onUp = (e: PointerEvent) => {
    target.removeEventListener("pointermove", onMove);
    target.removeEventListener("pointerup", onUp);
    target.removeEventListener("pointercancel", onUp);
    // 快速点按就松开时最后一帧可能还没落，终值不能丢
    if (frame) {
      cancelAnimationFrame(frame);
      applyPending();
    }
    target.releasePointerCapture(e.pointerId);
  };

  target.addEventListener("pointermove", onMove);
  target.addEventListener("pointerup", onUp);
  target.addEventListener("pointercancel", onUp);
}

/** 分隔条聚焦后用方向键调尺寸：朝「面板变大」的方向为正，步长同脚本页分隔条 */
function onResizeKeydown(event: KeyboardEvent) {
  const step = event.shiftKey ? 32 : 8;
  const placement = inspectorPlacement.value;
  let delta = 0;
  if (placement === "bottom") {
    if (event.key === "ArrowUp") delta = step;
    else if (event.key === "ArrowDown") delta = -step;
  } else if (placement === "left") {
    if (event.key === "ArrowRight") delta = step;
    else if (event.key === "ArrowLeft") delta = -step;
  } else {
    if (event.key === "ArrowLeft") delta = step;
    else if (event.key === "ArrowRight") delta = -step;
  }
  if (delta === 0) return;
  event.preventDefault();
  if (placement === "bottom") {
    setHeight((heightPx.value ?? Math.round(workspaceHeight() * 0.4)) + delta, workspaceHeight());
  } else {
    setWidth(widthPx.value + delta);
  }
}
</script>

<template>
  <aside
    ref="rootEl"
    class="inspector"
    :class="[`dock-${inspectorPlacement}`, { collapsed: !open }]"
  >
    <button
      v-if="!open"
      type="button"
      class="handle glass glass-soft"
      v-tip="t('ocr.inspectorExpand')"
      :aria-label="t('ocr.inspectorExpand')"
      @click="toggle"
    >
      {{ expandGlyph }}
    </button>

    <div
      v-if="open"
      class="resize-handle"
      :class="`edge-${inspectorPlacement}`"
      :style="{ cursor: resizeCursor }"
      role="separator"
      :aria-orientation="inspectorPlacement === 'bottom' ? 'horizontal' : 'vertical'"
      :aria-label="t('ocr.inspectorResize')"
      :aria-valuenow="inspectorPlacement === 'bottom' ? (heightPx ?? undefined) : widthPx"
      v-tip="t('ocr.inspectorResetSize')"
      tabindex="0"
      @pointerdown="onResizePointerDown"
      @keydown="onResizeKeydown"
      @dblclick="resetSize(workspaceHeight())"
    />

    <AppPanel v-show="open" class="panel-fill">
      <template #header>
        <div class="head-row">
          <div class="head-title">
            <h3>{{ t("ocr.inspectorTitle") }}</h3>
            <span
              class="status"
              :class="{
                error: !!lastError && !busy,
                busy,
                ready: hasImage && !busy && !lastError,
              }"
            >
              <span v-if="busy" class="status-spinner" aria-hidden="true" />
              {{ statusText }}
            </span>
          </div>
          <div class="head-actions">
            <AppButton v-if="showCancel" variant="ghost" @click="cancelInFlight">
              {{ t("ocr.cancel") }}
            </AppButton>
            <AppButton v-if="showRetry" variant="ghost" @click="runRecognize">
              {{ t("ocr.retry") }}
            </AppButton>
            <AppButton variant="ghost" :disabled="!fullText" @click="copyText(fullText)">
              {{ t("ocr.copyAll") }}
            </AppButton>
            <AppButton
              variant="ghost"
              :aria-haspopup="'menu'"
              :aria-expanded="saveMenuOpen"
              :disabled="!fullText"
              @click="openSaveMenu"
            >
              {{ t("ocr.save") }}
            </AppButton>
            <AppButton variant="ghost" @click="toggle">
              {{ t("ocr.inspectorCollapse") }}
            </AppButton>
          </div>
        </div>
      </template>

      <div class="content">
        <AppTabs
          v-model="resultTab"
          class="tabs"
          :items="resultTabs"
          :label="t('ocr.resultTabs')"
        />

        <template v-if="resultTab === 'log'">
          <section class="list" role="tabpanel">
            <p v-if="copyLog.length === 0" class="empty">{{ t("ocr.copyLogEmpty") }}</p>
            <ul v-else data-scrollbar="thin">
              <li v-for="entry in copyLog" :key="entry.id">
                <div class="log-main">
                  <span class="log-time">{{ formatLogTime(entry.at) }}</span>
                  <button
                    type="button"
                    class="word"
                    @keydown.enter.prevent="copyLogEntry(entry)"
                    @keydown.down="onLogKeydown($event)"
                    @keydown.up="onLogKeydown($event)"
                    @dblclick="copyLogEntry(entry)"
                  >
                    {{ entry.text }}
                  </button>
                </div>
                <AppButton variant="ghost" @click="copyLogEntry(entry)">
                  {{ t("ocr.copy") }}
                </AppButton>
              </li>
            </ul>
          </section>
        </template>
        <template v-else-if="!hasImage || words.length === 0">
          <p class="empty">{{ emptyHint }}</p>
        </template>
        <template v-else>
          <section v-if="resultTab === 'full'" class="full" role="tabpanel">
            <pre class="full-text" data-scrollbar="thin">{{ fullText }}</pre>
          </section>
          <section v-else class="list" role="tabpanel">
            <ul ref="listEl" data-scrollbar="thin">
              <li
                v-for="(word, index) in words"
                :key="index"
                :data-word-index="index"
                :class="{ active: highlightIndex === index }"
                @mouseenter="setHighlight(index)"
                @mouseleave="setHighlight(null)"
              >
                <button type="button" class="word" @dblclick="copyText(word.text)">
                  {{ word.text }}
                </button>
                <AppButton variant="ghost" @click="copyText(word.text)">
                  {{ t("ocr.copy") }}
                </AppButton>
              </li>
            </ul>
          </section>
        </template>
      </div>
    </AppPanel>

    <AppContextMenu
      :open="saveMenuOpen"
      :x="saveMenuX"
      :y="saveMenuY"
      :items="saveMenuItems"
      @close="saveMenuOpen = false"
      @select="onExport"
    />
  </aside>
</template>

<style scoped>
.inspector {
  flex-shrink: 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  position: relative;
  background: transparent;
}

/* 顶栏按面板宽度换行（面板可拖宽，与窗口宽度无关）。收起时宽度由内容撑开，不能做尺寸容器 */
.inspector:not(.collapsed) {
  container-type: inline-size;
}

.inspector.dock-right,
.inspector.dock-left {
  width: 100%;
  height: 100%;
}

.inspector.dock-right {
  border-left: 1px solid var(--glass-control-border);
}

.inspector.dock-left {
  border-right: 1px solid var(--glass-control-border);
}

.inspector.dock-bottom {
  width: 100%;
  height: 100%;
  border-top: 1px solid var(--glass-control-border);
}

.inspector.collapsed {
  width: auto;
  height: auto;
  min-height: 0;
  background: transparent;
  border: none;
  overflow: visible;
}

.inspector.dock-bottom.collapsed {
  width: auto;
}

.resize-handle {
  position: absolute;
  z-index: 3;
  background: transparent;
  touch-action: none;
}

.resize-handle:hover,
.resize-handle:active,
.resize-handle:focus-visible {
  background: color-mix(in srgb, var(--accent) 35%, transparent);
}

/* 4px 的条光靠底色不够显眼；描边画在条内，免得被面板的 overflow 裁掉 */
.resize-handle:focus-visible {
  outline: 2px solid var(--focus-ring);
  outline-offset: -2px;
}

.resize-handle.edge-right {
  left: 0;
  top: 0;
  bottom: 0;
  width: 4px;
}

.resize-handle.edge-left {
  right: 0;
  top: 0;
  bottom: 0;
  width: 4px;
}

.resize-handle.edge-bottom {
  left: 0;
  right: 0;
  top: 0;
  height: 4px;
}

.panel-fill {
  flex: 1;
  width: 100%;
  min-height: 0;
  height: 100%;
  border: none;
  border-radius: 0;
}

.panel-fill::after {
  display: none;
}

.head-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-2);
  flex-wrap: wrap;
  min-width: 0;
}

.head-title {
  display: flex;
  flex-direction: row;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-2);
  min-width: 0;
  /* 按内容宽度参与换行判断：空间不够时按钮换行，而不是压缩状态标签 */
  flex: 1 1 auto;
}

.head-actions {
  display: flex;
  align-items: center;
  gap: var(--space-1);
  flex-shrink: 0;
  margin-left: auto;
}

/* 面板不够宽：标题和按钮各占一行，顶栏高度只随面板宽度变、不随识别状态跳。
   英文「识别中」状态一行约需 400px */
@container (max-width: 415px) {
  .head-actions {
    flex-basis: 100%;
    justify-content: flex-end;
  }
}

.head-actions :deep(.btn),
.list :deep(.btn) {
  min-height: 28px;
  padding: 0 var(--space-2);
  font-size: var(--text-sm);
}

.head-row h3 {
  margin: 0;
  font-size: var(--text-md);
  font-weight: var(--font-weight-title);
  letter-spacing: 0.01em;
  white-space: nowrap;
}

.status {
  margin: 0;
  display: inline-flex;
  align-items: center;
  gap: var(--space-1);
  flex-shrink: 0;
  max-width: 100%;
  padding: 1px var(--space-2);
  border-radius: var(--radius);
  border: 1px solid var(--border);
  background: color-mix(in srgb, var(--surface-2) 88%, transparent);
  font-size: var(--text-xs);
  color: var(--text-muted);
  line-height: 1.25;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.status.busy {
  color: var(--accent-text);
  border-color: color-mix(in srgb, var(--accent) 35%, var(--border));
  background: color-mix(in srgb, var(--accent) 10%, var(--surface));
}

.status.error {
  color: var(--danger);
  border-color: color-mix(in srgb, var(--danger) 35%, var(--border));
  background: color-mix(in srgb, var(--danger) 8%, var(--surface));
}

.status.ready {
  color: var(--text);
}

.status-spinner {
  box-sizing: border-box;
  width: 10px;
  height: 10px;
  flex-shrink: 0;
  border: 2px solid color-mix(in srgb, var(--accent) 28%, transparent);
  border-top-color: var(--accent-text);
  border-radius: 50%;
  animation: ocr-status-spin 0.7s linear infinite;
}

@keyframes ocr-status-spin {
  to {
    transform: rotate(360deg);
  }
}

.content {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
  min-height: 0;
  height: 100%;
}

.tabs {
  display: flex;
  gap: var(--space-1);
  flex-shrink: 0;
  border-bottom: 1px solid var(--glass-control-border);
}

.empty {
  margin: auto;
  padding: var(--space-3) var(--space-4);
  color: var(--text-muted);
  font-size: var(--text-sm);
  line-height: 1.45;
  text-align: center;
  max-width: 14rem;
}

.full,
.list {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
  min-height: 0;
  flex: 1;
}

.full-text {
  margin: 0;
  flex: 1;
  min-height: 0;
  padding: var(--space-2) var(--space-3);
  border: 1px solid var(--glass-control-border);
  border-radius: var(--radius);
  background: var(--paper);
  font-size: var(--text-sm);
  line-height: 1.5;
  white-space: pre-wrap;
  word-break: break-word;
  overflow: auto;
}

ul {
  list-style: none;
  margin: 0;
  padding: 0;
  display: flex;
  flex-direction: column;
  gap: 1px;
  overflow: auto;
  min-height: 0;
  flex: 1;
}

li {
  display: flex;
  align-items: center;
  gap: var(--space-1);
  min-height: 30px;
  padding: 2px var(--space-2);
  border-radius: var(--radius);
  border-left: 2px solid transparent;
  transition: background var(--motion-fast);
}

li:hover {
  background: color-mix(in srgb, var(--accent) 6%, var(--surface-2));
}

li.active {
  background: color-mix(in srgb, var(--accent) 10%, var(--surface-2));
  border-left-color: var(--accent-text);
}

.log-main {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.log-time {
  font-size: var(--text-xs);
  color: var(--text-muted);
  line-height: 1.2;
}

.word {
  flex: 1;
  min-width: 0;
  text-align: left;
  border: none;
  background: transparent;
  color: var(--text);
  cursor: pointer;
  font-size: var(--text-sm);
  padding: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.handle {
  appearance: none;
  box-sizing: border-box;
  min-width: 32px;
  height: 28px;
  padding: 0 var(--space-2);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  border: 0;
  border-radius: var(--radius);
  box-shadow: var(--glass-edge-shadow), var(--shadow-panel);
  color: var(--text);
  cursor: pointer;
  font-size: var(--text-md);
  line-height: 1;
  flex-shrink: 0;
}

.handle:hover {
  --glass-rim: var(--glass-rim-hover);
  background-color: var(--glass-soft-hover);
}

.handle:focus-visible {
  outline: 2px solid var(--focus-ring);
  outline-offset: 2px;
}

:root[data-motion="off"] .status-spinner {
  animation: none;
  border-top-color: color-mix(in srgb, var(--accent) 28%, transparent);
  border-color: var(--accent-text);
}
</style>
