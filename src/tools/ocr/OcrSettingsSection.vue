<script setup lang="ts">
import { openUrl } from "@tauri-apps/plugin-opener";
import { storeToRefs } from "pinia";
import { computed, onMounted } from "vue";
import { useI18n } from "vue-i18n";

import AppButton from "@/components/common/AppButton.vue";
import AppField from "@/components/common/AppField.vue";
import AppIcon from "@/components/common/AppIcon.vue";
import AppInput from "@/components/common/AppInput.vue";
import AppSelect, { type AppSelectOption } from "@/components/common/AppSelect.vue";
import AppConfirm from "@/components/common/AppConfirm.vue";
import { useMessageStore } from "@/composables/messageStore";
import { useUnsavedLeaveGuard } from "@/composables/useUnsavedLeaveGuard";
import type { OcrInspectorPlacement } from "@/tools/ocr/settings";
import { useOcrSettingsStore } from "@/tools/ocr/ocrSettingsStore";
import { formatAppError } from "@/utils/error";

const { t, te } = useI18n();
const { success, error } = useMessageStore();
const {
  engines,
  values,
  activeEngine,
  activeEngineInfo,
  timeoutMs,
  inspectorPlacement,
  busy,
  dirty,
} = storeToRefs(useOcrSettingsStore());
const { load, save, fieldLabelKey, engineLabelKey } = useOcrSettingsStore();

const activeFields = computed(() => activeEngineInfo.value?.fields ?? []);

function report(err: unknown) {
  error(formatAppError(err, (key) => t(key)));
}

function labelForEngine(id: string): string {
  const key = engineLabelKey(id);
  return te(key) ? t(key) : id;
}

function labelForField(name: string): string {
  const key = fieldLabelKey(name);
  return te(key) ? t(key) : name;
}

function fieldLabel(name: string, required: boolean): string {
  const base = labelForField(name);
  return required ? base : `${base}（${t("settings.ocrFieldOptional")}）`;
}

const engineOptions = computed<AppSelectOption[]>(() =>
  engines.value.map((eng) => ({ value: eng.id, label: labelForEngine(eng.id) })),
);

const placementOptions = computed<AppSelectOption<OcrInspectorPlacement>[]>(() => [
  { value: "left", label: t("settings.ocrInspectorPlacementLeft") },
  { value: "right", label: t("settings.ocrInspectorPlacementRight") },
  { value: "bottom", label: t("settings.ocrInspectorPlacementBottom") },
]);

function inputType(kind: string): "text" | "password" | "url" {
  if (kind === "password") return "password";
  if (kind === "url") return "url";
  return "text";
}

/** 在系统浏览器打开密钥的获取页面；可打开的域名在 capabilities 里限定 */
async function openHelp(url: string) {
  try {
    await openUrl(url);
  } catch (err) {
    report(err);
  }
}

onMounted(() => {
  void load().catch(report);
});

async function onSave(): Promise<boolean> {
  try {
    await save();
    success(t("settings.ocrSaved"));
    return true;
  } catch (err) {
    report(err);
    return false;
  }
}

const leave = useUnsavedLeaveGuard({
  isDirty: () => dirty.value,
  save: onSave,
  // 丢弃即重新拉取已保存的配置，表单回到后端状态；拉取失败只提示，不拦离开
  discard: () => load().catch(report),
});
</script>

<template>
  <section class="section glass">
    <h2>{{ t("settings.ocrSection") }}</h2>
    <p class="hint">{{ t("settings.ocrKeyringHint") }}</p>
    <AppField :label="t('settings.ocrEngine')">
      <AppSelect v-model="activeEngine" :options="engineOptions" />
    </AppField>

    <AppField
      v-for="field in activeFields"
      :key="field.settingKey"
      :label="fieldLabel(field.name, field.required)"
    >
      <template v-if="field.helpUrl" #label-extra>
        <button type="button" class="help-link" @click="openHelp(field.helpUrl)">
          {{ t("settings.ocrFieldHelp") }}
          <AppIcon name="external" :size="12" />
        </button>
      </template>
      <AppInput
        v-model="values[field.settingKey]"
        :type="inputType(field.kind)"
        :placeholder="field.name === 'model' ? 'PP-OCRv5' : undefined"
      />
    </AppField>

    <AppField :label="t('settings.ocrTimeout')">
      <AppInput v-model="timeoutMs" type="number" :min="1" :step="1000" />
    </AppField>
    <AppField :label="t('settings.ocrInspectorPlacement')">
      <AppSelect v-model="inspectorPlacement" :options="placementOptions" />
    </AppField>
    <AppButton variant="primary" :disabled="busy" @click="onSave">
      {{ t("settings.ocrSave") }}
    </AppButton>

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
  padding: var(--space-4);
  border-radius: var(--radius);
  box-shadow: var(--glass-edge-shadow), var(--shadow-panel);
}

h2 {
  margin: 0 0 var(--space-2);
  font-size: var(--text-base);
  font-weight: var(--font-weight-title);
  color: var(--text);
}

.hint {
  margin: 0 0 var(--space-3);
  font-size: var(--text-sm);
  color: var(--text-muted);
  line-height: 1.4;
}

/* 与 AppInput 的 420px 上限对齐 */
.section .app-input,
.section .app-select {
  max-width: 420px;
}

.help-link {
  appearance: none;
  border: 0;
  padding: 0;
  background: transparent;
  display: inline-flex;
  align-items: center;
  gap: var(--space-1);
  font-size: var(--text-sm);
  color: var(--accent-text);
  cursor: pointer;
}

.help-link:hover {
  text-decoration: underline;
}

.help-link:focus-visible {
  outline: 2px solid var(--focus-ring);
  outline-offset: 2px;
}
</style>
