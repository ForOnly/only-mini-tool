import { computed, ref } from "vue";
import { defineStore } from "pinia";

import { getOcrSettings, saveOcrEngineSettings, saveOcrSettings, testOcrEngine } from "@/api/ocr";
import type { OcrEngineInfo, OcrEngineTestResult, OcrSettingsBundle } from "@/api/types";
import { i18n } from "@/i18n";
import {
  DEFAULT_OCR_ACTIVE_ENGINE,
  DEFAULT_OCR_HISTORY_DAYS,
  DEFAULT_OCR_HISTORY_LIMIT,
  DEFAULT_OCR_INSPECTOR_PLACEMENT,
  DEFAULT_OCR_TIMEOUT_MS,
  normalizeInspectorPlacement,
  type OcrInspectorPlacement,
} from "@/tools/ocr/settings";
import { formatAppError } from "@/utils/error";

const { t } = i18n.global;

type Form = {
  activeEngine: string;
  timeoutMs: string;
  inspectorPlacement: string;
  historyEnabled: boolean;
  historyLimit: string;
  historyDays: string;
  screenshotCopy: boolean;
  values: Record<string, string>;
};

/** OCR 配置：引擎字段按引擎各存各的，「默认引擎」单独选。 */
export const useOcrSettingsStore = defineStore("ocrSettings", () => {
  const engines = ref<OcrEngineInfo[]>([]);
  /** 所有引擎的字段值，按 setting 键 */
  const values = ref<Record<string, string>>({});
  const activeEngine = ref(DEFAULT_OCR_ACTIVE_ENGINE);
  const timeoutMs = ref(DEFAULT_OCR_TIMEOUT_MS);
  const inspectorPlacement = ref<OcrInspectorPlacement>(DEFAULT_OCR_INSPECTOR_PLACEMENT);
  const historyEnabled = ref(true);
  const historyLimit = ref(String(DEFAULT_OCR_HISTORY_LIMIT));
  const historyDays = ref(String(DEFAULT_OCR_HISTORY_DAYS));
  const screenshotCopy = ref(true);
  const busy = ref(false);
  /** 加载成功过没有。在这之前表单里只是默认值，存下去会把已有配置盖掉 */
  const loaded = ref(false);
  const errorMessage = ref<string | null>(null);

  /** 最近一次加载或保存时的表单；与当前表单不一致即有未保存改动。
   *  加载成功前为 null：加载失败时表单里只是默认值，不算用户的改动。
   *  保存时表单通常已经是发出去的样子，没有别的写入能提醒 dirty 重算，所以换基线必须是响应式的 */
  const baseline = ref<Form | null>(null);

  function form(): Form {
    return {
      activeEngine: activeEngine.value,
      timeoutMs: timeoutMs.value,
      inspectorPlacement: inspectorPlacement.value,
      historyEnabled: historyEnabled.value,
      historyLimit: historyLimit.value,
      historyDays: historyDays.value,
      screenshotCopy: screenshotCopy.value,
      // 基线要的是快照：直接引用的话它会随表单一起变
      values: { ...values.value },
    };
  }

  const dirty = computed(
    () => baseline.value !== null && JSON.stringify(form()) !== JSON.stringify(baseline.value),
  );

  function fieldValuesOf(id: string): Record<string, string> {
    const info = engines.value.find((engine) => engine.id === id);
    const out: Record<string, string> = {};
    for (const field of info?.fields ?? []) {
      out[field.settingKey] = (values.value[field.settingKey] ?? "").trim();
    }
    return out;
  }

  /** 这个引擎的卡片有没有未保存的改动。比的是原值、不带 trim，和整页的 dirty 同一个口径 */
  function engineDirty(id: string): boolean {
    if (!baseline.value) return false;
    const info = engines.value.find((engine) => engine.id === id);
    return (info?.fields ?? []).some(
      (field) =>
        (values.value[field.settingKey] ?? "") !== (baseline.value?.values[field.settingKey] ?? ""),
    );
  }

  async function load(): Promise<void> {
    const bundle: OcrSettingsBundle = await getOcrSettings();
    engines.value = bundle.engines;
    const next: Record<string, string> = {};
    for (const [k, v] of Object.entries(bundle.values ?? {})) {
      next[k] = v ?? "";
    }
    values.value = next;
    activeEngine.value = bundle.activeEngine || DEFAULT_OCR_ACTIVE_ENGINE;
    timeoutMs.value = bundle.timeoutMs || DEFAULT_OCR_TIMEOUT_MS;
    inspectorPlacement.value = normalizeInspectorPlacement(bundle.inspectorPlacement);
    historyEnabled.value = bundle.historyEnabled;
    historyLimit.value = String(bundle.historyLimit);
    historyDays.value = String(bundle.historyDays);
    screenshotCopy.value = bundle.screenshotCopy;
    errorMessage.value = null;
    baseline.value = form();
    loaded.value = true;
  }

  /** 条数与天数：非负整数，0 = 不限 */
  function parseCount(raw: string, invalidKey: string): number {
    const text = raw.trim();
    if (!/^\d+$/.test(text)) {
      // 前端自己的校验、文案已本地化：不带 code，避免命中 errors.validation_error 通用文案
      throw new Error(t(invalidKey));
    }
    return Number(text);
  }

  /** 页面的保存：有改动的引擎字段和与引擎无关的全局设置一起存 */
  async function save(): Promise<void> {
    busy.value = true;
    try {
      const placement = normalizeInspectorPlacement(inspectorPlacement.value);
      // 历史关着时那两个输入框不在页面上：沿用上次保存的值，不为看不见的输入框报错
      const limit = historyEnabled.value
        ? parseCount(historyLimit.value, "settings.ocrHistoryLimitInvalid")
        : Number(baseline.value?.historyLimit ?? DEFAULT_OCR_HISTORY_LIMIT);
      const days = historyEnabled.value
        ? parseCount(historyDays.value, "settings.ocrHistoryDaysInvalid")
        : Number(baseline.value?.historyDays ?? DEFAULT_OCR_HISTORY_DAYS);
      for (const engine of engines.value) {
        if (engineDirty(engine.id)) {
          await saveEngine(engine.id);
        }
      }
      // 全局项在发请求之前定下来
      const sent = {
        activeEngine: activeEngine.value,
        timeoutMs: timeoutMs.value,
        inspectorPlacement: placement,
        historyEnabled: historyEnabled.value,
        historyLimit: String(limit),
        historyDays: String(days),
        screenshotCopy: screenshotCopy.value,
      };
      // 先把表单归一化成发出去的样子再去等响应：等响应期间敲进来的改动留在表单里，仍算未保存
      inspectorPlacement.value = placement;
      historyLimit.value = sent.historyLimit;
      historyDays.value = sent.historyDays;
      await saveOcrSettings({
        ...sent,
        activeEngine: sent.activeEngine || DEFAULT_OCR_ACTIVE_ENGINE,
        timeoutMs: sent.timeoutMs.trim() || DEFAULT_OCR_TIMEOUT_MS,
        historyLimit: limit,
        historyDays: days,
      });
      errorMessage.value = null;
      // 基线记发出去的这一份
      baseline.value = { ...(baseline.value ?? form()), ...sent };
    } catch (error) {
      errorMessage.value = formatAppError(error, t);
      throw error;
    } finally {
      busy.value = false;
    }
  }

  /** 保存一个引擎的字段，默认引擎不跟着变 */
  async function saveEngine(id: string): Promise<void> {
    const saved = fieldValuesOf(id);
    await saveOcrEngineSettings({ engine: id, values: saved });
    for (const [key, value] of Object.entries(saved)) {
      // 等响应期间又被改过的字段不回写，留给人接着改；基线是存下去的值，它算未保存
      if ((values.value[key] ?? "").trim() === value) values.value[key] = value;
    }
    const base = baseline.value;
    if (base) {
      baseline.value = { ...base, values: { ...base.values, ...saved } };
    }
  }

  /** 用表单里的当前值拿内置样图真识别一次，不必先保存 */
  function testEngine(id: string): Promise<OcrEngineTestResult> {
    return testOcrEngine({ engine: id, values: fieldValuesOf(id) });
  }

  function fieldLabelKey(name: string): string {
    return `settings.ocrField_${name}`;
  }

  function engineLabelKey(id: string): string {
    return `settings.ocrEngine_${id}`;
  }

  /** 必填字段都已填；没登记的引擎按已配置算，不做误报。 */
  function engineConfigured(id: string): boolean {
    const info = engines.value.find((e) => e.id === id);
    if (!info) {
      return true;
    }
    return info.fields
      .filter((field) => field.required)
      .every((field) => (values.value[field.settingKey] ?? "").trim() !== "");
  }

  return {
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
    loaded,
    errorMessage,
    dirty,
    load,
    save,
    saveEngine,
    engineDirty,
    testEngine,
    fieldLabelKey,
    engineLabelKey,
    engineConfigured,
  };
});
