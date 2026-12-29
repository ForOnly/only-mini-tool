/** 脚本包的格式说明：src/assets/script-package-format.md 在构建时内嵌进来。「导入脚本」对话框展示其中的模板，
 *  「保存模板说明」把整篇原样写成文件，交给 AI 照着写脚本包。字段与规则以文档里指向的 Rust 定义为准，
 *  scriptPackageDoc.test.ts 检查文档提到的字段和模板是否还对得上。 */
import doc from "@/assets/script-package-format.md?raw";

export const PACKAGE_DOC = doc;

/** 文档里第一段 ```json 代码块：能直接导入的最小脚本包 */
export function packageTemplateJson(): string {
  const match = /```json\r?\n([\s\S]*?)```/.exec(doc);
  if (!match) throw new Error("script package doc has no json template");
  return match[1].trimEnd();
}
