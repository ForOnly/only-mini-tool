import { ref } from "vue";
import { defineStore } from "pinia";
import { check as requestCheck, type Update } from "@tauri-apps/plugin-updater";

import { isInstalledBuild } from "@/api/updater";

export const RELEASES_URL = "https://github.com/ForOnly/only-mini-tool/releases";

/** GitHub 连不上时不能让检查一直挂着 */
const CHECK_TIMEOUT_MS = 15_000;

export type UpdateStatus = "idle" | "checking" | "available" | "installing" | "upToDate" | "error";

export interface UpdateFailure {
  stage: "check" | "install";
  detail: string;
}

/** 插件的错误是 Rust 侧的字符串，IPC 被拒时才是 Error */
function describeFailure(err: unknown): string {
  if (err && typeof err === "object" && "message" in err) {
    const message = (err as { message?: unknown }).message;
    if (typeof message === "string" && message) {
      return message;
    }
  }
  return String(err);
}

export const useUpdaterStore = defineStore("updater", () => {
  const status = ref<UpdateStatus>("idle");
  const currentVersion = ref("");
  const version = ref("");
  const date = ref("");
  const notes = ref("");
  /** 检查与安装的失败都记在这里，由设置页展示；启动时的检查不另弹提示 */
  const failure = ref<UpdateFailure | null>(null);
  /** null 表示还不知道（或不在桌面环境里） */
  const installedBuild = ref<boolean | null>(null);
  const downloaded = ref(0);
  const total = ref<number | null>(null);

  // Update 持有后端的资源句柄，套上响应式代理会失效
  let update: Update | null = null;

  async function refreshInstallable() {
    installedBuild.value = await isInstalledBuild();
  }

  /** 检查结果只写进状态，失败不抛：启动时的检查不该因为断网弹东西 */
  async function check() {
    if (status.value === "checking" || status.value === "installing") {
      return;
    }
    status.value = "checking";
    const previous = update;
    try {
      const found = await requestCheck({ timeout: CHECK_TIMEOUT_MS });
      update = found;
      currentVersion.value = found?.currentVersion ?? currentVersion.value;
      version.value = found?.version ?? "";
      date.value = found?.date ?? "";
      notes.value = found?.body ?? "";
      failure.value = null;
      status.value = found ? "available" : "upToDate";
    } catch (err) {
      failure.value = { stage: "check", detail: describeFailure(err) };
      status.value = "error";
    }
    // 上一轮的句柄只是清理，关不掉不算这次检查失败
    void previous?.close().catch(() => undefined);
  }

  /** Windows 上安装器一拉起应用就退出，成功时这个函数不会走到头。
   *  `beforeInstall` 在下载完、交给安装器之前执行：运行中的任务和终端要先收尾。 */
  async function install(beforeInstall?: () => Promise<void>) {
    if (!update || status.value !== "available") {
      return;
    }
    status.value = "installing";
    downloaded.value = 0;
    total.value = null;
    try {
      await update.download((event) => {
        if (event.event === "Started") {
          total.value = event.data.contentLength ?? null;
        } else if (event.event === "Progress") {
          downloaded.value += event.data.chunkLength;
        }
      });
      await beforeInstall?.();
      await update.install();
    } catch (err) {
      // 更新包的句柄还在，直接重试即可，不必重新检查
      failure.value = { stage: "install", detail: describeFailure(err) };
    } finally {
      if (status.value === "installing") {
        status.value = "available";
      }
    }
  }

  return {
    status,
    currentVersion,
    version,
    date,
    notes,
    failure,
    installedBuild,
    downloaded,
    total,
    refreshInstallable,
    check,
    install,
  };
});
