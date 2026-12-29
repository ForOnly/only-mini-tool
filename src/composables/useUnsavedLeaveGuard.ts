import { onBeforeRouteLeave, useRouter, type RouteLocationNormalized } from "vue-router";
import { ref } from "vue";

/** 离开确认：有未保存改动时拦下路由，三分支——保存并离开 / 丢弃并离开 / 取消。
 *  弹窗由调用方用返回的 open 渲染；舞台停用时调用 close() 收起。
 *  discard 自行处理自己的失败（不抛错）：丢了之后总是离开，否则重新加载失败会把人困在页面上；
 *  save 返回 false 时确认框回来，人留在原页。 */
export function useUnsavedLeaveGuard(options: {
  isDirty: () => boolean;
  /** 返回是否保存成功，失败则留在原页 */
  save: () => Promise<boolean>;
  /** 把表单恢复到已保存的状态，之后才导航（否则会再次被拦） */
  discard: () => Promise<void> | void;
  /** 默认任何离开都确认；传入可只对部分目标确认 */
  shouldConfirm?: (to: RouteLocationNormalized) => boolean;
}) {
  const router = useRouter();
  const open = ref(false);
  let target: string | null = null;
  let discardChosen = false;

  function takeTarget(): string | null {
    const next = target;
    target = null;
    open.value = false;
    return next;
  }

  onBeforeRouteLeave((to) => {
    if (discardChosen) {
      discardChosen = false;
      return true;
    }
    if (!options.isDirty() || (options.shouldConfirm && !options.shouldConfirm(to))) {
      return true;
    }
    target = to.fullPath;
    open.value = true;
    return false;
  });

  async function saveAndLeave() {
    const next = takeTarget();
    if (!(await options.save())) {
      // 没存下去就把确认框请回来：不然只剩一条会消失的提示，下次离开又被拦，像在原地打转。
      // 存不下去的原因由页面的 save 提示
      open.value = true;
      target = next;
      return;
    }
    if (next) await router.push(next);
  }

  async function discardAndLeave() {
    const next = takeTarget();
    discardChosen = true;
    await options.discard();
    if (next) await router.push(next);
  }

  function close() {
    target = null;
    open.value = false;
  }

  return { open, saveAndLeave, discardAndLeave, close };
}
