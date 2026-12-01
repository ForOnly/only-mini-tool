import { createPinia } from "pinia";

// 每个窗口一个 JS 上下文，即一份 store 树；在组件 setup 之外需要 pinia 实例时从这里取
export const pinia = createPinia();
