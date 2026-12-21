<script setup lang="ts">
/** 脚本编辑器：通用 CodeEditor + Python 领域 providers（params 补全/关键字/black）。
 *  高亮语言来自语言定义的 editorLanguage，可以改，CodeEditor 自己跟着切。 */

import { onMounted, watch } from "vue";

import CodeEditor from "@/components/editor/CodeEditor.vue";
import { loadMonaco } from "@/components/editor/monacoLoader";
import type { ScriptParamDef } from "@/api/types";
import { useMessageStore } from "@/composables/messageStore";
import {
  registerPythonProviders,
  setParamsSchema,
  setScriptId,
} from "@/tools/scripts/monacoPython";

const props = withDefaults(
  defineProps<{
    modelValue: string;
    /** Monaco 语言 id（语言定义的 editorLanguage，空为纯文本） */
    language: string;
    /** 格式化按脚本实际生效的运行时执行，后端要脚本 id */
    scriptId?: number;
    paramsSchema?: ScriptParamDef[];
    /** Ctrl+Enter 触发 run（没有运行入口的宿主不开，保留 Monaco 默认键位） */
    runShortcut?: boolean;
  }>(),
  {
    scriptId: undefined,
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

watch(
  () => props.scriptId,
  (id) => {
    setScriptId(id ?? null);
  },
  { immediate: true },
);
</script>

<template>
  <CodeEditor
    :model-value="modelValue"
    :language="language || 'plaintext'"
    :run-shortcut="runShortcut"
    @update:model-value="emit('update:modelValue', $event)"
    @save="emit('save')"
    @run="emit('run')"
  />
</template>
