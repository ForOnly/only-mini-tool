<script setup lang="ts">
import { computed, ref } from "vue";
import { useI18n } from "vue-i18n";
import {
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogOverlay,
  AlertDialogPortal,
  AlertDialogRoot,
  AlertDialogTitle,
} from "reka-ui";

import AppButton from "@/components/common/AppButton.vue";

const props = withDefaults(
  defineProps<{
    open: boolean;
    title: string;
    message?: string;
    confirmLabel?: string;
    cancelLabel?: string;
    /** 第三动作（如「丢弃」）：渲染在取消钮左侧；不传则不渲染 */
    neutralLabel?: string;
    danger?: boolean;
    /** 表单类弹窗：放宽宽度，字段排得下两列 */
    wide?: boolean;
    /** 初始焦点落在哪个钮；不传按 danger 定（危险落取消，其余落确认） */
    initialFocus?: "confirm" | "cancel" | "neutral";
  }>(),
  {
    message: "",
    confirmLabel: undefined,
    cancelLabel: undefined,
    neutralLabel: "",
    danger: false,
    wide: false,
    initialFocus: undefined,
  },
);

const emit = defineEmits<{
  confirm: [];
  cancel: [];
  neutral: [];
}>();

const { t } = useI18n();

const resolvedConfirmLabel = computed(() => props.confirmLabel ?? t("common.confirm"));
const resolvedCancelLabel = computed(() => props.cancelLabel ?? t("common.cancel"));

/** AppButton 的根元素是 <button>；自定义 actions 插槽时拿不到，退回 Reka 的默认聚焦 */
const cancelButton = ref<{ $el?: HTMLButtonElement } | null>(null);
const confirmButton = ref<{ $el?: HTMLButtonElement } | null>(null);
const neutralButton = ref<{ $el?: HTMLButtonElement } | null>(null);

/** Reka 默认聚焦内容里第一个可聚焦元素：三键危险框会落在「丢弃」上，顺手回车就是丢改动。
 *  危险时改聚焦取消钮、其余聚焦确认钮；确认钮会盖掉当前内容的框（「采用远端」）由调用方指定 */
function onOpenAutoFocus(event: Event): void {
  const wanted = props.initialFocus ?? (props.danger ? "cancel" : "confirm");
  const target = { confirm: confirmButton, cancel: cancelButton, neutral: neutralButton }[wanted];
  if (!target.value?.$el) return;
  event.preventDefault();
  target.value.$el.focus();
}

/** Esc 经 Reka 回到 update:open(false)，按取消处理；点遮罩不会关闭（AlertDialog 拦下了） */
function onOpenChange(open: boolean) {
  if (!open) {
    emit("cancel");
  }
}
</script>

<template>
  <AlertDialogRoot :open="open" @update:open="onOpenChange">
    <AlertDialogPortal>
      <AlertDialogOverlay class="overlay glass-scrim" />
      <AlertDialogContent
        class="dialog glass glass-strong"
        :class="{ wide }"
        @open-auto-focus="onOpenAutoFocus"
      >
        <AlertDialogTitle class="title">{{ title }}</AlertDialogTitle>
        <AlertDialogDescription v-if="message" class="message">
          {{ message }}
        </AlertDialogDescription>
        <div v-if="$slots.default" class="body">
          <slot />
        </div>
        <div class="actions">
          <slot name="actions">
            <AppButton
              v-if="neutralLabel"
              ref="neutralButton"
              variant="ghost"
              class="neutral"
              @click="emit('neutral')"
            >
              {{ neutralLabel }}
            </AppButton>
            <AppButton ref="cancelButton" variant="ghost" @click="emit('cancel')">
              {{ resolvedCancelLabel }}
            </AppButton>
            <AppButton
              ref="confirmButton"
              variant="primary"
              :class="{ danger }"
              @click="emit('confirm')"
            >
              {{ resolvedConfirmLabel }}
            </AppButton>
          </slot>
        </div>
      </AlertDialogContent>
    </AlertDialogPortal>
  </AlertDialogRoot>
</template>

<style scoped>
.overlay {
  position: fixed;
  inset: 0;
  z-index: var(--z-dialog);
  background: color-mix(in srgb, #000 40%, transparent);
  animation: overlay-in var(--motion-fast) both;
}

.overlay[data-state="closed"] {
  animation: overlay-out var(--motion-exit) both;
}

.dialog {
  position: fixed;
  top: 50%;
  left: 50%;
  transform: translate(-50%, -50%);
  z-index: calc(var(--z-dialog) + 1);
  width: min(420px, calc(100% - 2 * var(--space-5)));
  /* 超出视口的高度交给正文滚动，标题和按钮留在原位 */
  max-height: calc(100% - 2 * var(--space-5));
  padding: var(--space-5);
  border-radius: calc(var(--radius) + 2px);
  box-shadow: var(--glass-edge-shadow), var(--shadow-panel);
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
  animation: dialog-in var(--motion-enter) both;
}

.dialog.wide {
  width: min(640px, calc(100% - 2 * var(--space-5)));
}

.dialog[data-state="closed"] {
  animation: dialog-out var(--motion-exit) both;
}

.title {
  margin: 0;
  font-size: var(--text-lg);
  font-weight: var(--font-weight-title);
  color: var(--text);
}

.message {
  white-space: pre-line;
  overflow-wrap: anywhere;
  margin: 0;
  font-size: var(--text-md);
  line-height: 1.45;
  color: var(--text-muted);
}

.body {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
  min-height: 0;
  overflow: auto;
  /* 滚动容器会裁掉贴边的外框：四周各让出一个焦点环的宽度，布局净尺寸不变 */
  margin: calc(var(--space-1) * -1);
  padding: var(--space-1);
}

.actions {
  flex-wrap: wrap;
  display: flex;
  justify-content: flex-end;
  gap: var(--space-2);
  margin-top: var(--space-2);
}

.actions :deep(.neutral) {
  margin-right: auto;
}

.actions :deep(.btn.danger) {
  background: var(--danger-solid);
  border-color: var(--danger-solid);
  color: var(--on-danger);
}

.actions :deep(.btn.danger:hover) {
  background: color-mix(in srgb, var(--danger-solid) 88%, #000);
  border-color: color-mix(in srgb, var(--danger-solid) 88%, #000);
}

@keyframes overlay-in {
  from {
    opacity: 0;
  }
}

@keyframes overlay-out {
  to {
    opacity: 0;
  }
}

@keyframes dialog-in {
  from {
    opacity: 0;
    transform: translate(-50%, calc(-50% + 5px)) scale(0.985);
  }
}

@keyframes dialog-out {
  to {
    opacity: 0;
    transform: translate(-50%, calc(-50% + 5px)) scale(0.985);
  }
}

:root[data-motion="off"] .overlay,
:root[data-motion="off"] .dialog {
  animation: none;
}
</style>
