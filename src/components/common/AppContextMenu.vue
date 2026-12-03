<script setup lang="ts">
import { watch } from "vue";
import {
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuPortal,
  DropdownMenuRoot,
  DropdownMenuTrigger,
} from "reka-ui";

import type { ContextMenuItem } from "@/components/common/contextMenuTypes";

const props = defineProps<{
  open: boolean;
  x: number;
  y: number;
  items: ContextMenuItem[];
}>();

const emit = defineEmits<{
  close: [];
  select: [id: string];
}>();

// Reka 关菜单时默认把焦点还给触发元素；这里触发元素是定位用的空壳，
// 改为还给打开前的元素（如终端的输入框），否则关掉菜单后键盘输入会落空
let restoreTarget: HTMLElement | null = null;

watch(
  () => props.open,
  (open) => {
    if (open) {
      restoreTarget = document.activeElement as HTMLElement | null;
    }
  },
);

function onOpenChange(open: boolean) {
  if (!open) {
    emit("close");
  }
}

function onCloseAutoFocus(event: Event) {
  event.preventDefault();
  restoreTarget?.focus();
}

function onSelect(item: ContextMenuItem) {
  emit("select", item.id);
}
</script>

<template>
  <!-- 非模态：点菜单外面只关菜单，不吞掉那一下点击 -->
  <DropdownMenuRoot :open="open" :modal="false" @update:open="onOpenChange">
    <!-- 菜单按触发元素的矩形定位：放一个 0×0 的空壳在目标坐标即可，越界翻转由 Reka 处理。
         用 span 而非默认的 button：不留下看不见的 Tab 停靠点 -->
    <DropdownMenuTrigger as="span" class="anchor" :style="{ left: `${x}px`, top: `${y}px` }" />
    <DropdownMenuPortal>
      <!-- 弹层根元素由 Reka 经 Teleport 渲染，且 MenuContent 的根是片段：scoped 的作用域属性传不到它上，
           这一处改用 CSS Modules（类名直接写在元素上）。插槽里的菜单项仍走 scoped -->
      <DropdownMenuContent
        :class="[$style.menu, 'glass', 'glass-strong']"
        :side-offset="0"
        :collision-padding="8"
        :loop="true"
        @close-auto-focus="onCloseAutoFocus"
      >
        <DropdownMenuItem
          v-for="item in items"
          :key="item.id"
          class="ctx-item"
          :class="{ danger: item.danger }"
          :disabled="item.disabled"
          :text-value="item.label"
          @select="onSelect(item)"
        >
          {{ item.label }}
        </DropdownMenuItem>
      </DropdownMenuContent>
    </DropdownMenuPortal>
  </DropdownMenuRoot>
</template>

<style scoped>
.anchor {
  position: fixed;
  width: 0;
  height: 0;
}

.ctx-item {
  appearance: none;
  border: 0;
  background: transparent;
  color: var(--text);
  text-align: left;
  padding: var(--space-2) var(--space-3);
  border-radius: calc(var(--radius) - 2px);
  font-size: var(--text-md);
  cursor: pointer;
  outline: none;
}

.ctx-item[data-highlighted] {
  background: color-mix(in srgb, var(--text) 10%, transparent);
}

.ctx-item.danger[data-highlighted] {
  color: var(--danger);
}

.ctx-item[data-disabled] {
  color: var(--text-muted);
  cursor: not-allowed;
}
</style>

<style module>
.menu {
  z-index: calc(var(--z-message) + 1);
  min-width: 8.5rem;
  padding: var(--space-1);
  border-radius: var(--radius);
  box-shadow: var(--glass-edge-shadow), var(--shadow-menu);
  display: flex;
  flex-direction: column;
  animation: ctx-enter var(--motion-fast) both;
}

.menu[data-state="closed"] {
  animation: ctx-out var(--motion-fast) both;
}

@keyframes ctx-enter {
  from {
    opacity: 0;
    transform: translateY(-4px);
  }
  to {
    opacity: 1;
    transform: translateY(0);
  }
}

@keyframes ctx-out {
  to {
    opacity: 0;
  }
}

@keyframes ctx-enter-fade {
  from {
    opacity: 0;
  }
  to {
    opacity: 1;
  }
}

@media (prefers-reduced-motion: reduce) {
  .menu {
    animation-name: ctx-enter-fade;
  }
}
</style>
