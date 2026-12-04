import { computed, ref } from "vue";
import { defineStore } from "pinia";

import { getOcrSettings, saveOcrSettings } from "@/api/ocr";
import type { OcrEngineInfo, OcrSettingsBundle } from "@/api/types";
import {
  DEFAULT_OCR_ACTIVE_ENGINE,
  DEFAULT_OCR_INSPECTOR_PLACEMENT,
  DEFAULT_OCR_TIMEOUT_MS,
  normalizeInspectorPlacement,
  type OcrInspectorPlacement,
} from "@/tools/ocr/settings";
import { formatAppError } from "@/utils/error";

export const useOcrSettingsStore = defineStore("ocrSettings", () => {
  const engines = ref<OcrEngineInfo[]>([]);
  const values = ref<Record<string, string>>({});
  const activeEngine = ref(DEFAULT_OCR_ACTIVE_ENGINE);
  const timeoutMs = ref(DEFAULT_OCR_TIMEOUT_MS);
  const inspectorPlacement = ref<OcrInspectorPlacement>(DEFAULT_OCR_INSPECTOR_PLACEMENT);
  const busy = ref(false);
  const errorMessage = ref<string | null>(null);

  const activeEngineInfo = computed(
    () => engines.value.find((e) => e.id === activeEngine.value) ?? engines.value[0] ?? null,
  );

  /** 最近一次加载或保存时的表单快照；与当前表单不一致即有未保存改动。
   *  加载成功前为 null：加载失败时表单里只是默认值，不算用户的改动 */
  let baseline: string | null = null;

  function snapshot(): string {
    return JSON.stringify({
      activeEngine: activeEngine.value,
      timeoutMs: timeoutMs.value,
      inspectorPlacement: inspectorPlacement.value,
      values: values.value,
    });
  }

  const dirty = computed(() => baseline !== null && snapshot() !== baseline);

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
    errorMessage.value = null;
    baseline = snapshot();
  }

  async function save(): Promise<void> {
    busy.value = true;
    try {
      const info = activeEngineInfo.value;
      const fieldValues: Record<string, string> = {};
      if (info) {
        for (const field of info.fields) {
          fieldValues[field.settingKey] = (values.value[field.settingKey] ?? "").trim();
        }
      }
      const placement = normalizeInspectorPlacement(inspectorPlacement.value);
      await saveOcrSettings({
        activeEngine: activeEngine.value || DEFAULT_OCR_ACTIVE_ENGINE,
        timeoutMs: timeoutMs.value.trim() || DEFAULT_OCR_TIMEOUT_MS,
        inspectorPlacement: placement,
        values: fieldValues,
      });
      inspectorPlacement.value = placement;
      // 合并回本地 values，便于切引擎后仍看到已保存值
      values.value = { ...values.value, ...fieldValues };
      errorMessage.value = null;
      baseline = snapshot();
    } catch (error) {
      errorMessage.value = formatAppError(error);
      throw error;
    } finally {
      busy.value = false;
    }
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
    activeEngineInfo,
    timeoutMs,
    inspectorPlacement,
    busy,
    errorMessage,
    dirty,
    load,
    save,
    fieldLabelKey,
    engineLabelKey,
    engineConfigured,
  };
});
