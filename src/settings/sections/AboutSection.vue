<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { useI18n } from "vue-i18n";
import { getVersion } from "@tauri-apps/api/app";
import { openUrl } from "@tauri-apps/plugin-opener";

import AppButton from "@/components/common/AppButton.vue";
import AppConfirm from "@/components/common/AppConfirm.vue";
import { useMessageStore } from "@/composables/messageStore";
import { RELEASES_URL, useUpdaterStore } from "@/composables/updaterStore";
import { prepareUpdateInstall } from "@/platform/updatePrepare";
import { useExitStore } from "@/shell/exitStore";
import { formatAppError } from "@/utils/error";

const { t } = useI18n();
const updater = useUpdaterStore();
const exit = useExitStore();
const { error } = useMessageStore();

const appVersion = ref("");
const confirmOpen = ref(false);
const confirmMessage = ref("");

const busy = computed(() => updater.status === "checking" || updater.status === "installing");

const failureText = computed(() => {
  const failure = updater.failure;
  if (!failure) {
    return "";
  }
  const key =
    failure.stage === "check" ? "settings.updateCheckFailed" : "settings.updateInstallFailed";
  return t(key, { detail: failure.detail });
});

const progress = computed(() => {
  if (updater.total) {
    return `${Math.floor((updater.downloaded / updater.total) * 100)}%`;
  }
  return `${(updater.downloaded / 1024 / 1024).toFixed(1)} MB`;
});

const statusText = computed(() => {
  switch (updater.status) {
    case "checking":
      return t("settings.updateChecking");
    case "installing":
      return t("settings.updateInstalling", { progress: progress.value });
    case "upToDate":
      return t("settings.updateUpToDate");
    case "available": {
      const time = Date.parse(updater.date);
      const date = Number.isNaN(time) ? "" : ` · ${new Date(time).toLocaleDateString()}`;
      return t("settings.updateAvailable", { version: updater.version }) + date;
    }
    case "error":
      return failureText.value;
    default:
      return t("settings.updateIdle");
  }
});

function report(err: unknown) {
  error(formatAppError(err, (key) => t(key)));
}

onMounted(() => {
  void getVersion()
    .then((version) => {
      appVersion.value = version;
    })
    .catch(report);
  void updater.refreshInstallable().catch(report);
});

async function askInstall() {
  // 点下去才取会中断的东西：工具的 store 在关闭后会重建，提前取会读到旧实例
  let reasons: string[];
  try {
    reasons = await exit.reasons();
  } catch (err) {
    report(err);
    return;
  }
  confirmMessage.value = [
    ...reasons,
    t("settings.updateConfirmMessage", { version: updater.version }),
  ].join("\n");
  confirmOpen.value = true;
}

async function confirmInstall() {
  confirmOpen.value = false;
  // 收尾排在下载之后：下载失败时，运行中的任务和终端原样保留
  await updater.install(prepareUpdateInstall);
}

async function openReleases() {
  try {
    await openUrl(RELEASES_URL);
  } catch (err) {
    report(err);
  }
}
</script>

<template>
  <section class="about-section glass">
    <div class="head">
      <h2>{{ t("settings.aboutTitle") }}</h2>
      <span v-if="appVersion" class="version">{{
        t("settings.aboutVersion", { version: appVersion })
      }}</span>
    </div>

    <p class="status">{{ statusText }}</p>

    <template v-if="updater.status === 'available'">
      <div class="actions">
        <AppButton v-if="updater.installedBuild !== false" @click="askInstall">
          {{ t("settings.updateInstall") }}
        </AppButton>
        <AppButton variant="ghost" @click="openReleases">
          {{ t("settings.updateReleases") }}
        </AppButton>
      </div>
      <p v-if="updater.installedBuild === false" class="hint">{{ t("settings.updatePortable") }}</p>
      <details v-if="updater.notes" class="notes">
        <summary>{{ t("settings.updateNotes") }}</summary>
        <pre data-scrollbar="thin">{{ updater.notes }}</pre>
      </details>
    </template>

    <p v-if="updater.status !== 'error' && failureText" class="failure">{{ failureText }}</p>

    <div class="actions">
      <AppButton variant="ghost" :disabled="busy" @click="updater.check()">
        {{ t("settings.updateCheck") }}
      </AppButton>
    </div>

    <AppConfirm
      :open="confirmOpen"
      :title="t('settings.updateConfirmTitle')"
      :message="confirmMessage"
      :confirm-label="t('settings.updateInstall')"
      @confirm="confirmInstall"
      @cancel="confirmOpen = false"
    />
  </section>
</template>

<style scoped>
.about-section {
  /* 其余面板靠自身的外边距隔开；调试面板原本排在末位、不留下边距 */
  margin-top: var(--space-4);
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
  padding: var(--space-4);
  border-radius: var(--radius);
  box-shadow: var(--glass-edge-shadow), var(--shadow-panel);
}

.head {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  gap: var(--space-3);
  flex-wrap: wrap;
}

h2 {
  margin: 0;
  font-size: var(--text-base);
  font-weight: var(--font-weight-title);
  color: var(--text);
}

.version,
.hint {
  margin: 0;
  color: var(--text-muted);
  font-size: var(--text-md);
  line-height: 1.45;
}

.status {
  margin: 0;
  font-size: var(--text-md);
  line-height: 1.45;
}

.actions {
  display: flex;
  gap: var(--space-2);
  flex-wrap: wrap;
}

.failure {
  margin: 0;
  color: var(--danger);
  font-size: var(--text-md);
  line-height: 1.45;
  word-break: break-word;
}

.notes summary {
  cursor: pointer;
  font-size: var(--text-md);
  color: var(--text);
}

.notes pre {
  margin: var(--space-2) 0 0;
  max-height: 240px;
  overflow: auto;
  padding: var(--space-3);
  border-radius: var(--radius);
  border: 1px solid var(--glass-control-border);
  background: var(--paper);
  font-family: inherit;
  font-size: var(--text-md);
  line-height: 1.45;
  white-space: pre-wrap;
  word-break: break-word;
}
</style>
