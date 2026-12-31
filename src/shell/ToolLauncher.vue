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
import { vTip } from "@/components/common/tooltip";
import AppIcon, { type IconName } from "@/components/common/AppIcon.vue";
import type { ContextMenuItem } from "@/components/common/contextMenuTypes";
import ToolCard from "@/components/common/ToolCard.vue";
import { toolEntryPath } from "@/router";
import { useToolSessionStore } from "@/platform/toolSessionStore";
import { tools, type ToolDefinition } from "@/tools/registry";

const { t } = useI18n();
const router = useRouter();
const session = useToolSessionStore();

const sortedTools = computed(() => [...tools].sort((a, b) => a.order - b.order));

/** 每张卡片各自一个菜单，同一时刻只开一个 */
const openId = ref<string | null>(null);
const confirmCloseId = ref<string | null>(null);

function menuItems(tool: ToolDefinition): (ContextMenuItem & { icon: IconName })[] {
  const busy = session.isDisposing(tool.id);
  return [
    { id: "open", icon: "chevronRight", label: t("launcher.open"), disabled: busy },
    {
      id: "configure",
      icon: "gear",
      label: t("launcher.configure"),
      disabled: busy || !tool.settingsSection,
    },
    {
      id: "close",
      icon: "close",
      label: t("launcher.close"),
      disabled: busy || !session.isRunning(tool.id),
      danger: true,
    },
  ];
}

const confirmCloseTitle = computed(() => t("launcher.closeConfirmTitle"));
/** 工具点名了会丢什么（未保存的草稿、运行中的脚本）就照它说的，否则是通用提示 */
const confirmCloseMessage = computed(() => {
  const tool = tools.find((item) => item.id === confirmCloseId.value);
  const warnings = tool?.session?.closeWarnings?.() ?? [];
  return warnings.length ? warnings.join("\n") : t("launcher.closeConfirmMessage");
});

function onOpenChange(toolId: string, open: boolean) {
  if (open) openId.value = toolId;
  else if (openId.value === toolId) openId.value = null;
}

// 选中后 Reka 自行关菜单
async function onMenuSelect(id: string, actionId: string) {
  if (id !== openId.value || session.isDisposing(id)) {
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
      <h1>{{ t("launcher.desktop") }}</h1>
      <div class="grid" role="list">
        <div v-for="tool in sortedTools" :key="tool.id" class="card-wrap" role="listitem">
          <ToolCard
            :class="{ scripts: tool.id === 'scripts' }"
            :title="t(tool.labelKey)"
            :description="tool.descriptionKey ? t(tool.descriptionKey) : undefined"
            :icon="tool.icon"
            :running="session.isRunning(tool.id)"
            :disabled="session.isDisposing(tool.id)"
            @click="router.push(toolEntryPath(tool.id))"
          />
          <!-- 非模态：点别的卡片时那一下点击不被吞掉，直接切到那个菜单 -->
          <DropdownMenuRoot
            :open="openId === tool.id"
            :modal="false"
            @update:open="(open) => onOpenChange(tool.id, open)"
          >
            <DropdownMenuTrigger as-child>
              <button
                type="button"
                class="more"
                v-tip="t('shell.moreActions')"
                :aria-label="t('shell.moreActions') + ' · ' + t(tool.labelKey)"
                :disabled="session.isDisposing(tool.id)"
              >
                <AppIcon name="more" :size="19" />
              </button>
            </DropdownMenuTrigger>
            <DropdownMenuPortal>
              <!-- 弹层根元素由 Reka 经 Teleport 渲染，且 MenuContent 的根是片段：scoped 的作用域属性传不到它上，
                   这一处改用 CSS Modules（类名直接写在元素上）。插槽里的菜单项仍走 scoped -->
              <DropdownMenuContent
                :class="[$style.menu, 'glass', 'glass-strong', 'popup-motion']"
                align="end"
                :side-offset="4"
                :collision-padding="8"
              >
                <DropdownMenuItem
                  v-for="item in menuItems(tool)"
                  :key="item.id"
                  class="menu-item"
                  :class="{ danger: item.danger }"
                  :disabled="item.disabled"
                  :text-value="item.label"
                  @select="onMenuSelect(tool.id, item.id)"
                >
                  <AppIcon :name="item.icon" />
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
  overflow: hidden;
}

.grid-wrap {
  flex: 1;
  min-height: 0;
  padding: var(--space-5);
  overflow: auto;
}

.grid-wrap > h1,
.grid {
  max-width: calc(2 * var(--launcher-card-max) + var(--launcher-gap));
  margin: 0 auto;
}

.grid-wrap > h1 {
  padding-block: var(--space-4);
  font-size: var(--text-xl);
  font-weight: var(--font-weight-title);
}

.grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(min(100%, var(--launcher-card-min)), 1fr));
  gap: var(--launcher-gap);
  align-content: start;
  justify-content: start;
}

.card-wrap {
  position: relative;
}

.scripts {
  --glass-icon-bg: var(--script-icon-bg);
  --glass-icon-edge: var(--script-icon-edge);
  --tool-ink: var(--script-icon);
}

.more {
  position: absolute;
  top: var(--space-4);
  right: var(--space-4);
  display: grid;
  place-items: center;
  width: 34px;
  height: 34px;
  border: 1px solid var(--glass-control-border);
  border-radius: calc(var(--radius) - 3px);
  background: color-mix(in srgb, var(--paper) 45%, transparent);
  color: var(--text-muted);
  cursor: pointer;
  transition:
    background-color var(--motion-fast),
    color var(--motion-fast),
    transform var(--motion-spring);
}

.more:is(:hover, :focus-visible, [data-state="open"]):enabled {
  background-color: color-mix(in srgb, var(--accent) 14%, var(--paper));
  color: var(--accent-text);
}
.more:disabled {
  cursor: wait;
}
:root:not([data-motion="off"]) .more:active:enabled {
  transform: scale(0.94);
}

.menu-item {
  display: flex;
  align-items: center;
  gap: var(--space-2);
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
  transition:
    background-color var(--motion-fast),
    color var(--motion-fast);
}

.menu-item[data-highlighted] {
  background: color-mix(in srgb, var(--text) 10%, transparent);
}

.menu-item.danger[data-highlighted] {
  color: var(--danger);
  background: color-mix(in srgb, var(--danger) 10%, transparent);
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
}
</style>
