<script setup lang="ts">
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { storeToRefs } from "pinia";
import { onActivated, onDeactivated, onMounted, onUnmounted, ref, watch } from "vue";
import { useI18n } from "vue-i18n";

import { useMessageStore } from "@/composables/messageStore";
import { extractClipboardImageBlob } from "@/tools/ocr/copyText";
import { useOcrStore } from "@/tools/ocr/ocrStore";
import OcrQueueStrip from "@/tools/ocr/OcrQueueStrip.vue";
import OcrWorkspace from "@/tools/ocr/OcrWorkspace.vue";

defineOptions({ name: "OcrStage" });

const OCR_ERROR_KEY = "ocr.lastError";

const { t } = useI18n();
const { lastError, queue } = storeToRefs(useOcrStore());
const { pasteImage, pasteFromBlob, openPaths, openFile, cancelInFlight } = useOcrStore();
const { error, dismissByKey } = useMessageStore();

const stageEl = ref<HTMLElement | null>(null);
/** 拖入时的提示：几张图，跟着鼠标 */
const dragCount = ref(0);
const dragX = ref(0);
const dragY = ref(0);

let unlistenDrop: (() => void) | undefined;
let listenersBound = false;
let bindGen = 0;

function isEditableTarget(target: EventTarget | null): boolean {
  const el = target as HTMLElement | null;
  return !!el && (el.tagName === "INPUT" || el.tagName === "TEXTAREA" || el.isContentEditable);
}

function onPaste(event: ClipboardEvent) {
  if (isEditableTarget(event.target)) {
    return;
  }
  event.preventDefault();
  const blob = extractClipboardImageBlob(event.clipboardData);
  if (blob) {
    void pasteFromBlob(blob);
    return;
  }
  void pasteImage();
}

/** Ctrl+O 打开图片、Esc 取消进行中的识别；输入框里的按键不抢 */
function onKeydown(event: KeyboardEvent) {
  if (isEditableTarget(event.target)) {
    return;
  }
  if (
    event.ctrlKey &&
    !event.altKey &&
    !event.shiftKey &&
    !event.metaKey &&
    event.code === "KeyO"
  ) {
    event.preventDefault();
    void openFile();
  } else if (event.key === "Escape") {
    void cancelInFlight();
  }
}

/** 拖入事件给的是物理像素，页面按 CSS 像素画，原点还要减去工作区自己的位置 */
function trackCursor(x: number, y: number) {
  const rect = stageEl.value?.getBoundingClientRect();
  const ratio = window.devicePixelRatio;
  dragX.value = x / ratio - (rect?.left ?? 0);
  dragY.value = y / ratio - (rect?.top ?? 0);
}

async function bindListeners() {
  if (listenersBound) {
    return;
  }
  listenersBound = true;
  const gen = ++bindGen;
  window.addEventListener("paste", onPaste, true);
  window.addEventListener("keydown", onKeydown, true);
  try {
    const unlisten = await getCurrentWebview().onDragDropEvent((event) => {
      const drop = event.payload;
      if (drop.type === "leave") {
        dragCount.value = 0;
        return;
      }
      trackCursor(drop.position.x, drop.position.y);
      if (drop.type === "enter") {
        dragCount.value = drop.paths.length;
      } else if (drop.type === "drop") {
        dragCount.value = 0;
        void openPaths(drop.paths);
      }
    });
    if (gen !== bindGen) {
      unlisten();
      return;
    }
    unlistenDrop = unlisten;
  } catch {
    /* web / 无 drop API 时忽略 */
  }
}

function unbindListeners() {
  if (!listenersBound) {
    return;
  }
  listenersBound = false;
  bindGen += 1;
  window.removeEventListener("paste", onPaste, true);
  window.removeEventListener("keydown", onKeydown, true);
  unlistenDrop?.();
  unlistenDrop = undefined;
}

onMounted(() => {
  void bindListeners();
});
onActivated(() => {
  void bindListeners();
});
onUnmounted(unbindListeners);
onDeactivated(unbindListeners);

watch(lastError, (msg) => {
  if (msg) {
    error(msg, { key: OCR_ERROR_KEY });
  } else {
    dismissByKey(OCR_ERROR_KEY);
  }
});
</script>

<template>
  <section ref="stageEl" class="ocr-stage">
    <OcrQueueStrip v-if="queue.length" />
    <OcrWorkspace />
    <Transition name="fade">
      <p
        v-if="dragCount > 0"
        class="drop-hint glass glass-strong"
        :style="{ left: `${dragX}px`, top: `${dragY}px` }"
      >
        {{ dragCount === 1 ? t("ocr.dropHintOne") : t("ocr.dropHint", { count: dragCount }) }}
      </p>
    </Transition>
  </section>
</template>

<style scoped>
.ocr-stage {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  position: relative;
}

.drop-hint {
  position: absolute;
  z-index: 7;
  margin: 0;
  padding: var(--space-1) var(--space-3);
  border-radius: var(--radius);
  color: var(--text);
  font-size: var(--text-md);
  white-space: nowrap;
  pointer-events: none;
  transform: translate(12px, 12px);
}
</style>
