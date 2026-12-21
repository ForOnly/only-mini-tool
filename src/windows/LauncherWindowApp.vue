<script setup lang="ts">
/** 快速启动器小窗。条目由主窗口整份发来，这里只做筛选和选择；
 *  选定的指令交回主窗口执行，自己随即收起；失焦与 Esc 也收起。窗口高度跟着结果数长，到上限后在列表里滚。 */

import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { emit, type UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWindow, LogicalSize } from "@tauri-apps/api/window";

import type { LauncherCommand } from "@/api/types";
import AppIcon from "@/components/common/AppIcon.vue";
import { onInterWindowEvent } from "@/platform/events";
import {
  LAUNCHER_RECENT_KEY,
  type LauncherItem,
  rankItems,
  readRecentItems,
  rememberRecentItem,
} from "@/platform/launcherProtocol";
import { LAUNCHER_WIDTH } from "@/platform/quickLauncher";

const PADDING = 8;
const INPUT_HEIGHT = 48;
const ROW_HEIGHT = 40;
const FOOT_HEIGHT = 28;
/** 最多露出几行，再多在列表里滚 */
const ROW_LIMIT = 9;

const { t } = useI18n();
const win = getCurrentWindow();

const query = ref("");
const items = ref<LauncherItem[]>([]);
const loaded = ref(false);
const active = ref(0);
const recentIds = ref(readRecentItems());
const inputEl = ref<HTMLInputElement | null>(null);
const listEl = ref<HTMLElement | null>(null);

const visible = computed(() => rankItems(items.value, recentIds.value, query.value));
const current = computed(() => visible.value[active.value]);

function rowId(index: number): string {
  return `launcher-row-${index}`;
}

function groupLabel(item: LauncherItem): string {
  return item.group === "running" ? "" : t(`launcher.group.${item.group}`);
}

function run(item: LauncherItem, command: LauncherCommand = item.command) {
  recentIds.value = rememberRecentItem(recentIds.value, item.id);
  try {
    localStorage.setItem(LAUNCHER_RECENT_KEY, JSON.stringify(recentIds.value));
  } catch (err) {
    console.warn("[launcher] recent items not saved:", err);
  }
  void emit("launcher-command", command).catch((err: unknown) => {
    console.error("[launcher] command not delivered:", err);
  });
  void win.hide();
}

function scrollActiveIntoView() {
  listEl.value?.querySelector(`#${rowId(active.value)}`)?.scrollIntoView({ block: "nearest" });
}

function move(step: number) {
  const size = visible.value.length;
  if (!size) return;
  active.value = (active.value + step + size) % size;
  scrollActiveIntoView();
}

function onKeydown(event: KeyboardEvent) {
  // 输入法组字时的按键不当作操作
  if (event.isComposing) return;
  const item = current.value;
  switch (event.key) {
    case "ArrowDown":
      event.preventDefault();
      move(1);
      break;
    case "ArrowUp":
      event.preventDefault();
      move(-1);
      break;
    case "Enter":
      if (!item) return;
      event.preventDefault();
      run(item, event.ctrlKey && item.alt ? item.alt : item.command);
      break;
    case "ArrowRight":
      // 光标在末尾时才是「打开这个脚本」，否则留给输入框挪光标
      if (!item?.alt || inputEl.value?.selectionStart !== query.value.length) return;
      event.preventDefault();
      run(item, item.alt);
      break;
    case "Escape":
      event.preventDefault();
      void win.hide();
      break;
  }
}

let unlisten: UnlistenFn[] = [];
let hadFocus = false;
/** 尺寸变更排队：连续输入时后一次不能被前一次盖掉 */
let sizing: Promise<unknown> = Promise.resolve();

watch(visible, async () => {
  active.value = 0;
  await nextTick();
  const rows = Math.max(1, Math.min(visible.value.length, ROW_LIMIT));
  const height = PADDING * 2 + INPUT_HEIGHT + rows * ROW_HEIGHT + FOOT_HEIGHT;
  sizing = sizing.then(() => win.setSize(new LogicalSize(LAUNCHER_WIDTH, height)));
});

onMounted(async () => {
  const stops: UnlistenFn[] = [];
  try {
    stops.push(
      await onInterWindowEvent("launcher-items", (event) => {
        items.value = event.payload;
        loaded.value = true;
      }),
    );
    stops.push(
      await win.onFocusChanged(({ payload }) => {
        if (payload) {
          hadFocus = true;
          // 再次呼出时输入框是空的
          query.value = "";
          inputEl.value?.focus();
        } else if (hadFocus) {
          hadFocus = false;
          void win.hide();
        }
      }),
    );
  } catch (err) {
    for (const stop of stops) stop();
    console.error("[launcher] listeners not attached:", err);
    return;
  }
  unlisten = stops;
  await emit("launcher-ready").catch((err: unknown) => {
    console.error("[launcher] ready not delivered:", err);
  });
});

onBeforeUnmount(() => {
  for (const stop of unlisten) stop();
});
</script>

