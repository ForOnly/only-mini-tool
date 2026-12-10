<script setup lang="ts">
import { computed } from "vue";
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
  }>(),
  {
    message: "",
    confirmLabel: undefined,
    cancelLabel: undefined,
    neutralLabel: "",
    danger: false,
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

/** Esc 与点遮罩都经 Reka 回到 update:open(false)，一律按取消处理 */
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
      <AlertDialogContent class="dialog glass glass-strong">
        <AlertDialogTitle class="title">{{ title }}</AlertDialogTitle>
        <AlertDialogDescription v-if="message" class="message">
          {{ message }}
        </AlertDialogDescription>
        <div v-if="$slots.default" class="body">
          <slot />
        </div>
        <div class="actions">
          <AppButton v-if="neutralLabel" variant="ghost" class="neutral" @click="emit('neutral')">
            {{ neutralLabel }}
          </AppButton>
          <AppButton variant="ghost" @click="emit('cancel')">
            {{ resolvedCancelLabel }}
          </AppButton>
          <AppButton variant="primary" :class="{ danger }" @click="emit('confirm')">
            {{ resolvedConfirmLabel }}
          </AppButton>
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
  animation: overlay-out var(--motion-fast) both;
}

.dialog {
  position: fixed;
  top: 50%;
  left: 50%;
  transform: translate(-50%, -50%);
  z-index: calc(var(--z-dialog) + 1);
  width: min(420px, calc(100% - 2 * var(--space-5)));
  padding: var(--space-5);
  border-radius: calc(var(--radius) + 2px);
  box-shadow: var(--glass-edge-shadow), var(--shadow-panel);
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
  animation: dialog-in var(--motion-fast) both;
}

.dialog[data-state="closed"] {
  animation: dialog-out var(--motion-fast) both;
}

.title {
  margin: 0;
  font-size: var(--text-lg);
  font-weight: var(--font-weight-title);
  color: var(--text);
}

.message {
  margin: 0;
  font-size: var(--text-md);
  line-height: 1.45;
  color: var(--text-muted);
}

.body {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
}

.actions {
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
  color: #fff;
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
    transform: translate(-50%, calc(-50% + 6px));
  }
}

@keyframes dialog-out {
  to {
    opacity: 0;
    transform: translate(-50%, calc(-50% + 6px));
  }
}

@media (prefers-reduced-motion: reduce) {
  .overlay,
  .dialog {
    animation: none;
  }
}
</style>
