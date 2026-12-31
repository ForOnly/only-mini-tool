<script setup lang="ts">
/** 快捷键录制：点一下进入录制，下一次按键组合就是绑定值；Esc 取消录制，单独按修饰键不算。
 *  值是规范写法（`control+alt+KeyK`），保存前由后端校验；清空就是不绑。 */

import { inject, onBeforeUnmount, ref } from "vue";
import { useI18n } from "vue-i18n";

import { FIELD_KEY } from "@/components/common/fieldContext";
import AppButton from "@/components/common/AppButton.vue";
import AppIcon from "@/components/common/AppIcon.vue";
import { hotkeyFromEvent, hotkeyLabel } from "@/platform/hotkeys";

withDefaults(
  defineProps<{
    modelValue?: string | null;
    disabled?: boolean;
  }>(),
  {
    modelValue: undefined,
    disabled: false,
  },
);

const emit = defineEmits<{
  "update:modelValue": [value: string];
}>();

const { t } = useI18n();
const field = inject(FIELD_KEY, null);
const recording = ref(false);

function stopRecording() {
  recording.value = false;
  window.removeEventListener("keydown", onKeydown, true);
  window.removeEventListener("blur", stopRecording);
}

function onKeydown(event: KeyboardEvent) {
  event.preventDefault();
  event.stopPropagation();
  if (event.key === "Escape") {
    stopRecording();
    return;
  }
  const hotkey = hotkeyFromEvent(event);
  if (!hotkey) return;
  stopRecording();
  emit("update:modelValue", hotkey);
}

function toggle() {
  if (recording.value) {
    stopRecording();
    return;
  }
  recording.value = true;
  // 捕获阶段拦在最前面：编辑器、页面自己的快捷键都收不到这一下
  window.addEventListener("keydown", onKeydown, true);
  window.addEventListener("blur", stopRecording);
}

onBeforeUnmount(stopRecording);
</script>

<template>
  <div class="recorder">
    <button
      type="button"
      class="value"
      :id="field?.controlId"
      :aria-describedby="field?.describedBy.value"
      :class="{ recording, bound: !!modelValue && !recording }"
      :aria-pressed="recording"
      :disabled="disabled"
      @click="toggle"
    >
      <template v-if="recording">{{ t("hotkeys.recording") }}</template>
      <template v-else-if="modelValue">{{ hotkeyLabel(modelValue) }}</template>
      <template v-else>{{ t("hotkeys.unbound") }}</template>
    </button>
    <AppButton
      v-if="modelValue && !recording"
      variant="ghost"
      icon
      class="clear"
      :label="t('hotkeys.clear')"
      @click="emit('update:modelValue', '')"
    >
      <AppIcon name="close" />
    </AppButton>
  </div>
</template>

<style scoped>
.recorder {
  display: flex;
  align-items: center;
  gap: var(--space-2);
}

.value {
  flex: 1;
  min-width: 0;
  min-height: 32px;
  padding: 0 var(--space-3);
  border: 1px solid var(--glass-control-border);
  border-radius: var(--radius);
  background: var(--control-fill);
  color: var(--text-muted);
  font: inherit;
  font-size: var(--text-md);
  text-align: left;
  cursor: pointer;
  transition:
    border-color var(--motion-fast),
    color var(--motion-fast),
    opacity var(--motion-fast);
}

.value:not(.recording):not(:disabled):hover {
  border-color: var(--accent);
}

/* 已绑定的值是真实配置，用正文色；未绑定才保持灰色 */
.value.bound {
  color: var(--text);
}

.value.recording {
  border-color: var(--accent);
  color: var(--accent-text);
}

.value:disabled {
  cursor: default;
  opacity: 0.6;
}

.value:focus-visible {
  outline: 2px solid var(--focus-ring);
  outline-offset: 1px;
}

.clear {
  flex-shrink: 0;
}
</style>
