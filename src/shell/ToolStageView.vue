<script setup lang="ts">
import { computed, shallowRef, watch } from "vue";
import { useRouter } from "vue-router";

import { useToolSessionStore } from "@/platform/toolSessionStore";
import { tools } from "@/tools/registry";

defineOptions({ name: "ToolStageView" });

const router = useRouter();
const session = useToolSessionStore();

// 舞台按工具各缓存一份，建立时认领工具；缓存期间全局路由已指向别处，不能再跟着 route 走
const stageRoute = shallowRef(router.currentRoute.value);
const tool = tools.find((t) => t.id === stageRoute.value.meta.tool) ?? null;

watch(router.currentRoute, (location) => {
  if (location.meta.tool === tool?.id) {
    stageRoute.value = location;
  }
});

// 工具关闭后卸掉页面，重开时从干净状态挂载
const showStage = computed(() => !!tool && session.isRunning(tool.id));
</script>

<template>
  <main class="stage">
    <RouterView v-if="showStage" :route="stageRoute" />
  </main>
</template>

<style scoped>
.stage {
  height: 100%;
  min-width: 0;
  min-height: 0;
  overflow: hidden;
  background: transparent;
  display: flex;
  flex-direction: column;
}
</style>
