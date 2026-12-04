<script setup lang="ts">
/** 脚本编辑器：通用 CodeEditor + python 领域 providers（params 补全/关键字/black）。 */

import { onMounted, watch } from "vue";

import CodeEditor from "@/components/editor/CodeEditor.vue";
import { loadMonaco } from "@/components/editor/monacoLoader";
import type { ScriptParamDef } from "@/api/types";
import { useMessageStore } from "@/composables/messageStore";
import { registerPythonProviders, setParamsSchema } from "@/tools/scripts/monacoPython";

const props = withDefaults(
  defineProps<{
    modelValue: string;
    paramsSchema?: ScriptParamDef[];
    /** Ctrl+Enter 触发 run（没有运行入口的宿主不开，保留 Monaco 默认键位） */
    runShortcut?: boolean;
  }>(),
  {
    paramsSchema: undefined,
    runShortcut: false,
  },
);

const emit = defineEmits<{
  "update:modelValue": [value: string];
  save: [];
  run: [];
}>();

const { report } = useMessageStore();

onMounted(async () => {
  try {
    const m = await loadMonaco();
    registerPythonProviders(m, report);
  } catch (err) {
    // 加载失败由 CodeEditor 显式展示，此处仅记录
    console.error("[monaco] python providers init failed:", err);
  }
});

watch(
  () => props.paramsSchema,
  (schema) => {
    setParamsSchema(schema ?? []);
  },
  { immediate: true, deep: true },
);
</script>

<template>
  <CodeEditor
    :model-value="modelValue"
    language="python"
    :run-shortcut="runShortcut"
    @update:model-value="emit('update:modelValue', $event)"
    @save="emit('save')"
    @run="emit('run')"
  />
</template>