<template>
  <div class="launcher" role="dialog" :aria-label="t('launcher.title')">
    <div class="search">
      <AppIcon name="search" :size="18" />
      <input
        ref="inputEl"
        v-model="query"
        type="text"
        role="combobox"
        autocomplete="off"
        spellcheck="false"
        :placeholder="t('launcher.placeholder')"
        aria-controls="launcher-list"
        :aria-expanded="visible.length > 0"
        :aria-activedescendant="current ? rowId(active) : undefined"
        @keydown="onKeydown"
      />
      <span v-if="visible.length > 1" class="count">{{ visible.length }}</span>
    </div>

    <ul id="launcher-list" ref="listEl" role="listbox" class="list" data-scrollbar="thin">
      <li
        v-for="(item, index) in visible"
        :id="rowId(index)"
        :key="item.id"
        role="option"
        :aria-selected="index === active"
        :class="{ active: index === active }"
        @pointermove="active = index"
        @click="run(item)"
      >
        <span v-if="groupLabel(item)" class="group">{{ groupLabel(item) }}</span>
        <span class="title">{{ item.title }}</span>
        <span v-if="item.description" class="description">{{ item.description }}</span>
        <span v-if="item.busy" class="busy">{{ t("launcher.running") }}</span>
        <AppIcon v-if="item.pinned" class="pin" name="pin" :size="14" />
        <kbd v-if="item.hotkey" class="hotkey">{{ item.hotkey }}</kbd>
        <button
          v-if="item.alt"
          type="button"
          class="alt"
          :title="t('launcher.openScript')"
          :aria-label="t('launcher.openScript')"
          @click.stop="run(item, item.alt)"
        >
          <AppIcon name="chevronRight" :size="16" />
        </button>
      </li>
    </ul>

    <p v-if="loaded && !visible.length" class="empty">
      {{ t("launcher.noMatches", { query: query.trim() }) }}
    </p>

    <p class="foot">{{ t("launcher.hint") }}</p>
  </div>
</template>

<style scoped>
.launcher {
  display: flex;
  flex-direction: column;
  box-sizing: border-box;
  width: 100vw;
  height: 100vh;
  padding: 8px;
  overflow: hidden;
  color: var(--text);
  font-size: var(--text-md);
}

.search {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  height: 48px;
  flex-shrink: 0;
  padding-inline: var(--space-3);
  border: 1px solid var(--glass-control-border);
  border-radius: var(--radius);
  background: var(--paper);
  color: var(--text-muted);
}

.search input {
  flex: 1;
  min-width: 0;
  border: 0;
  outline: 0;
  background: transparent;
  color: var(--text);
  font: inherit;
  font-size: var(--text-lg);
}

.search input::placeholder {
  color: var(--text-muted);
}

.count {
  flex-shrink: 0;
  color: var(--text-muted);
  font-size: var(--text-sm);
  font-variant-numeric: tabular-nums;
}

.list {
  list-style: none;
  margin: 0;
  padding: 0;
  max-height: 360px;
  overflow: auto;
}

.list li {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  height: 40px;
  padding-inline: var(--space-3);
  border-radius: var(--radius);
  cursor: pointer;
  user-select: none;
}

.list li.active {
  background: var(--paper);
}

.group {
  flex-shrink: 0;
  padding: 1px 6px;
  border-radius: 999px;
  background: color-mix(in srgb, var(--text) 8%, transparent);
  color: var(--text-muted);
  font-size: var(--text-xs);
  line-height: 1.5;
}

.title {
  flex-shrink: 0;
  max-width: 50%;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.description {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  color: var(--text-muted);
  font-size: var(--text-sm);
}

.busy {
  flex-shrink: 0;
  color: var(--accent-text);
  font-size: var(--text-xs);
}

.pin {
  flex-shrink: 0;
  color: var(--text-muted);
}

.hotkey {
  flex-shrink: 0;
  padding: 1px 6px;
  border: 1px solid var(--glass-control-border);
  border-radius: 4px;
  background: var(--paper);
  color: var(--text-muted);
  font-family: inherit;
  font-size: var(--text-xs);
  line-height: 1.5;
}

.alt {
  flex-shrink: 0;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 24px;
  height: 24px;
  padding: 0;
  border: 0;
  border-radius: var(--radius);
  background: transparent;
  color: var(--text-muted);
  cursor: pointer;
  opacity: 0;
}

.list li.active .alt,
.list li:focus-within .alt {
  opacity: 1;
}

.alt:hover {
  background: color-mix(in srgb, var(--text) 10%, transparent);
  color: var(--text);
}

.empty {
  display: flex;
  align-items: center;
  height: 40px;
  margin: 0;
  padding-inline: var(--space-3);
  color: var(--text-muted);
  font-size: var(--text-md);
}

.foot {
  display: flex;
  align-items: center;
  height: 28px;
  margin: 0;
  padding-inline: var(--space-2);
  color: var(--text-muted);
  font-size: var(--text-xs);
  white-space: nowrap;
}
</style>
