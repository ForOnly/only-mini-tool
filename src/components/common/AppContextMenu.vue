<script setup lang="ts">
/** 贴着坐标弹出的菜单：右键菜单由宿主传指针位置，按钮菜单传按钮左下角。宿主在自己的 contextmenu 里
 *  preventDefault + stopPropagation 后把坐标传进来（stopPropagation 是桌面守卫的既有约定，
 *  这里也靠它区分「按在宿主里」和「按在别处」）。 */
import { computed, nextTick, onBeforeUnmount, ref, watch } from "vue";
import {
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuPortal,
  DropdownMenuRoot,
  type FocusOutsideEvent,
  type PointerDownOutsideEvent,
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

/** 定位锚点是 0×0 的虚拟元素。不往页面里放真实的定位元素：position: fixed 的元素落在带
 *  backdrop-filter 的祖先（玻璃面板）里会改参照系，视口坐标直接成了面板内坐标，菜单就偏了。
 *  坐标在定位时才读，对象只建一次；开着时坐标变了，菜单自己跟过去。 */
const reference = computed(() => ({
  getBoundingClientRect: () => ({
    x: props.x,
    y: props.y,
    left: props.x,
    right: props.x,
    top: props.y,
    bottom: props.y,
    width: 0,
    height: 0,
  }),
}));

const content = ref<{ $el?: HTMLElement } | null>(null);

// Reka 关菜单时默认把焦点还给触发元素；这里没有触发元素，
// 改为还给打开前的元素（如终端的输入框），否则关掉菜单后键盘输入会落空
let restoreTarget: HTMLElement | null = null;

/** 右键按下不关菜单：松开时宿主的 contextmenu 会把菜单挪到新位置，一关一开只会闪一下。
 *  这次按下会让宿主里的元素拿到焦点（终端把焦点抢回输入框），焦点外移同样不算关闭；
 *  松开后冒到 document 的 contextmenu 说明按在宿主之外，这时才关。 */
let rightPressActive = false;

function onPointerDownOutside(event: PointerDownOutsideEvent) {
  if (event.detail.originalEvent.button !== 2) return;
  rightPressActive = true;
  event.preventDefault();
  document.addEventListener("pointerup", endRightPress, { once: true, capture: true });
}

function endRightPress() {
  rightPressActive = false;
}

function onFocusOutside(event: FocusOutsideEvent) {
  if (rightPressActive) event.preventDefault();
}

/** 冒到 document 的 contextmenu 说明按在宿主之外（宿主内的被宿主 stop 掉了）；
 *  按在菜单自己身上的不算。 */
function closeFromOutsideContextMenu(event: MouseEvent) {
  rightPressActive = false;
  const el = content.value?.$el;
  if (el instanceof HTMLElement && el.contains(event.target as Node)) return;
  emit("close");
}

watch(
  () => props.open,
  (open) => {
    rightPressActive = false;
    if (open) {
      restoreTarget = document.activeElement as HTMLElement | null;
      document.addEventListener("contextmenu", closeFromOutsideContextMenu);
      // 贴着按钮打开时坐标可能没变，光靠坐标的 watch 聚不了焦
      void focusContent();
    } else {
      document.removeEventListener("contextmenu", closeFromOutsideContextMenu);
    }
  },
);

/** 焦点给菜单本身，Esc 和方向键才归菜单 */
async function focusContent() {
  await nextTick();
  if (!props.open) return;
  const el = content.value?.$el;
  if (el instanceof HTMLElement) {
    el.querySelector<HTMLElement>("[data-reka-menu-content]")?.focus({
      preventScroll: true,
    });
  }
}

// 菜单挪位后把焦点收回来
watch(
  () => [props.x, props.y],
  () => {
    if (props.open) void focusContent();
  },
);

onBeforeUnmount(() => {
  document.removeEventListener("contextmenu", closeFromOutsideContextMenu);
  document.removeEventListener("pointerup", endRightPress, true);
});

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
    <DropdownMenuPortal>
      <!-- 弹层根元素由 Reka 经 Teleport 渲染，且 MenuContent 的根是片段：scoped 的作用域属性传不到它上，
           这一处改用 CSS Modules（类名直接写在元素上）。插槽里的菜单项仍走 scoped -->
      <DropdownMenuContent
        ref="content"
        :class="[$style.menu, 'glass', 'glass-strong']"
        :reference="reference"
        align="start"
        side="bottom"
        :side-offset="0"
        update-position-strategy="always"
        :collision-padding="8"
        :loop="true"
        @pointer-down-outside="onPointerDownOutside"
        @focus-outside="onFocusOutside"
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
