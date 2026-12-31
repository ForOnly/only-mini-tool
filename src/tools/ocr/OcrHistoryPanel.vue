<script setup lang="ts">
/** 识别历史面板：按全文搜、重新打开、换引擎重识别、复制、删除。点一条，画布与结果面板切过去。 */
import { convertFileSrc } from "@tauri-apps/api/core";
import { storeToRefs } from "pinia";
import { computed, ref, watch } from "vue";
import { useI18n } from "vue-i18n";

import { clearOcrHistory, deleteOcrHistory, listOcrHistory } from "@/api/ocr";
import type { OcrHistoryEntry } from "@/api/types";
import AppButton from "@/components/common/AppButton.vue";
import AppConfirm from "@/components/common/AppConfirm.vue";
import AppIcon from "@/components/common/AppIcon.vue";
import { useMessageStore } from "@/composables/messageStore";
import { copyTextToClipboard } from "@/tools/ocr/copyText";
import { useOcrStore } from "@/tools/ocr/ocrStore";
import { useOcrSettingsStore } from "@/tools/ocr/ocrSettingsStore";
import { formatUtcStamp } from "@/utils/dateTime";
import { formatAppError } from "@/utils/error";
import { vTip } from "@/components/common/tooltip";

/** 一次最多列这么多条；保留策略默认 200 条 */
const HISTORY_LIMIT = 200;

const props = defineProps<{ open: boolean }>();
const emit = defineEmits<{ close: [] }>();

const { t, te } = useI18n();
const { success, error } = useMessageStore();
const { historyId } = storeToRefs(useOcrStore());
const { showHistoryEntry, runRecognize } = useOcrStore();
const settings = useOcrSettingsStore();

const entries = ref<OcrHistoryEntry[]>([]);
const search = ref("");
const loading = ref(false);
const clearing = ref(false);
/** 缩略图还没生成出来时退回显示原图 */
const fullSize = ref(new Set<number>());

let searchTimer: ReturnType<typeof setTimeout> | null = null;
let loadSeq = 0;

/** 缩略图的文件名规则与后端一致：原图去掉扩展名，加 `-thumb.png` */
function thumbPath(imagePath: string): string {
  return imagePath.replace(/\.[^.\\/]+$/, "") + "-thumb.png";
}

function imageUrl(entry: OcrHistoryEntry): string {
  return convertFileSrc(
    fullSize.value.has(entry.id) ? entry.imagePath : thumbPath(entry.imagePath),
  );
}

function engineLabel(id: string): string {
  const key = settings.engineLabelKey(id);
  return te(key) ? t(key) : id;
}

async function load(): Promise<void> {
  const seq = ++loadSeq;
  loading.value = true;
  try {
    const found = await listOcrHistory({ search: search.value, limit: HISTORY_LIMIT });
    if (seq === loadSeq) {
      entries.value = found;
    }
  } catch (err) {
    error(formatAppError(err, t));
  } finally {
    if (seq === loadSeq) {
      loading.value = false;
    }
  }
}

watch(
  () => props.open,
  (open) => {
    if (open) {
      search.value = "";
      void load();
    }
  },
  { immediate: true },
);

// 新的识别入库后列表跟着更新
watch(historyId, () => {
  if (props.open) {
    void load();
  }
});

watch(search, () => {
  if (searchTimer !== null) {
    clearTimeout(searchTimer);
  }
  searchTimer = setTimeout(() => void load(), 250);
});

const empty = computed(() => !loading.value && entries.value.length === 0);

function openEntry(entry: OcrHistoryEntry) {
  showHistoryEntry(entry);
}

/** 换引擎重识别：先把这条显示出来，再用当前引擎跑一遍 */
async function recognizeAgain(entry: OcrHistoryEntry) {
  showHistoryEntry(entry);
  await runRecognize();
}

async function onCopy(entry: OcrHistoryEntry) {
  try {
    await copyTextToClipboard(entry.text);
    success(t("ocr.copied"));
  } catch {
    error(t("ocr.copyFailed"));
  }
}

