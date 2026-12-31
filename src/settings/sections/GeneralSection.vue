<script setup lang="ts">
/** 通用：关闭行为、开机自启、系统通知、启动器、退出应用。 */

import { computed, onMounted, ref } from "vue";
import { useI18n } from "vue-i18n";

import AppHelpTip from "@/components/common/AppHelpTip.vue";
import AppButton from "@/components/common/AppButton.vue";
import AppField from "@/components/common/AppField.vue";
import AppSelect, { type AppSelectOption } from "@/components/common/AppSelect.vue";
import { useAppSettingsStore, type CloseBehavior } from "@/composables/appSettingsStore";
import { useMessageStore } from "@/composables/messageStore";
import { useLauncherStore } from "@/platform/launcherStore";
import { notify } from "@/platform/notifications";
import { useTrayStore } from "@/platform/trayStore";
import type { SettingField } from "@/settings/sections";
import { useExitStore } from "@/shell/exitStore";

const NOTIFY_ITEMS: { flag: "script" | "ocr" | "update"; key: string }[] = [
  { flag: "script", key: "settings.notifyScript" },
  { flag: "ocr", key: "settings.notifyOcr" },
  { flag: "update", key: "settings.notifyUpdate" },
];

defineProps<{ fields?: SettingField[] }>();
const { t } = useI18n();
const settings = useAppSettingsStore();
const launcher = useLauncherStore();
const tray = useTrayStore();
const exit = useExitStore();
const { report, info } = useMessageStore();

const autostartBusy = ref(false);

const closeOptions = computed<AppSelectOption<CloseBehavior>[]>(() => [
  { value: "tray", label: t("settings.closeTray") },
  { value: "quit", label: t("settings.closeQuit") },
]);

/** 启动器「全部」下每种类型露几条；0 表示不限。设置里存的是字符串，这里也用字符串 */
const limitOptions = computed<AppSelectOption<string>[]>(() => [
  ...[3, 5, 8, 10].map((count) => ({
    value: String(count),
    label: t("settings.launcherLimitItems", { count }),
  })),
  { value: "0", label: t("settings.launcherLimitAll") },
]);

const closeHint = computed(() => {
  if (settings.closeBehavior === "quit") return t("settings.closeQuitHint");
  return tray.available ? "" : t("settings.closeTrayUnavailable");
});

/** 自启项和设置对不上时说明原因：启动时写失败，或者被系统、安全软件动过 */
const autostartText = computed(() => {
  const status = settings.autostart;
  if (!status?.supported) return "";
  if (status.startupError)
    return t("settings.autostartStartupFailed", { detail: status.startupError });
  if (status.enabled && status.effective === false) return t("settings.autostartDrift");
  return "";
});

const autostartFailed = ref(false);
async function loadAutostart() {
  if (autostartBusy.value) return;
  autostartBusy.value = true;
  autostartFailed.value = false;
  try {
    await settings.refreshAutostart();
  } catch (err) {
    autostartFailed.value = true;
    report(err);
  } finally {
    autostartBusy.value = false;
  }
}
onMounted(loadAutostart);

async function setClose(value: CloseBehavior) {
  try {
    await settings.setCloseBehavior(value);
  } catch (err) {
    report(err);
  }
}

async function onAutostart(event: Event) {
  autostartBusy.value = true;
  try {
    await settings.setAutostartEnabled((event.target as HTMLInputElement).checked);
  } catch (err) {
    report(err);
  } finally {
    autostartBusy.value = false;
  }
}

async function onNotify(flag: "all" | "script" | "ocr" | "update", event: Event) {
  try {
    await settings.setNotifyFlag(flag, (event.target as HTMLInputElement).checked);
  } catch (err) {
    report(err);
  }
}

/** 发一条真的系统通知，不看应用里的开关也不看焦点：这个按钮就是让人当场确认系统给不给显示 */
function testNotify() {
  notify(t("settings.notifyTestTitle"), t("settings.notifyTestBody"));
  info(t("settings.notifyTestSent"));
}

function quit() {
  void exit.request().catch(report);
}
</script>

