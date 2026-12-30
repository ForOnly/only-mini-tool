<script setup lang="ts">
/** 设置页「语言」段：列表、新增、编辑、删除、恢复内置、定义文件的导入导出。
 *  语言定义描述脚本文件长什么样、怎么启动、支持哪些能力；内置语言也在同一张表里，
 *  可以改。有脚本或运行时在用的语言删不掉（后端拒绝并点名）。 */

import { storeToRefs } from "pinia";
import { computed, onMounted, ref } from "vue";
import { useI18n } from "vue-i18n";
import { open, save } from "@tauri-apps/plugin-dialog";

import AppButton from "@/components/common/AppButton.vue";
import AppConfirm from "@/components/common/AppConfirm.vue";
import AppField from "@/components/common/AppField.vue";
import AppInput from "@/components/common/AppInput.vue";
import AppSelect, { type AppSelectOption } from "@/components/common/AppSelect.vue";
import EnvRowsEditor, { type EnvRow } from "@/components/common/EnvRowsEditor.vue";
import {
  createLanguage,
  deleteLanguage,
  exportLanguage,
  importLanguageFile,
  resetLanguage,
  updateLanguage,
} from "@/api/scripts";
import type { FormatterKind, LanguageDef, LaunchStyle, LineEndings, ModuleKind } from "@/api/types";
import { useMessageStore } from "@/composables/messageStore";
import { EDITOR_LANGUAGES, languageLabel } from "@/tools/scripts/languages";
import { useScriptsStore } from "@/tools/scripts/scriptsStore";
import { errorMessage, formatAppError, getErrorCode } from "@/utils/error";

const { t } = useI18n();
const { success, report } = useMessageStore();
// 语言列表放在 store 里：下面的运行时段按语言分组、新建运行时取默认值，都读同一份
const { languages } = storeToRefs(useScriptsStore());
const { refreshLanguages } = useScriptsStore();

const ID_RE = /^[a-z][a-z0-9_-]{0,31}$/;

const busy = ref(false);
/** 编辑弹窗开着。和表单数据分开记：关闭动画期间数据还在，弹窗不会先塌一下再消失 */
const editing = ref(false);
/** 表单数据；关闭后留着，下次打开时替换 */
const form = ref<LanguageDef | null>(null);
const isNew = ref(false);
const advancedOpen = ref(false);
const envRows = ref<EnvRow[]>([]);
/** 环境变量编辑器里重复的 KEY：这些行没进表单，存下去会悄悄少一行。
 *  每次打开表单清零：编辑器没挂载时不会重报，上一次留下的会一直拦着保存 */
const envDuplicateKeys = ref<string[]>([]);
const deleteId = ref<string | null>(null);
const resetId = ref<string | null>(null);
/** 保存被拦下或后端拒绝时的提示：弹窗是模态的，顶部消息条会被它盖住 */
const saveError = ref("");

const lineEndingsOptions = computed<AppSelectOption<LineEndings>[]>(() => [
  { value: "preserve", label: t("scripts.langLineEndingsPreserve") },
  { value: "lf", label: "LF" },
  { value: "crlf", label: "CRLF" },
]);

const launchOptions = computed<AppSelectOption<LaunchStyle>[]>(() => [
  { value: "argv", label: t("scripts.langLaunchArgv") },
  { value: "commandLine", label: t("scripts.langLaunchCommandLine") },
]);

const moduleOptions = computed<AppSelectOption<ModuleKind>[]>(() => [
  { value: "none", label: t("scripts.langParamsNone") },
  { value: "python", label: "Python" },
  { value: "powershell", label: "PowerShell" },
  { value: "javascript", label: "JavaScript" },
  { value: "lua", label: "Lua" },
  { value: "shell", label: "Bash" },
  { value: "batch", label: t("scripts.langBatch") },
  { value: "ruby", label: "Ruby" },
  { value: "php", label: "PHP" },
  { value: "perl", label: "Perl" },
  { value: "r", label: "R" },
]);

const formatterOptions = computed<AppSelectOption<FormatterKind>[]>(() => [
  { value: "none", label: t("scripts.langFormatterNone") },
  { value: "black", label: "black" },
]);

