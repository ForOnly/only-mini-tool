<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, shallowRef } from "vue";
import { useI18n } from "vue-i18n";
import { emitTo, listen, type UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import AppIcon, { type IconName } from "@/components/common/AppIcon.vue";
import type { TrayAction, TrayContent } from "@/platform/trayPanel";

const { t } = useI18n();
const win = getCurrentWindow();
const content = shallowRef<TrayContent>();
const menu = ref<HTMLElement>();
const icons: Record<string, IconName> = {
  launcher: "search",
  main: "grid",
  "ocr:screenshot": "scan",
  "ocr:recognize-files": "image",
  "ocr:recognize-clipboard": "copy",
  "check-update": "refresh",
  settings: "gear",
  quit: "power",
  task: "eye",
  script: "terminal",
};
const groups = computed(() => {
  const sections = new Map<string, TrayAction[]>();
  for (const action of content.value?.actions ?? []) {
    const kind = action.id.split(":")[0];
    const key =
      kind === "launcher" || kind === "main"
        ? "start"
        : kind === "settings" || kind === "check-update"
          ? "manage"
          : kind;
    if (!sections.has(key)) sections.set(key, []);
    sections.get(key)!.push(action);
  }
  return Array.from(sections, ([key, items]) => ({ key, items }));
});
const deliveryFailed = ref(false);
let dismissed = true;
async function dismiss(id?: string, run = false) {
  if (dismissed) return;
  dismissed = true;
  const session = content.value?.session;
  try {
    if (id) {
      await emitTo("main", "tray-select", { session, id, run });
      return;
    }
  } catch (err) {
    if (content.value?.session === session) {
      dismissed = false;
      deliveryFailed.value = true;
    }
    console.error("[tray] menu action failed", err);
    return;
  }
  void emitTo("main", "tray-select", { session }).catch((err: unknown) =>
    console.warn("[tray] dismiss failed", err),
  );
  if (content.value?.session === session)
    await win.hide().catch((err: unknown) => {
      dismissed = false;
      console.error("[tray] hide failed", err);
    });
}
function navigate(event: KeyboardEvent) {
  if (event.key === "Escape") {
    event.preventDefault();
    void dismiss();
    return;
  }
  if (!["ArrowUp", "ArrowDown", "Home", "End", "Tab"].includes(event.key)) return;
  event.preventDefault();
  const buttons = Array.from(
    menu.value?.querySelectorAll<HTMLButtonElement>("button:enabled") ?? [],
  );
  if (!buttons.length) return;
  const at = buttons.findIndex((b) => b === document.activeElement);
  const last = buttons.length - 1;
  const backward = event.key === "ArrowUp" || (event.key === "Tab" && event.shiftKey);
  const next =
    event.key === "Home"
      ? 0
      : event.key === "End"
        ? last
        : backward
          ? at <= 0
            ? last
            : at - 1
          : (at + 1) % buttons.length;
  buttons[next].focus();
}
const stops: UnlistenFn[] = [];
onMounted(async () => {
  stops.push(
    await listen<TrayContent>("tray-content", async ({ payload }) => {
      deliveryFailed.value = false;
      content.value = payload;
      await nextTick();
      if (!menu.value) return;
      menu.value.scrollTop = 0;
      menu.value.focus({ preventScroll: true });
      dismissed = false;
      await emitTo("main", "tray-measured", {
        session: payload.session,
        height: menu.value.scrollHeight,
      });
    }),
  );
  stops.push(
    await win.onFocusChanged(({ payload }) => {
      if (!payload) void dismiss();
      else menu.value?.focus({ preventScroll: true });
    }),
  );
  await emitTo("main", "tray-mounted");
});
onBeforeUnmount(() => stops.forEach((stop) => stop()));
</script>

<template>
  <div
    ref="menu"
    class="tray"
    tabindex="-1"
    role="menu"
    :aria-label="t('app.name')"
    data-scrollbar="thin"
    @keydown="navigate"
  >
    <div v-if="deliveryFailed" role="alert">{{ t("launcher.deliveryFailed") }}</div>
    <section v-for="group in groups" :key="group.key" :class="group.key" role="group">
      <div v-if="group.key === 'task' || group.key === 'script'" class="caption">
        {{ t(group.key === "task" ? "launcher.group.running" : "tray.pinned") }}
      </div>
      <div v-for="action in group.items" :key="action.id" class="row">
        <button
          type="button"
          role="menuitem"
          tabindex="-1"
          :disabled="action.enabled === false"
          :class="{ hero: action.id === 'launcher' }"
          @click="dismiss(action.id)"
        >
          <span class="icon">
            <AppIcon
              :name="icons[action.id] ?? icons[group.key]"
              :size="action.id === 'launcher' ? 19 : 17"
            />
          </span>
          <span class="text" :title="action.title">{{ action.title ?? action.text }}</span>
          <kbd v-if="action.accelerator">{{ action.accelerator }}</kbd>
        </button>
        <button
          v-if="group.key === 'script'"
          class="run"
          role="menuitem"
          type="button"
          tabindex="-1"
          :title="t('launcher.runNamed', { name: action.title ?? action.text })"
          :aria-label="t('launcher.runNamed', { name: action.title ?? action.text })"
          @click="dismiss(action.id, true)"
        >
          <AppIcon name="play" :size="16" />
        </button>
      </div>
    </section>
  </div>
</template>

<style scoped>
.tray {
  max-height: 100vh;
  overflow: auto;
  box-sizing: border-box;
  padding: 8px;
  background: var(--paper);
  color: var(--text);
  outline: none;
  box-shadow: inset 0 0 0 1px var(--glass-control-border);
}
section + section {
  margin-top: 5px;
  padding-top: 5px;
  border-top: 1px solid color-mix(in srgb, var(--text) 10%, transparent);
}
.caption {
  font-size: 12px;
  color: var(--text-muted);
  padding: 4px 12px;
  font-weight: 500;
}
.row {
  display: flex;
  align-items: center;
}
.run {
  width: 34px;
  height: 32px;
  flex: none;
  justify-content: center;
  padding: 0;
  color: var(--accent-text);
}
button {
  min-width: 0;
  display: flex;
  align-items: center;
  gap: 11px;
  width: 100%;
  height: 36px;
  color: inherit;
  background: transparent;
  border: 0;
  border-radius: 8px;
  font: inherit;
  font-size: 14px;
  cursor: pointer;
  text-align: left;
  padding: 0 12px;
  transition:
    background-color var(--motion-fast),
    color var(--motion-fast);
}
.icon {
  display: grid;
  place-items: center;
  width: 20px;
  color: var(--text-muted);
  flex: none;
}
.text {
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.hero {
  height: 46px;
  margin-bottom: 3px;
  background: color-mix(in srgb, var(--accent) 10%, transparent);
  font-weight: 600;
}
.hero .icon,
.hero,
.task .icon {
  color: var(--accent-text);
}
.script .icon {
  color: var(--accent-text);
}
button:hover,
button:focus-visible {
  background: color-mix(in srgb, var(--text) 7%, transparent);
  outline-offset: -2px;
}
.hero:hover,
.hero:focus-visible {
  background: color-mix(in srgb, var(--accent) 18%, transparent);
}
.quit button:hover,
.quit button:focus-visible {
  background: color-mix(in srgb, var(--danger) 10%, transparent);
  color: var(--danger);
}
button:hover .icon,
button:focus-visible .icon {
  color: inherit;
}
kbd {
  margin-left: auto;
  color: var(--text-muted);
  font: inherit;
  font-size: 12px;
  font-weight: 400;
  white-space: nowrap;
}
</style>
