<template>
  <div class="glass-backdrop" aria-hidden="true">
    <div class="drift">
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

.still .blob {
  animation-play-state: paused;
}

:root[data-motion="off"] .blob {
  animation: none;
}
</style>
