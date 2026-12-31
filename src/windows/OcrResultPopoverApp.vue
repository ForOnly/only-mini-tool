<script setup lang="ts">
/** 截图识别的结果浮层。文字、可换的引擎由主窗口备好，按钮也交回主窗口执行；不因失焦收起，
 *  按 Esc 或 × 才关，人可以把它挪到一边边看边干活，需要时置顶。 */

import { emit } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { onBeforeUnmount, onMounted, ref } from "vue";
import { useI18n } from "vue-i18n";

import type { OcrPopoverAction, OcrPopoverContent } from "@/api/types";
import AppIcon from "@/components/common/AppIcon.vue";
import { usePersistedRef } from "@/composables/usePersistedRef";
import { onInterWindowEvent } from "@/platform/events";
import { useOcrSettingsStore } from "@/tools/ocr/ocrSettingsStore";
import { vTip } from "@/components/common/tooltip";

const { t, te } = useI18n();
const win = getCurrentWindow();
const { engineLabelKey } = useOcrSettingsStore();

/** 主窗口发来内容之前只有一片空白 */
const content = ref<OcrPopoverContent | null>(null);
const copied = ref(false);
let copiedTimer: ReturnType<typeof setTimeout> | undefined;
let copiedIndexTimer: ReturnType<typeof setTimeout> | undefined;
let stops: (() => void)[] = [];

/** 置顶：浮在别的窗口前面；记在本机，下次弹出的浮层沿用 */
const pinned = usePersistedRef<boolean>("ocr.popover.pinned", true);
/** 全文 / 分条：记在本机，下次还是这个视图 */
const view = usePersistedRef<"text" | "items">("ocr.popover.view", "text");
/** 分条视图里刚复制过的那一条 */
const copiedIndex = ref<number | null>(null);

function engineName(id: string): string {
  const key = engineLabelKey(id);
  return te(key) ? t(key) : id;
}

function act(action: OcrPopoverAction) {
  if (action.kind === "copy") {
    clearTimeout(copiedTimer);
    copied.value = true;
    copiedTimer = setTimeout(() => {
      copied.value = false;
    }, 1500);
  }
  void emit("ocr-popover-action", action).catch(console.error);
}

function copyItem(index: number) {
  clearTimeout(copiedIndexTimer);
  copiedIndex.value = index;
  copiedIndexTimer = setTimeout(() => {
    copiedIndex.value = null;
  }, 1500);
  act({ kind: "copyItem", index });
}

/** 窗口真切过去了才改状态：先改再调的话，调失败时本机记住的置顶态就和窗口对不上 */
function togglePinned() {
  const next = !pinned.value;
  void win.setAlwaysOnTop(next).then(() => {
    pinned.value = next;
  }, console.error);
}

/** 双击的第二次按下不让浏览器选词：双击是复制，选区高亮会跟着冒出来；单击拖开照样能选中一段 */
function onItemMousedown(event: MouseEvent) {
  if (event.detail === 2) event.preventDefault();
}

/** 选完把焦点交还页面：停在下拉上的话 Esc 到不了浮层 */
function onEngineChange(event: Event) {
  const select = event.target as HTMLSelectElement;
  act({ kind: "useEngine", engine: select.value });
  select.blur();
}

/** 按住标题栏拖窗口。不用 data-tauri-drag-region：它自带双击最大化，这个窗口不可调大小，
 *  双击一下会被撑满屏幕。按钮和下拉上按下不拖，双击的第二下也不拖；按下不交给浏览器，
 *  否则拖的就是标题上的文字选区。 */
function onHeadMousedown(event: MouseEvent) {
  if (event.button !== 0 || event.detail !== 1) return;
  if (event.target instanceof Element && event.target.closest("button, select")) return;
  event.preventDefault();
  void win.startDragging().catch(console.error);
}

/** Esc 关浮层。焦点停在下拉上时先把它交还给页面：展开着的下拉由浏览器收起，
 *  交还之前 Esc 归下拉，浮层关不掉。 */
function onKeydown(event: KeyboardEvent) {
  if (event.key !== "Escape") return;
  if (event.target instanceof HTMLSelectElement) {
    event.target.blur();
    return;
  }
  act({ kind: "close" });
}

onMounted(async () => {
  window.addEventListener("keydown", onKeydown);
  try {
    stops.push(
      await onInterWindowEvent("ocr-popover-show", ({ payload }) => {
        content.value = payload;
      }),
    );
  } catch (err) {
    console.error("[ocr-popover] listeners not attached:", err);
    return;
  }
  // 浮层是主窗口按置顶建出来的；上次取消过置顶的，沿用。不挡 ready：置顶设不上也不该让浮层出不来
  void win.setAlwaysOnTop(pinned.value).catch(console.error);
  await emit("ocr-popover-ready").catch((err: unknown) =>
    console.error("[ocr-popover] ready not delivered:", err),
  );
});

