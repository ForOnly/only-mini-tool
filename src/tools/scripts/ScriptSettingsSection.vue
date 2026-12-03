<script setup lang="ts">
import { open } from "@tauri-apps/plugin-dialog";
import { computed, nextTick, onBeforeUnmount, onMounted, ref } from "vue";
import { useI18n } from "vue-i18n";

import AppButton from "@/components/common/AppButton.vue";
import AppConfirm from "@/components/common/AppConfirm.vue";
import AppField from "@/components/common/AppField.vue";
import AppInput from "@/components/common/AppInput.vue";
import TerminalTabs from "@/components/terminal/TerminalTabs.vue";
import {
  createScriptVenv,
  createScriptsVenv,
  deleteScriptVenv,
  getScriptsSettings,
  listScriptVenvs,
  saveScriptsSettings,
} from "@/api/scripts";
import { setSetting } from "@/api/settings";
import type { ScriptVenvSummary } from "@/api/types";
import { openChildWindow } from "@/platform/childWindow";
import { useMessageStore } from "@/composables/messageStore";
import { useUnsavedLeaveGuard } from "@/composables/useUnsavedLeaveGuard";
import { formatAppError } from "@/utils/error";

const { t } = useI18n();
const { success, error } = useMessageStore();

const pythonPath = ref("python");
const defaultWorkspace = ref("");
const envPrefix = ref("PARAM_");
const activeVenv = ref("");
const env = ref<{ key: string; value: string }[]>([]);
const busy = ref(false);
const venvCreating = ref(false);
const venvs = ref<ScriptVenvSummary[]>([]);
const newVenvName = ref("");
const deleteVenvName = ref<string | null>(null);
/** venv 终端展开区（v-show 保挂载——收起不销毁会话，重展开回放） */
const terminalExpanded = ref(false);
const terminalTabs = ref<InstanceType<typeof TerminalTabs> | null>(null);

const envMap = computed(() => {
  const out: Record<string, string> = {};
  for (const row of env.value) {
    const k = row.key.trim();
    if (k) out[k] = row.value;
  }
  return out;
});

/** 表单的保存投影；与最近一次加载 / 保存时的快照不一致即有未保存改动 */
function formValues() {
  return {
    pythonPath: pythonPath.value.trim() || "python",
    defaultWorkspace: defaultWorkspace.value.trim(),
    envPrefix: envPrefix.value.trim() || "PARAM_",
    venv: activeVenv.value,
    env: envMap.value,
  };
}
const baseline = ref(formValues());
const dirty = computed(() => JSON.stringify(formValues()) !== JSON.stringify(baseline.value));

/** 细节版错误展示：泛化文案 + 原始 message（后端细节如 exit code/stderr/校验规则）。
 * formatAppError 命中 i18n code 键时只返回泛化文案，会吞掉细节——此处组合展示。 */
function report(err: unknown) {
  const localized = formatAppError(err, (key) => t(key));
  const raw =
    err && typeof err === "object" && "message" in err
      ? String((err as { message?: unknown }).message ?? "")
      : "";
  const detail = raw.length > 300 ? `${raw.slice(0, 300)}…` : raw;
  error(detail && detail !== localized ? `${localized} — ${detail}` : localized);
}

async function loadVenvs() {
  venvs.value = await listScriptVenvs();
}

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
    await loadVenvs();
  } finally {
    busy.value = false;
  }
}

async function onSave(): Promise<boolean> {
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
  discard: () => load().catch(report),
});

/** 设为默认：单键写入，不连带表单中未保存的其他字段 */
async function onSetDefaultVenv(name: string) {
  const next = activeVenv.value === name ? "" : name;
  try {
    await setSetting("scripts.venv", next);
    activeVenv.value = next;
    // 这一项已经单独保存，只把快照里的 venv 对齐，其余字段的未保存状态不受影响
    baseline.value = { ...baseline.value, venv: next };
  } catch (err) {
    report(err);
  }
}

async function onCreateVenv() {
  const name = newVenvName.value.trim();
  if (!name) return;
  venvCreating.value = true;
  try {
    await createScriptVenv(name);
    newVenvName.value = "";
    await loadVenvs();
    success(t("scripts.venvCreated"));
  } catch (err) {
    report(err);
  } finally {
    venvCreating.value = false;
  }
}

