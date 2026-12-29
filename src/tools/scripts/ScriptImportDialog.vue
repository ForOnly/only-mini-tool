<script setup lang="ts">
/** 「导入脚本」的第一屏：脚本包长什么样、模板能直接照抄，格式说明可以保存成 Markdown 交给 AI 照着写。
 *  「选择文件…」才进文件选择器。模板和保存出去的说明都出自 src/assets/script-package-format.md。 */
import { save } from "@tauri-apps/plugin-dialog";
import { useI18n } from "vue-i18n";

import { writeTextFile } from "@/api/files";
import AppConfirm from "@/components/common/AppConfirm.vue";
import { useMessageStore } from "@/composables/messageStore";
import { PACKAGE_DOC, packageTemplateJson } from "@/tools/scripts/scriptPackageDoc";

defineProps<{ open: boolean }>();
const emit = defineEmits<{ pick: []; close: [] }>();

const { t } = useI18n();
const { success, report } = useMessageStore();
const template = packageTemplateJson();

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
    :confirm-label="t('scripts.importPickFile')"
    :neutral-label="t('scripts.importSaveDoc')"
    :cancel-label="t('common.cancel')"
    wide
    @confirm="emit('pick')"
    @neutral="saveDoc"
    @cancel="emit('close')"
  >
    <h3 class="section">{{ t("scripts.importSectionTemplate") }}</h3>
    <!-- 可聚焦：键盘也能滚到模板里全选复制 -->
    <pre class="template" tabindex="0">{{ template }}</pre>
    <p class="hint">{{ t("scripts.importDialogMoreHint") }}</p>
  </AppConfirm>
</template>

<style scoped>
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