async function onDelete(entry: OcrHistoryEntry) {
  try {
    await deleteOcrHistory(entry.id);
    // 正在看的就是这一条：图与结果留着，只是以后不再出现在历史里
    if (historyId.value === entry.id) {
      historyId.value = null;
    }
    await load();
  } catch (err) {
    error(formatAppError(err, t));
  }
}

function onImgError(entry: OcrHistoryEntry) {
  const next = new Set(fullSize.value);
  next.add(entry.id);
  fullSize.value = next;
}

async function clearHistory(): Promise<void> {
  clearing.value = false;
  try {
    await clearOcrHistory();
    historyId.value = null;
    await load();
    success(t("settings.ocrHistoryCleared"));
  } catch (err) {
    error(formatAppError(err, t));
  }
}
</script>

<template>
  <Transition name="pop">
    <aside v-if="open" class="history glass glass-strong" :aria-label="t('ocr.historyTitle')">
      <header class="head">
        <h3>{{ t("ocr.historyTitle") }}</h3>
        <AppButton variant="ghost" icon :label="t('common.close')" @click="emit('close')">
          <AppIcon name="close" />
        </AppButton>
      </header>
      <input
        v-model="search"
        type="search"
        class="search"
        :placeholder="t('ocr.historySearch')"
        :aria-label="t('ocr.historySearch')"
      />
      <p v-if="!settings.historyEnabled" class="hint">{{ t("ocr.historyDisabled") }}</p>

      <p v-if="loading && !entries.length" class="hint empty-hint">{{ t("common.loading") }}</p>

      <ul v-else-if="!empty" class="list" data-scrollbar="thin">
        <li v-for="entry in entries" :key="entry.id" :class="{ active: entry.id === historyId }">
          <button
            type="button"
            class="entry"
            v-tip="t('ocr.historyOpen')"
            @click="openEntry(entry)"
          >
            <img
              class="thumb"
              :src="imageUrl(entry)"
              alt=""
              draggable="false"
              @error="onImgError(entry)"
            />
            <span class="body">
              <span class="text" v-tip="entry.text">{{
                entry.text || t("ocr.historyNoText")
              }}</span>
              <span class="meta">
                {{ formatUtcStamp(entry.createdAt) }} · {{ engineLabel(entry.engine) }} ·
                {{ t(`ocr.source.${entry.source}`) }}
              </span>
            </span>
          </button>
          <div class="row-actions">
            <button
              type="button"
              class="row-btn"
              v-tip="t('ocr.historyRecognizeAgain')"
              :aria-label="t('ocr.historyRecognizeAgain')"
              @click="recognizeAgain(entry)"
            >
              <AppIcon name="refresh" :size="14" />
            </button>
            <button
              type="button"
              class="row-btn"
              v-tip="t('ocr.copyAll')"
              :aria-label="t('ocr.copyAll')"
              :disabled="!entry.text"
              @click="onCopy(entry)"
            >
              <AppIcon name="copy" :size="14" />
            </button>
            <button
              type="button"
              class="row-btn danger"
              v-tip="t('common.delete')"
              :aria-label="t('common.delete')"
              @click="onDelete(entry)"
            >
              <AppIcon name="close" :size="14" />
            </button>
          </div>
        </li>
      </ul>
      <p v-else class="hint empty-hint">{{ t("ocr.historyEmpty") }}</p>

      <footer v-if="entries.length" class="foot">
        <AppButton variant="ghost" @click="clearing = true">
          {{ t("settings.ocrHistoryClear") }}
        </AppButton>
      </footer>

      <AppConfirm
        :open="clearing"
        :title="t('settings.ocrHistoryClear')"
        :message="t('settings.ocrHistoryClearConfirm')"
        :confirm-label="t('settings.ocrHistoryClear')"
        :cancel-label="t('common.cancel')"
        @confirm="clearHistory"
        @cancel="clearing = false"
      />
    </aside>
  </Transition>
