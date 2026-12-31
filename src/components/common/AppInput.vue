<script setup lang="ts">
import { computed, inject } from "vue";

import { FIELD_KEY } from "@/components/common/fieldContext";

withDefaults(
  defineProps<{
    modelValue?: string;
    type?: "text" | "password" | "number" | "url";
    placeholder?: string;
    disabled?: boolean;
    autocomplete?: string;
    min?: number | string;
    max?: number | string;
    step?: number | string;
    /** 多行文本：换成 textarea */
    multiline?: boolean;
    /** 不在 AppField 里时给控件的可访问名称 */
    ariaLabel?: string;
  }>(),
  {
    modelValue: "",
    type: "text",
    placeholder: undefined,
    disabled: false,
    autocomplete: "off",
    min: undefined,
    max: undefined,
    step: undefined,
    multiline: false,
    ariaLabel: undefined,
  },
);

const emit = defineEmits<{
  "update:modelValue": [value: string];
}>();

// 放在 AppField 里时自动关联其标签与提示
const field = inject(FIELD_KEY, null);
const id = computed(() => field?.controlId);
const describedBy = computed(() => field?.describedBy.value);

function onInput(event: Event) {
  emit("update:modelValue", (event.target as HTMLInputElement).value);
}
</script>

<template>
  <textarea
    v-if="multiline"
    :id="id"
    class="app-input area"
    rows="3"
    :value="modelValue"
    :placeholder="placeholder"
    :disabled="disabled"
    :autocomplete="autocomplete"
    :aria-label="ariaLabel"
    :aria-describedby="describedBy"
    @input="onInput"
  />
  <input
    v-else
    :id="id"
    class="app-input"
    :type="type"
    :value="modelValue"
    :placeholder="placeholder"
    :disabled="disabled"
    :autocomplete="autocomplete"
    :min="min"
    :max="max"
    :step="step"
    :aria-label="ariaLabel"
    :aria-describedby="describedBy"
    @input="onInput"
  />
</template>

<style scoped>
.app-input {
  box-sizing: border-box;
  width: 100%;
  max-width: 420px;
  padding: var(--space-2) var(--space-3);
  border-radius: var(--radius);
  border: 1px solid var(--glass-control-border);
  background: var(--control-fill);
  color: var(--text);
  font-size: var(--text-md);
  line-height: 1.25;
  transition:
    background-color var(--motion-fast),
    box-shadow var(--motion-fast),
    border-color var(--motion-fast),
    opacity var(--motion-fast);
}

.app-input:hover:not(:disabled) {
  border-color: color-mix(in srgb, var(--accent-text) 45%, var(--glass-control-border));
}

.app-input:focus {
  border-color: var(--accent-text);
  background-color: var(--paper);
  box-shadow: 0 0 0 3px color-mix(in srgb, var(--accent) 12%, transparent);
}

.app-input:focus-visible {
  outline: 2px solid var(--focus-ring);
  outline-offset: var(--input-focus-offset);
}

.app-input:disabled {
  opacity: 0.55;
  cursor: not-allowed;
}

.app-input::placeholder {
  color: var(--text-muted);
}

.area {
  display: block;
  resize: vertical;
  min-height: 4.5em;
  line-height: 1.4;
}
</style>