/** workspace `.venv` 快捷创建（等价列表中该条目的创建） */
async function onCreateWorkspaceVenv() {
  venvCreating.value = true;
  try {
    await createScriptsVenv();
    await loadVenvs();
    success(t("scripts.venvCreated"));
  } catch (err) {
    report(err);
  } finally {
    venvCreating.value = false;
  }
}

async function confirmDeleteVenv() {
  const name = deleteVenvName.value;
  deleteVenvName.value = null;
  if (name == null) return;
  try {
    await deleteScriptVenv(name);
    if (activeVenv.value === name) activeVenv.value = "";
    await loadVenvs();
    success(t("scripts.venvDeleted"));
  } catch (err) {
    report(err);
  }
}

async function pickWorkspace() {
  const selected = await open({ directory: true, multiple: false });
  if (typeof selected === "string") {
    defaultWorkspace.value = selected;
  }
}

/** 打开某 venv 的终端标签（同 venv 幂等激活；收起/重开不销毁会话） */
async function openVenvTerminal(v: ScriptVenvSummary) {
  terminalExpanded.value = true;
  await nextTick();
  const ws = defaultWorkspace.value.trim();
  void terminalTabs.value?.addSession(
    `venv:${v.name}`,
    { venv: v.name, cwd: ws || undefined, title: v.name },
    v.name,
    v.name,
  );
}

/** 整组拖出为独立终端窗口：所有权移交子窗（非 main attach 即归属，关窗销毁），
 *  本地清标签并折叠（防本页离开时误杀已移交会话）。未就绪标签给出提示。 */
async function popOutTerminals() {
  const payload = terminalTabs.value?.sessionsPayload();
  if (!payload || payload.ids.length === 0) {
    error(t("terminal.popOutNotReady"));
    return;
  }
  const label = `terminal-${payload.ids[0].slice(0, 8)}-${payload.ids.length}`;
  await openChildWindow({
    kind: "terminal",
    label,
    title: t("terminal.tabTitle"),
    params: {
      sessionIds: payload.ids,
      titles: payload.titles,
    },
  });
  terminalTabs.value?.releaseAllTabs();
  terminalExpanded.value = false;
}

onMounted(() => {
  void load().catch(report);
});

/** 会话随页面走：离开设置页销毁全部标签会话（收起是 v-show 不触发本钩子） */
onBeforeUnmount(() => {
  void terminalTabs.value?.disposeAllTabs();
});
</script>

