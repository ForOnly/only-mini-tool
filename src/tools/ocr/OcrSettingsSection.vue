<script setup lang="ts">
import { openUrl } from "@tauri-apps/plugin-opener";
import { storeToRefs } from "pinia";
import { computed, nextTick, onMounted, reactive, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { useRoute } from "vue-router";

import { clearOcrHistory } from "@/api/ocr";
import AppButton from "@/components/common/AppButton.vue";
import AppConfirm from "@/components/common/AppConfirm.vue";
import AppField from "@/components/common/AppField.vue";
import AppIcon from "@/components/common/AppIcon.vue";
import AppInput from "@/components/common/AppInput.vue";
import AppSelect, { type AppSelectOption } from "@/components/common/AppSelect.vue";
import { useMessageStore } from "@/composables/messageStore";
import { useUnsavedLeaveGuard } from "@/composables/useUnsavedLeaveGuard";
import type { OcrInspectorPlacement } from "@/tools/ocr/settings";
import { useOcrSettingsStore } from "@/tools/ocr/ocrSettingsStore";
import { formatAppError } from "@/utils/error";

const { t, te } = useI18n();
const route = useRoute();
const { success, error } = useMessageStore();
const {
  engines,
  values,
  activeEngine,
  timeoutMs,
  inspectorPlacement,
  historyEnabled,
  historyLimit,
  historyDays,
  screenshotCopy,
  busy,
  dirty,
  loaded,
} = storeToRefs(useOcrSettingsStore());
const { load, save, saveEngine, engineDirty, testEngine, fieldLabelKey, engineLabelKey } =
  useOcrSettingsStore();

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

/** 测试连接的状态按引擎各记各的 */
const testing = ref<string | null>(null);
const testResult = reactive<Record<string, { ok: boolean; text: string }>>({});

async function onTest(id: string) {
  testing.value = id;
  try {
    const result = await testEngine(id);
    const summary = t("settings.ocrTestOk", { count: result.wordCount, ms: result.elapsedMs });
    testResult[id] = { ok: true, text: result.text ? `${summary} ${result.text}` : summary };
  } catch (err) {
    testResult[id] = { ok: false, text: formatAppError(err, (key) => t(key)) };
  } finally {
    testing.value = null;
  }
}

const clearing = ref(false);

async function onClearHistory(): Promise<void> {
  clearing.value = false;
  try {
    await clearOcrHistory();
    success(t("settings.ocrHistoryCleared"));
  } catch (err) {
    report(err);
  }
}

/** 识别页与结果浮层的「去配置」带着引擎 id 过来，直接落到那张卡片 */
async function scrollToEngine() {
  const engine = typeof route.query.engine === "string" ? route.query.engine : "";
  if (!engine) {
    return;
  }
  await nextTick();
  document.getElementById(`ocr-engine-${engine}`)?.scrollIntoView({ block: "center" });
}

onMounted(async () => {
  try {
    await load();
  } catch (err) {
    report(err);
  }
  // 卡片要等配置加载完才画出来，落点放在加载之后
  await scrollToEngine();
});

watch(
  () => route.query.engine,
  () => void scrollToEngine(),
);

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

async function onSaveEngine(id: string) {
  try {
    await saveEngine(id);
    success(t("settings.ocrSaved"));
  } catch (err) {
    report(err);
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

    <AppField :label="t('settings.ocrDefaultEngine')">
      <AppSelect v-model="activeEngine" :options="engineOptions" />
    </AppField>

    <!-- 每个引擎一张卡片，各存各的字段；配第二个引擎不会动到默认引擎 -->
    <article
      v-for="engine in engines"
      :id="`ocr-engine-${engine.id}`"
      :key="engine.id"
      class="card"
    >
      <header class="card-head">
        <h3>
          {{ labelForEngine(engine.id) }}
          <span v-if="engine.id === activeEngine" class="tag">
            {{ t("settings.ocrEngineDefaultTag") }}
          </span>
        </h3>
        <div class="actions">
          <AppButton :disabled="testing === engine.id" @click="onTest(engine.id)">
            {{ testing === engine.id ? t("settings.ocrTesting") : t("settings.ocrTestConnection") }}
          </AppButton>
          <AppButton
            variant="primary"
            :disabled="busy || !engineDirty(engine.id)"
            @click="onSaveEngine(engine.id)"
          >
            {{ t("settings.ocrSave") }}
          </AppButton>
        </div>
      </header>
      <p v-if="testResult[engine.id]" class="test-result" :class="{ ok: testResult[engine.id].ok }">
        {{ testResult[engine.id].text }}
      </p>

      <AppField
        v-for="field in engine.fields"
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
    </article>

    <h3>{{ t("settings.ocrGeneralTitle") }}</h3>
    <AppField :label="t('settings.ocrTimeout')">
      <AppInput v-model="timeoutMs" type="number" :min="1" :step="1000" />
    </AppField>
    <AppField :label="t('settings.ocrInspectorPlacement')">
      <AppSelect v-model="inspectorPlacement" :options="placementOptions" />
    </AppField>

    <h3>{{ t("settings.ocrHistoryTitle") }}</h3>
    <label class="check">
      <input v-model="historyEnabled" type="checkbox" />
      <span>{{ t("settings.ocrHistoryEnable") }}</span>
    </label>
    <template v-if="historyEnabled">
      <AppField :label="t('settings.ocrHistoryLimit')" :hint="t('settings.ocrHistoryZero')">
        <AppInput v-model="historyLimit" type="number" :min="0" :step="10" />
      </AppField>
      <AppField :label="t('settings.ocrHistoryDays')" :hint="t('settings.ocrHistoryZero')">
        <AppInput v-model="historyDays" type="number" :min="0" :step="1" />
      </AppField>
    </template>
    <p class="hint">{{ t("settings.ocrHistoryPrivacy") }}</p>
    <AppButton variant="ghost" :disabled="clearing" @click="clearing = true">
      {{ t("settings.ocrHistoryClear") }}
    </AppButton>

    <h3>{{ t("ocr.screenshotTitle") }}</h3>
    <label class="check">
      <input v-model="screenshotCopy" type="checkbox" />
      <span>{{ t("settings.ocrScreenshotCopy") }}</span>
    </label>

    <AppButton variant="primary" :disabled="busy || !loaded" @click="onSave">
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
    <AppConfirm
      :open="clearing"
      :title="t('settings.ocrHistoryClear')"
      :message="t('settings.ocrHistoryClearConfirm')"
      :confirm-label="t('settings.ocrHistoryClear')"
      :cancel-label="t('common.cancel')"
      @confirm="onClearHistory"
      @cancel="clearing = false"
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

h3 {
  margin: var(--space-4) 0 var(--space-2);
  font-size: var(--text-md);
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

.card {
  margin-top: var(--space-4);
  padding: var(--space-3);
  border: 1px solid var(--glass-control-border);
  border-radius: var(--radius);
  scroll-margin-block: var(--space-4);
}

.card-head {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-2);
  margin-bottom: var(--space-2);
}

.card-head h3 {
  margin: 0;
}

.tag {
  margin-left: var(--space-2);
  padding: 1px 6px;
  border-radius: 999px;
  background: color-mix(in srgb, var(--text) 8%, transparent);
  color: var(--text-muted);
  font-size: var(--text-xs);
}

.actions {
  display: flex;
  gap: var(--space-2);
}

.test-result {
  margin: 0 0 var(--space-3);
  font-size: var(--text-sm);
  line-height: 1.4;
  color: var(--danger);
  overflow-wrap: anywhere;
}

.test-result.ok {
  color: var(--text-muted);
}

.check {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  margin-bottom: var(--space-3);
  font-size: var(--text-md);
  color: var(--text);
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
