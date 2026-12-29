import { describe, expect, it, vi } from "vitest";

type LeaveGuard = (to: { fullPath: string }) => boolean;

// 路由替身：守卫只用到 push 和注册离开守卫，注册下的那个由测试直接调
const router = vi.hoisted(() => {
  const guards: LeaveGuard[] = [];
  return {
    guards,
    push: vi.fn(async () => undefined),
    register: (guard: LeaveGuard) => guards.push(guard),
  };
});

vi.mock("vue-router", () => ({
  useRouter: () => router,
  onBeforeRouteLeave: (guard: LeaveGuard) => router.register(guard),
}));

const { useUnsavedLeaveGuard } = await import("./useUnsavedLeaveGuard");

const target = { fullPath: "/tool/scripts/list" };

function setup(isDirty: boolean, save: () => Promise<boolean>) {
  router.guards.length = 0;
  router.push.mockClear();
  const leave = useUnsavedLeaveGuard({ isDirty: () => isDirty, save, discard: () => undefined });
  const guard = router.guards[0];
  if (!guard) throw new Error("leave guard not registered");
  return { leave, guard };
}

describe("useUnsavedLeaveGuard", () => {
  it("有未保存改动：拦下路由，打开确认框", () => {
    const { leave, guard } = setup(true, async () => true);

    expect(guard(target)).toBe(false);
    expect(leave.open.value).toBe(true);
  });

  it("没有未保存改动：直接放行", () => {
    const { leave, guard } = setup(false, async () => true);

    expect(guard(target)).toBe(true);
    expect(leave.open.value).toBe(false);
  });

  it("保存成功：去原定目标", async () => {
    const { leave, guard } = setup(true, async () => true);
    guard(target);

    await leave.saveAndLeave();
    expect(leave.open.value).toBe(false);
    expect(router.push).toHaveBeenCalledWith(target.fullPath);
  });

  it("保存没成功：确认框回来，留在原页，之后丢弃还能去原定目标", async () => {
    const { leave, guard } = setup(true, async () => false);
    guard(target);

    await leave.saveAndLeave();
    expect(leave.open.value).toBe(true);
    expect(router.push).not.toHaveBeenCalled();

    await leave.discardAndLeave();
    expect(router.push).toHaveBeenCalledWith(target.fullPath);
  });

  it("页面自己发起的离开（切到别的脚本）：confirmTo 打开确认框，确认后去给定地址", async () => {
    const { leave } = setup(true, async () => true);

    leave.confirmTo("/tool/scripts/8");
    expect(leave.open.value).toBe(true);
    expect(leave.target.value).toBe("/tool/scripts/8");

    await leave.discardAndLeave();
    expect(router.push).toHaveBeenCalledWith("/tool/scripts/8");
    expect(leave.target.value).toBeNull();
  });

  it("target 跟着路由守卫记下的目标走，取消后清空", () => {
    const { leave, guard } = setup(true, async () => true);
    guard(target);
    expect(leave.target.value).toBe(target.fullPath);

    leave.close();
    expect(leave.target.value).toBeNull();
  });
});
