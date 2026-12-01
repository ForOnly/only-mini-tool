<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from "vue";
import { useI18n } from "vue-i18n";
import { useRouter } from "vue-router";

import AppConfirm from "@/components/common/AppConfirm.vue";
import AppContextMenu from "@/components/common/AppContextMenu.vue";
import type { ContextMenuItem } from "@/components/common/contextMenuTypes";
import ToolCard from "@/components/common/ToolCard.vue";
import { toolEntryPath } from "@/router";
import { useToolSessionStore } from "@/platform/toolSessionStore";
import { tools } from "@/tools/registry";

const MENU_HALF = 68;

const { t } = useI18n();
const router = useRouter();
const session = useToolSessionStore();

const sortedTools = computed(() => [...tools].sort((a, b) => a.order - b.order));

const menuId = ref<string | null>(null);
const menuX = ref(0);
const menuY = ref(0);
const confirmCloseId = ref<string | null>(null);

const menuOpen = computed(() => menuId.value !== null);

const menuItems = computed<ContextMenuItem[]>(() => {
  const id = menuId.value;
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
const confirmCloseMessage = computed(() => t("launcher.closeConfirmMessage"));

function openMenuForCard(id: string, event: MouseEvent) {
  if (menuId.value === id) {
    menuId.value = null;
    return;
  }
  const card = (event.currentTarget as HTMLElement | null) ?? null;
  const rect = card?.getBoundingClientRect();
  if (rect) {
    menuX.value = rect.left + rect.width / 2 - MENU_HALF;
    menuY.value = rect.bottom + 4;
  } else {
    menuX.value = event.clientX;
    menuY.value = event.clientY;
  }
  menuId.value = id;
}

function closeMenu() {
  menuId.value = null;
}

async function onMenuSelect(actionId: string) {
  const id = menuId.value;
  if (!id) {
    return;
  }
  closeMenu();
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

function onKeydown(event: KeyboardEvent) {
  if (event.key === "Escape" && menuId.value) {
    event.preventDefault();
    closeMenu();
  }
}

onMounted(() => {
  window.addEventListener("keydown", onKeydown);
});

onUnmounted(() => {
  window.removeEventListener("keydown", onKeydown);
});
</script>

<template>
  <div class="launcher">
    <div class="grid-wrap">
      <div class="grid" role="list">
        <div v-for="tool in sortedTools" :key="tool.id" class="card-wrap" role="listitem">
          <ToolCard
            :title="t(tool.labelKey)"
            :description="tool.descriptionKey ? t(tool.descriptionKey) : undefined"
            :icon="tool.icon"
            :running="session.isRunning(tool.id)"
            :aria-expanded="menuId === tool.id"
            @click="openMenuForCard(tool.id, $event)"
          />
        </div>
      </div>
    </div>

    <AppContextMenu
      :open="menuOpen"
      :x="menuX"
      :y="menuY"
      :items="menuItems"
      @close="closeMenu"
      @select="onMenuSelect"
    />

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
</style>
