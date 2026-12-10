<script setup lang="ts">
/** 脚本库设置：Python 与工作区（表单 + 保存）在前，虚拟环境（创建 / 默认 / 终端）在后。
 *  两段共用两个值：全局启用的 venv（随表单保存一并落库）与默认 workspace。 */

import { open } from "@tauri-apps/plugin-dialog";
import { computed, onMounted, ref } from "vue";
import { useI18n } from "vue-i18n";

import AppButton from "@/components/common/AppButton.vue";
import AppConfirm from "@/components/common/AppConfirm.vue";
import AppField from "@/components/common/AppField.vue";
import AppInput from "@/components/common/AppInput.vue";
import EnvRowsEditor, { type EnvRow } from "@/components/common/EnvRowsEditor.vue";
import { getScriptsSettings, saveScriptsSettings } from "@/api/scripts";
import type { ScriptsSettingsSave } from "@/api/types";
import { useMessageStore } from "@/composables/messageStore";
import { useUnsavedLeaveGuard } from "@/composables/useUnsavedLeaveGuard";
import ScriptVenvSection from "@/tools/scripts/ScriptVenvSection.vue";

const { t } = useI18n();
const { success, error, report } = useMessageStore();

const pythonPath = ref("python");
const defaultWorkspace = ref("");
const envPrefix = ref("PARAM_");
const activeVenv = ref("");
const env = ref<EnvRow[]>([]);
/** 环境变量编辑器里重复的 KEY：这些行没进表单，存下去会悄悄少一行 */
const envDuplicateKeys = ref<string[]>([]);
const busy = ref(false);

/** 表单的保存投影；与最近一次加载 / 保存时的快照不一致即有未保存改动 */
function formValues(): ScriptsSettingsSave {
  const envMap: { [key in string]?: string } = {};
  for (const row of env.value) {
    const key = row.key.trim();
    if (key) envMap[key] = row.value;
  }
  return {
    pythonPath: pythonPath.value.trim() || "python",
    defaultWorkspace: defaultWorkspace.value.trim(),
    envPrefix: envPrefix.value.trim() || "PARAM_",
    venv: activeVenv.value,
    env: envMap,
  };
}
const baseline = ref(formValues());
const dirty = computed(() => JSON.stringify(formValues()) !== JSON.stringify(baseline.value));

async function load() {
  busy.value = true;
  try {
    const bundle = await getScriptsSettings();
    pythonPath.value = bundle.pythonPath || "python";
    defaultWorkspace.value = bundle.defaultWorkspace || "";
    envPrefix.value = bundle.envPrefix || "PARAM_";
    activeVenv.value = bundle.venv || "";
    env.value = Object.entries(bundle.env ?? {}).map(([key, value]) => ({
      key,
      value: value ?? "",
    }));
    baseline.value = formValues();
  } finally {
    busy.value = false;
  }
}

async function onSave(): Promise<boolean> {
  const duplicates = envDuplicateKeys.value;
  if (duplicates.length) {
    error(t("scripts.envDuplicateKeys", { keys: duplicates.join(", ") }));
    return false;
  }
  busy.value = true;
  try {
    await saveScriptsSettings(formValues());
    baseline.value = formValues();
    success(t("scripts.settingsSaved"));
    return true;
  } catch (err) {
    report(err);
    return false;
  } finally {
    busy.value = false;
  }
}

const leave = useUnsavedLeaveGuard({
  isDirty: () => dirty.value,
  save: onSave,
  discard: () => load().catch((err: unknown) => void report(err)),
});

/** 虚拟环境段把某个 venv 设为全局默认：它已单独落库，只对齐快照里的 venv，
 *  其余字段的未保存状态不受影响 */
function onActiveVenv(name: string) {
  activeVenv.value = name;
  baseline.value = { ...baseline.value, venv: name };
}

async function pickWorkspace() {
  const selected = await open({ directory: true, multiple: false });
  if (typeof selected === "string") {
    defaultWorkspace.value = selected;
  }
}

onMounted(() => {
  load().catch(report);
});
</script>

<template>
  <div class="scripts-settings">
    <section class="section glass">
      <h2>{{ t("scripts.settingsPythonSection") }}</h2>
      <AppField :label="t('scripts.pythonPath')" :hint="t('scripts.pythonPathHint')">
        <AppInput v-model="pythonPath" :disabled="busy" />
      </AppField>
      <AppField :label="t('scripts.defaultWorkspace')">
        <div class="row">
          <AppInput v-model="defaultWorkspace" :disabled="busy" />
          <AppButton variant="ghost" :disabled="busy" @click="pickWorkspace">
            {{ t("scripts.browse") }}
          </AppButton>
        </div>
      </AppField>
      <AppField :label="t('scripts.envPrefix')" :hint="t('scripts.envPrefixHint')">
        <AppInput v-model="envPrefix" :disabled="busy" :placeholder="'PARAM_'" />
      </AppField>
      <div class="block">
        <h3>{{ t("scripts.globalEnv") }}</h3>
        <EnvRowsEditor
          :model-value="env"
          :add-label="t('scripts.addEnv')"
          :remove-label="t('scripts.remove')"
          :key-placeholder="t('scripts.envKey')"
          :value-placeholder="t('scripts.envValue')"
          @update:model-value="(rows) => (env = rows)"
          @update:duplicates="(keys) => (envDuplicateKeys = keys)"
        />
      </div>
      <AppButton variant="primary" :disabled="busy" @click="onSave">
        {{ t("scripts.saveSettings") }}
      </AppButton>
    </section>

    <ScriptVenvSection
      :default-workspace="defaultWorkspace"
      :active-venv="activeVenv"
      @update:active-venv="onActiveVenv"
    />

    <AppConfirm
      :open="leave.open.value"
      :title="t('settings.unsavedTitle')"
      :message="t('settings.unsavedMessage')"
      :confirm-label="t('common.save')"
      :cancel-label="t('common.cancel')"
      :neutral-label="t('common.discard')"
      @confirm="leave.saveAndLeave"
      @neutral="leave.discardAndLeave"
      @cancel="leave.close"
    />
  </div>
</template>

<style scoped>
.scripts-settings {
  display: flex;
  flex-direction: column;
  gap: var(--space-4);
}

.section {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
  padding: var(--space-4);
  border-radius: var(--radius);
  box-shadow: var(--glass-edge-shadow), var(--shadow-panel);
}

.section h2,
.block h3 {
  margin: 0;
  color: var(--text);
}

.section h2 {
  font-size: var(--text-lg);
}

.block {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
}

.block h3 {
  font-size: var(--text-md);
}

.row {
  display: flex;
  gap: var(--space-2);
  align-items: center;
}

.row > :deep(.app-input) {
  flex: 1;
}
</style>
