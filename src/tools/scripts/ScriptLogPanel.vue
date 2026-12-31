<script setup lang="ts">
/** 运行日志内容：工具条 + 输出区。运行中显示流式预览，结束后以完整结果为准，
 *  或显示从历史里打开的那次输出；贴底时自动跟随新输出，用户上滚后不抢滚动，
 *  右下角给「回到底部」。输出里的 ANSI 颜色解成样式片段渲染，复制 / 另存用剥离后的纯文本。
 *  面板高度/标签头由 ScriptBottomPanel 承担。 */

import { storeToRefs } from "pinia";
import { computed, nextTick, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { save } from "@tauri-apps/plugin-dialog";

import type { OutputTruncation } from "@/api/types";
import { copyTextToClipboard } from "@/api/clipboard";
import { writeTextFile } from "@/api/files";
import AppButton from "@/components/common/AppButton.vue";
import AppIcon from "@/components/common/AppIcon.vue";
import AppInput from "@/components/common/AppInput.vue";
import { ansiPalette } from "@/components/terminal/terminalTheme";
import { useAppearanceStore } from "@/composables/appearanceStore";
import { useMessageStore } from "@/composables/messageStore";
import { usePersistedRef } from "@/composables/usePersistedRef";
import { ansiCssVars, type AnsiSpan, stripAnsi, styledLines } from "@/tools/scripts/ansi";
import { formatRunTime } from "@/tools/scripts/runFormat";
import { type RunSnapshot, useScriptRunStore } from "@/tools/scripts/scriptRunStore";
import { keyHint } from "@/utils/keyHint";
import { vTip } from "@/components/common/tooltip";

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
  spans: AnsiSpan[];
  /** 去掉样式后的整行文字：过滤、复制与超长输出的尾段用 */
  text: string;
  stderr: boolean;
  heading: boolean;
}

/** 16 色随明暗主题取值，与终端共用一套色板：以 --ansi-* 变量挂在根元素上，片段样式里引用 */
const { appearance } = storeToRefs(useAppearanceStore());
const ansiStyle = computed(() => ansiCssVars(ansiPalette(appearance.value?.resolved ?? "light")));

/** 按输出源各自解析：搜索词变化时不用重新解 ANSI */
const stdoutSpans = computed(() => styledLines(output.value.stdout));
const stderrSpans = computed(() => styledLines(output.value.stderr));

function linesOf(spans: AnsiSpan[][], stderr: boolean): Line[] {
  return spans.map((parts) => ({
    spans: parts,
    text: parts.map((part) => part.text).join(""),
    stderr,
    heading: false,
  }));
}

function heading(text: string): Line {
  return { spans: [], text, stderr: false, heading: true };
}

/** 两路都有输出时各加一个标题行分开；只有一路时不用标题，颜色已经说明了是哪路 */
const allLines = computed<Line[]>(() => {
  const lines: Line[] = [];
  const out = stdoutSpans.value;
  const err = stderrSpans.value;
  const both = out.length > 0 && err.length > 0;
  if (out.length) {
    if (both) lines.push(heading(t("scripts.logStdout")));
    lines.push(...linesOf(out, false));
  }
  if (err.length) {
    if (both) lines.push(heading(""), heading(t("scripts.logStderr")));
    lines.push(...linesOf(err, true));
  }
  return lines;
});

const searchOpen = ref(false);
const query = ref("");
// 面板常驻（v-show）：换个脚本就把搜索词清掉，别拿旧词去滤新脚本的输出
watch(
  () => props.scriptId,
  () => {
    query.value = "";
  },
);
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

interface Part {
  text: string;
  hit: boolean;
  css?: string;
}

/** 一行切成要渲染的片段：有搜索词时在每个样式片段内部按命中切分，颜色不丢 */
function partsOf(line: Line): Part[] {
  if (line.heading) return [{ text: line.text, hit: false }];
  const n = needle.value;
  if (!n) return line.spans.map((span) => ({ ...span, hit: false }));
  const parts: Part[] = [];
  for (const span of line.spans) {
    const lower = span.text.toLowerCase();
    let from = 0;
    for (;;) {
      const at = lower.indexOf(n, from);
      if (at < 0) {
        if (from < span.text.length)
          parts.push({ text: span.text.slice(from), hit: false, css: span.css });
        break;
      }
      if (at > from) parts.push({ text: span.text.slice(from, at), hit: false, css: span.css });
      parts.push({ text: span.text.slice(at, at + n.length), hit: true, css: span.css });
      from = at + n.length;
    }
  }
  return parts;
}

const wrap = usePersistedRef<boolean>("scripts.log.wrap", true);

function toggleSearch() {
  searchOpen.value = !searchOpen.value;
  if (!searchOpen.value) query.value = "";
}

const searchEl = ref<{ $el?: HTMLInputElement } | null>(null);

/** 页面级 Ctrl+F：打开搜索并把焦点交给搜索框 */
async function focusSearch() {
  searchOpen.value = true;
  await nextTick();
  searchEl.value?.$el?.focus();
}

