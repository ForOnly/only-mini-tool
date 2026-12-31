/** 统一悬停提示：`v-tip="'文案'"` 挂在任何元素上，全窗口只有一个宿主（AppTooltipHost）负责定位与进出场。
 *  不用 Reka 的 TooltipTrigger 逐个包按钮——AppButton 这类要保持根节点就是 button 的组件包一层就散架，
 *  几十个 TooltipRoot 也没必要；宿主拿当前悬停的元素当虚拟锚点。 */
import type { Directive } from "vue";
import { ref } from "vue";

/** 悬停多久出提示 */
export const HOVER_DELAY = 300;
/** 一条提示关掉后这段时间内再悬停别的元素不等延迟，连着扫一排按钮时不会每个都顿一下 */
const SKIP_DELAY = 300;

const label = ref("");
const anchor = ref<HTMLElement | null>(null);
const open = ref(false);
let showTimer: ReturnType<typeof setTimeout> | undefined;
let pending: HTMLElement | undefined;
let lastClosedAt = -Infinity;

export function showTooltip(el: HTMLElement, text: string) {
  clearTimeout(showTimer);
  pending = undefined;
  label.value = text;
  anchor.value = el;
  open.value = true;
}

function schedule(el: HTMLElement, text: string) {
  clearTimeout(showTimer);
  if (open.value || performance.now() - lastClosedAt < SKIP_DELAY) {
    showTooltip(el, text);
    return;
  }
  pending = el;
  showTimer = setTimeout(() => showTooltip(el, text), HOVER_DELAY);
}

/** 只关自己这条：快速从 A 挪到 B 时，A 的离开事件可能晚于 B 的进入，不能把 B 的提示关掉 */
function hide(el?: HTMLElement | null) {
  if (!el || pending === el) {
    clearTimeout(showTimer);
    pending = undefined;
  }
  if (el && anchor.value !== el) return;
  if (open.value) {
    open.value = false;
    lastClosedAt = performance.now();
  }
}

export const tooltipState = { label, anchor, open };

/** 宿主那边（Esc / 滚动 / 点外面）要关时用 */
export function closeTooltip() {
  hide();
}

interface TipHandlers {
  enter: () => void;
  leave: () => void;
  focus: () => void;
  blur: () => void;
  down: () => void;
}

const handlers = new WeakMap<HTMLElement, TipHandlers>();

function attach(el: HTMLElement, text: string, overflowOnly = false) {
  detach(el);
  const needsTip = () =>
    !overflowOnly || el.scrollWidth > el.clientWidth || el.scrollHeight > el.clientHeight;
  const h: TipHandlers = {
    enter: () => {
      if (needsTip()) schedule(el, text);
    },
    leave: () => hide(el),
    // 键盘聚焦即时出，图标钮的可访问名顺便让人看见
    focus: () => {
      if (needsTip()) showTooltip(el, text);
    },
    blur: () => hide(el),
    down: () => hide(el),
  };
  el.addEventListener("pointerenter", h.enter);
  el.addEventListener("pointerleave", h.leave);
  el.addEventListener("focusin", h.focus);
  el.addEventListener("focusout", h.blur);
  el.addEventListener("pointerdown", h.down);
  handlers.set(el, h);
}

function detach(el: HTMLElement) {
  const h = handlers.get(el);
  if (!h) return;
  el.removeEventListener("pointerenter", h.enter);
  el.removeEventListener("pointerleave", h.leave);
  el.removeEventListener("focusin", h.focus);
  el.removeEventListener("focusout", h.blur);
  el.removeEventListener("pointerdown", h.down);
  handlers.delete(el);
  hide(el);
}

/** `v-tip`：值为空时不绑定，.overflow 仅在文字截断时显示 */
export const vTip: Directive<HTMLElement, string | undefined> = {
  mounted(el, binding) {
    if (binding.value) attach(el, binding.value, binding.modifiers.overflow);
  },
  updated(el, binding) {
    if (binding.value === binding.oldValue) return;
    if (binding.value) attach(el, binding.value, binding.modifiers.overflow);
    else detach(el);
  },
  beforeUnmount(el) {
    detach(el);
  },
};
