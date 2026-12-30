<script setup lang="ts">
/** 头部脚本名的下拉切换：搜索 + 列表 + 键盘。顺序沿用列表页（固定优先、最近活动），过滤规则与
 *  列表页搜索框共用（scriptsStore.matches）。这里只上报选中的脚本，导航与未保存确认由页面做。 */

import { PopoverContent, PopoverPortal, PopoverRoot, PopoverTrigger } from "reka-ui";
import { storeToRefs } from "pinia";
import { computed, nextTick, ref, watch } from "vue";
import { useI18n } from "vue-i18n";

import AppIcon from "@/components/common/AppIcon.vue";
import AppInput from "@/components/common/AppInput.vue";
import { languageLabel } from "@/tools/scripts/languages";
import { useScriptsStore } from "@/tools/scripts/scriptsStore";
import { keyHint } from "@/utils/keyHint";
import { vTip } from "@/components/common/tooltip";

const props = defineProps<{
  scriptId: number;
  name: string;
}>();
const emit = defineEmits<{ switch: [id: number] }>();

const { t } = useI18n();
const store = useScriptsStore();
const { list } = storeToRefs(store);
const { languageOf, matches } = store;

const open = ref(false);
const query = ref("");
/** 键盘高亮的那一项 */
const active = ref(0);
const searchEl = ref<{ $el?: HTMLInputElement } | null>(null);

const items = computed(() => list.value.filter((item) => matches(item, query.value)));
const currentIndex = computed(() => items.value.findIndex((item) => item.id === props.scriptId));

/** 过滤结果变了：高亮回到当前脚本，不在结果里就第一项 */
function reactivate() {
  active.value = Math.max(0, currentIndex.value);
}

watch(query, reactivate);
watch(open, async (isOpen) => {
  if (!isOpen) return;
  query.value = "";
  await nextTick();
  reactivate();
});

function languageName(id: string): string {
  const def = languageOf(id);
  return def ? languageLabel(def, t) : id;
}

function pick(id: number) {
  if (id !== props.scriptId) emit("switch", id);
  open.value = false;
}

/** 页面级 Ctrl+P 打开切换器 */
defineExpose({
  open: () => {
    open.value = true;
  },
});

/** 搜索框里 ↑↓ / Home / End 挪高亮，Enter 选中；Esc 由 Popover 自己收 */
function onSearchKeydown(event: KeyboardEvent) {
  const count = items.value.length;
  if (!count) return;
  switch (event.key) {
    case "ArrowDown":
      event.preventDefault();
      active.value = (active.value + 1) % count;
      break;
    case "ArrowUp":
      event.preventDefault();
      active.value = (active.value - 1 + count) % count;
      break;
    case "Home":
      event.preventDefault();
      active.value = 0;
      break;
    case "End":
      event.preventDefault();
      active.value = count - 1;
      break;
    case "Enter": {
      const item = items.value[active.value];
      if (item) pick(item.id);
      break;
    }
  }
}
</script>