/** 语言定义里空串表示不高亮，下拉里用 plaintext 这个哨兵值 */
const PLAINTEXT = "plaintext";
const editorLanguageOptions = computed<AppSelectOption[]>(() => [
  { value: PLAINTEXT, label: t("scripts.langHighlightNone") },
  ...EDITOR_LANGUAGES.map((id) => ({ value: id, label: id })),
]);

const canSave = computed(() => {
  const f = form.value;
  return !!f && f.label.trim() !== "" && ID_RE.test(f.id) && !busy.value;
});

/** 重复 KEY 的提示跟着编辑器的状态走：出现重复就显示，改掉就消失 */
const duplicateError = computed(() =>
  envDuplicateKeys.value.length
    ? t("scripts.envDuplicateKeys", { keys: envDuplicateKeys.value.join(", ") })
    : "",
);

const deleteName = computed(() => languages.value.find((def) => def.id === deleteId.value));
const resetName = computed(() => languages.value.find((def) => def.id === resetId.value));

async function load() {
  await refreshLanguages();
}

function nameOf(def: LanguageDef): string {
  return languageLabel(def, t);
}

function blankLanguage(): LanguageDef {
  return {
    id: "",
    label: "",
    builtIn: false,
    extension: "txt",
    lineEndings: "preserve",
    bom: false,
    prelude: "",
    launch: "argv",
    defaultProgram: "",
    defaultArgs: "",
    env: {},
    paramsModule: "none",
    formatter: "none",
    probe: "",
    editorLanguage: "",
  };
}

function startCreate() {
  saveError.value = "";
  form.value = blankLanguage();
  isNew.value = true;
  advancedOpen.value = false;
  envRows.value = [];
  envDuplicateKeys.value = [];
  editing.value = true;
}

function startEdit(def: LanguageDef) {
  saveError.value = "";
  form.value = { ...def, env: { ...def.env } };
  isNew.value = false;
  advancedOpen.value =
    def.lineEndings !== "preserve" || def.bom || def.prelude !== "" || def.launch !== "argv";
  envRows.value = Object.entries(def.env).map(([key, value]) => ({ key, value: value ?? "" }));
  envDuplicateKeys.value = [];
  editing.value = true;
}

function cancelEdit() {
  // 保存进行中不关：结果要么落进已关的表单，要么提示没人看
  if (busy.value) return;
  editing.value = false;
}

function envMap(): { [key in string]?: string } {
  const out: { [key in string]?: string } = {};
  for (const row of envRows.value) {
    const key = row.key.trim();
    if (key) out[key] = row.value;
  }
  return out;
}

async function onSave() {
  const f = form.value;
  // 关闭动画期间按钮已恢复可点、表单数据还在：editing 为假时的提交一律不认
  if (!editing.value || !f || !canSave.value) return;
  saveError.value = "";
  if (envDuplicateKeys.value.length) {
    // 重复行可能收在折叠的高级区里：展开，让被点名的行就在眼前
    advancedOpen.value = true;
    return;
  }
  const creating = isNew.value;
  busy.value = true;
  try {
    const payload: LanguageDef = {
      ...f,
      id: f.id.trim(),
      label: f.label.trim(),
      env: envMap(),
    };
    if (creating) {
      await createLanguage(payload);
    } else {
      await updateLanguage(f.id, payload);
    }
  } catch (err) {
    // 失败时表单留着，改完直接重试
    saveError.value = formatAppError(err, t);
    return;
  } finally {
    busy.value = false;
  }
  editing.value = false;
  await load().catch(report);
  success(t(creating ? "scripts.languageCreated" : "scripts.languageSaved"));
}

async function confirmDelete() {
  const id = deleteId.value;
  deleteId.value = null;
  if (id == null) return;
  try {
    await deleteLanguage(id);
    await load();
    success(t("scripts.languageDeleted"));
  } catch (err) {
    report(err);
  }
}

/** 内置语言改乱了：恢复成默认定义 */
async function confirmReset() {
  const id = resetId.value;
  resetId.value = null;
  if (id == null) return;
  try {
    await resetLanguage(id);
    await load();
    success(t("scripts.languageResetDone"));
  } catch (err) {
    report(err);
  }
}

