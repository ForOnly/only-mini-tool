import { ref, watch, type Ref } from "vue";

/** 存进 localStorage 的界面偏好（标签、折叠态之类）。
 *  读取失败或存储不可用时退回初始值，不抛错；须在组件或 store 的 setup 里调用。 */
export function usePersistedRef<T extends string | boolean>(key: string, initial: T): Ref<T> {
  const value = ref(initial) as Ref<T>;
  try {
    const raw = localStorage.getItem(key);
    if (raw != null) {
      value.value = (typeof initial === "boolean" ? raw === "1" : raw) as T;
    }
  } catch {
    /* 隐私模式等读不到：用初始值 */
  }
  watch(value, (next) => {
    try {
      localStorage.setItem(key, typeof next === "boolean" ? (next ? "1" : "0") : next);
    } catch {
      /* 配额满或存储不可用：本次会话内仍生效 */
    }
  });
  return value;
}
