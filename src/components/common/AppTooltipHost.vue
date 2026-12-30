<script setup lang="ts">
/** 悬停提示的宿主：每个窗口根挂一个（AppShell / ChildWindowRoot），文案与锚点来自 tooltip.ts 的 v-tip。 */
import { TooltipContent, TooltipPortal, TooltipProvider, TooltipRoot } from "reka-ui";

import { closeTooltip, tooltipState } from "@/components/common/tooltip";
</script>

<template>
  <TooltipProvider>
    <TooltipRoot :open="tooltipState.open.value" @update:open="(value) => !value && closeTooltip()">
      <TooltipPortal>
        <TooltipContent
          :reference="tooltipState.anchor.value"
          :aria-label="tooltipState.label.value"
          :class="[$style.tip, 'glass', 'glass-strong']"
          side="top"
          :side-offset="6"
          :avoid-collisions="true"
        >
          {{ tooltipState.label.value }}
        </TooltipContent>
      </TooltipPortal>
    </TooltipRoot>
  </TooltipProvider>
</template>

<style module>
.tip {
  /* 要盖过对话框与下拉（calc(var(--z-dialog) + 2)） */
  z-index: calc(var(--z-dialog) + 3);
  max-width: 18rem;
  padding: 4px 8px;
  border-radius: 8px;
  color: var(--text);
  font-size: var(--text-sm);
  line-height: 1.4;
  /* 不可悬停：否则鼠标挪到提示上时它还赖着 */
  pointer-events: none;
  box-shadow: var(--glass-edge-shadow), var(--shadow-menu);
  /* 定位在外层包裹层上，这里的位移动画不与它打架；进出场与下拉同一套 */
  animation: tip-enter var(--motion-fast) both;
}

.tip[data-state="closed"] {
  animation: tip-out var(--motion-fast) both;
}

@keyframes tip-enter {
  from {
    opacity: 0;
    transform: translateY(4px);
  }
  to {
    opacity: 1;
    transform: translateY(0);
  }
}

@keyframes tip-out {
  to {
    opacity: 0;
  }
}
</style>