const FILE_FILTERS = [{ name: t("scripts.languageFileKind"), extensions: ["json"] }];

/** 导出成语言定义文件（JSON）：文件里不带本机的绝对路径 */
async function onExport(def: LanguageDef) {
  try {
    const path = await save({ defaultPath: `${def.id}.json`, filters: FILE_FILTERS });
    if (typeof path !== "string") return;
    await exportLanguage(def.id, path);
    success(t("scripts.languageExported", { name: nameOf(def) }));
  } catch (err) {
    report(err);
  }
}

/** 导入时标识已存在：先问一句再覆盖 */
const overwriteAsk = ref<{ path: string; id: string } | null>(null);

async function onImport() {
  try {
    const selected = await open({ multiple: false, filters: FILE_FILTERS });
    if (typeof selected === "string") await importFrom(selected, false);
  } catch (err) {
    report(err);
  }
}

async function importFrom(path: string, overwrite: boolean) {
  overwriteAsk.value = null;
  try {
    const imported = await importLanguageFile(path, overwrite);
    await load();
    success(t("scripts.languageImported", { name: nameOf(imported) }));
  } catch (err) {
    // 后端在错误原文里给了撞上的标识
    const id = errorMessage(err);
    if (getErrorCode(err) === "scripts.language_id_exists" && id) {
      overwriteAsk.value = { path, id };
      return;
    }
    report(err);
  }
}

function confirmOverwrite() {
  const ask = overwriteAsk.value;
  overwriteAsk.value = null;
  if (ask) void importFrom(ask.path, true);
}

onMounted(() => {
  load().catch(report);
});
</script>