<template>
  <section class="section glass">
    <h2>{{ t("settings.section.general") }}</h2>

    <div v-show="!fields || fields.includes('closeBehavior')" class="group">
      <AppField
        :label="t('settings.closeBehavior')"
        :hint="closeHint"
        :tip="closeHint ? undefined : t('settings.closeHint')"
      >
        <AppSelect
          :model-value="settings.closeBehavior"
          :options="closeOptions"
          @update:model-value="setClose"
        />
      </AppField>
    </div>

    <div v-show="!fields || fields.includes('autostartEnable')" class="group">
      <div v-if="autostartFailed" class="retry">
        <p role="status" class="hint failure">{{ t("settings.autostartReadFailed") }}</p>
        <AppButton variant="ghost" @click="loadAutostart">{{ t("common.retry") }}</AppButton>
      </div>
      <template v-else-if="settings.autostart?.supported">
        <label class="check">
          <input
            type="checkbox"
            :checked="settings.autostart.enabled"
            :disabled="autostartBusy"
            @change="onAutostart"
          />
          <span>{{ t("settings.autostartEnable") }}</span>
        </label>
        <p v-if="autostartText" class="hint">{{ autostartText }}</p>
      </template>
      <p v-else-if="settings.autostart" class="hint">{{ t("settings.autostartUnsupported") }}</p>
      <p v-else class="hint" role="status">{{ t("common.loading") }}</p>
    </div>

    <div v-show="!fields || fields.includes('notifyAll')" class="group">
      <div class="inline">
        <label class="check">
          <input type="checkbox" :checked="settings.notify.all" @change="onNotify('all', $event)" />
          <span>{{ t("settings.notifyAll") }}</span>
        </label>
        <AppHelpTip :label="t('settings.notifyAll')" :text="t('settings.notifyHint')" />
      </div>
      <div class="checks">
        <label v-for="item in NOTIFY_ITEMS" :key="item.flag" class="check sub">
          <input
            type="checkbox"
            :checked="settings.notify[item.flag]"
            :disabled="!settings.notify.all"
            @change="onNotify(item.flag, $event)"
          />
          <span>{{ t(item.key) }}</span>
        </label>
      </div>
      <p v-if="!settings.systemNotificationsEnabled" class="hint failure">
        {{ t("settings.notifySystemOff") }}
      </p>
      <div>
        <AppButton variant="ghost" @click="testNotify">{{ t("settings.notifyTest") }}</AppButton>
      </div>
    </div>

    <div v-show="!fields || fields.includes('launcherLimit')" class="group">
      <AppField :label="t('settings.launcherLimit')" :tip="t('settings.launcherLimitHint')">
        <AppSelect
          :model-value="launcher.groupLimit"
          :options="limitOptions"
          @update:model-value="launcher.setGroupLimit"
        />
      </AppField>
    </div>

    <div v-show="!fields || fields.includes('quitApp')" class="group">
      <div class="inline">
        <AppButton variant="ghost" @click="quit">{{ t("settings.quitApp") }}</AppButton>
        <span class="hint">{{ t("settings.quitHint") }}</span>
      </div>
    </div>
  </section>
</template>

<style scoped>
.section {
  display: flex;
  flex-direction: column;
  gap: var(--space-4);
  padding: var(--space-4);
  margin-bottom: var(--space-4);
  border-radius: var(--radius);
  box-shadow: var(--glass-edge-shadow), var(--shadow-panel);
}

h2 {
  margin: 0;
  font-size: var(--text-base);
  font-weight: var(--font-weight-title);
  color: var(--text);
}

.group :deep(.app-field) {
  margin-bottom: 0;
}

.group {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
}

.inline,
.retry {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: var(--space-2);
}

.checks {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2) var(--space-5);
}

.check {
  display: flex;
  flex-direction: row;
  align-items: center;
  gap: var(--space-2);
  font-size: var(--text-md);
}

.check.sub {
  padding-left: var(--space-5);
}

.hint {
  margin: 0;
  color: var(--text-muted);
  font-size: var(--text-sm);
  line-height: 1.45;
}

.failure {
  color: var(--danger);
}
</style>
