<script setup lang="ts">
/** 子窗口裸根：挂对应窗口 App + 全局 toast 宿主（子窗内错误可见）。 */

import AppMessageHost from "@/components/common/AppMessageHost.vue";
import GlassBackdrop from "@/components/common/GlassBackdrop.vue";
import type { ChildWindowSpec } from "@/windows";

defineProps<{
  spec: ChildWindowSpec;
}>();
</script>

<template>
  <div class="child-window-root">
    <GlassBackdrop />
    <div class="content">
      <component :is="spec.component" v-bind="spec.props" />
    </div>
    <AppMessageHost />
  </div>
</template>

<style scoped>
.child-window-root {
  position: relative;
  width: 100vw;
  height: 100vh;
  overflow: hidden;
}

.content {
  position: relative;
  z-index: 1;
  width: 100%;
  height: 100%;
}
</style>
