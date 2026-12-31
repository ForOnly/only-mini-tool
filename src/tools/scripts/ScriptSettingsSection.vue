<script setup lang="ts">
/** 脚本库设置：「工作区与参数」表单（默认 workspace、env 前缀、超时与输出保存、全局 env）在前，
 *  语言、运行时两段在后——各自在弹窗里编辑、单独保存，不和表单共用快照。
 *  解释器归运行时、语言归语言定义，都不在这个表单里。 */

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
import ScriptLanguageSection from "@/tools/scripts/ScriptLanguageSection.vue";
import ScriptRuntimeSection from "@/tools/scripts/ScriptRuntimeSection.vue";
import { timeoutInputText, timeoutMsFromInput } from "@/tools/scripts/timeout";

const { t } = useI18n();
const { success, error, report } = useMessageStore();

const defaultWorkspace = ref("");
const envPrefix = ref("PARAM_");
const env = ref<EnvRow[]>([]);
/** 环境变量编辑器里重复的 KEY：这些行没进表单，存下去会悄悄少一行 */
const envDuplicateKeys = ref<string[]>([]);
const defaultTimeout = ref("");
const saveOutput = ref(true);
const busy = ref(false);

/** 表单的保存投影；与最近一次加载 / 保存时的快照不一致即有未保存改动 */
function formValues(): ScriptsSettingsSave {
  const envMap: { [key in string]?: string } = {};
  for (const row of env.value) {
    const key = row.key.trim();
    if (key) envMap[key] = row.value;
  }
  return {
    defaultWorkspace: defaultWorkspace.value.trim(),
    envPrefix: envPrefix.value.trim() || "PARAM_",
    env: envMap,
    // 留空或填错的值在 onSave 里拦下，到不了后端
    timeoutMs: timeoutMsFromInput(defaultTimeout.value) ?? Number.NaN,
    saveOutput: saveOutput.value,
  };
}
const baseline = ref(formValues());
const dirty = computed(() => JSON.stringify(formValues()) !== JSON.stringify(baseline.value));

async function load() {
  busy.value = true;
  try {
    const bundle = await getScriptsSettings();
    defaultWorkspace.value = bundle.defaultWorkspace || "";
    envPrefix.value = bundle.envPrefix || "PARAM_";
    env.value = Object.entries(bundle.env ?? {}).map(([key, value]) => ({
      key,
      value: value ?? "",
    }));
    defaultTimeout.value = timeoutInputText(bundle.timeoutMs);
    saveOutput.value = bundle.saveOutput;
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
  if (timeoutMsFromInput(defaultTimeout.value) === undefined) {
    error(t("errors.scripts.timeout_invalid"));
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
      <h2>{{ t("scripts.settingsWorkspaceSection") }}</h2>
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
      <AppField :label="t('scripts.defaultTimeout')" :hint="t('scripts.timeoutHint')">
        <AppInput
          v-model="defaultTimeout"
          type="number"
          min="1"
          max="86400"
          step="1"
          :disabled="busy"
        />
      </AppField>
      <label class="check">
        <input v-model="saveOutput" type="checkbox" :disabled="busy" />
        {{ t("scripts.saveOutput") }}
      </label>
      <p class="hint">{{ t("scripts.saveOutputHint") }}</p>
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
      <div>
        <AppButton variant="primary" :disabled="busy" @click="onSave">
          {{ t("scripts.saveSettings") }}
        </AppButton>
      </div>
    </section>

    <ScriptLanguageSection />
    <ScriptRuntimeSection :default-workspace="defaultWorkspace" />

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
  font-weight: var(--font-weight-title);
}

.section h2 {
  font-size: var(--text-base);
  font-weight: var(--font-weight-title);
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

.check {
  display: inline-flex;
  align-items: center;
  gap: var(--space-2);
  font-size: var(--text-md);
  color: var(--text);
}

.hint {
  margin: calc(var(--space-2) * -1) 0 0;
  font-size: var(--text-sm);
  color: var(--text-muted);
}
</style>
