<script setup lang="ts">
/** 界面图标：24 网格、1.5 描边、随文字颜色。窗控与工具图标另有来源，不走这里。 */

export type IconName =
  | "activity"
  | "grid"
  | "terminal"
  | "bolt"
  | "power"
  | "scan"
  | "image"
  | "back"
  | "external"
  | "chevronRight"
  | "chevronDown"
  | "gear"
  | "plus"
  | "maximize"
  | "restore"
  | "search"
  | "copy"
  | "save"
  | "wrap"
  | "pin"
  | "more"
  | "play"
  | "import"
  | "refresh"
  | "eye"
  | "trash"
  | "close"
  | "check"
  | "reset"
  | "code"
  | "home";

withDefaults(
  defineProps<{
    name: IconName;
    /** 边长（px） */
    size?: number;
  }>(),
  {
    size: 16,
  },
);

const PATHS: Record<IconName, string[]> = {
  activity: ["M2 12h5l3-9 4 18 3-9h5"],
  grid: ["M4 4h6v6H4z M14 4h6v6h-6z M4 14h6v6H4z M14 14h6v6h-6z"],
  scan: [
    "M3 8V5a2 2 0 0 1 2-2h3m8 0h3a2 2 0 0 1 2 2v3M3 16v3a2 2 0 0 0 2 2h3m8 0h3a2 2 0 0 0 2-2v-3M3 12h18",
  ],
  terminal: ["M4 6l6 6-6 6M12 18h8"],
  bolt: ["M14 2 4 14h7l-1 8 10-12h-7z"],
  power: ["M12 3v9M6.4 5.6a9 9 0 1 0 11.2 0"],
  image: [
    "M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2Z",
    "M3 17l5-5 4 4 4-5 5 6",
    "M15 8a1.5 1.5 0 1 1-3 0 1.5 1.5 0 0 1 3 0Z",
  ],
  back: ["M9 14L4 9l5-5", "M4 9h10.5a5.5 5.5 0 0 1 0 11H14"],
  home: [
    "M15 21v-8a1 1 0 0 0-1-1h-4a1 1 0 0 0-1 1v8",
    "M3 10a2 2 0 0 1 .709-1.528l7-5.999a2 2 0 0 1 2.582 0l7 5.999A2 2 0 0 1 21 10v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z",
  ],
  external: [
    "M15 3h6v6",
    "M10 14L21 3",
    "M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6",
  ],
  chevronRight: ["M9 6l6 6-6 6"],
  chevronDown: ["M6 9l6 6 6-6"],
  plus: ["M12 5v14", "M5 12h14"],
  maximize: [
    "M8 3H5a2 2 0 0 0-2 2v3",
    "M16 3h3a2 2 0 0 1 2 2v3",
    "M16 21h3a2 2 0 0 0 2-2v-3",
    "M8 21H5a2 2 0 0 1-2-2v-3",
  ],
  restore: [
    "M8 3v3a2 2 0 0 1-2 2H3",
    "M21 8h-3a2 2 0 0 1-2-2V3",
    "M3 16h3a2 2 0 0 1 2 2v3",
    "M16 21v-3a2 2 0 0 1 2-2h3",
  ],
  gear: [
    "M12 15.5a3.5 3.5 0 1 0 0-7 3.5 3.5 0 0 0 0 7Z",
    "M19.4 15a1.7 1.7 0 0 0 .3 1.9l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.9-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.2a1.7 1.7 0 0 0-1-1.5 1.7 1.7 0 0 0-1.9.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.9 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.2a1.7 1.7 0 0 0 1.5-1 1.7 1.7 0 0 0-.3-1.9l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.9.3h.1A1.7 1.7 0 0 0 11 3.2V3a2 2 0 1 1 4 0v.2a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.9-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.9v.1a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.2a1.7 1.7 0 0 0-1.5 1Z",
  ],
  search: ["M10.5 17a6.5 6.5 0 1 0 0-13 6.5 6.5 0 0 0 0 13Z", "M15.5 15.5 21 21"],
  copy: [
    "M8 9.5A1.5 1.5 0 0 1 9.5 8h10A1.5 1.5 0 0 1 21 9.5v10a1.5 1.5 0 0 1-1.5 1.5h-10A1.5 1.5 0 0 1 8 18.5Z",
    "M16 8V5.5A1.5 1.5 0 0 0 14.5 4h-10A1.5 1.5 0 0 0 3 5.5v10A1.5 1.5 0 0 0 4.5 17H8",
  ],
  save: [
    "M5 3h11l5 5v11a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2Z",
    "M17 21v-8H7v8",
    "M7 3v5h8",
  ],
  wrap: ["M3 6h15a3 3 0 0 1 0 6H9", "M12 9l-3 3 3 3", "M3 18h18"],
  pin: ["M12 17v5", "M5 17h14", "M9 17l-1-7 2-6h4l2 6-1 7", "M7 10h10"],
  more: [
    "M6 13a1 1 0 1 0 0-2 1 1 0 0 0 0 2Z",
    "M12 13a1 1 0 1 0 0-2 1 1 0 0 0 0 2Z",
    "M18 13a1 1 0 1 0 0-2 1 1 0 0 0 0 2Z",
  ],
  play: ["M7 5.5v13a1 1 0 0 0 1.5.86l10-6.5a1 1 0 0 0 0-1.72l-10-6.5A1 1 0 0 0 7 5.5Z"],
  import: ["M12 3v12", "M7 10l5 5 5-5", "M4 21h16"],
  refresh: ["M21 12a9 9 0 1 1-2.64-6.36L21 8", "M21 3v5h-5"],
  eye: ["M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7-10-7-10-7Z", "M12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6Z"],
  trash: [
    "M3 6h18",
    "M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6",
    "M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2",
    "M10 11v6",
    "M14 11v6",
  ],
  close: ["M6 6l12 12", "M18 6L6 18"],
  check: ["M5 12.5l4.5 4.5L19 7"],
  reset: ["M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8", "M3 3v5h5"],
  code: ["m16 18 6-6-6-6", "m8 6-6 6 6 6"],
};
</script>

<template>
  <!-- 尺寸走内联样式：调用方的 class 一定能覆盖默认值，不受样式注入顺序影响 -->
  <svg
    class="app-icon"
    :style="{ width: `${size}px`, height: `${size}px` }"
    viewBox="0 0 24 24"
    fill="none"
    aria-hidden="true"
  >
    <path
      v-for="d in PATHS[name]"
      :key="d"
      :d="d"
      stroke="currentColor"
      stroke-width="1.5"
      stroke-linecap="round"
      stroke-linejoin="round"
    />
  </svg>
</template>

<style scoped>
.app-icon {
  display: block;
  flex-shrink: 0;
}
</style>
