<script setup lang="ts">
/** 全局快捷键：启动器的在这里改；脚本自己的在脚本的「配置」里绑定，这里只列出来。 */

import { computed, onMounted } from "vue";
import { useI18n } from "vue-i18n";

import AppHelpTip from "@/components/common/AppHelpTip.vue";
import AppButton from "@/components/common/AppButton.vue";
import AppField from "@/components/common/AppField.vue";
import HotkeyRecorder from "@/components/common/HotkeyRecorder.vue";
import { vTip } from "@/components/common/tooltip";
import { useAppSettingsStore } from "@/composables/appSettingsStore";
import { useMessageStore } from "@/composables/messageStore";
import { hotkeyLabel } from "@/platform/hotkeys";
import { useHotkeyStore } from "@/platform/hotkeyStore";
import { useLauncherStore } from "@/platform/launcherStore";
import { useScriptDirectoryStore } from "@/platform/scriptDirectoryStore";

import type { SettingField } from "@/settings/sections";

defineProps<{ fields?: SettingField[] }>();
const { t } = useI18n();
const settings = useAppSettingsStore();
const hotkeys = useHotkeyStore();
const directory = useScriptDirectoryStore();
const launcher = useLauncherStore();
const { report } = useMessageStore();

const bound = computed(() =>
  directory.list.flatMap((script) =>
    script.hotkey ? [{ id: script.id, name: script.name, hotkey: hotkeyLabel(script.hotkey) }] : [],
  ),
);

onMounted(() => {
  void directory.refresh().catch(report);
});

async function changeAppHotkey(kind: "launcher" | "screenshot", value: string) {
  try {
    await hotkeys.changeAppHotkey(kind, value);
  } catch (err) {
    report(err);
  }
}

function openScript(scriptId: number) {
  void launcher.focusScript(scriptId).catch(report);
}
</script>

<template>
  <section class="section glass">
    <div class="heading">
      <h2>{{ t("settings.section.hotkeys") }}</h2>
      <AppHelpTip :label="t('settings.section.hotkeys')" :text="t('settings.globalHotkeyHint')" />
    </div>

    <AppField
      v-show="!fields || fields.includes('hotkeyLauncher')"
      :label="t('settings.hotkeyLauncher')"
    >
      <HotkeyRecorder
        :model-value="settings.launcherHotkey"
        @update:model-value="changeAppHotkey('launcher', $event)"
      />
    </AppField>

    <AppField
      v-show="!fields || fields.includes('hotkeyScreenshot')"
      :label="t('settings.hotkeyScreenshot')"
      :hint="t('settings.hotkeyScreenshotHint')"
    >
      <HotkeyRecorder
        :model-value="settings.screenshotHotkey"
        @update:model-value="changeAppHotkey('screenshot', $event)"
      />
    </AppField>

    <div v-show="!fields || fields.includes('hotkeyScripts')" class="scripts">
      <h3>{{ t("settings.hotkeyScripts") }}</h3>
      <p v-if="!bound.length" class="hint">{{ t("settings.hotkeyScriptsEmpty") }}</p>
      <ul v-else class="list">
        <li v-for="script in bound" :key="script.id" class="row">
          <span class="name" v-tip="script.name">{{ script.name }}</span>
          <kbd class="hotkey">{{ script.hotkey }}</kbd>
          <AppButton variant="ghost" @click="openScript(script.id)">
            {{ t("settings.hotkeyScriptOpen") }}
          </AppButton>
        </li>
      </ul>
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

.section :deep(.app-field) {
  margin-bottom: 0;
}
.heading {
  display: flex;
  align-items: center;
  gap: var(--space-2);
}

h2,
h3 {
  margin: 0;
  color: var(--text);
  font-weight: var(--font-weight-title);
}

h2 {
  font-size: var(--text-base);
}

h3 {
  font-size: var(--text-md);
}

.scripts {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
}

.hint {
  margin: 0;
  color: var(--text-muted);
  font-size: var(--text-sm);
  line-height: 1.45;
}

.list {
  list-style: none;
  margin: 0;
  padding: 0;
}

.row {
  display: flex;
  align-items: center;
  gap: var(--space-3);
  min-height: 36px;
}

.name {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.hotkey {
  flex-shrink: 0;
  padding: 2px var(--space-2);
  border: 1px solid var(--glass-control-border);
  border-radius: 4px;
  background: var(--paper);
  color: var(--text-muted);
  font-family: inherit;
  font-size: var(--text-sm);
}
</style>
