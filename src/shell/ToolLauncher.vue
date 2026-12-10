<script setup lang="ts">
import { computed, ref } from "vue";
import { useI18n } from "vue-i18n";
import {
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuPortal,
  DropdownMenuRoot,
  DropdownMenuTrigger,
} from "reka-ui";
import { useRouter } from "vue-router";

import AppConfirm from "@/components/common/AppConfirm.vue";
import type { ContextMenuItem } from "@/components/common/contextMenuTypes";
import ToolCard from "@/components/common/ToolCard.vue";
import { toolEntryPath } from "@/router";
import { useToolSessionStore } from "@/platform/toolSessionStore";
import { tools } from "@/tools/registry";

const { t } = useI18n();
const router = useRouter();
const session = useToolSessionStore();

const sortedTools = computed(() => [...tools].sort((a, b) => a.order - b.order));

/** 每张卡片各自一个菜单，同一时刻只开一个 */
const openId = ref<string | null>(null);
const confirmCloseId = ref<string | null>(null);

const menuItems = computed<ContextMenuItem[]>(() => {
  const id = openId.value;
  if (!id) {
    return [];
  }
  const tool = tools.find((item) => item.id === id);
  const busy = session.isDisposing(id);
  return [
    { id: "open", label: t("launcher.open"), disabled: busy },
    {
      id: "configure",
      label: t("launcher.configure"),
      disabled: busy || !tool?.settingsSection,
    },
    {
      id: "close",
      label: t("launcher.close"),
      disabled: busy || !session.isRunning(id),
      danger: true,
    },
  ];
});

const confirmCloseTitle = computed(() => t("launcher.closeConfirmTitle"));
/** 工具点名了会丢什么（未保存的草稿、运行中的脚本）就照它说的，否则是通用提示 */
const confirmCloseMessage = computed(() => {
  const tool = tools.find((item) => item.id === confirmCloseId.value);
  const warnings = tool?.session?.closeWarnings?.() ?? [];
  return warnings.length ? warnings.join("\n") : t("launcher.closeConfirmMessage");
});

function onOpenChange(toolId: string, open: boolean) {
  openId.value = open ? toolId : null;
}

// 选中后 Reka 自行关菜单
async function onMenuSelect(actionId: string) {
  const id = openId.value;
  if (!id) {
    return;
  }
  if (actionId === "open") {
    await router.push(toolEntryPath(id));
    return;
  }
  if (actionId === "configure") {
    await router.push(`/tool-config/${id}`);
    return;
  }
  if (actionId === "close") {
    confirmCloseId.value = id;
  }
}

async function confirmClose() {
  const id = confirmCloseId.value;
  confirmCloseId.value = null;
  if (!id) {
    return;
  }
  await session.dispose(id);
}

function cancelClose() {
  confirmCloseId.value = null;
}
</script>

<template>
  <div class="launcher">
    <div class="grid-wrap">
      <div class="grid" role="list">
        <div v-for="tool in sortedTools" :key="tool.id" class="card-wrap" role="listitem">
          <!-- 非模态：点别的卡片时那一下点击不被吞掉，直接切到那个菜单 -->
          <DropdownMenuRoot
            :open="openId === tool.id"
            :modal="false"
            @update:open="(open) => onOpenChange(tool.id, open)"
          >
            <DropdownMenuTrigger as-child>
              <ToolCard
                :title="t(tool.labelKey)"
                :description="tool.descriptionKey ? t(tool.descriptionKey) : undefined"
                :icon="tool.icon"
                :running="session.isRunning(tool.id)"
              />
            </DropdownMenuTrigger>
            <DropdownMenuPortal>
              <!-- 弹层根元素由 Reka 经 Teleport 渲染，且 MenuContent 的根是片段：scoped 的作用域属性传不到它上，
                   这一处改用 CSS Modules（类名直接写在元素上）。插槽里的菜单项仍走 scoped -->
              <DropdownMenuContent
                :class="[$style.menu, 'glass', 'glass-strong']"
                align="center"
                :side-offset="4"
                :collision-padding="8"
              >
                <DropdownMenuItem
                  v-for="item in menuItems"
                  :key="item.id"
                  class="menu-item"
                  :class="{ danger: item.danger }"
                  :disabled="item.disabled"
                  :text-value="item.label"
                  @select="onMenuSelect(item.id)"
                >
                  {{ item.label }}
                </DropdownMenuItem>
              </DropdownMenuContent>
            </DropdownMenuPortal>
          </DropdownMenuRoot>
        </div>
      </div>
    </div>

    <AppConfirm
      :open="!!confirmCloseId"
      :title="confirmCloseTitle"
      :message="confirmCloseMessage"
      :confirm-label="t('launcher.close')"
      :cancel-label="t('launcher.cancel')"
      danger
      @confirm="confirmClose"
      @cancel="cancelClose"
    />
  </div>
</template>

<style scoped>
.launcher {
  display: flex;
  flex-direction: column;
  height: 100%;
  padding: var(--space-5);
  overflow: hidden;
}

.grid-wrap {
  flex: 1;
  min-height: 0;
  overflow: auto;
}

.grid {
  display: grid;
  grid-template-columns: repeat(
    auto-fill,
    minmax(var(--launcher-card-min), var(--launcher-card-max))
  );
  gap: var(--launcher-gap);
  align-content: start;
  justify-content: start;
}

.card-wrap {
  position: relative;
}

.menu-item {
  appearance: none;
  border: 0;
  background: transparent;
  color: var(--text);
  text-align: left;
  padding: var(--space-2) var(--space-3);
  border-radius: calc(var(--radius) - 2px);
  font-size: var(--text-md);
  cursor: pointer;
  outline: none;
}

.menu-item[data-highlighted] {
  background: color-mix(in srgb, var(--text) 10%, transparent);
}

.menu-item.danger[data-highlighted] {
  color: var(--danger);
}

.menu-item[data-disabled] {
  color: var(--text-muted);
  cursor: not-allowed;
}
</style>

<style module>
.menu {
  z-index: calc(var(--z-message) + 1);
  min-width: 8.5rem;
  padding: var(--space-1);
  border-radius: var(--radius);
  box-shadow: var(--glass-edge-shadow), var(--shadow-menu);
  display: flex;
  flex-direction: column;
  animation: menu-in var(--motion-fast) both;
}

.menu[data-state="closed"] {
  animation: menu-out var(--motion-fast) both;
}

@keyframes menu-in {
  from {
    opacity: 0;
    transform: translateY(-4px);
  }
}

@keyframes menu-out {
  to {
    opacity: 0;
  }
}

@media (prefers-reduced-motion: reduce) {
  .menu {
    animation: none;
  }
}
</style>
