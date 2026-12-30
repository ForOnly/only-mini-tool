<script setup lang="ts">
/** 快速启动器小窗。条目由主窗口整份发来，这里只做筛选和选择；
 *  选定的指令交回主窗口执行，自己随即收起；失焦与 Esc 也收起。窗口高度跟着结果数长，到上限后在列表里滚。 */

import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { emit, type UnlistenFn } from "@tauri-apps/api/event";
import { currentMonitor, getCurrentWindow, LogicalSize } from "@tauri-apps/api/window";

import type { LauncherCommand } from "@/api/types";
import AppIcon from "@/components/common/AppIcon.vue";
import { onInterWindowEvent } from "@/platform/events";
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
import { LAUNCHER_WIDTH, launcherTop } from "@/platform/quickLauncher";
import { vTip } from "@/components/common/tooltip";

const PADDING = 8;
const INPUT_HEIGHT = 48;
/** 筛选条：胶囊 28 高，上下各留 4 */
const FILTER_HEIGHT = 36;
const ROW_HEIGHT = 40;
/** 标题行的高度；吸顶后盖住的高度、条目行的 scroll-margin-top 都按它算 */
const HEADER_HEIGHT = 24;
const FOOT_HEIGHT = 28;
/** 列表区之外的高度：上下留白、输入框、筛选条、页脚 */
const CHROME_HEIGHT = PADDING * 2 + INPUT_HEIGHT + FILTER_HEIGHT + FOOT_HEIGHT;
/** 列表区的高度上限：9 条加 4 行标题；屏幕不够高时再让，见 listHeight */
const LIST_MAX_HEIGHT = ROW_HEIGHT * 9 + HEADER_HEIGHT * 4;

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
const win = getCurrentWindow();

const query = ref("");
const filter = ref<LauncherFilter>("all");
const items = ref<LauncherItem[]>([]);
const groupLimit = ref(DEFAULT_GROUP_LIMIT);
const loaded = ref(false);
const active = ref(0);
/** 屏幕还给窗口留的高度，小窗拿到焦点时现取；没取到过就不按屏幕封顶 */
const room = ref<number | null>(null);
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

/** 列表区多高：按行累加、封顶；屏幕不够高时让到工作区底边之上，窗口不压任务栏。没有行时给空态留一行 */
const listHeight = computed(() => {
  const content = rows.value.length
    ? rows.value.reduce((sum, row) => sum + (row.kind === "header" ? HEADER_HEIGHT : ROW_HEIGHT), 0)
    : ROW_HEIGHT;
  const cap = Math.max(
    ROW_HEIGHT,
    Math.min(LIST_MAX_HEIGHT, (room.value ?? Infinity) - CHROME_HEIGHT),
  );
  return Math.min(content, cap);
});

