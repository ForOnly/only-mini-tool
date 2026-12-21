import { setSetting } from "@/api/settings";
import { disposeAllTerminals } from "@/api/terminal";
import { SHOW_WINDOW_NEXT_START } from "@/settings/system/keys";
import { useToolSessionStore } from "@/platform/toolSessionStore";
import { useTrayStore } from "@/platform/trayStore";

/** 交给安装器之前的收尾。安装器拉起后进程随即被直接结束，退出时的清理一步都不会跑：脚本子进程和临时文件要先自己收好，
 *  托盘图标也要先收掉——不收，任务栏上会留一个鼠标划过才消失的残影，和新版启动后的图标并排。
 *  再留下标记——开机静默启动的应用装完更新，重新打开的必须是主窗口。 */
export async function prepareUpdateInstall(): Promise<void> {
  const session = useToolSessionStore();
  for (const id of Object.keys(session.running)) {
    await session.dispose(id);
  }
  await disposeAllTerminals();
  await useTrayStore().close();
  await setSetting(SHOW_WINDOW_NEXT_START, "true");
}
