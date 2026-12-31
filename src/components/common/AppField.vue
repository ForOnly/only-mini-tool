<script setup lang="ts">
import { computed, provide, useId } from "vue";

import { FIELD_KEY } from "@/components/common/fieldContext";
import AppHelpTip from "@/components/common/AppHelpTip.vue";

/** 表单字段：标签 + 控件 + 提示。AppInput / AppSelect 放在插槽里会自动拿到 id，
 *  与显式 <label for> 关联；hint 同时作为控件的 aria-describedby。
 *  compact：侧栏等窄处的紧凑样式（小号、弱化的标签）。 */

const props = withDefaults(
  defineProps<{
    label: string;
    hint?: string;
    tip?: string;
    required?: boolean;
    compact?: boolean;
  }>(),
  {
    hint: "",
    tip: "",
    required: false,
    compact: false,
  },
);

const controlId = useId();
const hintId = useId();

provide(FIELD_KEY, {
  controlId,
  describedBy: computed(() => (props.hint || props.tip ? hintId : undefined)),
});
</script>

<template>
  <div class="app-field" :class="{ compact }">
    <div class="label-row">
      <label :for="controlId" class="label">
        {{ label }}<span v-if="required" class="required" aria-hidden="true"> *</span>
      </label>
      <AppHelpTip v-if="tip" :label="label" :text="tip" />
      <!-- 标签右侧的补充入口（如密钥的获取链接） -->
      <slot name="label-extra" />
    </div>
    <!-- 原生控件（如 checkbox）不参与注入，从插槽参数拿 id 自行绑定 -->
    <slot :control-id="controlId" />
    <p v-if="hint" :id="hintId" class="hint">{{ hint }}</p>
    <span v-else-if="tip" :id="hintId" hidden>{{ tip }}</span>
  </div>
</template>

<style scoped>
.app-field {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
  margin-bottom: var(--space-4);
  font-size: var(--text-md);
  color: var(--text);
}

/* 标签与补充入口紧挨着排，不随行宽拉开 */
.label-row {
  display: flex;
  align-items: baseline;
  gap: var(--space-2);
}

.label {
  user-select: none;
}

.required {
  color: var(--danger);
}

.hint {
  margin: 0;
  font-size: var(--text-sm);
  line-height: 1.4;
  color: var(--text-muted);
}

.compact {
  gap: var(--space-1);
  margin-bottom: 0;
  font-size: var(--text-sm);
  color: var(--text-muted);
}

.compact .hint {
  font-size: var(--text-xs, 12px);
  line-height: 1.3;
}
</style>
