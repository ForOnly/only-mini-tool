<script setup lang="ts">
/** 快速启动器小窗。条目由主窗口整份发来，这里只做筛选和选择；
 *  选定的指令交回主窗口执行，收到回执再收起；失焦与 Esc 也收起。窗口高度跟着结果数长，到上限后在列表里滚。 */

import { computed, nextTick, ref, shallowRef, watch } from "vue";
import { useI18n } from "vue-i18n";
import { useMessageStore } from "@/composables/messageStore";
import { useLauncherWindow, launcherStyle, ROW_HEIGHT, HEADER_HEIGHT } from "./useLauncherWindow";

import type { LauncherCommand } from "@/api/types";
import AppIcon, { type IconName } from "@/components/common/AppIcon.vue";
import {
  buildRows,
  DEFAULT_GROUP_LIMIT,
  keptIndex,
  LAUNCHER_FILTERS,
  type LauncherFilter,
  type LauncherGroup,
  LAUNCHER_RECENT_KEY,
  type LauncherItem,
  type LauncherRow,
  readRecentItems,
  rememberRecentItem,
} from "@/platform/launcherProtocol";
import { vTip } from "@/components/common/tooltip";

const groupIcons: Record<LauncherGroup, IconName> = {
  running: "play",
  script: "terminal",
  tool: "grid",
  command: "bolt",
  settings: "gear",
};
type ItemRow = Extract<LauncherRow, { kind: "item" }>;
type HeaderRow = Extract<LauncherRow, { kind: "header" }>;
/** 列表的一段：一行标题带它下面的条目。只看某一类时没有标题，整个列表是一段 */
interface Section {
  key: string;
  group: LauncherGroup;
  header: { index: number; row: HeaderRow } | null;
  entries: { index: number; row: ItemRow }[];
}

const { t } = useI18n();

const query = ref("");
const filter = ref<LauncherFilter>("all");
const items = shallowRef<LauncherItem[]>([]);
const groupLimit = ref(DEFAULT_GROUP_LIMIT);
const loaded = ref(false);
const active = ref(0);
const recentIds = ref(readRecentItems());
const inputEl = ref<HTMLInputElement | null>(null);
const listEl = ref<HTMLElement | null>(null);

const rows = computed(() =>
  buildRows(items.value, recentIds.value, query.value, filter.value, groupLimit.value),
);
/** 选中的条目行：标题行不可选 */
const current = computed(() => {
  const row = rows.value[active.value];
  return row?.kind === "item" ? row : undefined;
});
const actionLabel = computed(() => {
  const kind = current.value?.item.command.kind;
  return kind === "command" ? t("launcher.execute") : t("launcher.open");
});
/** 匹配到的条数：收进标题行的也算 */
const matchCount = computed(() =>
  rows.value.reduce((count, row) => count + (row.kind === "header" ? row.hidden : 1), 0),
);
/** 选了某一类、没有搜索词、这一类又是空的：这不是「没有匹配」 */
const filterEmpty = computed(
  () => loaded.value && filter.value !== "all" && !query.value.trim() && !rows.value.length,
);

function filterLabel(entry: LauncherFilter): string {
  return t(entry === "all" ? "launcher.filterAll" : `launcher.group.${entry}`);
}

function rowId(index: number): string {
  return `launcher-row-${index}`;
}

/** 按标题行切段；下标仍是整个 rows 里的，id 和选中都按它 */
const sections = computed<Section[]>(() => {
  const result: Section[] = [];
  rows.value.forEach((row, index) => {
    if (row.kind === "header") {
      result.push({ key: row.id, group: row.group, header: { index, row }, entries: [] });
      return;
    }
    const open = result.at(-1);
    const section: Section = open ?? {
      key: row.group,
      group: row.group,
      header: null,
      entries: [],
    };
    if (!open) result.push(section);
    section.entries.push({ index, row });
  });
  return result;
});

const messages = useMessageStore();
const { collapse, submit } = useLauncherWindow({
  rows: () => rows.value,
  receive(content) {
    items.value = content.items;
    groupLimit.value = content.groupLimit;
    loaded.value = true;
  },
  focus: focusInput,
  reset() {
    query.value = "";
    filter.value = "all";
  },
  error(reason) {
    messages.error(t("launcher." + reason), { key: "launcher-send" });
  },
});
function run(item: LauncherItem, command: LauncherCommand = item.command) {
  submit(command, () => {
    recentIds.value = rememberRecentItem(recentIds.value, item.id);
    try {
      localStorage.setItem(LAUNCHER_RECENT_KEY, JSON.stringify(recentIds.value));
    } catch (err) {
      console.warn("[launcher] recent items not saved:", err);
    }
  });
}

