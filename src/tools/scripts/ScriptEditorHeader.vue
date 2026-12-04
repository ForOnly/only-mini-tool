<script setup lang="ts">
/** 编辑页顶栏：返回 / 拖出 / 脚本名与状态 / 生效 venv，右侧是终端、配置入口、保存、运行。
 *  取代原先挤在左栏顶部的操作条——操作横贯整行，窄窗下靠脚本名让位。 */

import { useI18n } from "vue-i18n";

import AppButton from "@/components/common/AppButton.vue";
import AppIcon from "@/components/common/AppIcon.vue";

withDefaults(
  defineProps<{
    name: string;
    dirty: boolean;
    saving?: boolean;
    running: boolean;
    /** 生效的 venv 名；空串 = 全局 Python；不传 = 尚未解析出来（不显示） */
    venvLabel?: string;
    /** 「未保存 · 已运行 Ns」 */
    statusText?: string;
  }>(),
  {
    saving: false,
    venvLabel: undefined,
    statusText: "",
  },
);

const emit = defineEmits<{
  back: [];
  popout: [];
  terminal: [];
  config: [];
  save: [];
  run: [];
  cancel: [];
}>();

const { t } = useI18n();
</script>

<template>
  <header class="editor-header glass-bar">
    <div class="icon-group">
      <AppButton variant="ghost" icon :label="t('scripts.backToList')" @click="emit('back')">
        <AppIcon name="back" />
      </AppButton>
      <AppButton variant="ghost" icon :label="t('scripts.popOutEditor')" @click="emit('popout')">
        <AppIcon name="external" />
      </AppButton>
    </div>
    <span class="name" :title="name">{{ name }}</span>
    <span v-if="statusText" class="status" :class="{ dirty }">
      <i v-if="dirty" class="dot" aria-hidden="true" />
      {{ statusText }}
    </span>
    <span v-if="venvLabel !== undefined" class="venv" :class="{ global: !venvLabel }">
      {{ venvLabel || t("scripts.venvGlobal") }}
    </span>
    <div class="spacer" />
    <AppButton variant="ghost" @click="emit('terminal')">{{ t("terminal.open") }}</AppButton>
    <AppButton variant="ghost" icon :label="t('scripts.openConfig')" @click="emit('config')">
      <AppIcon name="gear" />
    </AppButton>
    <AppButton variant="ghost" :disabled="saving || !dirty" @click="emit('save')">
      {{ t("scripts.save") }}
    </AppButton>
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

.name {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-weight: 600;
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

.venv {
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

.venv.global {
  color: var(--text-muted);
  background: color-mix(in srgb, var(--text-muted) 12%, transparent);
}

.spacer {
  flex: 1;
}
</style>
