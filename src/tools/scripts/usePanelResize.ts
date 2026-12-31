import { computed, onBeforeUnmount, onMounted, ref, type Ref } from "vue";

import { useFrameDrag } from "@/composables/useFrameDrag";

export type PanelResizeAxis = "x" | "y";

export interface UsePanelResizeOptions {
  storageKey: string;
  axis: PanelResizeAxis;
  /** 每次 move/reclamp 调用，窄窗下可动态收缩 */
  getMin: () => number;
  getMax: () => number;
  /** 无存值时的初始值（工厂，便于读容器尺寸） */
  defaultValue: () => number;
}

function readStored(key: string): number | null {
  try {
    const raw = localStorage.getItem(key);
    if (raw == null || raw === "") return null;
    const n = Number(raw);
    return Number.isFinite(n) ? n : null;
  } catch {
    return null;
  }
}

function writeStored(key: string, px: number) {
  try {
    localStorage.setItem(key, String(Math.round(px)));
  } catch {
    /* ignore quota / private mode */
  }
}

function clamp(n: number, min: number, max: number): number {
  if (max < min) return min;
  return Math.min(max, Math.max(min, n));
}

/**
 * 编辑页 panel 尺寸拖拽（日志高度 / 左栏宽度共用）。
 * delta 模式 + pointercancel/lostpointercapture，避免绝对坐标与 flex 压缩脱钩。
 */
export function usePanelResize(options: UsePanelResizeOptions): {
  value: Ref<number>;
  dragging: Ref<boolean>;
  atMax: Ref<boolean>;
  onPointerDown: (event: PointerEvent) => void;
  onKeydown: (event: KeyboardEvent) => void;
  reclamp: () => void;
  reset: () => void;
} {
  const { storageKey, axis, getMin, getMax, defaultValue } = options;

  function applyClamp(n: number): number {
    return clamp(Math.round(n), getMin(), getMax());
  }

  const stored = readStored(storageKey);
  const value = ref(applyClamp(stored ?? defaultValue()));
  const dragging = ref(false);
  /** 窗口缩放时 getMax 非响应式，用 epoch 触发 atMax 重算 */
  const boundsEpoch = ref(0);
  const atMax = computed(() => {
    void boundsEpoch.value;
    return value.value >= getMax();
  });

  const startDrag = useFrameDrag();

  function persist() {
    writeStored(storageKey, value.value);
  }

  function reclamp() {
    value.value = applyClamp(value.value);
    boundsEpoch.value += 1;
  }

  /** 回到默认尺寸并记下（分隔条双击） */
  function reset() {
    value.value = applyClamp(defaultValue());
    boundsEpoch.value += 1;
    persist();
  }

  function onPointerDown(event: PointerEvent) {
    if (dragging.value || event.button !== 0 || !event.isPrimary) return;
    event.preventDefault();
    event.stopPropagation();
    const start = value.value;
    const userSelect = document.body.style.userSelect;
    startDrag(
      event,
      (dx, dy) => {
        value.value = applyClamp(start + (axis === "y" ? -dy : dx));
      },
      () => {
        dragging.value = false;
        document.body.style.userSelect = userSelect;
        if (value.value !== start) persist();
      },
    );
    dragging.value = true;
    document.body.style.userSelect = "none";
  }

  function onKeydown(event: KeyboardEvent) {
    const step = event.shiftKey ? 32 : 8;
    let delta = 0;
    if (axis === "y") {
      if (event.key === "ArrowUp") delta = step;
      else if (event.key === "ArrowDown") delta = -step;
    } else {
      if (event.key === "ArrowRight") delta = step;
      else if (event.key === "ArrowLeft") delta = -step;
    }
    if (delta === 0) return;
    event.preventDefault();
    value.value = applyClamp(value.value + delta);
    persist();
  }

  function onWindowResize() {
    reclamp();
  }

  onMounted(() => {
    window.addEventListener("resize", onWindowResize);
    // 挂载后容器尺寸已就绪，再 clamp 一次（覆盖首屏前 getMax 偏小/偏大）
    reclamp();
  });

  onBeforeUnmount(() => {
    window.removeEventListener("resize", onWindowResize);
  });

  return { value, dragging, atMax, onPointerDown, onKeydown, reclamp, reset };
}
