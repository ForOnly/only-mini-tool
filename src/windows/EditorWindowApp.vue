<script setup lang="ts">
/** 脚本编辑器子窗口：按脚本 ID 独立加载/编辑/保存，复用主窗同一个 ScriptEditor
 *  （CodeEditor + python 领域 providers——子窗为独立 JS 上下文，各自注册一次天然幂等）。
 *  高亮语言取自语言定义，所以这里也要拉语言列表。
 *  文档状态与保存逻辑在 scriptDocStore，与主窗编辑页共用；跨窗同步由 store 内的
 *  script-changed 订阅驱动：别的窗口保存后拉取快照比对，非脏静默刷新、脏则三分支确认。
 *  dirty 关窗三分支确认；主题由入口注册的 appearance-changed 事件跟随。
 *  dirty 状态上报主窗口（editor-dirty）：退出应用时它要点名哪些脚本没保存。 */

import { emit } from "@tauri-apps/api/event";
import { storeToRefs } from "pinia";
import { computed, onMounted, onUnmounted, ref, watch } from "vue";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useI18n } from "vue-i18n";

import type { EditorDirty } from "@/api/types";
import AppButton from "@/components/common/AppButton.vue";
import AppConfirm from "@/components/common/AppConfirm.vue";
import { useMessageStore } from "@/composables/messageStore";
import { formatAppError } from "@/utils/error";
import { useScriptDocStore } from "@/tools/scripts/scriptDocStore";
import ScriptEditor from "@/tools/scripts/ScriptEditor.vue";
import { editorLanguageOf } from "@/tools/scripts/languages";
import { useScriptsStore } from "@/tools/scripts/scriptsStore";
import ChildWindowTitleBar from "@/windows/ChildWindowTitleBar.vue";
import { vTip } from "@/components/common/tooltip";

const props = defineProps<{
  scriptId: number;
}>();

const { t } = useI18n();
const { success, report } = useMessageStore();
const { current, draft, dirty, saving, pendingRemote } = storeToRefs(useScriptDocStore());
const { load, save, useRemote, keepLocal, dismissRemote } = useScriptDocStore();
const { languages } = storeToRefs(useScriptsStore());
const { refreshLanguages } = useScriptsStore();

const loadError = ref<string | null>(null);
const closeConfirm = ref(false);

const editorLanguage = computed(() =>
  editorLanguageOf(languages.value.find((def) => def.id === draft.value?.languageId)),
);

watch(
  [() => draft.value?.id, dirty],
  ([scriptId, isDirty]) => {
    if (!scriptId) return;
    const state: EditorDirty = { scriptId, name: current.value?.name ?? "", dirty: isDirty };
    void emit("editor-dirty", state).catch((err: unknown) => {
      console.error("[editor-window] dirty state not reported:", err);
    });
  },
  { immediate: true },
);

let unlistenClose: (() => void) | null = null;

async function onLoad() {
  try {
    await load(props.scriptId);
  } catch (err) {
    loadError.value = formatAppError(err, t);
  }
}

async function onSave(): Promise<boolean> {
  try {
    await save();
    success(t("scripts.saved"));
    return true;
  } catch (err) {
    report(err);
    return false;
  }
}

onMounted(async () => {
  // 语言列表拉不到只是没有高亮，不影响编辑
  void refreshLanguages().catch(report);
  await onLoad();
  const win = getCurrentWindow();
  unlistenClose = await win.onCloseRequested(async (event) => {
    if (!dirty.value) return; // 干净直接关（不拦截）
    await event.preventDefault();
    closeConfirm.value = true;
  });
});

onUnmounted(() => {
  unlistenClose?.();
});

async function confirmCloseSave() {
  closeConfirm.value = false;
  if (await onSave()) {
    await getCurrentWindow().destroy();
  }
}

function confirmCloseDiscard() {
  closeConfirm.value = false;
  void getCurrentWindow().destroy();
}
</script>

<template>
  <div class="editor-window">
    <ChildWindowTitleBar :title="current?.name ?? t('editor.windowTitle')" />
    <header class="toolbar glass-bar">
      <span class="name">{{ current?.name ?? "" }}</span>
      <span
        v-if="dirty"
        class="dirty-dot"
        role="status"
        :aria-label="t('scripts.dirty')"
        v-tip="t('scripts.dirty')"
      />
      <div class="spacer" />
      <AppButton variant="ghost" type="button" :disabled="saving || !dirty" @click="onSave">
        {{ t("scripts.save") }}
      </AppButton>
    </header>
    <main class="body">
      <div v-if="loadError" class="state" data-scrollbar="thin">{{ loadError }}</div>
      <!-- 文档就绪才挂载：create 初值即真实 body，undo 栈不留「空→全文」步
           （一次 Ctrl+Z 清空整个脚本的竞态根除） -->
      <div v-else-if="!draft" class="state">{{ t("scripts.loading") }}</div>
      <ScriptEditor
        v-else
        :model-value="draft.body"
        :language="editorLanguage"
        :script-id="draft.id"
        :params-schema="draft.paramsSchema"
        @update:model-value="draft.body = $event"
        @save="onSave"
      />
    </main>

    <AppConfirm
      :open="closeConfirm"
      :title="t('scripts.unsavedTitle')"
      :message="t('scripts.unsavedMessage')"
      :confirm-label="t('scripts.save')"
      :cancel-label="t('common.cancel')"
      :neutral-label="t('scripts.discard')"
      @confirm="confirmCloseSave"
      @neutral="confirmCloseDiscard"
      @cancel="closeConfirm = false"
    />

    <AppConfirm
      :open="pendingRemote !== null"
      :title="t('scripts.remoteUpdated')"
      :message="t('scripts.remoteUpdatedMessage')"
      :confirm-label="t('scripts.useRemote')"
      :cancel-label="t('common.cancel')"
      :neutral-label="t('scripts.keepLocal')"
      initial-focus="neutral"
      @confirm="useRemote"
      @neutral="keepLocal"
      @cancel="dismissRemote"
    />
  </div>
</template>

<style scoped>
.editor-window {
  display: flex;
  flex-direction: column;
  width: 100vw;
  height: 100vh;
  background: transparent;
}

.toolbar {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  padding: var(--space-1) var(--space-3);
}

.name {
  font-size: var(--text-sm);
  font-weight: 600;
  color: var(--text);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.dirty-dot {
  width: 8px;
  height: 8px;
  flex-shrink: 0;
  border-radius: 50%;
  background: var(--warning, #d97706);
}

.spacer {
  flex: 1;
}

.body {
  flex: 1;
  min-height: 0;
}

.state {
  padding: var(--space-4);
  font-size: var(--text-sm);
  color: var(--text-muted);
  word-break: break-all;
}
</style>
