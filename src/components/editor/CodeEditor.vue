<script setup lang="ts">
/** 通用 Monaco 编辑器组件：懒加载单例 + 语言按需注册 + 主题跟随 + v-model 契约。
 *  options prop 浅合并覆盖默认值（嵌套对象整体替换）；领域 provider 由调用方
 *  经 registerMonacoProviders 注册（见 tools/scripts/monacoPython.ts 示例）。
 *  字号（Ctrl+= / Ctrl+- / Ctrl+0）与自动换行（Alt+Z）是编辑器自己的偏好，记在本机。 */

import { storeToRefs } from "pinia";
import { onBeforeUnmount, onMounted, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import type { IDisposable, editor } from "monaco-editor/esm/vs/editor/editor.api";

import { useAppearanceStore } from "@/composables/appearanceStore";
import { usePersistedRef } from "@/composables/usePersistedRef";
import { ensureLanguage, loadMonaco, type MonacoModule } from "@/components/editor/monacoLoader";
import { defineOnlyThemes, themeNameFor, watchMonacoTheme } from "@/components/editor/monacoThemes";

const props = withDefaults(
  defineProps<{
    modelValue: string;
    /** Monaco 语言 id；可以改，组件会跟着切高亮 */
    language: string;
    options?: editor.IStandaloneEditorConstructionOptions;
    /** 开启 Ctrl+Enter → run 事件（会盖掉 Monaco 默认的「下方插入行」） */
    runShortcut?: boolean;
  }>(),
  {
    options: undefined,
    runShortcut: false,
  },
);

const emit = defineEmits<{
  "update:modelValue": [value: string];
  save: [];
  run: [];
}>();

const { t } = useI18n();
const { appearance } = storeToRefs(useAppearanceStore());
const fontSize = usePersistedRef<number>("editor.fontSize", 13);
const wrap = usePersistedRef<boolean>("editor.wordWrap", false);

const FONT_DEFAULT = 13;
const FONT_MIN = 11;
const FONT_MAX = 24;
/** 字号键：Ctrl+= / Ctrl+- / Ctrl+0（小键盘的加、减、0 也算） */
const ZOOM_KEYS: Record<string, number> = {
  Equal: 1,
  NumpadAdd: 1,
  Minus: -1,
  NumpadSubtract: -1,
  Digit0: 0,
  Numpad0: 0,
};

const host = ref<HTMLDivElement | null>(null);
const loadError = ref<string | null>(null);
/** Monaco 首开要等 chunk 加载和解析；超过 150ms 才亮占位，快的时候不闪 */
const showLoading = ref(false);
let loadingTimer: ReturnType<typeof setTimeout> | undefined;
let codeEditor: editor.IStandaloneCodeEditor | null = null;
let monacoModule: MonacoModule | null = null;
let saveAction: IDisposable | null = null;
let runAction: IDisposable | null = null;
let stopThemeWatch: (() => void) | null = null;
let stopPrefsWatch: (() => void) | null = null;

/** 基线选项（自原 ScriptEditor 迁入；options prop 浅合并覆盖） */
const BASE_OPTIONS: editor.IStandaloneEditorConstructionOptions = {
  automaticLayout: true,
  minimap: { enabled: false },
  scrollBeyondLastLine: false,
  // 补全显式触发（防默认漂移）：字母输入弹出 + 触发字符
  quickSuggestions: { other: true, comments: false, strings: false },
  suggestOnTriggerCharacters: true,
  // Monaco 自绘 DOM 滚动条不吃 CSS 伪元素，走 option 对齐全局滚动条
  scrollbar: {
    verticalScrollbarSize: 10, // 对齐 --scrollbar-size
    horizontalScrollbarSize: 10,
    useShadows: false,
  },
  tabSize: 4,
  insertSpaces: true,
  bracketPairColorization: { enabled: true },
  guides: { bracketPairs: true, indentation: true },
  stickyScroll: { enabled: true },
  wordBasedSuggestions: "off",
  smoothScrolling: true,
  padding: { top: 8 },
  renderWhitespace: "selection",
};

onMounted(async () => {
  if (!host.value) return;
  loadingTimer = setTimeout(() => {
    showLoading.value = true;
  }, 150);
  // 动态链任一环节失败：显式暴露（Vue 吞 async onMounted 错误——不 catch 即静默空白）
  try {
    const [m] = await Promise.all([loadMonaco(), ensureLanguage(props.language)]);
    clearTimeout(loadingTimer);
    showLoading.value = false;
    defineOnlyThemes(m);
    monacoModule = m;
    const scheme = appearance.value?.resolved ?? "light";
    codeEditor = m.editor.create(host.value, {
      ...BASE_OPTIONS,
      fontSize: fontSize.value,
      wordWrap: wrap.value ? "on" : "off",
      ...props.options,
      value: props.modelValue,
      language: props.language,
      theme: themeNameFor(scheme),
    });
    codeEditor.onDidChangeModelContent(() => {
      emit("update:modelValue", codeEditor?.getValue() ?? "");
    });
    // Ctrl+S → 保存（与调用方保存动作同函数）。用 addAction 而非 addCommand：
    // addCommand 登记的命令与键位不随编辑器销毁，每次挂载都会累积
    saveAction = codeEditor.addAction({
      id: "only-tool-save",
      label: "Save",
      keybindings: [m.KeyMod.CtrlCmd | m.KeyCode.KeyS],
      run: () => emit("save"),
    });
    if (props.runShortcut) {
      runAction = codeEditor.addAction({
        id: "only-tool-run",
        label: "Run",
        keybindings: [m.KeyMod.CtrlCmd | m.KeyCode.Enter],
        run: () => emit("run"),
      });
    }
    stopThemeWatch = watchMonacoTheme();
    // 字号 / 换行偏好在本组件外部也能改（换行按钮）：跟着写进编辑器。
    // await 之后建立的 watcher 不挂在组件作用域上，句柄留着自己停
    stopPrefsWatch = watch([fontSize, wrap], ([size, on]) => {
      codeEditor?.updateOptions({ fontSize: size, wordWrap: on ? "on" : "off" });
    });
  } catch (err) {
    console.error("[monaco] load failed:", err);
    loadError.value = String(err);
    clearTimeout(loadingTimer);
    showLoading.value = false;
  }
});

/** Alt+Z 切换自动换行，Ctrl+= / Ctrl+- / Ctrl+0 缩放字号。Monaco 没给这两组键绑命令，
 *  事件会冒泡到宿主元素；拦下来也顺带挡掉 WebView 自己的页面缩放 */
function onHostKeydown(event: KeyboardEvent) {
  const ctrl = event.ctrlKey || event.metaKey;
  if (event.altKey && !ctrl && event.code === "KeyZ") {
    event.preventDefault();
    wrap.value = !wrap.value;
    return;
  }
  const step = ctrl && !event.altKey ? ZOOM_KEYS[event.code] : undefined;
  if (step === undefined) return;
  event.preventDefault();
  fontSize.value =
    step === 0 ? FONT_DEFAULT : Math.min(FONT_MAX, Math.max(FONT_MIN, fontSize.value + step));
}

/** 在光标处插入文本（参数卡「插入到正文」用），插入后焦点回到编辑器 */
function insertAtCursor(text: string) {
  if (!codeEditor) return;
  const range = codeEditor.getSelection() ?? codeEditor.getModel()?.getFullModelRange();
  if (!range) return;
  codeEditor.executeEdits("insert-at-cursor", [{ range, text, forceMoveMarkers: true }]);
  codeEditor.focus();
}

defineExpose({
  insertAtCursor,
  wrap,
  toggleWrap: () => {
    wrap.value = !wrap.value;
  },
});

watch(
  () => props.modelValue,
  (value) => {
    if (!codeEditor) return;
    if (codeEditor.getValue() !== value) {
      // pushEditOperations 保留 undo 栈（「丢弃」后 Ctrl+Z 可撤销对照）
      const model = codeEditor.getModel();
      if (!model) return;
      model.pushEditOperations(
        [],
        [
          {
            range: model.getFullModelRange(),
            text: value,
          },
        ],
        () => null,
      );
    }
  },
);

watch(
  () => props.language,
  async (language) => {
    const model = codeEditor?.getModel();
    if (!model || !monacoModule) return;
    try {
      await ensureLanguage(language);
      // 等待语法包期间编辑器可能已销毁
      if (codeEditor?.getModel() === model) {
        monacoModule.editor.setModelLanguage(model, language || "plaintext");
      }
    } catch (err) {
      console.error("[monaco] language switch failed:", err);
    }
  },
);

onBeforeUnmount(() => {
  clearTimeout(loadingTimer);
  stopThemeWatch?.();
  stopThemeWatch = null;
  stopPrefsWatch?.();
  stopPrefsWatch = null;
  saveAction?.dispose();
  saveAction = null;
  runAction?.dispose();
  runAction = null;
  codeEditor?.dispose();
  codeEditor = null;
});
</script>

<template>
  <div v-if="loadError" class="editor-error">
    Monaco {{ t("editor.loadFailed") }}: {{ loadError }}
  </div>
  <div v-show="!loadError" ref="host" class="editor-host" @keydown="onHostKeydown">
    <div v-if="showLoading" class="editor-loading">
      <i class="ring" aria-hidden="true" />
      {{ t("common.loading") }}
    </div>
  </div>
</template>

<style scoped>
.editor-host {
  position: relative;
  width: 100%;
  height: 100%;
  min-height: 0;
}

.editor-loading {
  position: absolute;
  inset: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  gap: var(--space-2);
  color: var(--text-muted);
  font-size: var(--text-sm);
  pointer-events: none;
}

.ring {
  width: 14px;
  height: 14px;
  border: 2px solid color-mix(in srgb, var(--text-muted) 35%, transparent);
  border-top-color: var(--accent-text);
  border-radius: 50%;
  animation: editor-spin 0.7s linear infinite;
}

@keyframes editor-spin {
  to {
    transform: rotate(360deg);
  }
}

.editor-error {
  padding: var(--space-4);
  font-size: var(--text-sm);
  color: var(--warning, #c47f17);
  word-break: break-all;
}
</style>
