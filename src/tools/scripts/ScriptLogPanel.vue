<script setup lang="ts">
/** 运行日志内容：工具条 + 输出区。运行中显示流式预览，结束后以完整结果为准，
 *  或显示从历史里打开的那次输出；贴底时自动跟随新输出，用户上滚后不抢滚动。
 *  面板高度/标签头由 ScriptBottomPanel 承担。 */

import { computed, nextTick, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { save } from "@tauri-apps/plugin-dialog";

import type { OutputTruncation } from "@/api/types";
import { writeTextFile } from "@/api/files";
import AppButton from "@/components/common/AppButton.vue";
import AppIcon from "@/components/common/AppIcon.vue";
import AppInput from "@/components/common/AppInput.vue";
import { useMessageStore } from "@/composables/messageStore";
import { usePersistedRef } from "@/composables/usePersistedRef";
import { formatRunTime } from "@/tools/scripts/runFormat";
import { type RunSnapshot, useScriptRunStore } from "@/tools/scripts/scriptRunStore";

const props = defineProps<{
  scriptId: number;
  running: boolean;
  /** 另存输出时的默认文件名 */
  fileName?: string;
  /** 从历史里打开的那次输出；有值时代替当前输出 */
  snapshot?: RunSnapshot | null;
}>();

const emit = defineEmits<{
  closeSnapshot: [];
}>();

const { t } = useI18n();
const { success, report } = useMessageStore();
const run = useScriptRunStore();
const state = computed(() => run.stateOf(props.scriptId));

/** 正在显示的输出：历史快照 > 结束后的结果 > 运行中的预览 */
const output = computed(() => {
  if (props.snapshot) return props.snapshot.output;
  if (!props.running && state.value.result) return state.value.result;
  return { stdout: state.value.liveStdout, stderr: state.value.liveStderr };
});

const command = computed(() => {
  if (props.snapshot) return props.snapshot.record.command;
  return props.running ? "" : (state.value.result?.command ?? "");
});

interface Line {
  text: string;
  stderr: boolean;
  heading: boolean;
}

function linesOf(text: string, stderr: boolean): Line[] {
  if (!text) return [];
  const rows = text.split("\n");
  if (rows[rows.length - 1] === "") rows.pop();
  return rows.map((row) => ({ text: row, stderr, heading: false }));
}

function heading(text: string): Line {
  return { text, stderr: false, heading: true };
}

/** 两路都有输出时各加一个标题行分开；只有一路时不用标题，颜色已经说明了是哪路 */
const allLines = computed<Line[]>(() => {
  const { stdout, stderr } = output.value;
  const both = Boolean(stdout && stderr);
  const lines: Line[] = [];
  if (stdout) {
    if (both) lines.push(heading(t("scripts.logStdout")));
    lines.push(...linesOf(stdout, false));
  }
  if (stderr) {
    if (both) lines.push(heading(""), heading(t("scripts.logStderr")));
    lines.push(...linesOf(stderr, true));
  }
  return lines;
});

const searchOpen = ref(false);
const query = ref("");
const needle = computed(() => query.value.trim().toLowerCase());

const matched = computed(() =>
  needle.value
    ? allLines.value.filter(
        (line) => !line.heading && line.text.toLowerCase().includes(needle.value),
      )
    : allLines.value,
);

/** 逐行上色撑不住大输出：超过这个行数就只渲染一段纯文本 */
const COLOR_LINE_LIMIT = 3000;

const visible = computed(() => matched.value.slice(0, COLOR_LINE_LIMIT));
const overflow = computed(() => matched.value.length - visible.value.length);
/** 超出逐行上色上限的尾部：单个文本节点接在逐行渲染后面，逐行建节点撑不住大输出 */
const overflowText = computed(() =>
  overflow.value > 0
    ? matched.value
        .slice(COLOR_LINE_LIMIT)
        .map((line) => line.text)
        .join("\n")
    : null,
);

const placeholder = computed(() =>
  props.running && !props.snapshot ? t("scripts.runRunning") : t("scripts.logEmpty"),
);

const hasOutput = computed(() => Boolean(output.value.stdout || output.value.stderr));

const truncationText = computed(() => {
  const fmt = (bytes: number) => new Intl.NumberFormat().format(bytes);
  const notes: string[] = [];
  const add = (truncation: OutputTruncation | undefined, stream: string) => {
    if (truncation) {
      notes.push(
        t("scripts.outputTruncated", {
          stream,
          total: fmt(truncation.totalBytes),
          kept: fmt(truncation.keptBytes),
        }),
      );
    }
  };
  add(output.value.stdoutTruncation, t("scripts.logStdout"));
  add(output.value.stderrTruncation, t("scripts.logStderr"));
  return notes.join(" ");
});

/** 把一行按搜索词切成命中的与没命中的片段 */
function segments(text: string): { text: string; hit: boolean }[] {
  const n = needle.value;
  if (!n) return [{ text, hit: false }];
  const lower = text.toLowerCase();
  const parts: { text: string; hit: boolean }[] = [];
  let from = 0;
  for (;;) {
    const at = lower.indexOf(n, from);
    if (at < 0) {
      parts.push({ text: text.slice(from), hit: false });
      return parts;
    }
    if (at > from) parts.push({ text: text.slice(from, at), hit: false });
    parts.push({ text: text.slice(at, at + n.length), hit: true });
    from = at + n.length;
  }
}

const wrap = usePersistedRef<boolean>("scripts.log.wrap", true);

function toggleSearch() {
  searchOpen.value = !searchOpen.value;
  if (!searchOpen.value) query.value = "";
}

const bodyEl = ref<HTMLElement | null>(null);
const follow = ref(true);

function onScroll() {
  const el = bodyEl.value;
  if (el) {
    follow.value = el.scrollHeight - el.scrollTop - el.clientHeight < 24;
  }
}

watch(
  () => [output.value.stdout.length, output.value.stderr.length],
  async () => {
    if (!follow.value) return;
    await nextTick();
    const el = bodyEl.value;
    if (el) el.scrollTop = el.scrollHeight;
  },
);

// 新一轮运行从头看
watch(
  () => props.running,
  (isRunning) => {
    if (isRunning) follow.value = true;
  },
);

// 历史里那次输出不会再增长，回看时从头看；回到最新输出时贴底
watch(
  () => props.snapshot,
  async (snapshot) => {
    follow.value = true;
    await nextTick();
    const el = bodyEl.value;
    if (el) el.scrollTop = snapshot ? 0 : el.scrollHeight;
  },
);

/** 复制与另存用的正文：只有进程的输出，不带标题行 */
function rawText(): string {
  const { stdout, stderr } = output.value;
  if (!stdout) return stderr;
  return `${stdout}${stdout.endsWith("\n") ? "" : "\n"}${stderr}`;
}

async function copyCommand() {
  if (!command.value) return;
  try {
    await navigator.clipboard.writeText(command.value);
    success(t("scripts.commandCopied"));
  } catch {
    /* 剪贴板不可用时静默 */
  }
}

async function copyOutput() {
  try {
    await navigator.clipboard.writeText(rawText());
    success(t("scripts.outputCopied"));
  } catch {
    /* 剪贴板不可用时静默 */
  }
}

async function saveOutput() {
  try {
    const path = await save({
      defaultPath: `${props.fileName || "output"}.txt`,
      filters: [{ name: "Text", extensions: ["txt"] }],
    });
    if (!path) return;
    await writeTextFile(path, rawText());
    success(t("scripts.outputSaved"));
  } catch (err) {
    report(err);
  }
}
</script>

<template>
  <div class="log-body">
    <div class="toolbar">
      <template v-if="snapshot">
        <span class="snapshot-note">
          {{ t("scripts.snapshotBanner", { time: formatRunTime(snapshot.record.startedAt) }) }}
        </span>
        <AppButton variant="ghost" type="button" @click="emit('closeSnapshot')">
          {{ t("scripts.snapshotBack") }}
        </AppButton>
      </template>
      <template v-else>
        <span class="command-label">{{ t("scripts.commandLabel") }}</span>
        <code class="command-text" :title="command">{{ command }}</code>
        <AppButton variant="ghost" type="button" :disabled="!command" @click="copyCommand">
          {{ t("scripts.copyCommand") }}
        </AppButton>
      </template>
      <span class="spacer" />
      <AppInput
        v-if="searchOpen"
        v-model="query"
        class="search"
        type="text"
        :placeholder="t('scripts.logSearchPlaceholder')"
        :aria-label="t('scripts.logSearch')"
      />
      <AppButton
        variant="ghost"
        icon
        type="button"
        :label="t('scripts.logSearch')"
        :aria-pressed="searchOpen"
        :class="{ active: searchOpen }"
        @click="toggleSearch"
      >
        <AppIcon name="search" />
      </AppButton>
      <AppButton
        variant="ghost"
        icon
        type="button"
        :label="wrap ? t('scripts.logWrapOn') : t('scripts.logWrapOff')"
        :aria-pressed="wrap"
        :class="{ active: wrap }"
        @click="wrap = !wrap"
      >
        <AppIcon name="wrap" />
      </AppButton>
      <AppButton
        variant="ghost"
        icon
        type="button"
        :label="t('scripts.copyOutput')"
        :disabled="!hasOutput"
        @click="copyOutput"
      >
        <AppIcon name="copy" />
      </AppButton>
      <AppButton
        variant="ghost"
        icon
        type="button"
        :label="t('scripts.saveOutput')"
        :disabled="!hasOutput"
        @click="saveOutput"
      >
        <AppIcon name="save" />
      </AppButton>
    </div>
    <p v-if="truncationText" class="notice">{{ truncationText }}</p>
    <p v-else-if="overflow > 0" class="notice">
      {{ t("scripts.logTooManyLines", { shown: COLOR_LINE_LIMIT, hidden: overflow }) }}
    </p>
    <div
      ref="bodyEl"
      class="body"
      :class="{ 'no-wrap': !wrap }"
      data-scrollbar="thin"
      @scroll.passive="onScroll"
    >
      <template v-if="visible.length">
        <div
          v-for="(line, index) in visible"
          :key="index"
          class="line"
          :class="{ stderr: line.stderr, heading: line.heading }"
        >
          <template v-for="(part, partIndex) in segments(line.text)" :key="partIndex">
            <mark v-if="part.hit">{{ part.text }}</mark>
            <template v-else>{{ part.text }}</template>
          </template>
        </div>
        <!-- 尾部的换行、不换行与字体都继承 .body，不用再包一层 -->
        <template v-if="overflowText !== null">{{ overflowText }}</template>
      </template>
      <template v-else>{{ placeholder }}</template>
    </div>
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

.toolbar {
  display: flex;
  align-items: center;
  gap: var(--space-1);
  padding: var(--space-1) var(--space-2) var(--space-1) var(--space-3);
  border-bottom: 1px solid var(--glass-control-border);
  min-width: 0;
}

.toolbar :deep(.btn:not(.icon)) {
  min-height: 26px;
  padding: 0 var(--space-2);
  font-size: var(--text-xs, 12px);
}

.toolbar :deep(.btn.icon.active) {
  color: var(--accent);
}

.spacer {
  flex: 1;
}

.command-label {
  font-size: var(--text-xs, 12px);
  color: var(--text-muted);
  white-space: nowrap;
}

.command-text {
  flex-shrink: 1;
  min-width: 0;
  max-width: 40%;
  font-family: var(--font-mono);
  font-size: 12px;
  color: var(--text-muted);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.snapshot-note {
  font-size: var(--text-sm);
  color: var(--text-muted);
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.search {
  width: 160px;
}

.notice {
  margin: 0;
  padding: var(--space-1) var(--space-3);
  font-size: var(--text-sm);
  color: var(--warning);
  background: color-mix(in srgb, var(--warning) 10%, var(--paper));
  border-bottom: 1px solid var(--glass-control-border);
}

.body {
  flex: 1;
  min-height: 0;
  padding: var(--space-3);
  overflow: auto;
  font-family: var(--font-mono);
  font-size: 12.5px;
  line-height: 1.5;
  white-space: pre-wrap;
  word-break: break-word;
}

.body.no-wrap {
  white-space: pre;
}

.line {
  min-height: 1.5em;
}

.line.stderr {
  color: var(--danger);
}

.line.heading {
  margin-top: var(--space-2);
  color: var(--text-muted);
}

mark {
  color: inherit;
  background: color-mix(in srgb, var(--warning) 45%, transparent);
  border-radius: 3px;
}
</style>
