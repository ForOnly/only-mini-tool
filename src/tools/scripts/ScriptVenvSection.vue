<script setup lang="ts">
/** 设置页「虚拟环境」段：创建、列表、设为全局默认、终端。
 *  全局默认直接落单键（不连带表单其余字段），经 update:activeVenv 告知表单对齐快照。 */

import { computed, nextTick, onBeforeUnmount, onMounted, ref } from "vue";
import { useI18n } from "vue-i18n";

import AppButton from "@/components/common/AppButton.vue";
import AppConfirm from "@/components/common/AppConfirm.vue";
import AppInput from "@/components/common/AppInput.vue";
import TerminalTabs from "@/components/terminal/TerminalTabs.vue";
import {
  createScriptVenv,
  createScriptsVenv,
  deleteScriptVenv,
  listScriptVenvs,
} from "@/api/scripts";
import { setSetting } from "@/api/settings";
import type { ScriptVenvSummary } from "@/api/types";
import { useMessageStore } from "@/composables/messageStore";
import { openChildWindow } from "@/platform/childWindow";

const props = defineProps<{
  /** 表单里当前的默认 workspace（未保存的值也算——创建 .venv 与终端 cwd 用它） */
  defaultWorkspace: string;
  activeVenv: string;
}>();

const emit = defineEmits<{
  "update:activeVenv": [name: string];
}>();

const { t } = useI18n();
const { success, error, report } = useMessageStore();

const VENV_NAME_RE = /^[A-Za-z0-9_-]{1,64}$/;

const venvs = ref<ScriptVenvSummary[]>([]);
const newVenvName = ref("");
const venvCreating = ref(false);
const deleteVenvName = ref<string | null>(null);
/** venv 终端展开区（v-show 保挂载——收起不销毁会话，重展开回放） */
const terminalExpanded = ref(false);
const terminalTabs = ref<InstanceType<typeof TerminalTabs> | null>(null);

const canCreate = computed(() => VENV_NAME_RE.test(newVenvName.value.trim()));
const hasWorkspaceVenv = computed(() => venvs.value.some((v) => v.workspace));

async function loadVenvs() {
  venvs.value = await listScriptVenvs();
}

/** 设为默认 / 取消默认 */
async function onToggleDefault(name: string) {
  const next = props.activeVenv === name ? "" : name;
  try {
    await setSetting("scripts.venv", next);
    emit("update:activeVenv", next);
  } catch (err) {
    report(err);
  }
}

async function onCreateVenv() {
  const name = newVenvName.value.trim();
  if (!VENV_NAME_RE.test(name) || venvCreating.value) return;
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
    if (props.activeVenv === name) emit("update:activeVenv", "");
    await loadVenvs();
    success(t("scripts.venvDeleted"));
  } catch (err) {
    report(err);
  }
}

/** 打开某 venv 的终端标签（同 venv 幂等激活；收起/重开不销毁会话） */
async function openVenvTerminal(v: ScriptVenvSummary) {
  terminalExpanded.value = true;
  await nextTick();
  const ws = props.defaultWorkspace.trim();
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
  try {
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
  } catch (err) {
    report(err);
  }
}

onMounted(() => {
  loadVenvs().catch(report);
});

/** 会话随页面走：离开设置页销毁全部标签会话（收起是 v-show 不触发本钩子） */
onBeforeUnmount(() => {
  void terminalTabs.value?.disposeAllTabs();
});
</script>

<template>
  <section class="section glass">
    <h2>{{ t("scripts.venvTitle") }}</h2>
    <div class="row">
      <AppInput
        v-model="newVenvName"
        :placeholder="t('scripts.venvNamePlaceholder')"
        :aria-label="t('scripts.venvTitle')"
        class="venv-name-input"
        :disabled="venvCreating"
        @keydown.enter.prevent="onCreateVenv"
      />
      <AppButton variant="ghost" :disabled="venvCreating || !canCreate" @click="onCreateVenv">
        {{ venvCreating ? t("scripts.venvCreating") : t("scripts.venvCreate") }}
      </AppButton>
    </div>
    <p v-if="!venvs.length" class="hint">{{ t("scripts.venvNotCreated") }}</p>
    <AppButton
      v-if="defaultWorkspace.trim() && !hasWorkspaceVenv"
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
            ><template v-if="v.workspace">（{{ t("scripts.venvWorkspaceTag") }}）</template>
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
            @click="onToggleDefault(v.name)"
          >
            {{
              activeVenv === v.name ? t("scripts.venvDisableDefault") : t("scripts.venvSetDefault")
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

.venv-name-input {
  flex: 1;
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
