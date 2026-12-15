<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from "vue";
import { useRoute, useRouter } from "vue-router";

import AppConfirm from "@/components/common/AppConfirm.vue";
import GlassBackdrop from "@/components/common/GlassBackdrop.vue";
import AppMessageHost from "@/components/common/AppMessageHost.vue";
import { useMainCloseGuard } from "@/composables/useMainCloseGuard";
import { useUpdaterStore } from "@/composables/updaterStore";
import AppTitleBar from "@/shell/AppTitleBar.vue";

const route = useRoute();
const router = useRouter();
const updater = useUpdaterStore();

const {
  open: closeConfirmOpen,
  message: closeConfirmMessage,
  confirm: confirmClose,
  cancel: cancelClose,
} = useMainCloseGuard();

// 启动后查一次更新：结果只落在齿轮角标和设置页，检查失败不弹提示
onMounted(() => {
  void updater.check();
});

// 进出工具舞台都即时切换：终端、编辑器不做淡入淡出。
// Transition 的离场沿用新一次渲染的 name，所以要同时看来源和目标
const toolInvolved = ref(!!route.meta.tool);
const removeAfterEach = router.afterEach((to, from, failure) => {
  if (!failure) {
    toolInvolved.value = !!(to.meta.tool || from.meta.tool);
  }
});
onUnmounted(removeAfterEach);

const transitionName = computed(() => (toolInvolved.value ? "none" : "view-fade"));
// 工具舞台按工具各留一份缓存，其余视图按路径
const viewKey = computed(() => (route.meta.tool ? `tool:${route.meta.tool}` : route.path));
</script>

<template>
  <div class="shell">
    <GlassBackdrop />

    <div class="content">
      <AppTitleBar />

      <div class="body">
        <RouterView v-slot="{ Component }">
          <Transition :name="transitionName" mode="out-in">
            <KeepAlive :include="['ToolStageView']">
              <component :is="Component" :key="viewKey" />
            </KeepAlive>
          </Transition>
        </RouterView>
      </div>
    </div>

    <AppMessageHost />

    <AppConfirm
      :open="closeConfirmOpen"
      :title="$t('shell.closeConfirmTitle')"
      :message="closeConfirmMessage"
      :confirm-label="$t('shell.closeConfirmAction')"
      :cancel-label="$t('common.cancel')"
      danger
      @confirm="confirmClose"
      @cancel="cancelClose"
    />
  </div>
</template>

<style scoped>
.shell {
  height: 100%;
  overflow: hidden;
  position: relative;
}

/* 浮在流光底层之上 */
.content {
  position: relative;
  z-index: 1;
  height: 100%;
  display: flex;
  flex-direction: column;
}

.body {
  flex: 1;
  min-height: 0;
}

.view-fade-enter-active,
.view-fade-leave-active {
  transition: opacity var(--motion-normal);
}

.view-fade-enter-from,
.view-fade-leave-to {
  opacity: 0;
}

@media (prefers-reduced-motion: reduce) {
  .view-fade-enter-active,
  .view-fade-leave-active {
    transition: none;
  }
}
</style>