function scrollActiveIntoView() {
  listEl.value?.querySelector(`#${rowId(active.value)}`)?.scrollIntoView({ block: "nearest" });
}

function move(step: number): void {
  const size = rows.value.length;
  if (!size) return;
  let next = active.value;
  // 标题行不可选，跳过去
  do {
    next = (next + step + size) % size;
  } while (rows.value[next]?.kind !== "item");
  active.value = next;
  scrollActiveIntoView();
}

/** 切到某一类（或回到全部），焦点留给输入框。选中哪一行由下面的 watch 按 keptIndex 定 */
function pick(next: LauncherFilter): void {
  filter.value = next;
  inputEl.value?.focus();
}

/** 点了标题行上的「查看全部」：切到这一类，选中落在它原先收起的第一条上 */
let landing: string | null = null;
function expand(group: LauncherGroup, next: string | null): void {
  // 运行中的不限额，标题上没有这个按钮
  if (group === "running") return;
  landing = next;
  pick(group);
}

/** 上次 pointermove 的位置：小窗弹出在鼠标旁，系统会补一个 pointermove，没真正动过就不改选中 */
let lastPointer: { x: number; y: number } | null = null;

function onPointerMove(index: number, event: PointerEvent): void {
  const moved =
    lastPointer !== null && (lastPointer.x !== event.clientX || lastPointer.y !== event.clientY);
  lastPointer = { x: event.clientX, y: event.clientY };
  if (moved) active.value = index;
}

function onKeydown(event: KeyboardEvent) {
  // 输入法组字时的按键不当作操作
  if (event.isComposing || event.keyCode === 229) return;
  if (event.repeat && event.key === "Enter") return;
  const row = current.value;
  switch (event.key) {
    case "ArrowDown":
      event.preventDefault();
      move(1);
      break;
    case "ArrowUp":
      event.preventDefault();
      move(-1);
      break;
    case "PageDown":
    case "PageUp": {
      event.preventDefault();
      const step = event.key === "PageDown" ? 1 : -1;
      let remaining = Math.max(
        1,
        Math.floor(((listEl.value?.clientHeight ?? ROW_HEIGHT) - HEADER_HEIGHT) / ROW_HEIGHT),
      );
      for (let i = active.value + step; i >= 0 && i < rows.value.length; i += step) {
        if (rows.value[i].kind !== "item") continue;
        active.value = i;
        if (--remaining === 0) break;
      }
      scrollActiveIntoView();
      break;
    }
    case "Enter": {
      if (!row) return;
      event.preventDefault();
      run(
        row.item,
        event.ctrlKey && !event.altKey && !event.shiftKey && row.item.alt
          ? row.item.alt
          : row.item.command,
      );
      break;
    }
    case "Tab": {
      // 在类型间轮换：「查看全部」挪到标题行后键盘够不着，靠它切到那一类
      if (event.ctrlKey || event.altKey) return;
      event.preventDefault();
      const at = LAUNCHER_FILTERS.indexOf(filter.value);
      const step = event.shiftKey ? -1 : 1;
      pick(LAUNCHER_FILTERS[(at + step + LAUNCHER_FILTERS.length) % LAUNCHER_FILTERS.length]);
      break;
    }
    case "Backspace":
      // 输入框空着时退格是「回到全部」
      if (query.value || filter.value === "all") return;
      event.preventDefault();
      pick("all");
      break;
    case "Escape":
      event.preventDefault();
      collapse();
      break;
  }
}

watch([rows, query], async ([list, text], [lastList, lastText]) => {
  // 搜索词变了从第一条选起；其余变化（条目更新、切换类型）按 keptIndex 尽量停在原来那一行上
  const wanted = landing;
  landing = null;
  const kept = keptIndex(lastList, active.value, list, text !== lastText, wanted);
  active.value = kept === -1 ? 0 : kept;
  await nextTick();
  // 选中在第一条时直接回顶：窗口还是初始高度时算出的滚动量，长高后会残留
  const first = list.findIndex((row) => row.kind === "item");
  if (active.value === first && listEl.value) listEl.value.scrollTop = 0;
  else scrollActiveIntoView();
});

