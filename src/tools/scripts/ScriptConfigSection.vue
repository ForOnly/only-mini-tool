<script setup lang="ts">
/** 左栏「配置」段：名称、描述、workspace、venv 绑定（旁带新建，建好即绑定）。 */

import { storeToRefs } from "pinia";
import { computed, ref } from "vue";
import { useI18n } from "vue-i18n";
import { open } from "@tauri-apps/plugin-dialog";

import AppButton from "@/components/common/AppButton.vue";
import AppField from "@/components/common/AppField.vue";
import AppIcon from "@/components/common/AppIcon.vue";
import AppInput from "@/components/common/AppInput.vue";
import AppSelect, { type AppSelectOption } from "@/components/common/AppSelect.vue";
import type { ScriptDto, ScriptVenvSummary } from "@/api/types";
import { useMessageStore } from "@/composables/messageStore";
import { useScriptsStore } from "@/tools/scripts/scriptsStore";

const props = defineProps<{
  draft: ScriptDto;
  /** 可绑定的 venv（含默认 workspace 的 .venv 条目） */
  venvs: ScriptVenvSummary[];
  venvsLoaded: boolean;
}>();

const emit = defineEmits<{
  "update:draft": [value: ScriptDto];
  /** 新建的 venv 名称——调用方据此绑定 */
  created: [name: string];
}>();

const { t } = useI18n();
const { success, report } = useMessageStore();
const { createVenv } = useScriptsStore();
const { creatingVenv } = storeToRefs(useScriptsStore());

const VENV_NAME_RE = /^[A-Za-z0-9_-]{1,64}$/;

const adding = ref(false);
const newName = ref("");

const venvOptions = computed<AppSelectOption[]>(() =>
  props.venvs.map((v) => {
    const tag = v.workspace ? ` · ${t("scripts.venvWorkspaceTag")}` : "";
    return {
      value: v.name,
      label: `${v.name}${v.pythonVersion ? ` (${v.pythonVersion})` : ""}${tag}`,
    };
  }),
);

/** 绑定的 venv 已不在列表里（被删）：下拉显示为空，用提示行说明。
 *  不做成一个「不存在」选项——Reka 只在选项挂载时登记一次文案，同名 venv 之后建出来，
 *  选项文案变了标签也不会刷新。 */
const boundVenvMissing = computed(() => {
  const bound = props.draft.venvName;
  return !!bound && props.venvsLoaded && !props.venvs.some((v) => v.name === bound);
});

function patch(partial: Partial<ScriptDto>) {
  emit("update:draft", { ...props.draft, ...partial });
}

async function pickWorkspace() {
  const selected = await open({ directory: true, multiple: false });
  if (typeof selected === "string") {
    patch({ workspacePath: selected });
  }
}

async function onCreateVenv() {
  const name = newName.value.trim();
  if (!VENV_NAME_RE.test(name) || creatingVenv.value) return;
  try {
    await createVenv(name);
    success(t("scripts.venvCreated"));
    newName.value = "";
    adding.value = false;
    emit("created", name);
  } catch (err) {
    // 失败时保留输入，方便改名重试
    report(err);
  }
}
</script>

<template>
  <div class="config">
    <AppField compact :label="t('scripts.name')">
      <AppInput :model-value="draft.name" @update:model-value="patch({ name: $event })" />
    </AppField>
    <AppField compact :label="t('scripts.description')">
      <AppInput
        :model-value="draft.description"
        @update:model-value="patch({ description: $event })"
      />
    </AppField>
    <AppField compact :label="t('scripts.workspace')">
      <div class="row">
        <AppInput
          :model-value="draft.workspacePath ?? ''"
          :placeholder="t('scripts.workspacePlaceholder')"
          @update:model-value="patch({ workspacePath: $event || undefined })"
        />
        <AppButton variant="ghost" class="shrink" @click="pickWorkspace">
          {{ t("scripts.browse") }}
        </AppButton>
      </div>
    </AppField>
    <AppField compact :label="t('scripts.venvBind')" :hint="t('scripts.venvBindHint')">
      <div class="row">
        <AppSelect
          :model-value="draft.venvName ?? ''"
          :options="venvOptions"
          :unset-label="t('scripts.venvFollowGlobal')"
          @update:model-value="(venvName) => patch({ venvName: venvName || undefined })"
        />
        <AppButton
          variant="ghost"
          icon
          class="shrink"
          :label="t('scripts.venvCreateNew')"
          :aria-expanded="adding"
          @click="adding = !adding"
        >
          <AppIcon name="plus" />
        </AppButton>
      </div>
    </AppField>
    <p v-if="boundVenvMissing" class="warning">
      {{ t("scripts.boundVenvMissing", { name: draft.venvName }) }}
    </p>
    <div v-if="adding" class="row">
      <AppInput
        v-model="newName"
        :placeholder="t('scripts.venvNamePlaceholder')"
        :aria-label="t('scripts.venvTitle')"
        :disabled="creatingVenv"
        @keydown.enter.prevent="onCreateVenv"
      />
      <AppButton
        variant="ghost"
        class="shrink"
        :disabled="creatingVenv || !VENV_NAME_RE.test(newName.trim())"
        @click="onCreateVenv"
      >
        {{ creatingVenv ? t("scripts.venvCreating") : t("scripts.venvCreate") }}
      </AppButton>
    </div>
  </div>
</template>

<style scoped>
.config {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
}

.row {
  display: flex;
  gap: var(--space-2);
  align-items: center;
}

.row > :deep(.app-input),
.row > :deep(.app-select) {
  flex: 1;
  min-width: 0;
}

.warning {
  margin: calc(var(--space-2) * -1) 0 0;
  font-size: var(--text-sm);
  color: var(--warning);
}

.shrink {
  flex-shrink: 0;
}
</style>