</template>

<style scoped>
.pop-enter-active {
  transition:
    opacity var(--motion-enter),
    transform var(--motion-enter);
}

/* 离场时面板还在文档里，别让它挡住下面的点击 */
.pop-leave-active {
  transition: opacity var(--motion-exit);
  pointer-events: none;
}

.pop-enter-from {
  opacity: 0;
  transform: translateY(-4px);
}

.pop-leave-to {
  opacity: 0;
}

.history {
  position: absolute;
  top: var(--space-2);
  right: var(--space-2);
  bottom: var(--space-2);
  z-index: 6;
  width: min(360px, calc(100% - var(--space-2) * 2));
  display: flex;
  flex-direction: column;
  padding: var(--space-2);
  border-radius: var(--radius);
  box-shadow: var(--glass-edge-shadow), var(--shadow-panel);
}

.head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: var(--space-2);
}

h3 {
  margin: 0;
  font-size: var(--text-md);
  font-weight: var(--font-weight-title);
  color: var(--text);
}

.search {
  height: 32px;
  margin-bottom: var(--space-2);
  padding-inline: var(--space-2);
  border: 1px solid var(--glass-control-border);
  border-radius: var(--radius);
  background: var(--paper);
  color: var(--text);
  font: inherit;
  font-size: var(--text-md);
}

.list {
  list-style: none;
  margin: 0;
  padding: 0;
  flex: 1;
  min-height: 0;
  overflow: auto;
}

.list li {
  display: flex;
  align-items: center;
  gap: var(--space-1);
  border-radius: var(--radius);
  transition: background-color var(--motion-fast);
}

.list li.active {
  background: color-mix(in srgb, var(--text) 8%, transparent);
}

.entry {
  appearance: none;
  flex: 1;
  min-width: 0;
  display: flex;
  align-items: center;
  gap: var(--space-2);
  padding: var(--space-1);
  border: 0;
  background: transparent;
  color: var(--text);
  font: inherit;
  text-align: left;
  cursor: pointer;
}

.entry:focus-visible,
.row-btn:focus-visible {
  outline: 2px solid var(--focus-ring);
  outline-offset: 1px;
}

.thumb {
  flex-shrink: 0;
  width: 48px;
  height: 36px;
  border-radius: 4px;
  background: var(--paper);
  object-fit: cover;
}

.body {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.text {
  display: -webkit-box;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 2;
  overflow: hidden;
  font-size: var(--text-sm);
  line-height: 1.35;
  overflow-wrap: anywhere;
}

.meta {
  color: var(--text-muted);
  font-size: var(--text-xs);
}

.row-actions {
  display: flex;
  flex-shrink: 0;
  opacity: 0;
  transition: opacity var(--motion-fast);
}

.list li:hover .row-actions,
.list li:focus-within .row-actions,
.list li.active .row-actions {
  opacity: 1;
}

.row-btn {
  appearance: none;
  width: 24px;
  height: 24px;
  padding: 0;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  border: 0;
  border-radius: 4px;
  background: transparent;
  color: var(--text-muted);
  font-size: var(--text-md);
  line-height: 1;
  cursor: pointer;
  transition:
    background-color var(--motion-fast),
    color var(--motion-fast),
    opacity var(--motion-fast);
}

.row-btn:hover {
  background: color-mix(in srgb, var(--text) 10%, transparent);
  color: var(--text);
}

.row-btn:disabled {
  opacity: 0.4;
  cursor: default;
}

.row-btn.danger:hover {
  color: var(--danger);
}

.hint {
  margin: var(--space-2);
  font-size: var(--text-sm);
  color: var(--text-muted);
}

/* 没有记录时占着列表的位置，文案落在面板正中 */
.empty-hint {
  flex: 1;
  display: grid;
  place-content: center;
  margin: 0;
  text-align: center;
}

.foot {
  padding-top: var(--space-2);
}
</style>
