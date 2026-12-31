import { createSSRApp } from "vue";
import { renderToString } from "vue/server-renderer";
import { expect, it, vi } from "vitest";
import type { LauncherContent } from "@/platform/launcherProtocol";
import LauncherWindowApp from "./LauncherWindowApp.vue";
import { launcherStyle } from "./useLauncherWindow";

vi.mock("vue-i18n", () => ({ useI18n: () => ({ t: (key: string) => key }) }));
vi.mock("@/composables/messageStore", () => ({ useMessageStore: () => ({}) }));
vi.mock("@/components/common/tooltip", () => ({ vTip: {} }));
vi.mock("@/platform/quickLauncher", () => ({}));
vi.mock("./useLauncherWindow", async (original) => ({
  ...(await original<typeof import("./useLauncherWindow")>()),
  useLauncherWindow({ receive }: { receive: (content: LauncherContent) => void }) {
    receive(content);
    return {};
  },
}));
const content: LauncherContent = { groupLimit: 5, items: [] };
it("空态与分组列表渲染时使用原生窗口计算所需的尺寸", async () => {
  vi.stubGlobal("localStorage", { getItem: () => null });
  try {
    const empty = await renderToString(createSSRApp(LauncherWindowApp));
    expect(empty).toContain("height:" + launcherStyle.row + ";");
    content.items = [
      {
        id: "settings:about",
        group: "settings",
        title: "关于",
        command: { kind: "settings", section: "about" },
      },
    ];
    const html = await renderToString(createSSRApp(LauncherWindowApp));
    expect(html).toContain("padding:" + launcherStyle.padding + ";");
    for (const [selector, height] of [
      ['class="search"', launcherStyle.search],
      ['class="filters"', launcherStyle.filter],
      ['class="header"', launcherStyle.group],
      ['role="option"', launcherStyle.row],
      ['class="foot"', launcherStyle.footer],
    ] as const) {
      const tag = html.split(">").find((part) => part.includes(selector));
      expect(tag).toContain("height:" + height + ";");
    }
    expect(html).toContain("scroll-margin-top:" + launcherStyle.group + ";");
  } finally {
    content.items = [];
    vi.unstubAllGlobals();
  }
});
