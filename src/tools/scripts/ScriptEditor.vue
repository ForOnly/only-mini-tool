<script setup lang="ts">
/** 脚本编辑器：通用 CodeEditor + Python 领域 providers（params 补全/关键字/black）。
 *  高亮语言来自语言定义的 editorLanguage，可以改，CodeEditor 自己跟着切。
 *  右上角的按钮切换自动换行（Alt+Z）；给页面暴露「在光标处插入文本」。 */

import { computed, onMounted, ref, unref, watch } from "vue";
import { useI18n } from "vue-i18n";

import CodeEditor from "@/components/editor/CodeEditor.vue";
import { loadMonaco } from "@/components/editor/monacoLoader";
import AppButton from "@/components/common/AppButton.vue";
import AppIcon from "@/components/common/AppIcon.vue";
import type { ScriptParamDef } from "@/api/types";
import { useMessageStore } from "@/composables/messageStore";
import {
  registerPythonProviders,
  setParamsSchema,
  setScriptId,
} from "@/tools/scripts/monacoPython";
import { keyHint } from "@/utils/keyHint";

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

const { t } = useI18n();
const { report } = useMessageStore();

const editor = ref<InstanceType<typeof CodeEditor> | null>(null);
const wrapped = computed(() => unref(editor.value?.wrap) ?? false);

defineExpose({
  insertAtCursor: (text: string) => editor.value?.insertAtCursor(text),
});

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
  <div class="script-editor">
    <CodeEditor
      ref="editor"
      :model-value="modelValue"
      :language="language || 'plaintext'"
      :run-shortcut="runShortcut"
      @update:model-value="emit('update:modelValue', $event)"
      @save="emit('save')"
      @run="emit('run')"
    />
    <AppButton
      class="wrap-toggle"
      variant="ghost"
      icon
      :class="{ active: wrapped }"
      :label="keyHint(t('scripts.editorWrap'), 'Alt+Z')"
      :aria-pressed="wrapped"
      @click="editor?.toggleWrap()"
    >
      <AppIcon name="wrap" />
    </AppButton>
  </div>
</template>

<style scoped>
.script-editor {
  position: relative;
  width: 100%;
  height: 100%;
  min-height: 0;
}

/* 浮在编辑区右上角；平时半透明，鼠标进了编辑区或开着换行时才清晰 */
.script-editor .wrap-toggle {
  position: absolute;
  top: 6px;
  right: 16px;
  opacity: 0.45;
  transition: opacity var(--motion-fast);
}

.script-editor:hover .wrap-toggle,
.script-editor .wrap-toggle.active,
.script-editor .wrap-toggle:focus-visible {
  opacity: 1;
}

.script-editor .wrap-toggle.active {
  color: var(--accent);
}
</style>
