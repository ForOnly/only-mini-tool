/** 各语言参数模块里取一个参数的写法，与 script-package-format.md 第 5 节的表一致。
 *  批处理的模块只是把值设成环境变量，取值还得带设置里的前缀；没有参数模块的语言（none）给不了。 */

import type { LanguageDef, ScriptParamDef } from "@/api/types";

type Access = (key: string, envPrefix: string) => string;

const ACCESS: Record<LanguageDef["paramsModule"], Access | null> = {
  none: null,
  python: (key) => `params.${key}`,
  powershell: (key) => `$params.${key}`,
  javascript: (key) => `params.${key}`,
  lua: (key) => `params.${key}`,
  shell: (key) => `\${params[${key}]}`,
  batch: (key, envPrefix) => `%${envPrefix}${key.toUpperCase()}%`,
  ruby: (key) => `PARAMS[:${key}]`,
  php: (key) => `$params["${key}"]`,
  perl: (key) => `$params->{${key}}`,
  r: (key) => `params$${key}`,
};

/** 在脚本正文里读取这个参数的表达式；语言没有参数模块时返回 null */
export function paramRef(
  kind: LanguageDef["paramsModule"],
  def: Pick<ScriptParamDef, "key">,
  envPrefix = "PARAM_",
): string | null {
  return ACCESS[kind]?.(def.key.trim(), envPrefix) ?? null;
}
