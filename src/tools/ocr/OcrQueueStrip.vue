<script setup lang="ts">
/** 图片队列条带：多张图按顺序识别。点某一张，画布与结果面板切过去，不重新识别。 */
import { convertFileSrc } from "@tauri-apps/api/core";
import { storeToRefs } from "pinia";
import { computed } from "vue";
import { useI18n } from "vue-i18n";

import AppButton from "@/components/common/AppButton.vue";
import { useOcrStore, type QueueStatus } from "@/tools/ocr/ocrStore";
import { vTip } from "@/components/common/tooltip";

const { t } = useI18n();
const { queue, queuePaused, queueSummary, imagePath } = storeToRefs(useOcrStore());
const {
  pauseQueue,
  resumeQueue,
  cancelQueue,
  removeQueueItem,
  retryQueueItem,
  showQueueItem,
  exportQueue,
} = useOcrStore();

const running = computed(() => queueSummary.value.running > 0);
const unfinished = computed(() => running.value || queueSummary.value.pending > 0);

function statusLabel(status: QueueStatus): string {
  return t(`ocr.queueStatus.${status}`);
}
</script>

<template>
  <section class="queue glass glass-soft" :aria-label="t('ocr.queueTitle')">
    <div class="queue-head">
      <span class="queue-title">
        {{ t("ocr.queueTitle") }}
        <span class="count">
          {{
            t("ocr.queueProgress", {
              done: queueSummary.done + queueSummary.failed,
              total: queueSummary.total,
            })
          }}
        </span>
      </span>
      <div class="queue-actions">
        <AppButton v-if="queuePaused" variant="ghost" :disabled="!unfinished" @click="resumeQueue">
          {{ t("ocr.queueResume") }}
        </AppButton>
        <AppButton v-else variant="ghost" :disabled="!unfinished" @click="pauseQueue">
          {{ t("ocr.queuePause") }}
        </AppButton>
        <AppButton variant="ghost" :disabled="!unfinished" @click="cancelQueue">
          {{ t("ocr.queueCancelAll") }}
        </AppButton>
        <AppButton variant="ghost" :disabled="!queueSummary.done" @click="exportQueue('merged')">
          {{ t("ocr.queueExportMerged") }}
        </AppButton>
        <AppButton variant="ghost" :disabled="!queueSummary.done" @click="exportQueue('separate')">
          {{ t("ocr.queueExportSeparate") }}
        </AppButton>
      </div>
    </div>

    <ul class="queue-list" data-scrollbar="thin">
      <li
        v-for="item in queue"
        :key="item.id"
        :class="{ active: item.path === imagePath, [item.status]: true }"
      >
        <button
          type="button"
          class="thumb"
          v-tip="item.status === 'failed' ? (item.error ?? item.name) : item.name"
          :aria-label="item.name"
          @click="showQueueItem(item.id)"
        >
          <img :src="convertFileSrc(item.path)" alt="" draggable="false" />
          <span class="badge">{{ statusLabel(item.status) }}</span>
        </button>
        <button
          v-if="item.status === 'failed'"
          type="button"
          class="row-btn"
          v-tip="t('ocr.retry')"
          :aria-label="t('ocr.retry')"
          @click="retryQueueItem(item.id)"
        >
          ↻
        </button>
        <button
          type="button"
          class="row-btn"
          v-tip="t('ocr.queueRemove')"
          :aria-label="t('ocr.queueRemove')"
          @click="removeQueueItem(item.id)"
        >
          ×
        </button>
      </li>
    </ul>
  </section>
</template>

<style scoped>
.queue {
  flex-shrink: 0;
  margin: var(--space-2) var(--space-2) 0;
  padding: var(--space-2) var(--space-3);
  border-radius: var(--radius);
}

.queue-head {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-2);
  margin-bottom: var(--space-2);
}

.queue-title {
  font-size: var(--text-md);
  font-weight: var(--font-weight-title);
  color: var(--text);
}

.count {
  margin-left: var(--space-2);
  color: var(--text-muted);
  font-size: var(--text-sm);
  font-variant-numeric: tabular-nums;
}

.queue-actions {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-1);
}

.queue-list {
  list-style: none;
  margin: 0;
  padding: 0;
  display: flex;
  gap: var(--space-2);
  overflow-x: auto;
}

.queue-list li {
  position: relative;
  flex-shrink: 0;
  display: flex;
  gap: 2px;
  align-items: center;
}

.queue-list li.active .thumb {
  outline: 2px solid var(--focus-ring);
  outline-offset: 1px;
}

.thumb {
  appearance: none;
  position: relative;
  display: block;
  width: 72px;
  height: 52px;
  padding: 0;
  border: 0;
  border-radius: var(--radius);
  background: var(--paper);
  overflow: hidden;
  cursor: pointer;
}

.thumb img {
  width: 100%;
  height: 100%;
  object-fit: cover;
}

.queue-list li.failed .thumb img {
  opacity: 0.45;
}

.badge {
  position: absolute;
  left: 0;
  right: 0;
  bottom: 0;
  padding: 1px 0;
  background: color-mix(in srgb, var(--paper) 85%, transparent);
  color: var(--text-muted);
  font-size: var(--text-xs);
  line-height: 1.4;
  text-align: center;
}

.queue-list li.running .badge {
  color: var(--accent-text);
}

.queue-list li.failed .badge {
  color: var(--danger);
}

.row-btn {
  appearance: none;
  width: 20px;
  height: 20px;
  padding: 0;
  border: 0;
  border-radius: 4px;
  background: transparent;
  color: var(--text-muted);
  font-size: var(--text-md);
  line-height: 1;
  cursor: pointer;
}

.row-btn:hover {
  background: color-mix(in srgb, var(--text) 10%, transparent);
  color: var(--text);
}

.row-btn:focus-visible,
.thumb:focus-visible {
  outline: 2px solid var(--focus-ring);
  outline-offset: 1px;
}
</style>