/** 按下输入框以外的地方不挪焦点：焦点一旦离开输入框，打字、方向键、Esc 都没人接 */
function onMouseDown(event: MouseEvent): void {
  if (event.target instanceof Element && event.target.closest("input")) return;
  event.preventDefault();
}

async function focusInput(): Promise<void> {
  // 兜底：没经过失焦就被收起的话，搜索词和筛选在这里清
  query.value = "";
  filter.value = "all";
  // 组件不销毁，上次选中会留着：每次呼出都从第一条选起，keptIndex 之后也会按 id 把它留住
  const first = rows.value.findIndex((row) => row.kind === "item");
  active.value = first === -1 ? 0 : first;

  lastPointer = null;
  inputEl.value?.focus();
  await nextTick();
  if (listEl.value) listEl.value.scrollTop = 0;
}
</script>

<template>
  <div
    class="launcher"
    :style="{ padding: launcherStyle.padding }"
    role="dialog"
    :aria-label="t('launcher.title')"
    @mousedown="onMouseDown"
  >
    <!-- 按下非输入区域不挪焦点（见 onMouseDown）：焦点一旦离开输入框，打字、方向键、Esc 都没人接 -->
    <div class="search" :style="{ height: launcherStyle.search }">
      <AppIcon name="search" :size="22" />
      <input
        ref="inputEl"
        v-model="query"
        type="text"
        role="combobox"
        autocomplete="off"
        spellcheck="false"
        :placeholder="t('launcher.placeholder')"
        :aria-label="t('launcher.title')"
        aria-autocomplete="list"
        aria-controls="launcher-list"
        :aria-expanded="rows.length > 0"
        :aria-activedescendant="current ? rowId(active) : undefined"
        @keydown="onKeydown"
      />
      <span v-if="query && matchCount > 0" class="count">{{ matchCount }}</span>
      <button
        v-if="query"
        class="clear"
        type="button"
        :aria-label="t('common.clearSearch')"
        @click="
          query = '';
          inputEl?.focus();
        "
      >
        <AppIcon name="close" :size="15" />
      </button>
    </div>

    <div
      class="filters"
      :style="{ height: launcherStyle.filter }"
      role="group"
      :aria-label="t('launcher.filterLabel')"
    >
      <button
        v-for="entry in LAUNCHER_FILTERS"
        :key="entry"
        type="button"
        class="chip"
        :class="{ active: filter === entry }"
        :aria-pressed="filter === entry"
        @click="pick(entry)"
      >
        {{ filterLabel(entry) }}
      </button>
    </div>

    <ul id="launcher-list" ref="listEl" role="listbox" class="list" data-scrollbar="thin">
      <li v-for="section in sections" :key="section.key" role="presentation">
        <div
          v-if="section.header"
          :id="rowId(section.header.index)"
          class="header"
          :style="{ height: launcherStyle.group }"
        >
          <span :id="`${rowId(section.header.index)}-label`">
            {{ t(`launcher.group.${section.group}`) }}
          </span>
          <button
            v-if="section.header.row.hidden > 0"
            type="button"
            class="expand"
            @click.stop="expand(section.group, section.header.row.next)"
          >
            {{ t("launcher.showAll", { count: section.header.row.hidden }) }}
          </button>
        </div>
        <ul
          role="group"
          :aria-labelledby="section.header ? `${rowId(section.header.index)}-label` : undefined"
          :aria-label="section.header ? undefined : t(`launcher.group.${section.group}`)"
        >
          <li
            v-for="entry in section.entries"
            :id="rowId(entry.index)"
            :key="entry.row.id"
            role="option"
            :style="{
              height: launcherStyle.row,
              scrollMarginTop: section.header ? launcherStyle.group : undefined,
            }"
            :aria-selected="entry.index === active"
            :class="{ active: entry.index === active }"
            @pointermove="onPointerMove(entry.index, $event)"
            @click="run(entry.row.item)"
          >
            <span class="glyph" :class="entry.row.item.group" aria-hidden="true">
              <AppIcon :name="groupIcons[entry.row.item.group]" :size="18" />
            </span>
            <div class="copy">
              <span class="title" v-tip.overflow="entry.row.item.title">{{
                entry.row.item.title
              }}</span>
              <span
                v-if="entry.row.item.description"
                class="description"
                v-tip.overflow="entry.row.item.description"
              >
                {{ entry.row.item.description }}
              </span>
            </div>
            <span v-if="entry.row.item.busy" class="busy">{{ t("launcher.running") }}</span>
            <AppIcon v-if="entry.row.item.pinned" class="pin" name="pin" :size="14" />
            <kbd v-if="entry.row.item.hotkey" class="hotkey">{{ entry.row.item.hotkey }}</kbd>
            <button
              v-if="entry.row.item.alt"
              type="button"
              class="alt"
              v-tip="t('launcher.runNamed', { name: entry.row.item.title })"
              :aria-label="t('launcher.runNamed', { name: entry.row.item.title })"
              @click.stop="run(entry.row.item, entry.row.item.alt)"
            >
              <AppIcon name="play" :size="16" />
            </button>
          </li>
        </ul>
      </li>
    </ul>

    <div v-if="!rows.length" class="empty" :style="{ height: launcherStyle.row }" role="status">
      <span>{{
        !loaded
          ? t("common.loading")
          : filterEmpty
            ? t("launcher.emptyFilter")
            : t("launcher.noMatches", { query: query.trim() })
      }}</span>
      <button v-if="loaded && filter !== 'all'" type="button" class="expand" @click="pick('all')">
        {{ t("launcher.allResults") }}
      </button>
    </div>
    <footer class="foot" :style="{ height: launcherStyle.footer }">
      <div v-if="current" class="navigation">
        <kbd>↑</kbd><kbd>↓</kbd>{{ t("launcher.select") }}
      </div>
      <div class="category"><kbd>Tab</kbd>{{ t("launcher.switchType") }}</div>
      <div><kbd>Esc</kbd>{{ t("launcher.dismiss") }}</div>
      <div v-if="current?.item.alt" class="secondary">
        <kbd>Ctrl</kbd><kbd>Enter</kbd>{{ t("launcher.run") }}
      </div>
      <div v-if="current" class="primary"><kbd>Enter</kbd>{{ actionLabel }}</div>
    </footer>
  </div>
