/**
 * 桌面守卫：拦截浏览器默认右键与整页拖入。
 * 工具自有右键应 stopPropagation，避免触发全局监听；并自行 preventDefault。
 * 例外：文本类输入框与可编辑区域放行系统右键——剪切 / 复制 / 粘贴靠它；
 * Monaco 与终端在各自的容器上已 preventDefault，不受影响。
 */

const TEXT_INPUT_TYPES = new Set(["text", "password", "number", "url", "search", "email", "tel"]);

function isTextEntry(target: EventTarget | null): boolean {
  const el = target as HTMLElement | null;
  if (!el) {
    return false;
  }
  if (el.tagName === "TEXTAREA" || el.isContentEditable) {
    return true;
  }
  return el.tagName === "INPUT" && TEXT_INPUT_TYPES.has((el as HTMLInputElement).type);
}

export function installDesktopGuards(): void {
  window.addEventListener(
    "contextmenu",
    (event) => {
      if (isTextEntry(event.target)) {
        return;
      }
      event.preventDefault();
    },
    false,
  );

  window.addEventListener("dragover", (event) => {
    event.preventDefault();
  });
  window.addEventListener("drop", (event) => {
    event.preventDefault();
  });
}
