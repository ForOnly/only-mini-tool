<script setup lang="ts">
/** 截图覆盖窗：一块屏幕一层，盖满整屏。拖出矩形后把物理像素区域交给主窗口，自己随即关掉；
 *  Esc、右键取消。透过去看到的是实时桌面，真正识别用的是主窗口在进入框选那一刻定格的画面。 */

import { emit } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { computed, onMounted, ref } from "vue";
import { useI18n } from "vue-i18n";

import type { ScreenRegion } from "@/api/types";

/** 小于这个尺寸（物理像素）的拖动只当点了一下，不算选区 */
const MIN_SIZE = 4;

const props = defineProps<{
  /** 这块屏幕在虚拟屏幕里的位置与大小，都是物理像素 */
  x: number;
  y: number;
  w: number;
  h: number;
}>();

const { t } = useI18n();
const win = getCurrentWindow();
/** CSS 像素到物理像素的倍数，等于这块屏幕的缩放比例 */
const ratio = window.devicePixelRatio;
const viewW = props.w / ratio;
const viewH = props.h / ratio;

const anchorX = ref<number | null>(null);
const anchorY = ref(0);
const pointerX = ref(0);
const pointerY = ref(0);
let finished = false;

const dragging = computed(() => anchorX.value !== null);

/** 选区在窗口里的 CSS 像素矩形 */
const box = computed(() => {
  const ax = anchorX.value ?? 0;
  return {
    left: Math.min(ax, pointerX.value),
    top: Math.min(anchorY.value, pointerY.value),
    width: Math.abs(pointerX.value - ax),
    height: Math.abs(pointerY.value - anchorY.value),
  };
});

const boxStyle = computed(() => ({
  left: `${box.value.left}px`,
  top: `${box.value.top}px`,
  width: `${box.value.width}px`,
  height: `${box.value.height}px`,
}));

/** 交给后端的物理像素矩形：屏幕原点加上选区偏移 */
const region = computed<ScreenRegion>(() => ({
  x: props.x + Math.round(box.value.left * ratio),
  y: props.y + Math.round(box.value.top * ratio),
  width: Math.round(box.value.width * ratio),
  height: Math.round(box.value.height * ratio),
}));

const sizeLabel = computed(() => `${region.value.width} × ${region.value.height}`);

function clamp(value: number, max: number): number {
  return Math.min(Math.max(value, 0), max);
}

function onPointerDown(event: PointerEvent) {
  if (event.button !== 0 || finished) return;
  // 拖出窗口边缘时事件仍然回到这里，选区才跟得上
  (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
  anchorX.value = clamp(event.clientX, viewW);
  anchorY.value = clamp(event.clientY, viewH);
  pointerX.value = anchorX.value;
  pointerY.value = anchorY.value;
}

function onPointerMove(event: PointerEvent) {
  if (!dragging.value) return;
  pointerX.value = clamp(event.clientX, viewW);
  pointerY.value = clamp(event.clientY, viewH);
}

function onPointerUp() {
  if (!dragging.value) return;
  const picked = region.value;
  anchorX.value = null;
  if (picked.width < MIN_SIZE || picked.height < MIN_SIZE) return;
  finished = true;
  void emit("screenshot-select", picked).catch(console.error);
  void win.close().catch(() => undefined);
}

function cancel() {
  if (finished) return;
  finished = true;
  void emit("screenshot-cancel").catch(console.error);
  void win.close().catch(() => undefined);
}

function onKeydown(event: KeyboardEvent) {
  if (event.key === "Escape") {
    event.preventDefault();
    cancel();
  }
}

onMounted(() => {
  window.addEventListener("keydown", onKeydown);
  void emit("screenshot-ready").catch(console.error);
});
</script>

<template>
  <div
    class="overlay"
    @pointerdown="onPointerDown"
    @pointermove="onPointerMove"
    @pointerup="onPointerUp"
    @pointercancel="onPointerUp"
    @contextmenu.prevent="cancel"
  >
    <div v-if="!dragging" class="dim" />
    <div v-else class="selection" :style="boxStyle">
      <span class="size">{{ sizeLabel }}</span>
    </div>
    <p class="hint">{{ t("ocr.screenshotHint") }}</p>
  </div>
</template>

<style scoped>
.overlay {
  position: fixed;
  inset: 0;
  overflow: hidden;
  cursor: crosshair;
  user-select: none;
  touch-action: none;
}

.dim {
  position: absolute;
  inset: 0;
  background: rgb(0 0 0 / 28%);
}

/* 选区之外压暗靠一圈铺满的阴影：窗口自己裁掉溢出，选区就是透亮的洞 */
.selection {
  position: absolute;
  border: 1px solid #fff;
  box-shadow: 0 0 0 100vmax rgb(0 0 0 / 28%);
  pointer-events: none;
}

.size {
  position: absolute;
  left: 4px;
  bottom: calc(100% + 6px);
  padding: 2px 6px;
  border-radius: 4px;
  background: rgb(0 0 0 / 70%);
  color: #fff;
  font-size: 12px;
  line-height: 1.4;
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
}

.hint {
  position: absolute;
  left: 50%;
  bottom: 6vh;
  transform: translateX(-50%);
  margin: 0;
  padding: 4px 12px;
  border-radius: 999px;
  background: rgb(0 0 0 / 60%);
  color: #fff;
  font-size: 13px;
  line-height: 1.4;
  white-space: nowrap;
  pointer-events: none;
}
</style>