</template>

<style scoped>
.launcher {
  display: flex;
  flex-direction: column;
  box-sizing: border-box;
  width: 100vw;
  height: 100vh;
  --line: color-mix(in srgb, var(--text) 9%, transparent);
  --surface: color-mix(in srgb, var(--paper) 96%, var(--accent));
  background: var(--surface);
  box-shadow: inset 0 0 0 1px var(--line);
  overflow: hidden;
  color: var(--text);
  font-size: var(--text-md);
}

.search {
  display: flex;
  align-items: center;
  flex-shrink: 0;
  gap: 16px;
  padding-inline: 16px;
  color: var(--accent-text);
}
.clear {
  display: grid;
  place-items: center;
  background: transparent;
  border: 0;
  width: 26px;
  height: 26px;
  border-radius: 50%;
  color: inherit;
  cursor: pointer;
  transition:
    background-color var(--motion-fast),
    color var(--motion-fast);
}
.clear:hover {
  background: var(--glass-control-border);
  color: var(--text);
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

.filters {
  display: flex;
  white-space: nowrap;
  overflow-x: auto;
  scrollbar-width: none;
  align-items: stretch;
  gap: 18px;
  padding-inline: 10px;
  flex: none;
  box-shadow: inset 0 -1px var(--line);
}
.chip {
  position: relative;
  background: none;
  border: 0;
  padding: 0 4px;
  color: var(--text-muted);
  font: inherit;
  font-weight: 500;
  cursor: pointer;
  transition: color var(--motion-fast);
}
.chip::after {
  content: "";
  position: absolute;
  bottom: 0;
  left: 0;
  right: 0;
  border-radius: 4px;
  height: 2px;
  background: var(--accent);
  transform: scaleX(0);
  transition: transform var(--motion-fast);
}
.chip:hover {
  color: var(--text);
}
.chip.active {
  color: var(--accent-text);
  font-weight: 600;
}
.chip.active::after {
  transform: scaleX(1);
}
/* 高度由窗口决定（见 listHeight）：装不下时自己收缩、在里面滚 */
.list {
  list-style: none;
  margin: 0;
  padding: 0;
  overflow-y: auto;
  overflow-x: hidden;
  overscroll-behavior: contain;
  flex: 1;
  min-height: 0;
}

.list ul {
  list-style: none;
  margin: 0;
  padding: 0;
}

/* 分组标题吸顶，背景不透出下方条目。 */
.header {
  position: sticky;
  top: 0;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-2);
  padding-inline: 14px;
  z-index: 1;
  background-color: var(--surface);
  color: var(--text-muted);
  font-size: var(--text-sm);
  font-weight: 600;
}