<template>
  <PopoverRoot v-model:open="open">
    <PopoverTrigger as-child>
      <button
        type="button"
        class="switcher"
        v-tip="keyHint(t('scripts.switchScript'), 'Ctrl+P')"
        :aria-label="`${name} · ${t('scripts.switchScript')}`"
        aria-haspopup="listbox"
      >
        <span class="name">{{ name }}</span>
        <AppIcon name="chevronDown" :size="14" class="chevron" />
      </button>
    </PopoverTrigger>
    <PopoverPortal>
      <!-- 弹层根元素由 Reka 经 Teleport 渲染，根是定位用的包裹层：scoped 的作用域属性传不到它上，
           这一处和 AppSelect 一样改用 CSS Modules；插槽里的搜索框和列表仍走 scoped -->
      <PopoverContent
        :class="[$style.content, 'glass', 'glass-strong']"
        align="start"
        :side-offset="6"
        @open-auto-focus="
          (event) => {
            event.preventDefault();
            searchEl?.$el?.focus();
          }
        "
      >
        <AppInput
          ref="searchEl"
          v-model="query"
          :placeholder="t('scripts.switchSearch')"
          :aria-label="t('scripts.switchSearch')"
          autocomplete="off"
          @keydown="onSearchKeydown"
        />
        <ul role="listbox" :aria-label="t('scripts.switchScript')" class="list">
          <li
            v-for="(item, index) in items"
            :key="item.id"
            role="option"
            :aria-selected="item.id === scriptId"
          >
            <button
              type="button"
              class="item"
              :class="{ active: index === active, current: item.id === scriptId }"
              v-tip="item.description || item.name"
              @mouseenter="active = index"
              @click="pick(item.id)"
            >
              <AppIcon v-if="item.pinned" name="pin" :size="12" class="pin" />
              <span class="name">{{ item.name }}</span>
              <span class="lang">{{ languageName(item.languageId) }}</span>
              <span class="desc">{{ item.description }}</span>
              <AppIcon v-if="item.id === scriptId" name="check" :size="14" class="check" />
            </button>
          </li>
        </ul>
        <p v-if="!items.length" class="empty">{{ t("scripts.switchNoMatch") }}</p>
      </PopoverContent>
    </PopoverPortal>
  </PopoverRoot>
</template>

<style scoped>
.switcher {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
  max-width: 40vw;
  padding: 4px 8px;
  border: 0;
  border-radius: var(--radius);
  background: transparent;
  color: var(--text);
  font: inherit;
  font-weight: 600;
  cursor: pointer;
}

.switcher:hover,
.switcher[data-state="open"] {
  background: color-mix(in srgb, var(--text) 8%, transparent);
}

.switcher .name {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.chevron {
  flex-shrink: 0;
  color: var(--text-muted);
}

.list {
  list-style: none;
  margin: var(--space-2) 0 0;
  padding: 0;
  max-height: 50vh;
  overflow: auto;
}

.item {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  width: 100%;
  padding: 6px var(--space-2);
  border: 0;
  border-radius: calc(var(--radius) - 4px);
  background: transparent;
  color: var(--text);
  font: inherit;
  text-align: left;
  cursor: pointer;
}

.item.active {
  background: color-mix(in srgb, var(--text) 8%, transparent);
}

.item .name {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-weight: var(--font-weight-title);
}

.lang {
  flex-shrink: 0;
  padding: 1px 6px;
  border-radius: var(--radius);
  background: color-mix(in srgb, var(--accent) 12%, transparent);
  color: var(--accent-text);
  font-size: var(--text-xs);
}

.desc {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  color: var(--text-muted);
  font-size: var(--text-sm);
}

.pin,
.check {
  flex-shrink: 0;
}

.pin {
  color: var(--text-muted);
}

.check {
  color: var(--accent-text);
}

.empty {
  margin: var(--space-2) 0 var(--space-1);
  color: var(--text-muted);
  font-size: var(--text-sm);
  text-align: center;
}
</style>

<style module>
.content {
  width: 360px;
  max-width: calc(100vw - 2 * var(--space-4));
  padding: var(--space-2);
  /* Reka 把内容元素的 z-index 抄到定位包裹层上：层级要写在这里才生效 */
  z-index: calc(var(--z-dialog) + 2);
  border: 1px solid var(--glass-control-border);
  border-radius: calc(var(--radius) - 2px);
  box-shadow: var(--glass-edge-shadow), var(--shadow-menu);
  /* 定位在外层包裹层上，这里的位移动画不与它打架；进出场与右键菜单同一套 */
  animation: pop-enter var(--motion-fast) both;
}

.content[data-state="closed"] {
  animation: pop-out var(--motion-fast) both;
}

@keyframes pop-enter {
  from {
    opacity: 0;
    transform: translateY(-4px);
  }
  to {
    opacity: 1;
    transform: translateY(0);
  }
}

@keyframes pop-out {
  to {
    opacity: 0;
  }
}

@keyframes pop-enter-fade {
  from {
    opacity: 0;
  }
  to {
    opacity: 1;
  }
}

:root[data-motion="off"] .content {
  animation-name: pop-enter-fade;
}
</style>
