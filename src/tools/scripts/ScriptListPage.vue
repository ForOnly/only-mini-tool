<script setup lang="ts">
import { storeToRefs } from "pinia";
import { computed, onDeactivated, onMounted, ref } from "vue";
import { useI18n } from "vue-i18n";
import { useRouter } from "vue-router";

import AppButton from "@/components/common/AppButton.vue";
import AppConfirm from "@/components/common/AppConfirm.vue";
import AppField from "@/components/common/AppField.vue";
import AppInput from "@/components/common/AppInput.vue";
import AppSelect, { type AppSelectOption } from "@/components/common/AppSelect.vue";
import { useMessageStore } from "@/composables/messageStore";
import { formatRunTime, runStatusLabel } from "@/tools/scripts/runFormat";
import { useScriptsStore, type ScriptTemplate } from "@/tools/scripts/scriptsStore";
import { formatAppError } from "@/utils/error";

const { t } = useI18n();
const { success, report } = useMessageStore();
const router = useRouter();
const { list, listLoaded } = storeToRefs(useScriptsStore());
const { refreshList, createNew, rename, remove, openEditor } = useScriptsStore();

const createOpen = ref(false);
const createName = ref("");
const createTemplate = ref<ScriptTemplate>("argparse");
const createError = ref("");
const creating = ref(false);
const renameId = ref<number | null>(null);
const renameName = ref("");
const renameError = ref("");
const renaming = ref(false);
const deleteId = ref<number | null>(null);
const deleteName = ref("");

const TEMPLATE_OPTIONS: { value: ScriptTemplate; labelKey: string }[] = [
  { value: "argparse", labelKey: "scripts.templateArgparse" },
  { value: "env", labelKey: "scripts.templateEnv" },
  { value: "stdin", labelKey: "scripts.templateStdin" },
  { value: "paramsModule", labelKey: "scripts.templateParamsModule" },
  { value: "blank", labelKey: "scripts.templateBlank" },
];

const templateOptions = computed<AppSelectOption<ScriptTemplate>[]>(() =>
  TEMPLATE_OPTIONS.map((opt) => ({ value: opt.value, label: t(opt.labelKey) })),
);

/** 对话框里的错误就地显示（名称留空、重名），不弹到被遮住的角落 */
function errorText(err: unknown): string {
  return formatAppError(err, (key, params) => t(key, params));
}

// 弹窗 Teleport 到 body：舞台停用（返回桌面、去设置）时关闭，避免残留在别的视图上方
onDeactivated(() => {
  createOpen.value = false;
  renameId.value = null;
  deleteId.value = null;
});

onMounted(() => {
  refreshList().catch(report);
});

function startCreate() {
  createName.value = "";
  createError.value = "";
  createOpen.value = true;
}

async function confirmCreate() {
  const name = createName.value.trim();
  if (!name) {
    createError.value = t("errors.scripts.name_required");
    return;
  }
  creating.value = true;
  try {
    const dto = await createNew(name, createTemplate.value);
    success(t("scripts.created"));
    createOpen.value = false;
    await router.push({ name: "page:scripts.editor", params: { scriptId: dto.id } });
  } catch (err) {
    createError.value = errorText(err);
  } finally {
    creating.value = false;
  }
}

function startRename(id: number, name: string) {
  renameId.value = id;
  renameName.value = name;
  renameError.value = "";
}

async function confirmRename() {
  const id = renameId.value;
  const name = renameName.value.trim();
  if (id == null) return;
  if (!name) {
    renameError.value = t("errors.scripts.name_required");
    return;
  }
  renaming.value = true;
  try {
    await rename(id, name);
    success(t("scripts.renamed"));
    renameId.value = null;
  } catch (err) {
    renameError.value = errorText(err);
  } finally {
    renaming.value = false;
  }
}

function startDelete(id: number, name: string) {
  deleteId.value = id;
  deleteName.value = name;
}

async function confirmDelete() {
  const id = deleteId.value;
  deleteId.value = null;
  if (id == null) return;
  try {
    await remove(id);
    success(t("scripts.deleted"));
  } catch (err) {
    report(err);
  }
}

async function openItem(id: number) {
  try {
    await openEditor(id);
    await router.push({ name: "page:scripts.editor", params: { scriptId: id } });
  } catch (err) {
    report(err);
  }
}
</script>

