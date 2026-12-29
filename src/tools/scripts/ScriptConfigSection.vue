<script setup lang="ts">
/** 左栏「配置」段：名称、描述、workspace、语言、运行时绑定、超时覆盖与全局快捷键。
 *  运行时下拉只列同语言的；不绑就是跟随语言默认，语言没有默认时给一行提示。 */

import { computed } from "vue";
import { useI18n } from "vue-i18n";
import { useRouter } from "vue-router";
import { open } from "@tauri-apps/plugin-dialog";

import AppButton from "@/components/common/AppButton.vue";
import AppField from "@/components/common/AppField.vue";
import AppInput from "@/components/common/AppInput.vue";
import AppSelect, { type AppSelectOption } from "@/components/common/AppSelect.vue";
import HotkeyRecorder from "@/components/common/HotkeyRecorder.vue";
import type { LanguageDef, RuntimeDto, ScriptDto } from "@/api/types";
import { languageLabel } from "@/tools/scripts/languages";
import { timeoutInputText, timeoutMsFromInput } from "@/tools/scripts/timeout";

const props = defineProps<{
  draft: ScriptDto;
  languages: LanguageDef[];
  runtimes: RuntimeDto[];
  /** 脚本实际会用的运行时最近一次检测是坏的（编辑页算的，运行模式也要用）；没有就是空 */
  unusableRuntime?: RuntimeDto | null;
}>();

const emit = defineEmits<{
  "update:draft": [value: ScriptDto];
}>();

const { t } = useI18n();
const router = useRouter();

const languageOptions = computed<AppSelectOption[]>(() =>
  props.languages.map((def) => ({ value: def.id, label: languageLabel(def, t) })),
);

const sameLanguage = computed(() =>
  props.runtimes.filter((rt) => rt.languageId === props.draft.languageId),
);

const runtimeOptions = computed<AppSelectOption[]>(() =>
  sameLanguage.value.map((rt) => ({
    value: String(rt.id),
    label: rt.isDefault ? `${rt.name} · ${t("scripts.runtimeDefaultTag")}` : rt.name,
  })),
);

/** 语言没有默认运行时、脚本也没绑：点运行会报错，配置区先说明 */
const runtimeMissing = computed(
  () => props.draft.runtimeId == null && !sameLanguage.value.some((rt) => rt.isDefault),
);

/** 到设置的工具配置页修运行时，带着 id 过去，那边滚到这一行 */
function goConfigure() {
  const rt = props.unusableRuntime;
  if (!rt) return;
  void router.push({ path: "/tool-config/scripts", query: { runtime: String(rt.id) } });
}

function patch(partial: Partial<ScriptDto>) {
  emit("update:draft", { ...props.draft, ...partial });
}

function onLanguageChange(languageId: string) {
  // 绑定的运行时属于旧语言，带着保存会被拒
  patch({ languageId, runtimeId: undefined });
}

async function pickWorkspace() {
  const selected = await open({ directory: true, multiple: false });
  if (typeof selected === "string") {
    patch({ workspacePath: selected });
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
    <AppField compact :label="t('scripts.language')">
      <AppSelect
        :model-value="draft.languageId"
        :options="languageOptions"
        @update:model-value="onLanguageChange"
      />
    </AppField>
    <AppField compact :label="t('scripts.runtimeBind')">
      <AppSelect
        :model-value="draft.runtimeId == null ? '' : String(draft.runtimeId)"
        :options="runtimeOptions"
        :unset-label="t('scripts.runtimeFollowDefault')"
        @update:model-value="(id) => patch({ runtimeId: id ? Number(id) : undefined })"
      />
    </AppField>
    <div v-if="unusableRuntime" class="row unusable">
      <p class="warning">
        {{
          t("scripts.runtimeUnusableHint", {
            name: unusableRuntime.name,
            detail: unusableRuntime.lastCheckDetail ?? "",
          })
        }}
      </p>
      <AppButton variant="ghost" class="shrink" @click="goConfigure">
        {{ t("scripts.runtimeUnusableGo") }}
      </AppButton>
    </div>
    <AppField compact :label="t('scripts.timeout')" :hint="t('scripts.timeoutHint')">
      <AppInput
        type="number"
        min="1"
        max="86400"
        step="1"
        :model-value="timeoutInputText(draft.timeoutMs)"
        :placeholder="t('scripts.timeoutFollowDefault')"
        @update:model-value="patch({ timeoutMs: timeoutMsFromInput($event) })"
      />
    </AppField>
    <AppField compact :label="t('scripts.hotkey')" :hint="t('scripts.hotkeyHint')">
      <HotkeyRecorder
        :model-value="draft.hotkey"
        @update:model-value="patch({ hotkey: $event || undefined })"
      />
    </AppField>
    <p v-if="runtimeMissing" class="warning">{{ t("scripts.runtimeMissingHint") }}</p>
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

/* 不可用警告贴着运行时选择框，文字占满、按钮靠右 */
.unusable {
  margin-top: calc(var(--space-2) * -1);
  align-items: baseline;
}

.unusable .warning {
  margin: 0;
  flex: 1;
  min-width: 0;
}

.shrink {
  flex-shrink: 0;
}
</style>
