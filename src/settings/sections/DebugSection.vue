<script setup lang="ts">
import { storeToRefs } from "pinia";
import { onMounted, ref } from "vue";
import { useI18n } from "vue-i18n";

import { openDevtools } from "@/api/debug";
import { clearAppLog, getLogsDir, openLogsDir, readAppLog } from "@/api/logs";
import AppButton from "@/components/common/AppButton.vue";
import AppConfirm from "@/components/common/AppConfirm.vue";
import { useDebugStore } from "@/composables/debugStore";
import { useMessageStore } from "@/composables/messageStore";
import { formatAppError } from "@/utils/error";

const { t } = useI18n();
const { debugEnabled } = storeToRefs(useDebugStore());
const { setDebugEnabled } = useDebugStore();
const { error } = useMessageStore();

const logText = ref("");
const logsPath = ref("");
const debugHint = ref<string | null>(null);
const busy = ref(false);
const confirmClear = ref(false);

function report(err: unknown) {
  error(formatAppError(err, t));
}

onMounted(() => {
  if (debugEnabled.value) {
    debugHint.value = t("settings.debugRestartHint");
    void refreshLogs();
  }
});

async function onDebugToggle(event: Event) {
  const checked = (event.target as HTMLInputElement).checked;
  try {
    await setDebugEnabled(checked);
    debugHint.value = checked ? t("settings.debugRestartHint") : null;
    if (checked) {
      await refreshLogs();
    } else {
      logText.value = "";
      logsPath.value = "";
    }
  } catch (err) {
    report(err);
  }
}

async function refreshLogs() {
  if (!debugEnabled.value) {
    return;
  }
  busy.value = true;
  try {
    logText.value = await readAppLog();
    logsPath.value = await getLogsDir();
  } catch (err) {
    report(err);
  } finally {
    busy.value = false;
  }
}

async function onClearLogs() {
  confirmClear.value = false;
  if (!debugEnabled.value) {
    return;
  }
  busy.value = true;
  try {
    await clearAppLog();
    await refreshLogs();
  } catch (err) {
    report(err);
  } finally {
    busy.value = false;
  }
}

async function onOpenLogsDir() {
  try {
    await openLogsDir();
  } catch (err) {
    report(err);
  }
}

async function onOpenDevtools() {
  busy.value = true;
  try {
    await openDevtools();
  } catch (err) {
    report(err);
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <div class="debug-section glass">
    <h2>{{ t("settings.section.debug") }}</h2>
    <label class="field check">
      <input type="checkbox" :checked="debugEnabled" @change="onDebugToggle" />
      <span>{{ t("settings.debugEnable") }}</span>
    </label>
    <p v-if="debugHint" class="hint">{{ debugHint }}</p>

    <div v-if="debugEnabled" class="debug-panel">
      <div class="debug-head">
        <h3>{{ t("settings.logsTitle") }}</h3>
        <div class="actions">
          <AppButton variant="ghost" :disabled="busy" @click="onOpenDevtools">
            {{ t("settings.debugOpenDevtools") }}
          </AppButton>
          <AppButton variant="ghost" :disabled="busy" @click="refreshLogs">
            {{ t("settings.logsRefresh") }}
          </AppButton>
          <AppButton variant="ghost" :disabled="busy" @click="onOpenLogsDir">
            {{ t("settings.logsOpenDir") }}
          </AppButton>
          <AppButton variant="ghost" :disabled="busy" @click="confirmClear = true">
            {{ t("settings.logsClear") }}
          </AppButton>
        </div>
      </div>
      <p v-if="logsPath" class="path">{{ logsPath }}</p>
      <pre class="log" data-scrollbar="thin">{{ logText || t("settings.logsEmpty") }}</pre>
    </div>

    <AppConfirm
      :open="confirmClear"
      :title="t('settings.logsClearTitle')"
      :message="t('settings.logsClearMessage')"
      :confirm-label="t('settings.logsClear')"
      :cancel-label="t('common.cancel')"
      danger
      @confirm="onClearLogs"
      @cancel="confirmClear = false"
    />
  </div>
</template>

<style scoped>
.debug-section {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
  padding: var(--space-4);
  border-radius: var(--radius);
  box-shadow: var(--glass-edge-shadow), var(--shadow-panel);
}

.field.check {
  display: flex;
  flex-direction: row;
  align-items: center;
  gap: var(--space-3);
  font-size: var(--text-md);
}

.hint {
  margin: 0;
  color: var(--text-muted);
  font-size: var(--text-sm);
  line-height: 1.45;
}

.debug-panel {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
}

.debug-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-3);
  flex-wrap: wrap;
}

h2,
h3 {
  margin: 0;
  font-weight: var(--font-weight-title);
  color: var(--text);
}

h2 {
  font-size: var(--text-base);
}

h3 {
  font-size: var(--text-md);
}

.actions {
  display: flex;
  gap: var(--space-2);
  flex-wrap: wrap;
}

.path {
  margin: 0;
  font-size: var(--text-xs);
  color: var(--text-muted);
  word-break: break-all;
}

.log {
  /* 全项目唯一真实滚动链：滚到底不甩到外层设置页 */
  overscroll-behavior: contain;
  margin: 0;
  max-height: 320px;
  overflow: auto;
  padding: var(--space-3);
  border-radius: var(--radius);
  border: 1px solid var(--glass-control-border);
  background: var(--paper);
  font-size: var(--text-xs);
  line-height: 1.45;
  white-space: pre-wrap;
  word-break: break-word;
}
</style>
