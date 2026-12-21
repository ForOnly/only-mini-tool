import { describe, expect, it } from "vitest";

import type { ScriptParamDef } from "@/api/types";
import {
  formIssues,
  missingRequiredKeys,
  secretKeys,
  withSchemaDefaults,
} from "@/tools/scripts/paramValues";

function def(key: string, extra: Partial<ScriptParamDef>): ScriptParamDef {
  return {
    key,
    label: key,
    type: "string",
    required: false,
    options: [],
    passAs: "env",
    ...extra,
  };
}

const schema = [
  def("dir", { required: true, type: "path" }),
  def("count", { type: "number", default: "10" }),
  def("debug", { type: "boolean" }),
  def("note", {}),
];

describe("withSchemaDefaults", () => {
  it("fills missing values from defaults and treats booleans as false", () => {
    expect(withSchemaDefaults({}, schema)).toEqual({
      dir: "",
      count: "10",
      debug: "false",
      note: "",
    });
  });

  it("treats an empty value as unset and fills in the default", () => {
    expect(withSchemaDefaults({ count: "", note: "hi" }, schema)).toMatchObject({
      count: "10",
      note: "hi",
    });
  });
});

describe("missingRequiredKeys", () => {
  it("reports required params without a value or a default", () => {
    expect([...missingRequiredKeys(schema, withSchemaDefaults({}, schema))]).toEqual(["dir"]);
  });

  it("does not count a default value or whitespace padding as filled", () => {
    expect(missingRequiredKeys(schema, { dir: "D:\\ws" }).size).toBe(0);
    expect(missingRequiredKeys(schema, { dir: "   " }).has("dir")).toBe(true);
    expect(missingRequiredKeys([def("env", { required: true, default: "test" })], {}).size).toBe(0);
  });
});

describe("secretKeys", () => {
  it("lists only secret params", () => {
    const keys = secretKeys([
      def("token", { type: "secret" }),
      def("note", { type: "text" }),
      def("name", {}),
    ]);
    expect([...keys]).toEqual(["token"]);
  });
});

describe("formIssues", () => {
  const t = (key: string, params: Record<string, unknown>) =>
    Object.keys(params).length ? `${key}:${JSON.stringify(params)}` : key;
  const ranged = [
    def("count", { type: "number", min: 1, max: 10 }),
    def("ratio", { type: "number", min: 0 }),
    def("name", { required: true }),
    def("note", { type: "text" }),
  ];

  it("flags numbers outside the range and blank required values", () => {
    const issues = formIssues(
      ranged,
      { count: "11", ratio: "-0.5", name: "", note: "多行\n文本" },
      t,
    );
    expect(issues.get("count")).toBe('scripts.paramRangeBoth:{"min":1,"max":10}');
    expect(issues.get("ratio")).toBe('scripts.paramRangeMin:{"min":0}');
    expect(issues.get("name")).toBe("scripts.paramRequiredMissing");
    expect(issues.has("note")).toBe(false);
  });

  it("passes values inside the range and leaves empty optional numbers alone", () => {
    expect(formIssues(ranged, { name: "x" }, t).size).toBe(0);
    expect(formIssues(ranged, { name: "x", count: "10", ratio: "0" }, t).size).toBe(0);
  });
});