<template>
  <section class="section glass">
    <div class="head">
      <h2>{{ t("scripts.languageSection") }}</h2>
      <div class="actions">
        <AppButton variant="ghost" type="button" :disabled="busy" @click="onImport">
          {{ t("scripts.languageImport") }}
        </AppButton>
        <AppButton variant="ghost" type="button" @click="startCreate">
          {{ t("scripts.languageAdd") }}
        </AppButton>
      </div>
    </div>
    <p class="hint">{{ t("scripts.languageHint") }}</p>

    <ul class="items">
      <li v-for="def in languages" :key="def.id" class="item">
        <div class="item-main">
          <span class="item-name">
            {{ nameOf(def) }}
            <span v-if="def.builtIn" class="tag">{{ t("scripts.langBuiltIn") }}</span>
          </span>
          <span class="item-meta">{{ def.id }} · .{{ def.extension }}</span>
        </div>
        <div class="actions">
          <AppButton
            v-if="def.builtIn"
            variant="ghost"
            type="button"
            :disabled="busy"
            @click="resetId = def.id"
          >
            {{ t("scripts.languageReset") }}
          </AppButton>
          <AppButton variant="ghost" type="button" :disabled="busy" @click="onExport(def)">
            {{ t("scripts.languageExport") }}
          </AppButton>
          <AppButton variant="ghost" type="button" :disabled="busy" @click="startEdit(def)">
            {{ t("scripts.languageEdit") }}
          </AppButton>
          <AppButton variant="ghost" type="button" :disabled="busy" @click="deleteId = def.id">
            {{ t("scripts.languageDelete") }}
          </AppButton>
        </div>
      </li>
    </ul>

    <AppConfirm
      :open="editing"
      :title="isNew ? t('scripts.languageAdd') : t('scripts.languageEdit')"
      wide
      @cancel="cancelEdit"
    >
      <form v-if="form" id="language-def-form" class="form-body" @submit.prevent="onSave">
        <div class="grid">
          <AppField compact :label="t('scripts.langId')" :hint="t('scripts.langIdHint')">
            <AppInput
              :model-value="form.id"
              :disabled="busy || !isNew"
              spellcheck="false"
              @update:model-value="form.id = $event"
            />
          </AppField>
          <AppField compact :label="t('scripts.langLabel')">
            <AppInput
              :model-value="form.label"
              :disabled="busy"
              @update:model-value="form.label = $event"
            />
          </AppField>
          <AppField compact :label="t('scripts.langExtension')">
            <AppInput
              :model-value="form.extension"
              :disabled="busy"
              spellcheck="false"
              @update:model-value="form.extension = $event"
            />
          </AppField>
          <AppField compact :label="t('scripts.langEditorLanguage')">
            <AppSelect
              :model-value="form.editorLanguage || PLAINTEXT"
              :options="editorLanguageOptions"
              :disabled="busy"
              @update:model-value="form.editorLanguage = $event === PLAINTEXT ? '' : $event"
            />
          </AppField>
          <AppField compact :label="t('scripts.langDefaultProgram')">
            <AppInput
              :model-value="form.defaultProgram"
              :disabled="busy"
              spellcheck="false"
              @update:model-value="form.defaultProgram = $event"
            />
          </AppField>
          <AppField
            compact
            :label="t('scripts.langDefaultArgs')"
            :hint="t('scripts.langDefaultArgsHint')"
          >
            <AppInput
              :model-value="form.defaultArgs"
              :disabled="busy"
              spellcheck="false"
              @update:model-value="form.defaultArgs = $event"
            />
          </AppField>
        </div>
        <AppField compact :label="t('scripts.langProbe')" :hint="t('scripts.langProbeHint')">
          <template #default="{ controlId }">
            <textarea
              :id="controlId"
              v-model="form.probe"
              class="area"
              rows="2"
              spellcheck="false"
              :disabled="busy"
            />
          </template>
        </AppField>

        <AppButton
          variant="ghost"
          type="button"
          :aria-expanded="advancedOpen"
          @click="advancedOpen = !advancedOpen"
        >
          {{ t("scripts.langAdvanced") }}
        </AppButton>
        <!-- v-show：重复键的行只留在编辑器里，编辑器一卸载就没了，报错会指不到行 -->
        <div v-show="advancedOpen" class="advanced">
          <div class="grid">
            <AppField compact :label="t('scripts.langLineEndings')">
              <AppSelect
                v-model="form.lineEndings"
                :options="lineEndingsOptions"
                :disabled="busy"
              />
            </AppField>
            <AppField compact :label="t('scripts.langLaunch')">
              <AppSelect v-model="form.launch" :options="launchOptions" :disabled="busy" />
            </AppField>
            <AppField compact :label="t('scripts.langParamsModule')">
              <AppSelect v-model="form.paramsModule" :options="moduleOptions" :disabled="busy" />
            </AppField>
            <AppField compact :label="t('scripts.langFormatter')">
              <AppSelect v-model="form.formatter" :options="formatterOptions" :disabled="busy" />
            </AppField>
          </div>
          <label class="check">
            <input v-model="form.bom" type="checkbox" :disabled="busy" />
            {{ t("scripts.langBom") }}
          </label>
          <AppField compact :label="t('scripts.langPrelude')" :hint="t('scripts.langPreludeHint')">
            <template #default="{ controlId }">
              <textarea
                :id="controlId"
                v-model="form.prelude"
                class="area"
                rows="2"
                spellcheck="false"
                :disabled="busy"
              />
            </template>
          </AppField>
          <AppField compact :label="t('scripts.langEnv')" :hint="t('scripts.langEnvHint')">
            <EnvRowsEditor
              :model-value="envRows"
              :add-label="t('scripts.addEnv')"
              :remove-label="t('scripts.remove')"
              :key-placeholder="t('scripts.envKey')"
              :value-placeholder="t('scripts.envValue')"
              @update:model-value="(rows) => (envRows = rows)"
              @update:duplicates="(keys) => (envDuplicateKeys = keys)"
            />
          </AppField>
        </div>
      </form>

      <template #actions>
        <div class="form-footer">
          <p v-if="duplicateError || saveError" class="field-error" role="alert">
            {{ duplicateError || saveError }}
          </p>
          <div class="form-buttons">
            <AppButton variant="ghost" type="button" :disabled="busy" @click="cancelEdit">
              {{ t("common.cancel") }}
            </AppButton>
            <AppButton type="submit" form="language-def-form" :disabled="!canSave">
              {{ t("scripts.save") }}
            </AppButton>
          </div>
        </div>
      </template>
    </AppConfirm>

    <AppConfirm
      :open="deleteId != null"
      :title="t('scripts.languageDeleteTitle')"
      :message="t('scripts.languageDeleteMessage', { name: deleteName ? nameOf(deleteName) : '' })"
      :confirm-label="t('scripts.languageDelete')"
      :cancel-label="t('common.cancel')"
      danger
      @confirm="confirmDelete"
      @cancel="deleteId = null"
    />
    <AppConfirm
      :open="resetId != null"
      :title="t('scripts.languageResetTitle')"
      :message="t('scripts.languageResetMessage', { name: resetName ? nameOf(resetName) : '' })"
      :confirm-label="t('scripts.languageReset')"
      :cancel-label="t('common.cancel')"
      @confirm="confirmReset"
      @cancel="resetId = null"
    />

    <AppConfirm
      :open="overwriteAsk != null"
      :title="t('scripts.languageImport')"
      :message="t('scripts.languageImportOverwrite', { id: overwriteAsk?.id ?? '' })"
      :confirm-label="t('scripts.languageOverwrite')"
      :cancel-label="t('common.cancel')"
      danger
      @confirm="confirmOverwrite"
      @cancel="overwriteAsk = null"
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

