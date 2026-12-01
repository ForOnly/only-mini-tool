import type { InjectionKey, Ref } from "vue";

/** AppField 向内部控件提供的关联信息：控件据此设置 id 与 aria-describedby。 */
export interface FieldContext {
  controlId: string;
  describedBy: Ref<string | undefined>;
}

export const FIELD_KEY: InjectionKey<FieldContext> = Symbol("field");
