import { describe, expect, it } from "vitest";

import { PACKAGE_DOC, packageTemplateJson } from "@/tools/scripts/scriptPackageDoc";

/** 与后端 ScriptPackage / ScriptParamDef 的字段一一对应；那边加了字段，这里和文档都要跟着改 */
const PACKAGE_FIELDS = [
  "format",
  "version",
  "name",
  "description",
  "language",
  "timeoutMs",
  "paramsSchema",
  "env",
  "body",
];
const PARAM_FIELDS = [
  "key",
  "label",
  "type",
  "passAs",
  "required",
  "default",
  "options",
  "description",
  "min",
  "max",
  "step",
  "pathMode",
];
const BUILT_IN_LANGUAGE_IDS = [
  "python",
  "powershell",
  "batch",
  "bash",
  "javascript",
  "lua",
  "ruby",
  "php",
  "perl",
  "r",
];

describe("scriptPackageDoc", () => {
  it("文档里的模板是一份能直接导入的最小脚本包", () => {
    const template = JSON.parse(packageTemplateJson());
    expect(template.format).toBe("only-mini-tool/script");
    expect(template.version).toBe(1);
    expect(template.language).toEqual({ id: "python" });
    expect(template.timeoutMs).toBeUndefined();
    expect(template.paramsSchema).toHaveLength(1);
    expect(template.paramsSchema[0]).toMatchObject({
      key: "name",
      type: "string",
      passAs: "arg",
      required: true,
    });
    expect(template.body).toContain('add_argument("--name"');
  });

  it("文档提到每个字段、内置语言 id 与固定值", () => {
    for (const field of [...PACKAGE_FIELDS, ...PARAM_FIELDS]) {
      expect(PACKAGE_DOC).toContain(`\`${field}\``);
    }
    for (const id of BUILT_IN_LANGUAGE_IDS) {
      expect(PACKAGE_DOC).toContain(`\`${id}\``);
    }
    expect(PACKAGE_DOC).toContain('"only-mini-tool/script"');
    expect(PACKAGE_DOC).toContain("`PARAM_`");
  });
});
