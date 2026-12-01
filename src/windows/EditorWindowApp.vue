<script setup lang="ts">
/** 脚本编辑器子窗口：按脚本 ID 独立加载/编辑/保存（复用通用 CodeEditor +
 *  python 领域 providers——子窗为独立 JS 上下文，各自注册一次天然幂等）。
 *  文档状态与保存逻辑在 scriptDocStore，与主窗编辑页共用；跨窗同步由
 *  script-changed 事件驱动：别的窗口保存后拉取快照比对，非脏静默刷新、脏则三分支确认。
 *  dirty 关窗三分支确认；主题由入口注册的 appearance-changed 事件跟随。 */

import { storeToRefs } from "pinia";
import { onMounted, onUnmounted, ref } from "vue";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useI18n } from "vue-i18n";

import AppButton from "@/components/common/AppButton.vue";
import AppConfirm from "@/components/common/AppConfirm.vue";
import CodeEditor from "@/components/editor/CodeEditor.vue";
import { loadMonaco } from "@/components/editor/monacoLoader";
import { useMessageStore } from "@/composables/messageStore";
import { formatAppError } from "@/utils/error";
import { registerPythonProviders, setParamsSchema } from "@/tools/scripts/monacoPython";
import { useScriptDocStore } from "@/tools/scripts/scriptDocStore";
import ChildWindowTitleBar from "@/windows/ChildWindowTitleBar.vue";

const props = defineProps<{
  scriptId: number;
}>();

const { t } = useI18n();
const { success, error } = useMessageStore();
const { current, draft, dirty, saving, pendingRemote } = storeToRefs(useScriptDocStore());
const { load, save, useRemote, keepLocal, dismissRemote, watchRemote } = useScriptDocStore();

const loadError = ref<string | null>(null);
const closeConfirm = ref(false);

let unlistenClose: (() => void) | null = null;
let stopWatchRemote: (() => void) | undefined;

function report(err: unknown) {
  error(formatAppError(err, (key) => t(key)));
}

async function onLoad() {
  try {
    const dto = await load(props.scriptId);
    setParamsSchema(dto.paramsSchema);
    const m = await loadMonaco();
    registerPythonProviders(m, (err) => error(formatAppError(err, (key) => t(key))));
  } catch (err) {
    loadError.value = formatAppError(err, (key) => t(key));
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
  await onLoad();
  const win = getCurrentWindow();
  unlistenClose = await win.onCloseRequested(async (event) => {
    if (!dirty.value) return; // 干净直接关（不拦截）
    await event.preventDefault();
    closeConfirm.value = true;
  });
  stopWatchRemote = watchRemote(() => true);
});

onUnmounted(() => {
  unlistenClose?.();
  stopWatchRemote?.();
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
    <header class="toolbar">
      <span class="name">{{ current?.name ?? "" }}</span>
      <span
        v-if="dirty"
        class="dirty-dot"
        role="status"
        :aria-label="t('scripts.dirty')"
        :title="t('scripts.dirty')"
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
      <div v-else-if="!draft" class="state">{{ t("terminal.loading") }}</div>
      <CodeEditor
        v-else
        :model-value="draft.body"
        language="python"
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
  background: var(--bg);
}

.toolbar {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  padding: var(--space-1) var(--space-3);
  border-bottom: 1px solid var(--border);
  background: var(--surface);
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
  color: var(--warning, #c47f17);
  word-break: break-all;
}
</style>
