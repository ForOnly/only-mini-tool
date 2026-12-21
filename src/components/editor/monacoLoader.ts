/** Monaco 懒加载单例（从 ScriptEditor.vue 迁出泛化）：
 *  裁剪入口 editor.api + editor.all 贡献集（suggest/format/右键/find 的全功能
 *  依赖 editor.all，见 commit 315594f）；语言贡献经 ensureLanguage 按需注册，
 *  新语言只需在 languageContributions 加一行。 */

import editorWorker from "monaco-editor/esm/vs/editor/editor.worker?worker";

export type MonacoModule = typeof import("monaco-editor/esm/vs/editor/editor.api");

// worker 与环境必须先于 monaco.create 就绪（静态赋值，不依赖 monaco 命名空间）
self.MonacoEnvironment = {
  getWorker() {
    return new editorWorker();
  },
};

let monaco: MonacoModule | null = null;
let loading: Promise<MonacoModule> | null = null;

/** 已加载的 monaco（未就绪为 null——主题/provider 等全局操作需判空）。 */
export function getMonaco(): MonacoModule | null {
  return monaco;
}

export async function loadMonaco(): Promise<MonacoModule> {
  if (monaco) return monaco;
  if (loading) return loading;
  loading = (async () => {
    const [m] = await Promise.all([
      import("monaco-editor/esm/vs/editor/editor.api"),
      // 纯副作用：注册 editor 全功能贡献集
      import("monaco-editor/esm/vs/editor/editor.all.js"),
    ]);
    monaco = m as MonacoModule;
    return monaco;
  })();
  try {
    return await loading;
  } catch (err) {
    loading = null; // 失败允许重试（不留死缓存）
    throw err;
  }
}

/** 语言贡献按需注册（幂等）：Monaco 自带的轻量语法包，一种语言一个懒加载块。
 *  可选值清单在 tools/scripts/languages.ts 的 EDITOR_LANGUAGES，加语言两边各加一行。 */
const languageContributions: Record<string, () => Promise<unknown>> = {
  bat: () => import("monaco-editor/esm/vs/basic-languages/bat/bat.contribution"),
  cpp: () => import("monaco-editor/esm/vs/basic-languages/cpp/cpp.contribution"),
  csharp: () => import("monaco-editor/esm/vs/basic-languages/csharp/csharp.contribution"),
  css: () => import("monaco-editor/esm/vs/basic-languages/css/css.contribution"),
  dart: () => import("monaco-editor/esm/vs/basic-languages/dart/dart.contribution"),
  dockerfile: () =>
    import("monaco-editor/esm/vs/basic-languages/dockerfile/dockerfile.contribution"),
  go: () => import("monaco-editor/esm/vs/basic-languages/go/go.contribution"),
  graphql: () => import("monaco-editor/esm/vs/basic-languages/graphql/graphql.contribution"),
  html: () => import("monaco-editor/esm/vs/basic-languages/html/html.contribution"),
  ini: () => import("monaco-editor/esm/vs/basic-languages/ini/ini.contribution"),
  java: () => import("monaco-editor/esm/vs/basic-languages/java/java.contribution"),
  javascript: () =>
    import("monaco-editor/esm/vs/basic-languages/javascript/javascript.contribution"),
  kotlin: () => import("monaco-editor/esm/vs/basic-languages/kotlin/kotlin.contribution"),
  lua: () => import("monaco-editor/esm/vs/basic-languages/lua/lua.contribution"),
  markdown: () => import("monaco-editor/esm/vs/basic-languages/markdown/markdown.contribution"),
  mysql: () => import("monaco-editor/esm/vs/basic-languages/mysql/mysql.contribution"),
  php: () => import("monaco-editor/esm/vs/basic-languages/php/php.contribution"),
  powershell: () =>
    import("monaco-editor/esm/vs/basic-languages/powershell/powershell.contribution"),
  python: () => import("monaco-editor/esm/vs/basic-languages/python/python.contribution"),
  r: () => import("monaco-editor/esm/vs/basic-languages/r/r.contribution"),
  ruby: () => import("monaco-editor/esm/vs/basic-languages/ruby/ruby.contribution"),
  rust: () => import("monaco-editor/esm/vs/basic-languages/rust/rust.contribution"),
  shell: () => import("monaco-editor/esm/vs/basic-languages/shell/shell.contribution"),
  sql: () => import("monaco-editor/esm/vs/basic-languages/sql/sql.contribution"),
  swift: () => import("monaco-editor/esm/vs/basic-languages/swift/swift.contribution"),
  typescript: () =>
    import("monaco-editor/esm/vs/basic-languages/typescript/typescript.contribution"),
  xml: () => import("monaco-editor/esm/vs/basic-languages/xml/xml.contribution"),
  yaml: () => import("monaco-editor/esm/vs/basic-languages/yaml/yaml.contribution"),
};
const loadedLanguages = new Set<string>();

export async function ensureLanguage(language: string): Promise<void> {
  if (loadedLanguages.has(language)) return;
  const loader = languageContributions[language];
  if (!loader) {
    // 未登记语言会退化为 plaintext 无高亮——显式告警而非静默
    if (language && language !== "plaintext") {
      console.warn(`[monaco] no contribution registered for language "${language}"`);
    }
    return;
  }
  await loader();
  loadedLanguages.add(language);
}