onBeforeUnmount(() => {
  clearTimeout(copiedTimer);
  clearTimeout(copiedIndexTimer);
  window.removeEventListener("keydown", onKeydown);
  for (const stop of stops) stop();
});
</script>

<template>
  <div class="popover" role="dialog" :aria-label="t('ocr.screenshotTitle')">
    <template v-if="content">
      <header class="head" @mousedown="onHeadMousedown">
        <span class="engine">{{ engineName(content.engine) }}</span>
        <select
          v-if="content.otherEngines.length"
          class="switch"
          :aria-label="t('ocr.popoverSwitchEngine')"
          :value="content.engine"
          @change="onEngineChange"
        >
          <option :value="content.engine">{{ t("ocr.popoverSwitchEngine") }}</option>
          <option v-for="id in content.otherEngines" :key="id" :value="id">
            {{ engineName(id) }}
          </option>
        </select>
        <button
          type="button"
          class="icon"
          :class="{ on: pinned }"
          :aria-pressed="pinned"
          :aria-label="pinned ? t('ocr.popoverUnpin') : t('ocr.popoverPin')"
          v-tip="pinned ? t('ocr.popoverUnpin') : t('ocr.popoverPin')"
          @click="togglePinned"
        >
          <AppIcon name="pin" :size="16" />
        </button>
        <button
          type="button"
          class="icon close"
          :aria-label="t('common.close')"
          v-tip="t('common.close')"
          @click="act({ kind: 'close' })"
        >
          <AppIcon name="close" :size="16" />
        </button>
      </header>

      <div class="body" data-scrollbar="thin">
        <p v-if="content.loading" class="state">
          <span class="spinner" aria-hidden="true" />
          {{ t("ocr.popoverBusy") }}
        </p>
        <template v-else-if="content.error">
          <p class="state error">{{ content.error }}</p>
        </template>
        <ol v-else-if="view === 'items' && content.items.length" class="items">
          <!-- 双击才复制：单击拖开能选中条目里的一段文字 -->
          <li
            v-for="(item, index) in content.items"
            :key="index"
            class="item"
            v-tip="t('ocr.popoverItemCopy')"
            @mousedown="onItemMousedown"
            @dblclick="copyItem(index)"
          >
            <span class="index">{{ index + 1 }}</span>
            <span class="item-text">{{ item }}</span>
            <span v-if="copiedIndex === index" class="done" aria-live="polite">
              {{ t("ocr.copied") }}
            </span>
          </li>
        </ol>
        <p v-else-if="content.text" class="text">{{ content.text }}</p>
        <p v-else class="state">{{ t("ocr.inspectorNoWords") }}</p>
      </div>

      <footer class="actions">
        <div
          v-if="content.text && content.items.length"
          class="views"
          role="group"
          :aria-label="t('ocr.popoverViewLabel')"
        >
          <button
            type="button"
            class="view"
            :class="{ on: view === 'text' }"
            :aria-pressed="view === 'text'"
            @click="view = 'text'"
          >
            {{ t("ocr.popoverViewText") }}
          </button>
          <button
            type="button"
            class="view"
            :class="{ on: view === 'items' }"
            :aria-pressed="view === 'items'"
            @click="view = 'items'"
          >
            {{ t("ocr.popoverViewItems") }}
          </button>
        </div>
        <button
          v-if="content.notConfigured"
          type="button"
          class="action primary"
          @click="act({ kind: 'configure' })"
        >
          {{ t("ocr.engineGoConfig") }}
        </button>
        <!-- 三个操作都是图标按钮，提示放在 title 里；复制完短暂换成对勾 -->
        <button
          v-if="content.text && !content.loading"
          type="button"
          class="icon"
          :class="{ done: copied }"
          :aria-label="copied ? t('ocr.copied') : t('ocr.copyAll')"
          v-tip="copied ? t('ocr.copied') : t('ocr.copyAll')"
          @click="act({ kind: 'copy' })"
        >
          <AppIcon :name="copied ? 'check' : 'copy'" :size="16" />
        </button>
        <button
          v-if="!content.loading && !content.notConfigured"
          type="button"
          class="icon"
          :aria-label="t('ocr.popoverRetry')"
          v-tip="t('ocr.popoverRetry')"
          @click="act({ kind: 'retry' })"
        >
          <AppIcon name="refresh" :size="16" />
        </button>
        <button
          type="button"
          class="icon"
          :aria-label="t('ocr.popoverOpen')"
          v-tip="t('ocr.popoverOpen')"
          @click="act({ kind: 'open' })"
        >
          <AppIcon name="external" :size="16" />
        </button>
      </footer>
    </template>
  </div>
</template>

<style scoped>
.popover {
  width: 100vw;
  height: 100vh;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  color: var(--text);
  font-size: var(--text-md);
}

.head {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  flex-shrink: 0;
  padding: var(--space-2) var(--space-2) var(--space-1) var(--space-3);
  /* 整条是拖动区；下拉和按钮各自是 pointer */
  cursor: move;
  user-select: none;
}

.engine {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-weight: var(--font-weight-title);
}

