<script setup lang="ts">
/** 截图识别的结果浮层。文字、可换的引擎由主窗口备好，按钮也交回主窗口执行；失焦即关。 */

import { emit } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { onBeforeUnmount, onMounted, ref } from "vue";
import { useI18n } from "vue-i18n";

import type { OcrPopoverAction, OcrPopoverContent } from "@/api/types";
import { onInterWindowEvent } from "@/platform/events";
import { useOcrSettingsStore } from "@/tools/ocr/ocrSettingsStore";

const { t, te } = useI18n();
const win = getCurrentWindow();
const { engineLabelKey } = useOcrSettingsStore();

/** 主窗口发来内容之前只有一片空白 */
const content = ref<OcrPopoverContent | null>(null);
const copied = ref(false);
let copiedTimer: ReturnType<typeof setTimeout> | undefined;
let stops: (() => void)[] = [];
let hadFocus = false;

function engineName(id: string): string {
  const key = engineLabelKey(id);
  return te(key) ? t(key) : id;
}

function act(action: OcrPopoverAction) {
  if (action.kind === "copy") {
    copied.value = true;
    copiedTimer = setTimeout(() => {
      copied.value = false;
    }, 1500);
  }
  void emit("ocr-popover-action", action).catch(console.error);
}

function onEngineChange(event: Event) {
  act({ kind: "useEngine", engine: (event.target as HTMLSelectElement).value });
}

onMounted(async () => {
  try {
    stops.push(
      await onInterWindowEvent("ocr-popover-show", ({ payload }) => {
        content.value = payload;
      }),
    );
    stops.push(
      await win.onFocusChanged(({ payload }) => {
        if (payload) {
          hadFocus = true;
        } else if (hadFocus) {
          hadFocus = false;
          void win.close().catch(() => undefined);
        }
      }),
    );
  } catch (err) {
    console.error("[ocr-popover] listeners not attached:", err);
    return;
  }
  await emit("ocr-popover-ready").catch((err: unknown) =>
    console.error("[ocr-popover] ready not delivered:", err),
  );
});

onBeforeUnmount(() => {
  clearTimeout(copiedTimer);
  for (const stop of stops) stop();
});
</script>

<template>
  <div class="popover" role="dialog" :aria-label="t('ocr.screenshotTitle')">
    <template v-if="content">
      <header class="head">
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
          :aria-label="t('common.close')"
          @click="act({ kind: 'close' })"
        >
          ×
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
        <p v-else-if="content.text" class="text">{{ content.text }}</p>
        <p v-else class="state">{{ t("ocr.inspectorNoWords") }}</p>
      </div>

      <footer class="actions">
        <button
          v-if="content.notConfigured"
          type="button"
          class="action primary"
          @click="act({ kind: 'configure' })"
        >
          {{ t("ocr.engineGoConfig") }}
        </button>
        <button
          v-if="content.text && !content.loading"
          type="button"
          class="action"
          @click="act({ kind: 'copy' })"
        >
          {{ copied ? t("ocr.copied") : t("ocr.copyAll") }}
        </button>
        <button
          v-if="!content.loading && !content.notConfigured"
          type="button"
          class="action"
          @click="act({ kind: 'retry' })"
        >
          {{ t("ocr.popoverRetry") }}
        </button>
        <button type="button" class="action" @click="act({ kind: 'open' })">
          {{ t("ocr.popoverOpen") }}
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
  max-width: 11rem;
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
  width: 24px;
  height: 24px;
  padding: 0;
  border: 0;
  border-radius: 4px;
  background: transparent;
  color: var(--text-muted);
  font-size: var(--text-md);
  line-height: 1;
  cursor: pointer;
}

.icon:hover {
  background: color-mix(in srgb, var(--text) 10%, transparent);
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
  justify-content: flex-end;
  gap: var(--space-1);
  padding: var(--space-2);
}

.action {
  appearance: none;
  height: 28px;
  padding: 0 var(--space-3);
  border: 0;
  border-radius: var(--radius);
  background: color-mix(in srgb, var(--text) 8%, transparent);
  color: var(--text);
  font: inherit;
  font-size: var(--text-md);
  cursor: pointer;
}

.action:hover {
  background: color-mix(in srgb, var(--text) 14%, transparent);
}

/* 主按钮（如「去配置」）：颜色对齐主窗口 AppButton 的 primary */
.action.primary {
  background: var(--accent);
  color: var(--on-accent);
}

.action.primary:hover {
  background: var(--accent-hover);
}

.action:focus-visible,
.icon:focus-visible,
.switch:focus-visible {
  outline: 2px solid var(--focus-ring);
  outline-offset: 2px;
}

@keyframes popover-spin {
  to {
    transform: rotate(360deg);
  }
}

@media (prefers-reduced-motion: reduce) {
  .spinner {
    animation: none;
  }
}
</style>