.head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-3);
}

.section h2 {
  margin: 0;
  color: var(--text);
  font-size: var(--text-base);
  font-weight: var(--font-weight-title);
}

.hint {
  margin: 0;
  font-size: var(--text-sm);
  color: var(--text-muted);
}

.items {
  list-style: none;
  margin: 0;
  padding: 0;
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
}

.item {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-2);
  flex-wrap: wrap;
  padding: var(--space-2);
  background: color-mix(in srgb, var(--paper) 42%, transparent);
  border: 1px solid var(--glass-control-border);
  border-radius: var(--radius);
}

.item-main {
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
  flex: 1;
}

.item-name {
  font-size: var(--text-sm);
  font-weight: 600;
}

.item-meta {
  font-size: var(--text-xs, 12px);
  color: var(--text-muted);
  font-family: var(--font-mono);
}

.tag {
  margin-left: var(--space-1);
  padding: 0 5px;
  border-radius: var(--radius);
  color: var(--accent-text);
  background: color-mix(in srgb, var(--accent) 12%, transparent);
  font-size: var(--text-xs, 12px);
  font-weight: 500;
}

.form-body {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
}

/* 弹窗按钮区：提示在上，按钮靠右 */
.form-footer {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
  width: 100%;
}

.form-buttons {
  display: flex;
  justify-content: flex-end;
  gap: var(--space-2);
}

.field-error {
  margin: 0;
  /* 出错原文可能很长：限高滚动，别把表单挤没 */
  max-height: 6em;
  overflow: auto;
  font-size: var(--text-sm);
  color: var(--danger);
}

.grid {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(240px, 1fr));
  gap: var(--space-3);
}

.advanced {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
}

.check {
  display: inline-flex;
  align-items: center;
  gap: var(--space-2);
  font-size: var(--text-sm);
  color: var(--text);
}

/* 多行文本：样式跟 AppInput 一致，只是不限宽度、用等宽字体 */
.area {
  box-sizing: border-box;
  width: 100%;
  max-width: 640px;
  padding: var(--space-2) var(--space-3);
  border-radius: var(--radius);
  border: 1px solid var(--glass-control-border);
  background: color-mix(in srgb, var(--paper) 55%, transparent);
  color: var(--text);
  font-family: var(--font-mono);
  font-size: var(--text-sm);
  line-height: 1.4;
  resize: vertical;
}

.area:hover:not(:disabled) {
  border-color: color-mix(in srgb, var(--accent-text) 45%, var(--glass-control-border));
}

.area:focus-visible {
  outline: 2px solid var(--focus-ring);
  outline-offset: 2px;
}

.area:disabled {
  opacity: 0.55;
  cursor: not-allowed;
}

.actions {
  display: flex;
  align-items: center;
  gap: var(--space-1);
  flex-wrap: wrap;
}
</style>
