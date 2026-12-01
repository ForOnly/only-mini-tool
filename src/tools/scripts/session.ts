import { useScriptRunStore } from "@/tools/scripts/scriptRunStore";

/** 脚本库会话：关闭时取消运行中的脚本；状态随 store 销毁（见 registry 的 stores）。 */
export const scriptsSession = {
  async dispose(): Promise<void> {
    const run = useScriptRunStore();
    if (run.running) {
      await run.cancel().catch(() => {
        /* ignore */
      });
    }
  },
};
