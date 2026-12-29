<script setup lang="ts">
/** 脚本详情页顶栏：返回 / 模式切换 / 脚本名（点开切换脚本）与状态 / 生效运行时，右侧是终端、保存、运行。
 *  编辑模式多出拖出编辑器与配置入口；运行模式只留运行相关的东西。 */

import { computed } from "vue";
import { useI18n } from "vue-i18n";

import AppButton from "@/components/common/AppButton.vue";
import AppIcon from "@/components/common/AppIcon.vue";
import AppSegmented from "@/components/common/AppSegmented.vue";
import type { DetailMode } from "@/tools/scripts/viewMode";
import ScriptSwitcher from "@/tools/scripts/ScriptSwitcher.vue";

withDefaults(
  defineProps<{
    scriptId: number;
    name: string;
    mode: DetailMode;
    dirty: boolean;
    saving?: boolean;
    running: boolean;
    /** 生效的运行时名；语言没有默认运行时也没绑时为空串；不传 = 尚未解析出来（不显示） */
    runtimeLabel?: string;
    /** 「未保存 · 已运行 Ns」 */
    statusText?: string;
  }>(),
  {
    saving: false,
    runtimeLabel: undefined,
    statusText: "",
  },
);

const emit = defineEmits<{
  back: [];
  "update:mode": [mode: DetailMode];
  /** 在脚本名下拉里选了别的脚本 */
  switch: [id: number];
  popout: [];
  terminal: [];
  config: [];
  save: [];
  run: [];
  cancel: [];
}>();

const { t } = useI18n();
const modeOptions = computed<{ value: DetailMode; label: string }[]>(() => [
  { value: "run", label: t("scripts.modeRun") },
  { value: "edit", label: t("scripts.modeEdit") },
]);
</script>

<template>
  <header class="editor-header glass-bar">
    <div class="icon-group">
      <AppButton variant="ghost" icon :label="t('scripts.backToList')" @click="emit('back')">
        <AppIcon name="back" />
      </AppButton>
      <AppButton
        v-if="mode === 'edit'"
        variant="ghost"
        icon
        :label="t('scripts.popOutEditor')"
        @click="emit('popout')"
      >
        <AppIcon name="external" />
      </AppButton>
    </div>
    <AppSegmented
      :model-value="mode"
      :options="modeOptions"
      :label="t('scripts.modeSwitch')"
      @update:model-value="emit('update:mode', $event)"
    />
    <ScriptSwitcher :script-id="scriptId" :name="name" @switch="emit('switch', $event)" />
    <span v-if="statusText" class="status" :class="{ dirty }">
      <i v-if="dirty" class="dot" aria-hidden="true" />
      {{ statusText }}
    </span>
    <span v-if="runtimeLabel !== undefined" class="runtime" :class="{ missing: !runtimeLabel }">
      {{ runtimeLabel || t("scripts.runtimeMissing") }}
    </span>
    <div class="spacer" />
    <AppButton variant="ghost" @click="emit('terminal')">{{ t("terminal.open") }}</AppButton>
    <template v-if="mode === 'edit'">
      <AppButton variant="ghost" icon :label="t('scripts.openConfig')" @click="emit('config')">
        <AppIcon name="gear" />
      </AppButton>
      <AppButton variant="ghost" :disabled="saving || !dirty" @click="emit('save')">
        {{ t("scripts.save") }}
      </AppButton>
    </template>
    <AppButton v-if="!running" variant="primary" :disabled="saving" @click="emit('run')">
      {{ t("scripts.run") }}
    </AppButton>
    <AppButton v-else variant="primary" @click="emit('cancel')">
      {{ t("scripts.cancelRun") }}
    </AppButton>
  </header>
</template>

<style scoped>
.editor-header {
  display: flex;
  align-items: center;
  flex-shrink: 0;
  gap: var(--space-2);
  padding: var(--space-1) var(--space-3);
}

.icon-group {
  display: flex;
  align-items: center;
  gap: var(--space-1);
}

.status {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  flex-shrink: 0;
  color: var(--text-muted);
  font-size: var(--text-sm);
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
}

.status.dirty {
  color: var(--warning, #c47f17);
}

/* 没有「未保存」圆点时用间隔点和脚本名分开 */
.status:not(.dirty)::before {
  content: "·";
}

.dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: currentColor;
}

.runtime {
  flex-shrink: 0;
  max-width: 9em;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  padding: 1px 6px;
  border-radius: var(--radius);
  color: var(--accent-text);
  background: color-mix(in srgb, var(--accent) 12%, transparent);
  font-size: var(--text-xs, 12px);
}

.runtime.missing {
  color: var(--warning);
  background: color-mix(in srgb, var(--warning) 12%, transparent);
}

.spacer {
  flex: 1;
}
</style>
