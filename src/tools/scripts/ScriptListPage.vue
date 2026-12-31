<script setup lang="ts">
/** 脚本列表页：也是启动器。卡片上直接运行、固定，更多里是重命名 / 复制副本 / 导出 / 删除；
 *  代码文件拖进来直接导入，按钮导入先过一遍模板说明（ScriptImportDialog）。 */
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open, save } from "@tauri-apps/plugin-dialog";
import { storeToRefs } from "pinia";
import { computed, onActivated, onDeactivated, onMounted, onUnmounted, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { useRouter } from "vue-router";

import AppButton from "@/components/common/AppButton.vue";
import AppConfirm from "@/components/common/AppConfirm.vue";
import AppContextMenu from "@/components/common/AppContextMenu.vue";
import AppEmpty from "@/components/common/AppEmpty.vue";
import AppField from "@/components/common/AppField.vue";
import AppIcon from "@/components/common/AppIcon.vue";
import AppInput from "@/components/common/AppInput.vue";
import AppSelect, { type AppSelectOption } from "@/components/common/AppSelect.vue";
import type { ContextMenuItem } from "@/components/common/contextMenuTypes";
import { exportScript } from "@/api/scripts";
import type { ScriptSummary } from "@/api/types";
import { useMessageStore } from "@/composables/messageStore";
import { hotkeyLabel } from "@/platform/hotkeys";
import {
  TEMPLATE_LABEL_KEYS,
  exampleName,
  languageLabel,
  templatesFor,
  type ScriptTemplate,
} from "@/tools/scripts/languages";
import { formatRunTime, runStatusLabel } from "@/tools/scripts/runFormat";
import { scriptFileStem } from "@/tools/scripts/fileNames";
import ScriptImportDialog from "@/tools/scripts/ScriptImportDialog.vue";
import { useScriptRunStore } from "@/tools/scripts/scriptRunStore";
import { useScriptsStore } from "@/tools/scripts/scriptsStore";
import { formatAppError, getErrorCode } from "@/utils/error";
import { vTip } from "@/components/common/tooltip";

const { t } = useI18n();
const { success, report } = useMessageStore();
const router = useRouter();
const store = useScriptsStore();
const { list, listLoaded, languages, query } = storeToRefs(store);
// 搜索后的列表；搜索词记在 store 里，从编辑页回来还在
const { filteredList: items } = storeToRefs(store);
const { refreshList, refreshLanguages, createNew, rename, remove, openEditor, languageOf } = store;
const { requestRun, togglePin, duplicate, importFile, importContent, takeListAction } = store;
const { pendingListAction } = storeToRefs(store);
const runStore = useScriptRunStore();

const createOpen = ref(false);
const createName = ref("");
const createDescription = ref("");
const createLanguage = ref("");
const createTemplate = ref<ScriptTemplate>("blank");
const createError = ref("");
const creating = ref(false);
const renameId = ref<number | null>(null);
const renameName = ref("");
const renameError = ref("");
const renaming = ref(false);
const deleteId = ref<number | null>(null);
const deleteName = ref("");

const languageOptions = computed<AppSelectOption[]>(() =>
  languages.value.map((def) => ({ value: def.id, label: languageLabel(def, t) })),
);

function templateLabel(languageId: string, template: ScriptTemplate): string {
  const name = template === "example" ? exampleName(languageId, t) : undefined;
  return name ? t("scripts.templateExample", { name }) : t(TEMPLATE_LABEL_KEYS[template]);
}

const templateOptions = computed<AppSelectOption<ScriptTemplate>[]>(() =>
  templatesFor(createLanguage.value).map((template) => ({
    value: template,
    label: templateLabel(createLanguage.value, template),
  })),
);

/** 有没有哪种语言带示例：空态的「从示例开始」才显示 */
const hasExample = computed(() =>
  languages.value.some((def) => templatesFor(def.id).includes("example")),
);

// 语言列表到位或当前语言没了：退回列表里的第一种
watch(
  languages,
  (defs) => {
    if (!defs.some((def) => def.id === createLanguage.value)) {
      createLanguage.value = defs[0]?.id ?? "";
    }
  },
  { immediate: true },
);

// 模板跟着语言走：新语言没有当前模板（自定义语言只有空白）就换成它的第一个
watch(createLanguage, (languageId, previous) => {
  if (!templatesFor(languageId).includes(createTemplate.value)) {
    createTemplate.value = templatesFor(languageId)[0];
  }
  // 名称还是上一种语言的示例名：跟着换成新语言的示例名
  const before = exampleName(previous, t);
  if (createTemplate.value === "example" && before && createName.value === before) {
    createName.value = exampleName(languageId, t) ?? "";
  }
});

// 选了示例而名称还空着：拿示例名当默认名，想换就改
watch(createTemplate, (template) => {
  if (template !== "example" || createName.value.trim()) return;
  createName.value = exampleName(createLanguage.value, t) ?? "";
});

/** 卡片上的扩展名标签（如 .py）；语言已被删除时为空 */
function extensionOf(languageId: string): string {
  return languageOf(languageId)?.extension ?? "";
}

/** 对话框里的错误就地显示（名称留空、重名），不弹到被遮住的角落 */
function errorText(err: unknown): string {
  return formatAppError(err, t);
}

// 弹窗 Teleport 到 body：舞台停用（返回桌面、去设置）时关闭，避免残留在别的视图上方。
// 各弹窗的状态声明在下面，钩子真正触发时早已就位
onDeactivated(() => {
  pageActive.value = false;
  closeDialogs();
  reactivating = true;
});

/** 启动器命令「新建脚本」「导入脚本」落在这一页。页面不在前台时先留着，回来再执行——
 *  弹窗挂在 body 上，停用时打开会盖在别的视图上 */
const pageActive = ref(false);
// KeepAlive 下首次挂载 mounted 与 activated 各来一次，刷新只在 mounted 做；
// activated 只处理「出去又回来」（后台运行、别处的增删改都落在离开期间）
let reactivating = false;

function runPendingAction() {
  const action = takeListAction();
  if (action === "create") startCreate();
  else if (action === "import") importOpen.value = true;
}

watch(pendingListAction, () => {
  if (pageActive.value) runPendingAction();
});

// 页面停着的时候后台把脚本跑完了（启动器、快捷键触发）：现场看到结束就刷新，
// 回来那次交给 onActivated 的刷新
watch(
  () => runStore.finishedSeq,
  () => {
    if (pageActive.value) refreshList().catch(report);
  },
);

onMounted(() => {
  refreshList().catch(report);
  refreshLanguages().catch(report);
  void bindDrop();
  pageActive.value = true;
  runPendingAction();
});

onUnmounted(unbindDrop);

/** 搜索词记在 store 里：清空后焦点留在输入框，接着打字 */
const searchEl = ref<{ $el?: HTMLInputElement } | null>(null);

function clearSearch() {
  query.value = "";
  searchEl.value?.$el?.focus();
}

/** `template` 省略时用当前语言的第一个模板；当前语言没有这种模板（如示例）就换一种有的 */
function startCreate(template?: ScriptTemplate) {
  createName.value = "";
  createDescription.value = "";
  createError.value = "";
  if (template && !templatesFor(createLanguage.value).includes(template)) {
    const language = languages.value.find((def) => templatesFor(def.id).includes(template));
    if (language) createLanguage.value = language.id;
  }
  const available = templatesFor(createLanguage.value);
  createTemplate.value = template && available.includes(template) ? template : available[0];
  createOpen.value = true;
}

async function confirmCreate() {
  // 等后端期间再点一下会建出第二个：确认钮在 AppConfirm 里拿不到，在入口挡
  if (creating.value) return;
  const name = createName.value.trim();
  if (!name) {
    createError.value = t("errors.scripts.name_required");
    return;
  }
  creating.value = true;
  try {
    const { landed } = await createNew(
      name,
      createLanguage.value,
      createTemplate.value,
      createDescription.value,
    );
    success(t("scripts.created"));
    createOpen.value = false;
    await router.push({ name: "page:scripts.editor", params: { scriptId: landed } });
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
  if (id == null || renaming.value) return;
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

// 被别的脚本的未保存改动拦下时，去的是那一稿的编辑页
async function openItem(id: number) {
  try {
    const landed = await openEditor(id);
    await router.push({ name: "page:scripts.editor", params: { scriptId: landed } });
  } catch (err) {
    report(err);
  }
}

/** 卡片上的「运行」：进这个脚本的运行模式，页面就绪后带着上次参数开跑 */
async function runItem(id: number) {
  try {
    const landed = await requestRun(id);
    await router.push({ name: "page:scripts.editor", params: { scriptId: landed } });
  } catch (err) {
    report(err);
  }
}

async function onTogglePin(id: number) {
  try {
    await togglePin(id);
  } catch (err) {
    report(err);
  }
}

// 「更多」：菜单贴在按钮左下角
const menuId = ref<number | null>(null);
const menuX = ref(0);
const menuY = ref(0);

const menuItems = computed<ContextMenuItem[]>(() => [
  { id: "rename", label: t("scripts.rename") },
  { id: "duplicate", label: t("scripts.duplicate") },
  { id: "export", label: t("scripts.export") },
  { id: "delete", label: t("scripts.delete"), danger: true },
]);

function toggleMenu(event: MouseEvent, item: ScriptSummary) {
  if (menuId.value === item.id) {
    menuId.value = null;
    return;
  }
  const rect = (event.currentTarget as HTMLElement).getBoundingClientRect();
  menuX.value = rect.left;
  menuY.value = rect.bottom;
  menuId.value = item.id;
}

function onMenuSelect(action: string) {
  const id = menuId.value;
  menuId.value = null;
  if (id == null) return;
  const item = list.value.find((entry) => entry.id === id);
  if (!item) return;
  if (action === "rename") startRename(id, item.name);
  else if (action === "export") startExport(id);
  else if (action === "delete") startDelete(id, item.name);
  else if (action === "duplicate") void onDuplicate(id);
}

async function onDuplicate(id: number) {
  try {
    const copy = await duplicate(id);
    success(t("scripts.duplicated", { name: copy.name }));
  } catch (err) {
    report(err);
  }
}

// 导出：脚本包是 JSON；环境变量里可能有密钥，默认不带
const exportId = ref<number | null>(null);
const exportIncludeEnv = ref(false);

function startExport(id: number) {
  exportId.value = id;
  exportIncludeEnv.value = false;
}

async function confirmExport() {
  const id = exportId.value;
  const includeEnv = exportIncludeEnv.value;
  exportId.value = null;
  if (id == null) return;
  try {
    const item = list.value.find((entry) => entry.id === id);
    const path = await save({
      defaultPath: `${scriptFileStem(item?.name ?? "script")}.json`,
      filters: [{ name: t("scripts.exportFilter"), extensions: ["json"] }],
    });
    if (typeof path !== "string") return;
    await exportScript(id, path, includeEnv);
    success(t("scripts.exported", { path }));
  } catch (err) {
    report(err);
  }
}

// 导入：.json 当脚本包，代码文件按扩展名认语言。按钮先弹模板说明，「选择文件…」才进选择器
const importOpen = ref(false);
const importExtensions = computed(() => [
  "json",
  ...new Set(languages.value.map((def) => def.extension).filter(Boolean)),
]);

async function pickImportFile() {
  importOpen.value = false;
  try {
    const selected = await open({
      multiple: false,
      filters: [{ name: t("scripts.importFilter"), extensions: importExtensions.value }],
    });
    if (typeof selected === "string") await importOne(selected);
  } catch (err) {
    report(err);
  }
}

/** 导入对话框里粘贴的脚本包：成功才关对话框；失败把错误报出来、对话框留着，改完再导 */
async function importPasted(text: string) {
  try {
    const dto = await importContent(text);
    importOpen.value = false;
    success(t("scripts.imported", { name: dto.name }));
  } catch (err) {
    report(err);
  }
}

/** 扩展名认不出语言时停下来让用户选，选好再导一次 */
const pickLanguageFor = ref<string | null>(null);
const importLanguageId = ref("");

async function importOne(path: string, languageId?: string) {
  try {
    const dto = await importFile(path, languageId);
    success(t("scripts.imported", { name: dto.name }));
  } catch (err) {
    if (getErrorCode(err) !== "scripts.import_language_unsupported") {
      report(err);
      return;
    }
    // 一次只为一个文件选语言；连着拖进来几个认不出的，后面的直接报错
    if (pickLanguageFor.value) {
      report(err);
      return;
    }
    importLanguageId.value = languages.value[0]?.id ?? "";
    pickLanguageFor.value = path;
  }
}

async function confirmImportLanguage() {
  const path = pickLanguageFor.value;
  const languageId = importLanguageId.value;
  pickLanguageFor.value = null;
  if (path) await importOne(path, languageId || undefined);
}

// 拖入文件导入：监听挂在 webview 上，列表页不在前台时不接
const dropActive = ref(false);
let unlistenDrop: (() => void) | undefined;
let dropBound = false;
let dropGen = 0;

async function bindDrop() {
  if (dropBound) return;
  dropBound = true;
  const gen = ++dropGen;
  try {
    const unlisten = await getCurrentWebview().onDragDropEvent((event) => {
      if (event.payload.type === "drop") {
        dropActive.value = false;
        if (event.payload.paths.length) void importDropped(event.payload.paths);
      } else {
        dropActive.value = event.payload.type !== "leave";
      }
    });
    if (gen !== dropGen) {
      unlisten();
      return;
    }
    unlistenDrop = unlisten;
  } catch {
    /* web / 无 drop API 时忽略 */
  }
}

function unbindDrop() {
  if (!dropBound) return;
  dropBound = false;
  dropGen += 1;
  unlistenDrop?.();
  unlistenDrop = undefined;
  dropActive.value = false;
}

/** 一次导入一个：后到的认不出语言时，前一个的选语言框已经关了 */
async function importDropped(paths: string[]) {
  for (const path of paths) {
    await importOne(path);
  }
}

/** 选语言框标题里的文件名 */
function fileNameOf(path: string | null): string {
  return path?.split(/[\\/]/).pop() ?? "";
}

function closeDialogs() {
  createOpen.value = false;
  renameId.value = null;
  deleteId.value = null;
  exportId.value = null;
  pickLanguageFor.value = null;
  menuId.value = null;
}

onActivated(() => {
  pageActive.value = true;
  void bindDrop();
  runPendingAction();
  if (!reactivating) return;
  reactivating = false;
  refreshList().catch(report);
});
</script>

<template>
  <div class="list-page" :class="{ 'drop-active': dropActive }">
    <header class="head">
      <h1>{{ t("scripts.listTitle") }}</h1>
      <div class="search">
        <AppIcon name="search" />
        <AppInput
          ref="searchEl"
          :model-value="query"
          :placeholder="t('scripts.searchPlaceholder')"
          :aria-label="t('scripts.searchPlaceholder')"
          @update:model-value="query = $event"
          @keydown.esc.prevent="clearSearch"
        />
        <Transition name="fade">
          <button
            v-if="query"
            type="button"
            class="clear"
            :aria-label="t('scripts.clearSearch')"
            v-tip="t('scripts.clearSearch')"
            @click="clearSearch"
          >
            <AppIcon name="close" :size="14" />
          </button>
        </Transition>
      </div>
      <AppButton variant="ghost" @click="importOpen = true">{{ t("scripts.import") }}</AppButton>
      <AppButton variant="primary" @click="startCreate()">{{ t("scripts.new") }}</AppButton>
    </header>

    <div v-if="!list.length && listLoaded" class="empty-wrap">
      <AppEmpty icon="code" :title="t('scripts.empty')" :description="t('scripts.emptyHint')">
        <AppButton variant="primary" @click="startCreate()">{{ t("scripts.new") }}</AppButton>
        <AppButton variant="ghost" @click="importOpen = true">{{ t("scripts.import") }}</AppButton>
        <AppButton variant="ghost" v-if="hasExample" @click="startCreate('example')">
          {{ t("scripts.startFromExample") }}
        </AppButton>
      </AppEmpty>
    </div>

    <div v-else-if="!items.length && listLoaded" class="empty-wrap">
      <AppEmpty icon="search" :title="t('scripts.noMatches', { query: query.trim() })">
        <AppButton variant="ghost" @click="clearSearch">{{ t("scripts.clearSearch") }}</AppButton>
      </AppEmpty>
    </div>

    <ul v-else class="items scroll-cards">
      <li v-for="item in items" :key="String(item.id)" class="item glass glass-soft">
        <button type="button" class="main" @click="openItem(item.id)">
          <span class="name-row">
            <span class="name" v-tip.overflow="item.name">{{ item.name }}</span>
            <span v-if="extensionOf(item.languageId)" class="ext">
              .{{ extensionOf(item.languageId) }}
            </span>
            <kbd v-if="item.hotkey" class="hotkey" v-tip="t('scripts.hotkeyBound')">
              {{ hotkeyLabel(item.hotkey) }}
            </kbd>
          </span>
          <span v-if="item.description" class="desc" v-tip.overflow="item.description">
            {{ item.description }}
          </span>
          <span class="meta">
            <template v-if="runStore.isRunning(item.id)">
              <span class="run-status live">
                {{ t("scripts.runRunning") }} ·
                {{ t("scripts.runTimer", { secs: runStore.elapsedOf(item.id) ?? 0 }) }}
              </span>
            </template>
            <template v-else-if="item.lastRun">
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
          <AppButton variant="ghost" class="run" @click="runItem(item.id)">
            <AppIcon name="play" />
            {{ t("scripts.run") }}
          </AppButton>
          <AppButton
            variant="ghost"
            icon
            :label="item.pinned ? t('scripts.unpin') : t('scripts.pin')"
            :aria-pressed="item.pinned"
            @click="onTogglePin(item.id)"
          >
            <AppIcon name="pin" :class="{ on: item.pinned }" />
          </AppButton>
          <AppButton
            variant="ghost"
            icon
            :label="t('scripts.more')"
            aria-haspopup="menu"
            :aria-expanded="menuId === item.id"
            @click="toggleMenu($event, item)"
          >
            <AppIcon name="more" />
          </AppButton>
        </div>
      </li>
    </ul>

    <Transition name="fade">
      <div v-if="dropActive" class="drop-overlay" aria-hidden="true">
        {{ t("scripts.dropToImport") }}
      </div>
    </Transition>

    <AppContextMenu
      :open="menuId != null"
      :x="menuX"
      :y="menuY"
      :items="menuItems"
      @close="menuId = null"
      @select="onMenuSelect"
    />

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
      <AppField :label="t('scripts.description')">
        <AppInput
          v-model="createDescription"
          :placeholder="t('scripts.descriptionPlaceholder')"
          :aria-label="t('scripts.description')"
          :disabled="creating"
          @keydown.enter.prevent="confirmCreate"
        />
      </AppField>
      <AppField :label="t('scripts.language')">
        <AppSelect
          v-model="createLanguage"
          :options="languageOptions"
          :aria-label="t('scripts.language')"
        />
      </AppField>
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

    <ScriptImportDialog
      :open="importOpen"
      @pick="pickImportFile"
      @import-text="importPasted"
      @close="importOpen = false"
    />

    <AppConfirm
      :open="exportId != null"
      :title="t('scripts.exportTitle')"
      :confirm-label="t('scripts.export')"
      :cancel-label="t('common.cancel')"
      @confirm="confirmExport"
      @cancel="exportId = null"
    >
      <label class="check">
        <input v-model="exportIncludeEnv" type="checkbox" />
        {{ t("scripts.exportIncludeEnv") }}
      </label>
      <p class="field-hint">{{ t("scripts.exportIncludeEnvHint") }}</p>
    </AppConfirm>

    <AppConfirm
      :open="pickLanguageFor != null"
      :title="t('scripts.importPickLanguage')"
      :message="t('scripts.importPickLanguageMessage', { name: fileNameOf(pickLanguageFor) })"
      :confirm-label="t('common.confirm')"
      :cancel-label="t('common.cancel')"
      @confirm="confirmImportLanguage"
      @cancel="pickLanguageFor = null"
    >
      <AppField :label="t('scripts.language')">
        <AppSelect
          v-model="importLanguageId"
          :options="languageOptions"
          :aria-label="t('scripts.language')"
        />
      </AppField>
    </AppConfirm>
  </div>
</template>

<style scoped>
.list-page {
  position: relative;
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
  gap: var(--space-3);
}

.head h1 {
  margin: 0 auto 0 0;
  font-size: var(--text-lg);
  font-weight: var(--font-weight-title);
}

.search {
  position: relative;
  display: flex;
  align-items: center;
}

.search > :deep(.app-icon) {
  position: absolute;
  left: var(--space-2);
  color: var(--text-muted);
  pointer-events: none;
}

.search > :deep(.app-input) {
  width: 240px;
  padding-left: calc(var(--space-2) * 2 + 16px);
  padding-right: calc(var(--space-2) + 24px);
}

/* 清空钮浮在输入框右端，不占头部本就紧张的宽度 */
.search > .clear {
  position: absolute;
  right: var(--space-1);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 24px;
  height: 24px;
  border: 0;
  border-radius: calc(var(--radius) - 4px);
  background: transparent;
  color: var(--text-muted);
  cursor: pointer;
  transition:
    background-color var(--motion-fast),
    color var(--motion-fast);
}

.search > .clear:hover {
  color: var(--text);
  background: color-mix(in srgb, var(--text) 8%, transparent);
}

.search > .clear:focus-visible {
  outline: 2px solid var(--focus-ring);
  outline-offset: 1px;
}

.empty-wrap {
  overflow: auto;
  grid-template-columns: minmax(0, 1fr);
  flex: 1;
  min-height: 0;
  display: grid;
  place-items: center;
}

.items {
  list-style: none;
  margin: calc(-1 * var(--space-2));
  padding: var(--space-2);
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
  transition:
    background-color var(--motion-fast),
    box-shadow var(--motion-fast);
}

/* 悬停提亮整张卡片，与启动器卡片同一套；只染 .main 的话它止于操作区左侧，卡片会分截 */
.item:hover,
.item:has(:focus-visible) {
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

/* 焦点环向内收：卡片 overflow: hidden 会把外扩的环裁掉 */
.main:focus-visible {
  outline: 2px solid var(--focus-ring);
  outline-offset: -2px;
}

.name-row {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  max-width: 100%;
  min-width: 0;
}

.name {
  font-weight: 600;
  /* 与 .desc 一致：长名单行省略 */
  max-width: 100%;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

/* 扩展名标签：一眼看出脚本是什么语言 */
.ext {
  flex-shrink: 0;
  padding: 0 5px;
  border-radius: var(--radius);
  color: var(--accent-text);
  background: color-mix(in srgb, var(--accent) 12%, transparent);
  font-family: var(--font-mono);
  font-size: var(--text-xs, 12px);
  line-height: 18px;
}

.hotkey {
  flex-shrink: 0;
  padding: 0 5px;
  border: 1px solid var(--glass-control-border);
  border-radius: var(--radius);
  color: var(--text-muted);
  background: transparent;
  font-family: var(--font-mono);
  font-size: var(--text-xs, 12px);
  line-height: 16px;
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
  flex-wrap: wrap;
  max-width: 100%;
  font-size: var(--text-xs, 12px);
  color: var(--text-muted);
  font-variant-numeric: tabular-nums;
}

.run-status {
  font-weight: 600;
}

.run-status.live::before {
  content: "";
  display: inline-block;
  width: 7px;
  height: 7px;
  margin-right: 6px;
  border-radius: 50%;
  background: currentColor;
  vertical-align: 1px;
}

.run-status.live {
  color: var(--accent-text);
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

.run {
  display: inline-flex;
  align-items: center;
  gap: var(--space-2);
}

/* 固定了的图钉填实 */
.actions :deep(.app-icon.on) {
  fill: currentColor;
}

.drop-overlay {
  position: absolute;
  inset: var(--space-2);
  z-index: 1;
  display: grid;
  place-items: center;
  border: 2px dashed var(--accent);
  border-radius: var(--radius);
  background: color-mix(in srgb, var(--paper) 70%, transparent);
  color: var(--accent-text);
  font-size: var(--text-lg);
  pointer-events: none;
}

.field-error {
  margin: 0;
  font-size: var(--text-sm);
  color: var(--danger);
}

.field-hint {
  margin: var(--space-2) 0 0;
  font-size: var(--text-sm);
  color: var(--text-muted);
}

.check {
  display: inline-flex;
  align-items: center;
  gap: var(--space-2);
  font-size: var(--text-md);
  color: var(--text);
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
