import { describe, expect, it } from "vitest";

import type { LanguageDef } from "@/api/types";

import {
  BUILT_IN_LABEL_KEYS,
  EDITOR_LANGUAGES,
  editorLanguageOf,
  exampleFor,
  exampleName,
  languageLabel,
  templateBody,
  templatesFor,
} from "./languages";

const t = (key: string) => `t(${key})`;

function def(overrides: Partial<LanguageDef>): LanguageDef {
  return {
    id: "x",
    label: "X",
    builtIn: false,
    extension: "txt",
    lineEndings: "preserve",
    bom: false,
    prelude: "",
    launch: "argv",
    defaultProgram: "",
    defaultArgs: "",
    env: {},
    paramsModule: "none",
    formatter: "none",
    probe: "",
    editorLanguage: "",
    ...overrides,
  };
}

describe("languages templates", () => {
  it("模板清单：Python、PowerShell、JavaScript、Ruby、PHP、Perl 五种，Lua、Bash、批处理、R 没有 stdin；示例排在空白前，空白始终最后", () => {
    for (const id of ["python", "powershell", "javascript", "ruby", "php", "perl"]) {
      expect(templatesFor(id)).toEqual([
        "args",
        "env",
        "stdin",
        "paramsModule",
        "example",
        "blank",
      ]);
    }
    for (const id of ["lua", "bash", "batch", "r"]) {
      expect(templatesFor(id)).toEqual(["args", "env", "paramsModule", "example", "blank"]);
    }
  });

  it("内置语言的模板正文非空且以换行结尾", () => {
    expect(Object.keys(BUILT_IN_LABEL_KEYS)).toHaveLength(10);
    for (const id of Object.keys(BUILT_IN_LABEL_KEYS)) {
      for (const template of templatesFor(id)) {
        const body = templateBody(id, template);
        expect(body.length).toBeGreaterThan(0);
        expect(body.endsWith("\n")).toBe(true);
      }
    }
  });

  it("自定义语言没有约定可依，只有空白", () => {
    expect(templatesFor("mylang")).toEqual(["blank"]);
    expect(templateBody("mylang", "blank")).toBe("");
  });

  it("参数模块模板都引入同目录的 onlytool_params", () => {
    expect(templateBody("python", "paramsModule")).toContain("from onlytool_params import params");
    expect(templateBody("powershell", "paramsModule")).toContain("onlytool_params.ps1");
    expect(templateBody("javascript", "paramsModule")).toContain('require("./onlytool_params")');
    expect(templateBody("lua", "paramsModule")).toContain('require("onlytool_params")');
    expect(templateBody("bash", "paramsModule")).toContain("onlytool_params.sh");
    expect(templateBody("batch", "paramsModule")).toContain("onlytool_params.cmd");
    expect(templateBody("ruby", "paramsModule")).toContain('require_relative "onlytool_params"');
    expect(templateBody("php", "paramsModule")).toContain("onlytool_params.php");
    expect(templateBody("perl", "paramsModule")).toContain("do $ENV{ONLYTOOL_PARAMS}");
    expect(templateBody("r", "paramsModule")).toContain('source(Sys.getenv("ONLYTOOL_PARAMS"))');
  });
});

describe("examples", () => {
  it("内置语言各带一个示例：正文非空，参数都经参数模块取，标签走文案键", () => {
    for (const id of Object.keys(BUILT_IN_LABEL_KEYS)) {
      const example = exampleFor(id, t);
      expect(example, id).toBeDefined();
      expect(example!.body.length).toBeGreaterThan(0);
      expect(example!.body.endsWith("\n")).toBe(true);
      expect(example!.paramsSchema.length).toBeGreaterThan(0);
      for (const def of example!.paramsSchema) {
        expect(def.label).toMatch(/^t\(scripts\.example\.[a-zA-Z]+\.[a-zA-Z]+\)$/);
        // 参数模块通道下 key 必须是合法标识符
        expect(def.key).toMatch(/^[a-z][a-zA-Z0-9]*$/);
      }
      expect(exampleName(id, t)).toBe(`t(scripts.example.${example!.id}.name)`);
    }
  });

  it("示例正文与「参数模块」模板引用同一个参数模块", () => {
    expect(exampleFor("python", t)!.body).toContain("from onlytool_params import params");
    expect(exampleFor("powershell", t)!.body).toContain("onlytool_params.ps1");
    expect(exampleFor("javascript", t)!.body).toContain('require("./onlytool_params")');
    expect(exampleFor("lua", t)!.body).toContain('require("onlytool_params")');
    expect(exampleFor("bash", t)!.body).toContain("onlytool_params.sh");
    expect(exampleFor("batch", t)!.body).toContain("onlytool_params.cmd");
    expect(exampleFor("ruby", t)!.body).toContain('require_relative "onlytool_params"');
    expect(exampleFor("php", t)!.body).toContain("onlytool_params.php");
    expect(exampleFor("perl", t)!.body).toContain("do $ENV{ONLYTOOL_PARAMS}");
    expect(exampleFor("r", t)!.body).toContain('source(Sys.getenv("ONLYTOOL_PARAMS"))');
  });

  it("自定义语言没有示例", () => {
    expect(exampleFor("mylang", t)).toBeUndefined();
    expect(exampleName("mylang", t)).toBeUndefined();
  });
});

describe("languageLabel", () => {
  it("内置语言按 id 取文案，自定义语言用它自己填的显示名", () => {
    const python = def({ id: "python", label: "Python", builtIn: true });
    expect(languageLabel(python, t)).toBe("t(scripts.langPython)");
    expect(languageLabel(def({ id: "python", label: "内置被删后重建" }), t)).toBe("内置被删后重建");
    expect(languageLabel(def({ id: "ruby", label: "Ruby" }), t)).toBe("Ruby");
  });
});

describe("editorLanguageOf", () => {
  it("没填或没有语言定义就是纯文本", () => {
    expect(editorLanguageOf(undefined)).toBe("plaintext");
    expect(editorLanguageOf(def({}))).toBe("plaintext");
    expect(editorLanguageOf(def({ editorLanguage: "lua" }))).toBe("lua");
  });

  it("可选值清单里包含内置语言用的高亮 id（Perl 没有语法包，用纯文本）", () => {
    for (const id of [
      "python",
      "powershell",
      "bat",
      "shell",
      "javascript",
      "lua",
      "ruby",
      "php",
      "r",
    ]) {
      expect(EDITOR_LANGUAGES).toContain(id);
    }
  });
});