<template>
  <section class="section glass">
    <h2>{{ t("scripts.settingsSection") }}</h2>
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
      <div class="block-head">
        <h3>{{ t("scripts.globalEnv") }}</h3>
        <AppButton variant="ghost" @click="env.push({ key: '', value: '' })">
          {{ t("scripts.addEnv") }}
        </AppButton>
      </div>
      <div v-for="(row, index) in env" :key="index" class="row">
        <AppInput
          v-model="row.key"
          :placeholder="t('scripts.envKey')"
          :aria-label="t('scripts.envKey')"
        />
        <AppInput
          v-model="row.value"
          :placeholder="t('scripts.envValue')"
          :aria-label="t('scripts.envValue')"
        />
        <AppButton variant="ghost" @click="env.splice(index, 1)">
          {{ t("scripts.remove") }}
        </AppButton>
      </div>
    </div>
    <div class="block">
      <div class="block-head">
        <h3>{{ t("scripts.venvTitle") }}</h3>
        <div class="row">
          <AppInput
            v-model="newVenvName"
            :placeholder="t('scripts.venvNamePlaceholder')"
            :aria-label="t('scripts.name')"
            :disabled="venvCreating"
            class="venv-name-input"
            @keydown.enter.prevent="onCreateVenv"
          />
          <AppButton
            variant="ghost"
            :disabled="venvCreating || !newVenvName.trim()"
            @click="onCreateVenv"
          >
            {{ venvCreating ? t("scripts.venvCreating") : t("scripts.venvCreate") }}
          </AppButton>
        </div>
      </div>
      <p v-if="!venvs.length" class="hint">{{ t("scripts.venvNotCreated") }}</p>
      <AppButton
        v-if="defaultWorkspace.trim() && !venvs.some((v) => v.workspace)"
        variant="ghost"
        type="button"
        :disabled="venvCreating"
        @click="onCreateWorkspaceVenv"
      >
        {{ venvCreating ? t("scripts.venvCreating") : t("scripts.venvCreateWorkspace") }}
      </AppButton>
      <div v-for="v in venvs" :key="v.name" class="venv-item">
        <div class="venv-row">
          <div class="venv-main">
            <span class="venv-name">
              {{ v.name }}<template v-if="v.pythonVersion"> · {{ v.pythonVersion }}</template
              ><template v-if="v.workspace">（workspace）</template>
            </span>
            <span class="venv-path">{{ v.pythonPath }}</span>
          </div>
          <div class="row venv-actions">
            <AppButton variant="ghost" type="button" @click="openVenvTerminal(v)">
              {{ t("terminal.open") }}
            </AppButton>
            <AppButton
              v-if="!v.workspace"
              variant="ghost"
              type="button"
              @click="onSetDefaultVenv(v.name)"
            >
              {{
                activeVenv === v.name
                  ? t("scripts.venvDisableDefault")
                  : t("scripts.venvSetDefault")
              }}
            </AppButton>
            <AppButton variant="ghost" type="button" @click="deleteVenvName = v.name">
              {{ t("scripts.venvDelete") }}
            </AppButton>
          </div>
        </div>
      </div>
      <div v-show="terminalExpanded" class="terminal-area">
        <div class="terminal-area-head">
          <h4>{{ t("terminal.tabTitle") }}</h4>
          <div class="row">
            <AppButton variant="ghost" type="button" @click="popOutTerminals">
              {{ t("terminal.popOut") }}
            </AppButton>
            <AppButton variant="ghost" type="button" @click="terminalExpanded = false">
              {{ t("terminal.collapse") }}
            </AppButton>
          </div>
        </div>
        <div class="terminal-area-body">
          <TerminalTabs ref="terminalTabs" />
        </div>
      </div>
      <p class="hint">{{ t("scripts.venvHint") }}</p>
      <p class="hint">
        <template v-if="activeVenv">
          {{ t("scripts.venvActive", { name: activeVenv }) }}
        </template>
        <template v-else>{{ t("scripts.venvNoneActive") }}</template>
      </p>
    </div>
    <AppButton variant="primary" :disabled="busy" @click="onSave">
      {{ t("scripts.saveSettings") }}
    </AppButton>

    <AppConfirm
      :open="deleteVenvName != null"
      :title="t('scripts.venvDeleteTitle')"
      :message="t('scripts.venvDeleteMessage', { name: deleteVenvName ?? '' })"
      :confirm-label="t('scripts.venvDelete')"
      :cancel-label="t('common.cancel')"
      danger
      @confirm="confirmDeleteVenv"
      @cancel="deleteVenvName = null"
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
  </section>
</template>

<style scoped>
.section {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
  padding: var(--space-4);
  border-radius: var(--radius);
  box-shadow: var(--glass-edge-shadow), var(--shadow-panel);
}

.section h2 {
  margin: 0;
  font-size: var(--text-lg);
}

.row {
  display: flex;
  gap: var(--space-2);
  align-items: center;
}

.row > :deep(.app-input) {
  flex: 1;
}

.block {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
}

.block-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-2);
  flex-wrap: wrap;
}

.block-head h3 {
  margin: 0;
  font-size: var(--text-md);
  color: var(--text);
}

.venv-name-input {
  min-width: 160px;
}

/* venv 终端展开区：v-show 保挂载（收起不销毁会话） */
.terminal-area {
  display: flex;
  flex-direction: column;
  background: color-mix(in srgb, var(--paper) 42%, transparent);
  border: 1px solid var(--glass-control-border);
  border-radius: var(--radius);
  overflow: hidden;
}

.terminal-area-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-2);
  padding: var(--space-1) var(--space-2);
  border-bottom: 1px solid var(--glass-control-border);
}

.terminal-area-head h4 {
  margin: 0;
  font-size: var(--text-sm);
  color: var(--text);
}

.terminal-area-body {
  height: 320px;
  min-height: 0;
}

.venv-item {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
  padding: var(--space-2);
  background: color-mix(in srgb, var(--paper) 42%, transparent);
  border: 1px solid var(--glass-control-border);
  border-radius: var(--radius);
}

.venv-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-2);
  flex-wrap: wrap;
}

.venv-actions {
  flex-wrap: wrap;
  justify-content: flex-end;
}

.venv-main {
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
  flex: 1;
}

.venv-name {
  font-size: var(--text-sm);
  font-weight: 600;
}

.venv-path {
  font-size: var(--text-xs, 12px);
  color: var(--text-muted);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.hint {
  margin: 0;
  font-size: var(--text-sm);
  color: var(--text-muted);
  word-break: break-all;
}
</style>
