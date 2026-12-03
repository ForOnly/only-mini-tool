<script setup lang="ts">
/** 液态玻璃的流光底层：实底底色 + 三个缓慢漂移的色斑 + 极淡颗粒。
 *  色斑用渐变自带的衰减而不是 filter: blur——大面积模糊很贵。
 *  随鼠标轻微偏移；系统「减少动画」时不漂移、不跟随。 */

import { onBeforeUnmount, onMounted, ref } from "vue";

const driftEl = ref<HTMLElement | null>(null);

const motionQuery = window.matchMedia("(prefers-reduced-motion: reduce)");
let reduceMotion = motionQuery.matches;
let frame = 0;
let targetX = 0;
let targetY = 0;
let x = 0;
let y = 0;

function onPointerMove(event: PointerEvent) {
  if (reduceMotion) {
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

function onMotionChange(event: MediaQueryListEvent) {
  reduceMotion = event.matches;
  if (reduceMotion && driftEl.value) {
    driftEl.value.style.transform = "";
  }
}

onMounted(() => {
  motionQuery.addEventListener("change", onMotionChange);
  window.addEventListener("pointermove", onPointerMove);
});

onBeforeUnmount(() => {
  motionQuery.removeEventListener("change", onMotionChange);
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

@media (prefers-reduced-motion: reduce) {
  .blob {
    animation: none;
  }
}
</style>