const bodyEl = ref<HTMLElement | null>(null);
const follow = ref(true);
/** 上滚之后新来的行数：给「回到底部」按钮提示 */
const unseen = ref(0);

function onScroll() {
  const el = bodyEl.value;
  if (!el) return;
  follow.value = el.scrollHeight - el.scrollTop - el.clientHeight < 24;
  if (follow.value) unseen.value = 0;
}

watch(
  () => allLines.value.length,
  (count, prev) => {
    // 只在运行中累计：结束时输出从预览换成完整结果，行数的突变不算「新输出」
    if (!follow.value && props.running && count > prev) unseen.value += count - prev;
  },
);

const showJump = computed(() => !follow.value && (props.running || unseen.value > 0));

function jumpToBottom() {
  follow.value = true;
  unseen.value = 0;
  const el = bodyEl.value;
  if (el) el.scrollTop = el.scrollHeight;
}

defineExpose({ focusSearch });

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
    if (!isRunning) return;
    follow.value = true;
    unseen.value = 0;
  },
);

// 历史里那次输出不会再增长，回看时从头看；回到最新输出时贴底
watch(
  () => props.snapshot,
  async (snapshot) => {
    follow.value = true;
    unseen.value = 0;
    await nextTick();
    const el = bodyEl.value;
    if (el) el.scrollTop = snapshot ? 0 : el.scrollHeight;
  },
);

/** 复制与另存用的正文：只有进程的输出，不带标题行和转义序列 */
function rawText(): string {
  const { stdout, stderr } = output.value;
  const out = stripAnsi(stdout);
  const err = stripAnsi(stderr);
  if (!out) return err;
  return `${out}${stdout.endsWith("\n") ? "" : "\n"}${err}`;
}

async function copyCommand() {
  if (!command.value) return;
  try {
    await copyTextToClipboard(command.value);
    success(t("scripts.commandCopied"));
  } catch (err) {
    report(err);
  }
}

async function copyOutput() {
  if (!hasOutput.value) return;
  try {
    await copyTextToClipboard(rawText());
    success(t("scripts.outputCopied"));
  } catch (err) {
    report(err);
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
  <div class="log-body" :style="ansiStyle">
    <div class="toolbar">
      <template v-if="snapshot">
        <span class="snapshot-note">
          {{ t("scripts.snapshotBanner", { time: formatRunTime(snapshot.record.startedAt) }) }}
        </span>
        <AppButton variant="ghost" type="button" @click="emit('closeSnapshot')">
          {{ t("scripts.snapshotBack") }}
        </AppButton>
      </template>
      <!-- 运行中没有等效命令（结束后才有）：这一组先不占位 -->
      <template v-else-if="command">
        <span class="command-label">{{ t("scripts.commandLabel") }}</span>
        <code class="command-text" v-tip="command">{{ command }}</code>
        <AppButton variant="ghost" type="button" @click="copyCommand">
          {{ t("scripts.copyCommand") }}
        </AppButton>
      </template>
      <span class="spacer" />
      <AppInput
        v-if="searchOpen"
        ref="searchEl"
        v-model="query"
        class="search"
        type="text"
        :placeholder="t('scripts.logSearchPlaceholder')"
        :aria-label="keyHint(t('scripts.logSearch'), 'Ctrl+F')"
        @keydown.esc.prevent="toggleSearch"
      />
      <AppButton
        variant="ghost"
        icon
        type="button"
        :label="keyHint(t('scripts.logSearch'), 'Ctrl+F')"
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
          <template v-for="(part, partIndex) in partsOf(line)" :key="partIndex">
            <mark v-if="part.hit" :style="part.css">{{ part.text }}</mark>
            <span v-else-if="part.css" :style="part.css">{{ part.text }}</span>
            <template v-else>{{ part.text }}</template>
          </template>
        </div>
        <!-- 尾部的换行、不换行与字体都继承 .body，不用再包一层 -->
        <template v-if="overflowText !== null">{{ overflowText }}</template>
      </template>
      <template v-else>{{ placeholder }}</template>
    </div>
    <Transition name="fade">
      <AppButton v-if="showJump" class="jump" variant="ghost" type="button" @click="jumpToBottom">
        <AppIcon name="chevronDown" :size="14" />
        {{ unseen > 0 ? t("scripts.logNewLines", { count: unseen }) : t("scripts.logJumpBottom") }}
      </AppButton>
    </Transition>
  </div>
</template>

<style scoped>
.log-body {
  position: relative;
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
  font-size: var(--text-sm);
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

/* 浮在输出区右下角；选择器带上 .log-body 是为了压过 AppButton 自己的 position: relative */
.log-body .jump {
  position: absolute;
  right: var(--space-3);
  bottom: var(--space-2);
  min-height: 26px;
  padding: 2px var(--space-2);
  font-size: var(--text-xs, 12px);
  display: inline-flex;
  align-items: center;
  gap: 4px;
  box-shadow: var(--shadow-menu);
}
</style>
