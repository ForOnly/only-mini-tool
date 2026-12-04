<script setup lang="ts">
/** 运行日志内容：命令回显 + 输出区。运行中显示流式预览，结束后以完整结果为准；
 *  贴底时自动跟随新输出，用户上滚后不抢滚动。面板高度/标签头由 ScriptBottomPanel 承担。 */

import { computed, nextTick, ref, watch } from "vue";
import { useI18n } from "vue-i18n";

import AppButton from "@/components/common/AppButton.vue";
import { useMessageStore } from "@/composables/messageStore";
import { useScriptRunStore } from "@/tools/scripts/scriptRunStore";

const props = defineProps<{
  scriptId: number;
  running: boolean;
}>();

const { t } = useI18n();
const { success } = useMessageStore();
const run = useScriptRunStore();

/** 只认当前脚本的那次结果：换脚本后不串日志 */
const result = computed(() =>
  run.lastRun?.scriptId === props.scriptId ? run.lastRun.result : null,
);

const command = computed(() => result.value?.command ?? "");

function sections(stdout: string, stderr: string): string {
  return [
    t("scripts.logStdout"),
    stdout || t("scripts.logEmptySection"),
    "",
    t("scripts.logStderr"),
    stderr || t("scripts.logEmptySection"),
  ].join("\n");
}

const text = computed(() => {
  if (props.running) {
    if (!run.liveStdout && !run.liveStderr) return t("scripts.runRunning");
    return sections(run.liveStdout, run.liveStderr);
  }
  return result.value ? sections(result.value.stdout, result.value.stderr) : t("scripts.logEmpty");
});

const bodyEl = ref<HTMLElement | null>(null);
const follow = ref(true);

function onScroll() {
  const el = bodyEl.value;
  if (el) {
    follow.value = el.scrollHeight - el.scrollTop - el.clientHeight < 24;
  }
}

watch(text, async () => {
  if (!follow.value) return;
  await nextTick();
  const el = bodyEl.value;
  if (el) el.scrollTop = el.scrollHeight;
});

// 新一轮运行从头看
watch(
  () => props.running,
  (isRunning) => {
    if (isRunning) follow.value = true;
  },
);

async function copyCommand() {
  if (!command.value) return;
  try {
    await navigator.clipboard.writeText(command.value);
    success(t("scripts.commandCopied"));
  } catch {
    /* 剪贴板不可用时静默 */
  }
}
</script>

<template>
  <div class="log-body">
    <div v-if="command" class="command-row">
      <span class="command-label">{{ t("scripts.commandLabel") }}</span>
      <code class="command-text" :title="command">{{ command }}</code>
      <AppButton variant="ghost" type="button" @click="copyCommand">
        {{ t("scripts.copyCommand") }}
      </AppButton>
    </div>
    <p v-if="result?.boundVenvMissing" class="hint">
      {{ t("scripts.boundVenvMissing", { name: result.boundVenvMissing }) }}
    </p>
    <pre ref="bodyEl" class="body" data-scrollbar="thin" @scroll.passive="onScroll">{{ text }}</pre>
  </div>
</template>

<style scoped>
.log-body {
  display: flex;
  flex-direction: column;
  width: 100%;
  height: 100%;
  min-height: 0;
  background: var(--paper);
}

.command-row {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  padding: var(--space-1) var(--space-3);
  border-bottom: 1px solid var(--glass-control-border);
  min-width: 0;
}

.command-label {
  font-size: var(--text-xs, 12px);
  color: var(--text-muted);
  white-space: nowrap;
}

.command-text {
  flex: 1;
  min-width: 0;
  font-family: var(--font-mono);
  font-size: 12px;
  color: var(--text-muted);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.hint {
  margin: 0;
  padding: var(--space-1) var(--space-3);
  font-size: var(--text-sm);
  color: var(--warning, #c47f17);
  background: color-mix(in srgb, var(--warning, #c47f17) 10%, transparent);
}

.body {
  margin: 0;
  padding: var(--space-3);
  flex: 1;
  min-height: 0;
  overflow: auto;
  font-family: var(--font-mono);
  font-size: 12.5px;
  line-height: 1.5;
  white-space: pre-wrap;
  word-break: break-word;
}
</style>