.expand {
  flex-shrink: 0;
  padding: 0 6px;
  border: 0;
  border-radius: 999px;
  background: transparent;
  color: var(--accent-text);
  font: inherit;
  font-size: var(--text-xs);
  font-weight: 400;
  line-height: 1.5;
  cursor: pointer;
  transition: background-color var(--motion-fast);
}

.expand:hover {
  background: color-mix(in srgb, var(--text) 16%, transparent);
}

/* 外层的 li 只是分段用，不写在这里：它不能有 overflow，否则标题不跟着 .list 滚。高度对应 ROW_HEIGHT */
.list li[role="option"] {
  display: flex;
  align-items: center;
  padding: 0 12px;
  gap: 12px;
  border-radius: 10px;
  cursor: pointer;
  user-select: none;
}
.list li[role="option"].active {
  background: color-mix(in srgb, var(--accent) 13%, transparent);
  box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--accent) 14%, transparent);
}
.glyph {
  display: grid;
  place-items: center;
  width: 30px;
  height: 30px;
  flex: none;
  color: var(--accent-text);
  background: color-mix(in srgb, currentColor 11%, transparent);
  border-radius: 8px;
}
.script {
  color: color-mix(in srgb, #699cfa 72%, var(--text));
}
.command {
  color: color-mix(in srgb, #db9d47 62%, var(--text));
}
.settings {
  color: color-mix(in srgb, #a68af0 70%, var(--text));
}
.running {
  color: var(--success);
}
.copy {
  min-width: 0;
  flex: 1;
  display: flex;
  gap: 14px;
  align-items: center;
}
.title,
.description {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.title {
  font-size: 15px;
  font-weight: 500;
}
@media (min-width: 441px) {
  .title:not(:only-child) {
    flex: 0 1 clamp(112px, 23vw, 168px);
  }
}
.description {
  color: var(--text-muted);
  font-size: var(--text-sm);
  flex: 1;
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
  width: 32px;
  height: 32px;
  padding: 0;
  border: 0;
  border-radius: var(--radius);
  background: transparent;
  color: var(--text-muted);
  cursor: pointer;
  opacity: 0.85;
  transition:
    opacity var(--motion-fast),
    background-color var(--motion-fast),
    color var(--motion-fast);
}

.alt:hover,
.list li.active .alt,
.list li:focus-within .alt {
  opacity: 1;
}

.alt:hover {
  background: var(--accent);
  color: var(--on-accent);
}

.empty {
  gap: var(--space-2);
  display: flex;
  align-items: center;
  flex-shrink: 0;
  margin: 0;
  padding-inline: var(--space-3);
  color: var(--text-muted);
  font-size: var(--text-md);
}

.empty span {
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.empty .expand {
  color: var(--accent-text);
  cursor: pointer;
}
.foot div {
  display: inline-flex;
  align-items: center;
  gap: 4px;
}
.foot kbd {
  font: inherit;
  padding: 0 4px;
  line-height: 16px;
  border-radius: 4px;
  border: 1px solid var(--glass-control-border);
  background: var(--paper);
}
.foot .primary {
  color: var(--accent-text);
  font-weight: 600;
}
.foot .secondary,
.foot .primary {
  margin-left: auto;
}
.foot .secondary + .primary {
  margin-left: 0;
}
@media (max-width: 570px) {
  .foot .navigation {
    display: none;
  }
  .filters {
    gap: 6px;
  }
  .chip {
    padding-inline: 4px;
  }
}
@media (max-width: 440px) {
  .description,
  .foot .category,
  .hotkey {
    display: none;
  }
  .filters {
    padding: 0;
    gap: 2px;
  }
}
@media (max-width: 360px) {
  .foot .secondary,
  .pin {
    display: none;
  }
  .list li[role="option"] {
    gap: 8px;
    padding-inline: 6px;
  }
}
.foot {
  gap: var(--space-3);
  border-top: 1px solid var(--glass-control-border);
  display: flex;
  align-items: center;
  flex-shrink: 0;
  margin: 0;
  padding-inline: 12px;
  color: var(--text-muted);
  font-size: var(--text-xs);
  white-space: nowrap;
}
</style>
