import { setActivePinia } from "pinia";
import { createApp } from "vue";

import { i18n } from "./i18n";
import { applyLocale } from "./i18n/locale";
import { pinia } from "./pinia";
import { useAppSettingsStore } from "./composables/appSettingsStore";
import { useAppearanceStore } from "./composables/appearanceStore";
import { useDebugStore } from "./composables/debugStore";
import { installDesktopGuards } from "./utils/desktopGuards";
import ChildWindowRoot from "./windows/ChildWindowRoot.vue";
import { resolveChildWindow } from "./windows";
// 界面字体随包内置（仅拉丁字符集，中文由字体栈里的系统字体兜底）：
// 不依赖 Google Fonts，离线或被墙时首屏不会被外链样式表阻塞
import "@fontsource/ibm-plex-sans/latin-400.css";
import "@fontsource/ibm-plex-sans/latin-500.css";
import "@fontsource/ibm-plex-sans/latin-600.css";
import "@fontsource/ibm-plex-sans/latin-700.css";
import "./styles/tokens.css";
import "./styles/base.css";

async function bootstrap() {
  // 启动引导在 createApp 之前就要用 store，先手动激活（app.use 时会再设一次）
  setActivePinia(pinia);
  const { refreshDebug } = useDebugStore();
  const { refresh: refreshAppearance, watchRemote: watchAppearance } = useAppearanceStore();
  const { refresh: refreshAppSettings, watchLocale, locale } = useAppSettingsStore();
  // 先订阅再取当前值：两者之间发生的主题变更不会漏
  await watchAppearance();
  try {
    await refreshAppearance();
  } catch {
    /* 后端未就绪时保留 CSS media 回退 */
  }
  try {
    await refreshDebug();
  } catch {
    /* 后端未就绪时保持 debug=false */
  }
  try {
    await refreshAppSettings();
    await watchLocale();
    applyLocale(locale);
  } catch {
    /* 后端未就绪时用默认语言 */
  }
  installDesktopGuards();
  // 子窗口：同 bundle 查询参数分发裸根组件（终端/编辑器拖出、快速启动器、截图覆盖窗、识别结果浮层）
  const spec = resolveChildWindow(new URLSearchParams(window.location.search));
  if (spec) {
    // 要透出桌面的窗口连页面底色也不能有
    if (spec.bare) {
      document.documentElement.dataset.bare = "true";
    }
    createApp(ChildWindowRoot, { spec }).use(i18n).use(pinia).mount("#app");
    return;
  }
  // 壳与路由只在主窗口加载，不进子窗口的启动路径
  const [{ default: App }, { router }] = await Promise.all([
    import("./App.vue"),
    import("./router"),
  ]);
  createApp(App).use(i18n).use(pinia).use(router).mount("#app");
}

void bootstrap();