/** 收起前把搜索词和筛选清掉：下次呼出时窗口高度已经是对的，不会先矮后高 */
function collapse(): void {
  query.value = "";
  filter.value = "all";
  void win.hide();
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
  collapse();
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
  if (event.isComposing) return;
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
    case "Enter": {
      if (!row) return;
      event.preventDefault();
      run(row.item, event.ctrlKey && row.item.alt ? row.item.alt : row.item.command);
      break;
    }
    case "ArrowRight":
      // 光标在末尾时才是「打开这个脚本」，否则留给输入框挪光标
      if (!row?.item.alt) return;
      if (inputEl.value?.selectionStart !== query.value.length) return;
      event.preventDefault();
      run(row.item, row.item.alt);
      break;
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

let unlisten: UnlistenFn[] = [];
/** 尺寸变更排队：连续输入时后一次不能被前一次盖掉 */
let sizing: Promise<unknown> = Promise.resolve();

function resize(): void {
  sizing = sizing
    // 上一次失败不卡住后面的：不然这次会话里高度再也不更新
    .catch(() => undefined)
    .then(() => win.setSize(new LogicalSize(LAUNCHER_WIDTH, CHROME_HEIGHT + listHeight.value)))
    .catch((err: unknown) => console.error("[launcher] resize failed:", err));
}

/** 屏幕还给窗口留了多少：工作区底边到小窗顶边，扣掉下面的留白。读不到就报出来、保持原值 */
async function refreshRoom(): Promise<void> {
  try {
    const monitor = await currentMonitor();
    if (!monitor) throw new Error("current monitor unavailable");
    const { workArea, scaleFactor } = monitor;
    room.value =
      (workArea.position.y + workArea.size.height - launcherTop(monitor) - PADDING) / scaleFactor;
  } catch (err) {
    console.error("[launcher] screen room not read:", err);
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
  resize();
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
  // 小窗刚被挪到鼠标所在的屏幕：按那块屏幕重算能长多高。屏幕总是要读的，条目后到时 watch 会用上；
  // 条目还没到就先不调高度，免得窗口被压到最矮
  void refreshRoom().then(() => {
    if (loaded.value) resize();
  });
}

onMounted(async () => {
  const stops: UnlistenFn[] = [];
  try {
    stops.push(
      await onInterWindowEvent("launcher-items", (event) => {
        items.value = event.payload.items;
        groupLimit.value = event.payload.groupLimit;
        loaded.value = true;
      }),
    );
    stops.push(
      await win.onFocusChanged(({ payload }) => {
        // 失焦就收起，不看它之前拿没拿到过焦点：没拿到过的小窗留着也打不了字
        if (payload) void focusInput();
        else collapse();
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
  // 窗口可能先于页面拿到焦点（按需建窗、启动后立刻呼出），那次焦点事件接不到，这里补上
  await win.isFocused().then(
    (focused) => {
      if (focused) void focusInput();
    },
    (err: unknown) => console.error("[launcher] focus state not read:", err),
  );
});

onBeforeUnmount(() => {
  for (const stop of unlisten) stop();
});
</script>

<template>
  <div class="launcher" role="dialog" :aria-label="t('launcher.title')" @mousedown="onMouseDown">
    <!-- 按下非输入区域不挪焦点（见 onMouseDown）：焦点一旦离开输入框，打字、方向键、Esc 都没人接 -->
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
        :aria-expanded="rows.length > 0"
        :aria-activedescendant="current ? rowId(active) : undefined"
        @keydown="onKeydown"
      />
      <span v-if="matchCount > 1" class="count">{{ matchCount }}</span>
    </div>

    <div class="filters" role="group" :aria-label="t('launcher.filterLabel')">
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

    <ul
      id="launcher-list"
      ref="listEl"
      role="listbox"
      class="list"
      :class="{ headed: Boolean(sections[0]?.header) }"
      data-scrollbar="thin"
    >
      <li v-for="section in sections" :key="section.key" role="presentation">
        <div v-if="section.header" :id="rowId(section.header.index)" class="header">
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
            :aria-selected="entry.index === active"
            :class="{ active: entry.index === active }"
            @pointermove="onPointerMove(entry.index, $event)"
            @click="run(entry.row.item)"
          >
            <span class="title">{{ entry.row.item.title }}</span>
            <span v-if="entry.row.item.description" class="description">
              {{ entry.row.item.description }}
            </span>
            <span v-if="entry.row.item.busy" class="busy">{{ t("launcher.running") }}</span>
            <AppIcon v-if="entry.row.item.pinned" class="pin" name="pin" :size="14" />
            <kbd v-if="entry.row.item.hotkey" class="hotkey">{{ entry.row.item.hotkey }}</kbd>
            <button
              v-if="entry.row.item.alt"
              type="button"
              class="alt"
              v-tip="t('launcher.openScript')"
              :aria-label="t('launcher.openScript')"
              @click.stop="run(entry.row.item, entry.row.item.alt)"
            >
              <AppIcon name="chevronRight" :size="16" />
            </button>
          </li>
        </ul>
      </li>
    </ul>

    <p v-if="filterEmpty" class="empty">{{ t("launcher.emptyFilter") }}</p>
    <p v-else-if="loaded && !rows.length" class="empty">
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

/* 高度和 FILTER_HEIGHT 对应：28 加上下各 4 */
.filters {
  display: flex;
  flex-shrink: 0;
  gap: var(--space-2);
  height: 28px;
  margin-block: 4px;
}

.chip {
  padding: 0 10px;
  border: 0;
  border-radius: 999px;
  background: color-mix(in srgb, var(--text) 6%, transparent);
  color: var(--text-muted);
  font: inherit;
  font-size: var(--text-xs);
  line-height: 1;
  cursor: pointer;
}

.chip.active {
  background: color-mix(in srgb, var(--text) 14%, transparent);
  color: var(--text);
}

/* 高度由窗口决定（见 listHeight）：装不下时自己收缩、在里面滚 */
.list {
  list-style: none;
  margin: 0;
  padding: 0;
  overflow: auto;
}

.list ul {
  list-style: none;
  margin: 0;
  padding: 0;
}

/* 吸顶：滚到这一类中间时标题仍看得见，下一类的标题把它顶走。高度对应 HEADER_HEIGHT。
   底带不透明，条目从它底下滚过时不会透出影子；基色用 --bg，和窗口底色的渐变是同一套 */
.header {
  position: sticky;
  top: 0;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-2);
  height: 24px;
  padding-inline: var(--space-3);
  background-color: color-mix(in srgb, var(--text) 10%, var(--bg));
  box-shadow: inset 0 -1px 0 color-mix(in srgb, var(--text) 16%, transparent);
  color: var(--text);
  font-size: var(--text-sm);
  font-weight: var(--font-weight-title);
}

.expand {
  flex-shrink: 0;
  padding: 0 6px;
  border: 0;
  border-radius: 999px;
  background: transparent;
  color: var(--text);
  font: inherit;
  font-size: var(--text-xs);
  font-weight: 400;
  line-height: 1.5;
  cursor: pointer;
}

.expand:hover {
  background: color-mix(in srgb, var(--text) 16%, transparent);
}

/* 外层的 li 只是分段用，不写在这里：它不能有 overflow，否则标题不跟着 .list 滚。高度对应 ROW_HEIGHT */
.list li[role="option"] {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  height: 40px;
  padding-inline: var(--space-3);
  border-radius: var(--radius);
  cursor: pointer;
  user-select: none;
}

/* 比 .header 的底色（text 10%）再亮两档：暗色下 --paper 和窗口底色几乎同色，选中会看不出来 */
.list li[role="option"].active {
  background: color-mix(in srgb, var(--text) 20%, transparent);
}

/* 有标题行时，滚到顶的条目不被吸顶的标题盖住；高度对应 HEADER_HEIGHT。只看某一类时没有标题，不留这道边 */
.list.headed li[role="option"] {
  scroll-margin-top: 24px;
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
  flex-shrink: 0;
  height: 40px;
  margin: 0;
  padding-inline: var(--space-3);
  color: var(--text-muted);
  font-size: var(--text-md);
}

.foot {
  display: flex;
  align-items: center;
  flex-shrink: 0;
  height: 28px;
  margin: 0;
  padding-inline: var(--space-2);
  color: var(--text-muted);
  font-size: var(--text-xs);
  white-space: nowrap;
}
</style>
