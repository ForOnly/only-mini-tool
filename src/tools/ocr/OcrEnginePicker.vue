<script setup lang="ts">
/** 识别页左下角的引擎切换。只对本次打开生效，不写配置；切换与重识别的逻辑在 ocrStore。
 *  选项上的标记说明哪个是配置里的默认引擎、哪个还没配密钥。 */
import { storeToRefs } from "pinia";
import { computed } from "vue";
import { useI18n } from "vue-i18n";
import { useRouter } from "vue-router";

import AppSelect, { type AppSelectOption } from "@/components/common/AppSelect.vue";
import { useOcrSettingsStore } from "@/tools/ocr/ocrSettingsStore";
import { useOcrStore } from "@/tools/ocr/ocrStore";
import { vTip } from "@/components/common/tooltip";

const { t, te } = useI18n();
const router = useRouter();
const { busy, engineOverride, effectiveEngine } = storeToRefs(useOcrStore());
const { switchEngine } = useOcrStore();
const { engines, activeEngine } = storeToRefs(useOcrSettingsStore());
const { engineConfigured, engineLabelKey } = useOcrSettingsStore();

function nameOf(id: string): string {
  const key = engineLabelKey(id);
  return te(key) ? t(key) : id;
}

const options = computed<AppSelectOption[]>(() =>
  engines.value.map((eng) => {
    const tags: string[] = [];
    if (eng.id === activeEngine.value) {
      tags.push(t("ocr.engineDefaultTag"));
    }
    if (!engineConfigured(eng.id)) {
      tags.push(t("ocr.engineNotConfigured"));
    }
    const suffix = tags.length ? t("ocr.engineTags", { tags: tags.join(" · ") }) : "";
    return { value: eng.id, label: `${nameOf(eng.id)}${suffix}` };
  }),
);

const notConfigured = computed(
  () => engines.value.length > 0 && !engineConfigured(effectiveEngine.value),
);

// 默认引擎在配置页被改成和临时引擎相同时，就不再算临时
const temporary = computed(
  () => engineOverride.value != null && engineOverride.value !== activeEngine.value,
);
const tempHint = computed(() => t("ocr.engineTempHint", { name: nameOf(activeEngine.value) }));
/** 「去配置」落到当前引擎那张卡片；配置页按 query.engine 滚过去 */
function goConfigure() {
  void router.push({ path: "/tool-config/ocr", query: { engine: effectiveEngine.value } });
}
</script>

<template>
  <div v-if="engines.length" class="picker">
    <div class="row">
      <AppSelect
        class="engine"
        :model-value="effectiveEngine"
        :options="options"
        :disabled="busy"
        :aria-label="t('ocr.engineLabel')"
        v-tip="t('ocr.engineSessionHint')"
        @update:model-value="switchEngine"
      />
      <span v-if="temporary" class="tag" v-tip="tempHint">
        {{ t("ocr.engineTempTag") }}
      </span>
    </div>
    <button v-if="notConfigured" type="button" class="hint glass glass-strong" @click="goConfigure">
      {{ t("ocr.engineNotConfiguredHint") }} · {{ t("ocr.engineGoConfig") }}
    </button>
  </div>
</template>

<style scoped>
.picker {
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
  min-width: 0;
}

.row {
  display: flex;
  align-items: center;
  gap: var(--space-1);
}

/* 悬浮条里按内容收缩，和缩放按钮同高 */
.engine {
  width: auto;
  max-width: 16.5rem;
}

.engine :deep(.trigger) {
  min-height: 28px;
  padding: 0 var(--space-2);
  box-shadow: var(--glass-edge-shadow), var(--shadow-panel);
}

.engine :deep(.trigger > span) {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.tag {
  flex-shrink: 0;
  padding: 1px 6px;
  border-radius: var(--radius);
  background: color-mix(in srgb, var(--text) 10%, transparent);
  color: var(--text-muted);
  font-size: var(--text-xs, 12px);
  line-height: 1.5;
  white-space: nowrap;
}

.hint {
  appearance: none;
  height: 28px;
  padding: 0 var(--space-2);
  border: 0;
  border-radius: var(--radius);
  box-shadow: var(--glass-edge-shadow), var(--shadow-panel);
  color: var(--warning);
  font-size: var(--text-sm);
  line-height: 1;
  white-space: nowrap;
  cursor: pointer;
  /* 画布很窄时跟着收窄，文字用省略号截断 */
  max-width: 100%;
  overflow: hidden;
  text-overflow: ellipsis;
}

.hint:focus-visible {
  outline: 2px solid var(--focus-ring);
  outline-offset: 2px;
}
</style>
