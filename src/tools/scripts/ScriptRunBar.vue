<script setup lang="ts">
import { useI18n } from "vue-i18n";

import AppButton from "@/components/common/AppButton.vue";
import AppIcon from "@/components/common/AppIcon.vue";

defineProps<{
  dirty: boolean;
  running: boolean;
  saving?: boolean;
}>();

const emit = defineEmits<{
  back: [];
  save: [];
  run: [];
  cancel: [];
  popout: [];
}>();

const { t } = useI18n();
</script>

<template>
  <div class="run-bar">
    <!-- 左侧图标组：返回 + 拖出编辑器（状态文字已移底栏头部；260px 窄栏稳定单行） -->
    <div class="icon-group">
      <AppButton variant="ghost" icon :label="t('scripts.backToList')" @click="emit('back')">
        <AppIcon name="back" />
      </AppButton>
      <AppButton variant="ghost" icon :label="t('scripts.popOutEditor')" @click="emit('popout')">
        <AppIcon name="external" />
      </AppButton>
    </div>
    <div class="spacer" />
    <AppButton variant="ghost" :disabled="saving || !dirty" @click="emit('save')">
      {{ t("scripts.save") }}
    </AppButton>
    <AppButton v-if="!running" variant="primary" :disabled="saving" @click="emit('run')">
      {{ t("scripts.run") }}
    </AppButton>
    <AppButton v-else variant="primary" @click="emit('cancel')">
      {{ t("scripts.cancelRun") }}
    </AppButton>
  </div>
</template>

<style scoped>
.run-bar {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  padding-top: var(--space-2);
  border-top: 1px solid var(--border);
}

.icon-group {
  display: flex;
  align-items: center;
  gap: var(--space-1);
}

.spacer {
  flex: 1;
}
</style>
