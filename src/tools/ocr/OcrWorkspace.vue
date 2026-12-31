<script setup lang="ts">
import { storeToRefs } from "pinia";
import { computed, onActivated, onDeactivated, onMounted, ref } from "vue";

import ImageCanvas from "@/tools/ocr/ImageCanvas.vue";
import OcrHistoryPanel from "@/tools/ocr/OcrHistoryPanel.vue";
import ResultInspector from "@/tools/ocr/ResultInspector.vue";
import { useInspectorPrefsStore } from "@/tools/ocr/inspectorPrefsStore";
import { useOcrSettingsStore } from "@/tools/ocr/ocrSettingsStore";

defineOptions({ name: "OcrWorkspace" });

const { inspectorPlacement } = storeToRefs(useOcrSettingsStore());
const { load } = useOcrSettingsStore();
const {
  widthPx,
  heightPx,
  collapsed: inspectorCollapsed,
  historyOpen,
} = storeToRefs(useInspectorPrefsStore());
const { ensureHeight } = useInspectorPrefsStore();
const workspaceEl = ref<HTMLElement | null>(null);

function refreshPlacement() {
  void load().catch(() => {
    /* 布局回退默认 right，已在 normalize 中处理 */
  });
}

function syncHeightDefault() {
  const h = workspaceEl.value?.clientHeight ?? 0;
  if (h > 0) {
    ensureHeight(h);
  }
}

const slotStyle = computed(() => {
  if (inspectorCollapsed.value) {
    return undefined;
  }
  if (inspectorPlacement.value === "bottom") {
    return heightPx.value != null ? { height: `${heightPx.value}px` } : undefined;
  }
  return { width: `${widthPx.value}px` };
});

// 初次进入保活舞台时 mounted 和 activated 会接连触发。
let active = false;
function activate() {
  if (active) return;
  active = true;
  refreshPlacement();
  syncHeightDefault();
}
onMounted(activate);
onActivated(activate);
onDeactivated(() => {
  active = false;
});
</script>

<template>
  <div
    ref="workspaceEl"
    class="workspace"
    :class="[`placement-${inspectorPlacement}`, { 'is-collapsed': inspectorCollapsed }]"
  >
    <ImageCanvas class="canvas-slot" />
    <ResultInspector class="inspector-slot" :style="slotStyle" />
    <OcrHistoryPanel :open="historyOpen" @close="historyOpen = false" />
  </div>
</template>

<style scoped>
.workspace {
  flex: 1;
  min-height: 0;
  display: flex;
  overflow: hidden;
  position: relative;
}

.workspace.placement-right {
  flex-direction: row;
}

.workspace.placement-left {
  flex-direction: row-reverse;
}

.workspace.placement-bottom {
  flex-direction: column;
}

.canvas-slot {
  flex: 1;
  min-width: 0;
  min-height: 0;
}

/* 左右停靠时给画布至少留 240px：存的面板宽度再大也不把画布挤没。只限显示，不改存储，窗口变宽即恢复 */
.workspace.placement-right .inspector-slot,
.workspace.placement-left .inspector-slot {
  max-width: calc(100% - 240px);
}

/* 底部展开：高度由内联 style */
.workspace.placement-bottom .inspector-slot {
  width: 100%;
  min-height: 0;
  flex-shrink: 0;
  display: flex;
  flex-direction: column;
}

/* 收起：浮层按钮，不占 flex 列/行（对齐 canvas-bar） */
.workspace.is-collapsed .inspector-slot {
  position: absolute;
  z-index: 5;
  width: auto;
  height: auto;
  margin: 0;
  display: block;
}

.workspace.placement-right.is-collapsed .inspector-slot {
  top: var(--space-2);
  right: var(--space-2);
}

.workspace.placement-left.is-collapsed .inspector-slot {
  top: var(--space-2);
  left: var(--space-2);
}

.workspace.placement-bottom.is-collapsed .inspector-slot {
  bottom: var(--space-2);
  right: var(--space-2);
}
</style>
