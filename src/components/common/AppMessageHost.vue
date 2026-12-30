<script setup lang="ts">
import { storeToRefs } from "pinia";

import AppMessage from "@/components/common/AppMessage.vue";
import { useMessageStore } from "@/composables/messageStore";

const { messages } = storeToRefs(useMessageStore());
const { dismiss } = useMessageStore();
</script>

<template>
  <div class="host" aria-live="polite">
    <TransitionGroup name="msg" tag="div" class="stack">
      <AppMessage v-for="item in messages" :key="item.id" :item="item" @close="dismiss(item.id)" />
    </TransitionGroup>
  </div>
</template>

<style scoped>
.host {
  position: fixed;
  top: calc(var(--titlebar-height) + var(--space-2));
  inset-inline: 0;
  /* 要压过确认框：遮罩 --z-dialog、内容 +1、下拉列表 +2，不然保存失败的提示被遮罩压暗 */
  z-index: calc(var(--z-dialog) + 3);
  display: flex;
  flex-direction: column;
  align-items: center;
  pointer-events: none;
  padding-inline: var(--space-4);
}

.stack {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: var(--space-2);
  width: 100%;
  max-width: min(400px, 100%);
}

.stack :deep(.msg) {
  pointer-events: auto;
}

.msg-enter-active,
.msg-leave-active {
  transition:
    opacity var(--motion-normal),
    transform var(--motion-normal);
}

.msg-move {
  transition: transform var(--motion-normal);
}

.msg-enter-from {
  opacity: 0;
  transform: translateY(-8px);
}

.msg-leave-to {
  opacity: 0;
  transform: translateY(-8px);
}

.msg-leave-active {
  position: absolute;
  width: min(400px, calc(100vw - 2 * var(--space-4)));
}

:root[data-motion="off"] .msg-enter-active,
:root[data-motion="off"] .msg-leave-active,
:root[data-motion="off"] .msg-move {
  transition: opacity var(--motion-fast);
}

:root[data-motion="off"] .msg-enter-from,
:root[data-motion="off"] .msg-leave-to {
  transform: none;
}
</style>