<template>
  <div class="list-page">
    <header class="head">
      <h1>{{ t("scripts.listTitle") }}</h1>
      <AppButton variant="primary" @click="startCreate">{{ t("scripts.new") }}</AppButton>
    </header>

    <p v-if="!list.length && listLoaded" class="empty">
      {{ t("scripts.empty") }}
    </p>

    <ul v-else class="items">
      <li v-for="item in list" :key="String(item.id)" class="item glass glass-soft">
        <button type="button" class="main" @click="openItem(item.id)">
          <span class="name">{{ item.name }}</span>
          <span v-if="item.description" class="desc">{{ item.description }}</span>
          <span class="meta">
            <template v-if="item.lastRun">
              <span class="run-status" :class="item.lastRun.status">
                {{ runStatusLabel(item.lastRun.status) }}
              </span>
              <span aria-hidden="true">·</span>
              {{ t("scripts.lastRunAt", { time: formatRunTime(item.lastRun.startedAt) }) }}
            </template>
            <template v-else>
              {{ t("scripts.modifiedAt", { time: formatRunTime(item.updatedAt) }) }}
            </template>
          </span>
        </button>
        <div class="actions">
          <AppButton @click="startRename(item.id, item.name)">
            {{ t("scripts.rename") }}
          </AppButton>
          <AppButton variant="ghost" @click="startDelete(item.id, item.name)">
            {{ t("scripts.delete") }}
          </AppButton>
        </div>
      </li>
    </ul>

    <AppConfirm
      :open="createOpen"
      :title="t('scripts.new')"
      :confirm-label="t('common.confirm')"
      :cancel-label="t('common.cancel')"
      @confirm="confirmCreate"
      @cancel="createOpen = false"
    >
      <AppField :label="t('scripts.name')">
        <AppInput
          v-model="createName"
          :class="{ invalid: createError }"
          :placeholder="t('scripts.namePlaceholder')"
          :aria-invalid="createError ? 'true' : undefined"
          :disabled="creating"
          @keydown.enter.prevent="confirmCreate"
        />
      </AppField>
      <p v-if="createError" class="field-error" role="alert">{{ createError }}</p>
      <div class="template-row">
        <span class="template-label">{{ t("scripts.template") }}</span>
        <AppSelect
          v-model="createTemplate"
          class="template-select"
          :options="templateOptions"
          :aria-label="t('scripts.template')"
        />
      </div>
    </AppConfirm>

    <AppConfirm
      :open="renameId != null"
      :title="t('scripts.rename')"
      :confirm-label="t('common.confirm')"
      :cancel-label="t('common.cancel')"
      @confirm="confirmRename"
      @cancel="renameId = null"
    >
      <AppField :label="t('scripts.name')">
        <AppInput
          v-model="renameName"
          :class="{ invalid: renameError }"
          :placeholder="t('scripts.namePlaceholder')"
          :aria-invalid="renameError ? 'true' : undefined"
          :disabled="renaming"
          @keydown.enter.prevent="confirmRename"
        />
      </AppField>
      <p v-if="renameError" class="field-error" role="alert">{{ renameError }}</p>
    </AppConfirm>

    <AppConfirm
      :open="deleteId != null"
      :title="t('scripts.deleteConfirmTitle')"
      :message="t('scripts.deleteConfirmMessage', { name: deleteName })"
      :confirm-label="t('scripts.delete')"
      :cancel-label="t('common.cancel')"
      danger
      @confirm="confirmDelete"
      @cancel="deleteId = null"
    />
  </div>
</template>

<style scoped>
.list-page {
  display: flex;
  flex-direction: column;
  height: 100%;
  min-height: 0;
  padding: var(--space-4);
  gap: var(--space-3);
  /* 头部钉住，仅列表滚动（脚本多时「新建」不滚出视口） */
  overflow: hidden;
}

.head {
  flex-shrink: 0;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-3);
}

.head h1 {
  margin: 0;
  font-size: var(--text-lg);
  font-weight: var(--font-weight-title);
}

.empty {
  margin: var(--space-6) 0;
  color: var(--text-muted);
  text-align: center;
}

.items {
  list-style: none;
  margin: 0;
  padding: 0;
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
  flex: 1;
  min-height: 0;
  overflow: auto;
  /* 滚动条贴窗右（页面级惯例） */
  scrollbar-gutter: stable;
}

.item {
  /* 列表放不下时滚动，而不是把卡片压扁：overflow: hidden 让卡片的自动最小高度为 0 */
  flex-shrink: 0;
  display: flex;
  align-items: stretch;
  gap: var(--space-2);
  border-radius: var(--radius);
  box-shadow: var(--glass-edge-shadow), var(--shadow-panel);
  overflow: hidden;
}

/* 悬停提亮整张卡片，与启动器卡片同一套；只染 .main 的话它止于操作区左侧，卡片会分截 */
.item:hover {
  --glass-rim: var(--glass-rim-hover);
  background-color: var(--glass-soft-hover);
  box-shadow: var(--glass-edge-shadow), var(--shadow-panel-hover);
}

.main {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 2px;
  padding: var(--space-3);
  border: 0;
  background: transparent;
  color: inherit;
  text-align: left;
  cursor: pointer;
}

.name {
  font-weight: 600;
  /* 与 .desc 一致：长名单行省略 */
  max-width: 100%;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.desc {
  font-size: var(--text-sm);
  color: var(--text-muted);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  max-width: 100%;
}

.meta {
  display: flex;
  align-items: center;
  gap: 4px;
  font-size: var(--text-xs, 12px);
  color: var(--text-muted);
  font-variant-numeric: tabular-nums;
}

.run-status {
  font-weight: 600;
}

.run-status.completed {
  color: var(--success);
}

.run-status.failed {
  color: var(--danger);
}

.run-status.timedOut {
  color: var(--warning);
}

.actions {
  display: flex;
  align-items: center;
  gap: var(--space-1);
  padding: var(--space-2);
}

.field-error {
  margin: 0;
  font-size: var(--text-sm);
  color: var(--danger);
}

.invalid {
  border-color: var(--danger);
}

.template-row {
  display: flex;
  align-items: center;
  gap: var(--space-2);
}

.template-label {
  font-size: var(--text-sm);
  color: var(--text-muted);
  white-space: nowrap;
}

.template-row .template-select {
  flex: 1;
  min-width: 0;
}
</style>
