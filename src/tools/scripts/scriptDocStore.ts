import { getCurrentWindow } from "@tauri-apps/api/window";
import type { UnlistenFn } from "@tauri-apps/api/event";
import { computed, onScopeDispose, ref, toRaw, watch } from "vue";
import { defineStore } from "pinia";

import type { ScriptDto, ScriptUpdate } from "@/api/types";
import { getScript, updateScript } from "@/api/scripts";
import { onAppEvent } from "@/platform/events";
import { useScriptRunStore } from "@/tools/scripts/scriptRunStore";

/** 基准与草稿必须各持一份数据：ref 读出的是响应式代理，克隆前先取原始对象。 */
function cloneDto(dto: ScriptDto): ScriptDto {
  return structuredClone(toRaw(dto));
}

function normalizeEnv(env: ScriptDto["env"] | undefined): { [key in string]?: string } {
  const out: { [key in string]?: string } = {};
  for (const [k, v] of Object.entries(env ?? {})) {
    if (k) out[k] = v ?? "";
  }
  return out;
}

/** 脚本内容快照键（跨窗口变更比对用——全字段，比 updatedAt 秒级精度可靠）。
 *  固定状态不在里面：它不算内容变更，别处固定了当前脚本不该触发冲突裁决。 */
export function snapshotKey(dto: ScriptDto): string {
  return JSON.stringify({
    name: dto.name,
    description: dto.description,
    body: dto.body,
    workspacePath: dto.workspacePath ?? "",
    languageId: dto.languageId,
    hotkey: dto.hotkey ?? null,
    timeoutMs: dto.timeoutMs ?? null,
    runtimeId: dto.runtimeId ?? null,
    env: dto.env,
    paramsSchema: dto.paramsSchema,
  });
}

/** 保存时的全字段投影：空串路径视为未设置，env 归一化。 */
export function toUpdate(d: ScriptDto): ScriptUpdate {
  return {
    name: d.name,
    description: d.description,
    body: d.body,
    workspacePath: d.workspacePath || undefined,
    languageId: d.languageId,
    hotkey: d.hotkey ?? undefined,
    timeoutMs: d.timeoutMs ?? undefined,
    runtimeId: d.runtimeId ?? undefined,
    env: normalizeEnv(d.env),
    paramsSchema: d.paramsSchema,
  };
}

/** 当前打开的脚本文档（已保存基准 + 草稿）。主窗编辑页与编辑器子窗口共用；
 *  跨窗同步靠 script-changed 事件，比对用快照键。 */
export const useScriptDocStore = defineStore("scriptDoc", () => {
  const current = ref<ScriptDto | null>(null);
  const draft = ref<ScriptDto | null>(null);
  const saving = ref(false);
  /** 别处改了当前脚本而本地有未保存改动时，等待裁决的远端版本 */
  const pendingRemote = ref<ScriptDto | null>(null);

  const dirty = computed(() => {
    if (!current.value || !draft.value) return false;
    return snapshotKey(current.value) !== snapshotKey(draft.value);
  });

  async function load(id: number): Promise<ScriptDto> {
    const dto = await getScript(id);
    current.value = dto;
    draft.value = cloneDto(dto);
    pendingRemote.value = null;
    watchRemote();
    return dto;
  }

  async function save(): Promise<ScriptDto> {
    if (!draft.value) {
      throw new Error("no draft");
    }
    const d = draft.value;
    const sentKey = snapshotKey(d);
    saving.value = true;
    try {
      const updated = await updateScript(d.id, toUpdate(d));
      // 保存期间切换了脚本：迟到的响应属于旧文档，不写回
      if (draft.value?.id !== d.id) {
        return updated;
      }
      current.value = updated;
      pendingRemote.value = null;
      // 保存窗口期有并发编辑则保留本地草稿（保持 dirty），无编辑才回写
      if (snapshotKey(draft.value) === sentKey) {
        draft.value = cloneDto(updated);
      }
      return updated;
    } finally {
      saving.value = false;
    }
  }

  function discard() {
    if (current.value) {
      draft.value = cloneDto(current.value);
    }
  }

  /** 同窗口改名（列表页）：基准与草稿一起改，不产生 dirty。 */
  function rename(name: string) {
    if (current.value) current.value.name = name;
    if (draft.value) draft.value.name = name;
  }

  function clear() {
    current.value = null;
    draft.value = null;
    pendingRemote.value = null;
  }

  /** 别的窗口改了当前脚本：拉取比对。无本地改动静默刷新，有则挂起等页面裁决；
   *  拉取失败（脚本已删除）保持现状。 */
  async function syncFromRemote(): Promise<void> {
    if (saving.value || !current.value) return;
    const id = current.value.id;
    try {
      const remote = await getScript(id);
      // 拉取期间开始保存或切换了脚本：结果作废
      if (saving.value || current.value?.id !== id) return;
      if (snapshotKey(remote) === snapshotKey(current.value)) return;
      if (!dirty.value) {
        current.value = remote;
        draft.value = cloneDto(remote);
        return;
      }
      pendingRemote.value = remote;
    } catch {
      /* 脚本可能已在别处删除——保持现状 */
    }
  }

  function useRemote() {
    const remote = pendingRemote.value;
    pendingRemote.value = null;
    if (remote) {
      current.value = remote;
      draft.value = cloneDto(remote);
    }
  }

  /** 保留本地编辑，基准换成远端：dirty 继续，下次保存整体覆盖。 */
  function keepLocal() {
    const remote = pendingRemote.value;
    pendingRemote.value = null;
    if (remote) current.value = remote;
  }

  function dismissRemote() {
    pendingRemote.value = null;
  }

  /** 订阅别的窗口对当前脚本的改动，首次加载时建立、随 store 销毁。
   *  订阅挂在页面上会漏：退回列表后子窗口改了同一脚本，回来再保存就是静默覆盖。
   *  本窗口自己的改动已直接写入状态，按 origin 跳过。 */
  let unlistenRemote: UnlistenFn | undefined;
  let remoteWatchStarted = false;
  let scopeDisposed = false;
  onScopeDispose(() => {
    scopeDisposed = true;
    unlistenRemote?.();
  });

  /** 当前脚本运行期间编辑区要和正在跑的版本一致：这期间到达的远端改动先记账，运行结束后补同步。
   *  只看当前这个脚本——别的脚本在跑不影响它。 */
  const run = useScriptRunStore();
  let missedRemote = false;
  watch(
    () => (current.value ? run.isRunning(current.value.id) : false),
    (isRunning) => {
      if (!isRunning && missedRemote) {
        missedRemote = false;
        void syncFromRemote();
      }
    },
  );

  function watchRemote() {
    if (remoteWatchStarted) return;
    remoteWatchStarted = true;
    const ownLabel = getCurrentWindow().label;
    void onAppEvent("script-changed", ({ scriptId, origin }) => {
      if (origin === ownLabel || scriptId !== current.value?.id) return;
      if (run.isRunning(scriptId)) {
        missedRemote = true;
        return;
      }
      void syncFromRemote();
    }).then((un) => {
      // 订阅完成前 store 已销毁：立即取消，不留悬挂监听
      if (scopeDisposed) {
        un();
      } else {
        unlistenRemote = un;
      }
    });
  }

  return {
    current,
    draft,
    saving,
    pendingRemote,
    dirty,
    load,
    save,
    discard,
    rename,
    clear,
    syncFromRemote,
    useRemote,
    keepLocal,
    dismissRemote,
  };
});
