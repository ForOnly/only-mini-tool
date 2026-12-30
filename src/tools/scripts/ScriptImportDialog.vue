<script setup lang="ts">
/** 「导入脚本」的第一屏：脚本包长什么样、模板能直接照抄，格式说明可以保存成 Markdown 交给 AI 照着写。
 *  「选择文件…」才进文件选择器；AI 给出的包直接切到「粘贴导入」贴进来，不用先存成文件。
 *  模板和保存出去的说明都出自 src/assets/script-package-format.md。 */
import { computed, ref, watch } from "vue";
import { save } from "@tauri-apps/plugin-dialog";
import { useI18n } from "vue-i18n";

import { writeTextFile } from "@/api/files";
import AppConfirm from "@/components/common/AppConfirm.vue";
import AppInput from "@/components/common/AppInput.vue";
import AppSegmented from "@/components/common/AppSegmented.vue";
import { useMessageStore } from "@/composables/messageStore";
import { PACKAGE_DOC, packageTemplateJson } from "@/tools/scripts/scriptPackageDoc";

type Mode = "template" | "paste";

const props = defineProps<{ open: boolean }>();
const emit = defineEmits<{ pick: []; close: []; importText: [text: string] }>();

const { t } = useI18n();
const { success, report } = useMessageStore();
const template = packageTemplateJson();

const mode = ref<Mode>("template");
const pasted = ref("");
const modeOptions = computed<{ value: Mode; label: string }[]>(() => [
  { value: "template", label: t("scripts.importModeTemplate") },
  { value: "paste", label: t("scripts.importModePaste") },
]);

// 每次打开都回到模板这一屏；粘贴框里的文字留着，误关了再打开不用重贴
watch(
  () => props.open,
  (isOpen) => {
    if (isOpen) mode.value = "template";
  },
);

/** 这里只看是不是一个 JSON 对象；格式、版本、语言这些交给后端按文件导入的同一套规则校验 */
const pastedIssue = computed<string | null>(() => {
  const text = pasted.value.trim();
  if (!text) return null;
  try {
    const parsed: unknown = JSON.parse(text);
    return parsed && typeof parsed === "object" && !Array.isArray(parsed)
      ? null
      : t("scripts.importPasteNotObject");
  } catch (err) {
    return t("scripts.importPasteInvalid", {
      detail: err instanceof Error ? err.message : String(err),
    });
  }
});

/** 交给列表页导入；成不成功由那边处理，失败时对话框留着，改完再导 */
function submitPasted() {
  if (!pasted.value.trim() || pastedIssue.value) return;
  emit("importText", pasted.value.trim());
}

async function saveDoc() {
  try {
    const path = await save({
      defaultPath: "only-mini-tool-script-package.md",
      filters: [{ name: t("scripts.importDocFilter"), extensions: ["md"] }],
    });
    if (typeof path !== "string") return;
    await writeTextFile(path, PACKAGE_DOC);
    success(t("scripts.importDocSaved", { path }));
  } catch (err) {
    report(err);
  }
}
</script>

<template>
  <AppConfirm
    :open="open"
    :title="t('scripts.importTitle')"
    :message="t('scripts.importIntro')"
    :confirm-label="
      mode === 'paste' ? t('scripts.importPasteConfirm') : t('scripts.importPickFile')
    "
    :neutral-label="t('scripts.importSaveDoc')"
    :cancel-label="t('common.cancel')"
    wide
    @confirm="mode === 'paste' ? submitPasted() : emit('pick')"
    @neutral="saveDoc"
    @cancel="emit('close')"
  >
    <AppSegmented
      v-model="mode"
      class="mode"
      :options="modeOptions"
      :label="t('scripts.importMode')"
    />
    <template v-if="mode === 'paste'">
      <AppInput
        v-model="pasted"
        class="paste"
        multiline
        autocomplete="off"
        spellcheck="false"
        :placeholder="t('scripts.importPastePlaceholder')"
        :aria-label="t('scripts.importModePaste')"
      />
      <p v-if="pastedIssue" class="hint error" role="alert">{{ pastedIssue }}</p>
      <p v-else class="hint">{{ t("scripts.importPasteHint") }}</p>
    </template>
    <template v-else>
      <h3 class="section">{{ t("scripts.importSectionTemplate") }}</h3>
      <!-- 可聚焦：键盘也能滚到模板里全选复制 -->
      <pre class="template" tabindex="0">{{ template }}</pre>
      <p class="hint">{{ t("scripts.importDialogMoreHint") }}</p>
    </template>
  </AppConfirm>
</template>

<style scoped>
/* 弹窗正文是纵向 flex：分段控件不跟着拉满整行 */
.mode {
  align-self: flex-start;
  margin-bottom: var(--space-2);
}

.paste {
  width: 100%;
  min-height: 280px;
  font-family: var(--font-mono);
  font-size: var(--text-sm);
  line-height: 1.5;
}

.section {
  margin: var(--space-2) 0 0;
  font-size: var(--text-md);
  font-weight: var(--font-weight-title);
  color: var(--text);
}

.hint {
  margin: var(--space-2) 0 0;
  font-size: var(--text-sm);
  line-height: 1.5;
  color: var(--text-muted);
}

.hint.error {
  color: var(--danger);
}

.template {
  max-height: 360px;
  margin: 0;
  padding: var(--space-2) var(--space-3);
  overflow: auto;
  border-radius: var(--radius);
  background: color-mix(in srgb, var(--text) 6%, transparent);
  font-family: var(--font-mono);
  font-size: var(--text-sm);
  line-height: 1.5;
  white-space: pre-wrap;
  overflow-wrap: anywhere;
  user-select: text;
}

.template:focus-visible {
  outline: 2px solid var(--focus-ring);
  outline-offset: 2px;
}
</style>
