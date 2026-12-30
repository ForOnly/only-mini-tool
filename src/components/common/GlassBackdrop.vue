<script setup lang="ts">
/** 液态玻璃的流光底层：实底底色 + 三个缓慢漂移的色斑 + 极淡颗粒。
 *  色斑用渐变自带的衰减而不是 filter: blur——大面积模糊很贵。
 *  随鼠标轻微偏移；动效关着（设置里的「界面动效」）时不漂移、不跟随。 */

import { storeToRefs } from "pinia";
import { onBeforeUnmount, onMounted, ref, watch } from "vue";

import { useAppearanceStore } from "@/composables/appearanceStore";

const driftEl = ref<HTMLElement | null>(null);
const { motionReduced } = storeToRefs(useAppearanceStore());
let frame = 0;
let targetX = 0;
let targetY = 0;
let x = 0;
let y = 0;

function onPointerMove(event: PointerEvent) {
  if (motionReduced.value) {
    return;
  }
  targetX = (event.clientX / window.innerWidth - 0.5) * 24;
  targetY = (event.clientY / window.innerHeight - 0.5) * 24;
  if (!frame) {
    frame = requestAnimationFrame(tick);
  }
}

function tick() {
  x += (targetX - x) * 0.08;
  y += (targetY - y) * 0.08;
  if (driftEl.value) {
    driftEl.value.style.transform = `translate3d(${x.toFixed(1)}px, ${y.toFixed(1)}px, 0)`;
  }
  frame = Math.abs(targetX - x) + Math.abs(targetY - y) > 0.1 ? requestAnimationFrame(tick) : 0;
}

// 色斑自己的漂移由 data-motion="off" 的 CSS 分支停掉；这里把鼠标偏移归零
watch(motionReduced, (reduced) => {
  if (reduced && driftEl.value) {
    driftEl.value.style.transform = "";
  }
});

onMounted(() => {
  window.addEventListener("pointermove", onPointerMove);
});

onBeforeUnmount(() => {
  window.removeEventListener("pointermove", onPointerMove);
  cancelAnimationFrame(frame);
});
</script>

<template>
  <div class="glass-backdrop" aria-hidden="true">
    <!-- 内缩外扩一圈，鼠标偏移时不露边 -->
    <div ref="driftEl" class="drift">
      <span class="ribbon" />
      <span class="blob blob-1" />
      <span class="blob blob-2" />
    </div>
  </div>
</template>

<style scoped>
.glass-backdrop {
  position: absolute;
  inset: 0;
  overflow: hidden;
  background: linear-gradient(155deg, var(--glass-bg-start) 0%, var(--glass-bg-end) 100%);
  pointer-events: none;
}

.drift {
  position: absolute;
  inset: -15%;
  will-change: transform;
}

/* 斜向柔和光带：给上层玻璃提供可被 blur 糊开的明暗过渡，同时保持整体安静不杂乱 */
.ribbon {
  position: absolute;
  inset: 0;
  background: var(--glass-ribbon);
}

.blob {
  position: absolute;
  aspect-ratio: 1;
  border-radius: 50%;
}

.blob-1 {
  width: 46%;
  left: -4%;
  top: -12%;
  background: radial-gradient(circle, var(--glass-blob-1) 0%, transparent 66%);
  animation: drift-1 56s ease-in-out infinite alternate;
}

.blob-2 {
  width: 52%;
  right: -8%;
  bottom: -18%;
  background: radial-gradient(circle, var(--glass-blob-2) 0%, transparent 68%);
  animation: drift-2 66s ease-in-out infinite alternate;
}

@keyframes drift-1 {
  to {
    transform: translate3d(8%, 5%, 0) scale(1.08);
  }
}

@keyframes drift-2 {
  to {
    transform: translate3d(-7%, -8%, 0) scale(1.06);
  }
}

:root[data-motion="off"] .blob {
  animation: none;
}
</style>