.switch {
  max-width: 9rem;
  height: 24px;
  padding: 0 var(--space-2);
  border: 1px solid var(--glass-control-border);
  border-radius: var(--radius);
  background: var(--paper);
  color: var(--text-muted);
  font: inherit;
  font-size: var(--text-sm);
}

.icon {
  appearance: none;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  flex-shrink: 0;
  width: 26px;
  height: 26px;
  padding: 0;
  border: 0;
  border-radius: var(--radius);
  background: transparent;
  color: var(--text-muted);
  cursor: pointer;
  transition:
    background-color var(--motion-fast),
    color var(--motion-fast);
}

.icon:hover {
  background: color-mix(in srgb, var(--text) 10%, transparent);
  color: var(--text);
}

/* 置顶中：强调色加一层浅底，一眼看得出这个浮层浮在最前面 */
.icon.on {
  background: color-mix(in srgb, var(--accent) 18%, transparent);
  color: var(--accent-text);
}

/* 刚复制完：图标换成对勾，用强调色 */
.icon.done {
  color: var(--accent-text);
}

/* 关闭悬浮红底白字，和主窗口的窗控一致 */
.icon.close:hover {
  background: var(--danger-solid);
  color: var(--on-danger);
}

/* 全文 / 分条：外观和换引擎的下拉同一套；放在操作栏最左，其余按钮靠右 */
.views {
  display: inline-flex;
  height: 26px;
  margin-right: auto;
  overflow: hidden;
  border: 1px solid var(--glass-control-border);
  border-radius: var(--radius);
}

.view {
  appearance: none;
  padding: 0 var(--space-2);
  border: 0;
  background: transparent;
  color: var(--text-muted);
  font: inherit;
  font-size: var(--text-sm);
  cursor: pointer;
  transition:
    background-color var(--motion-fast),
    color var(--motion-fast);
}

.view.on {
  background: var(--paper);
  color: var(--text);
}

.body {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: 0 var(--space-3);
}

.text {
  margin: 0;
  white-space: pre-wrap;
  overflow-wrap: anywhere;
  user-select: text;
  line-height: 1.55;
}

.items {
  margin: 0 0 var(--space-2);
  padding: 0;
  list-style: none;
  display: flex;
  flex-direction: column;
  gap: 4px;
}

/* 每条一行、文字可选中：双击复制这一条。悬浮用手型光标，提示这一条能点 */
.item {
  display: flex;
  align-items: flex-start;
  gap: var(--space-2);
  padding: 4px var(--space-2);
  border-radius: var(--radius);
  background: color-mix(in srgb, var(--text) 6%, transparent);
  cursor: pointer;
  user-select: text;
  transition: background-color var(--motion-fast);
}

.item:hover {
  background: color-mix(in srgb, var(--text) 14%, transparent);
}

.index {
  flex-shrink: 0;
  min-width: 1.4em;
  color: var(--text-muted);
  font-size: var(--text-xs);
  font-variant-numeric: tabular-nums;
  line-height: 1.9;
}

.item-text {
  flex: 1;
  min-width: 0;
  white-space: pre-wrap;
  overflow-wrap: anywhere;
  line-height: 1.5;
}

.done {
  flex-shrink: 0;
  color: var(--accent-text);
  font-size: var(--text-xs);
  line-height: 1.9;
}

.state {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  margin: 0 0 var(--space-2);
  color: var(--text-muted);
}

.state.error {
  color: var(--danger);
  white-space: pre-wrap;
  overflow-wrap: anywhere;
}

.spinner {
  flex-shrink: 0;
  box-sizing: border-box;
  width: 14px;
  height: 14px;
  border: 2px solid color-mix(in srgb, var(--accent) 28%, transparent);
  border-top-color: var(--accent-text);
  border-radius: 50%;
  animation: popover-spin 0.7s linear infinite;
}

.actions {
  display: flex;
  flex-shrink: 0;
  align-items: center;
  justify-content: flex-end;
  gap: var(--space-2);
  padding: var(--space-2) var(--space-3);
}

/* 主按钮（「去配置」，操作栏里唯一的文字按钮）：颜色对齐主窗口 AppButton 的 primary */
.action.primary {
  appearance: none;
  height: 28px;
  padding: 0 var(--space-3);
  border: 0;
  border-radius: var(--radius);
  background: var(--accent);
  color: var(--on-accent);
  font: inherit;
  font-size: var(--text-md);
  cursor: pointer;
  transition: background-color var(--motion-normal);
}

.action.primary:hover {
  background: var(--accent-hover);
}

.action:focus-visible,
.icon:focus-visible,
.switch:focus-visible,
.view:focus-visible {
  outline: 2px solid var(--focus-ring);
  outline-offset: 2px;
}

@keyframes popover-spin {
  to {
    transform: rotate(360deg);
  }
}

:root[data-motion="off"] .spinner {
  animation: none;
  /* 停转后把缺口补成整圆，不然像一个卡死的进度环 */
  border-color: var(--accent-text);
}
</style>
