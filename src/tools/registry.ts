import { markRaw } from "vue";

import type { ToolDefinition } from "@/platform/toolTypes";
import { useInspectorPrefsStore } from "@/tools/ocr/inspectorPrefsStore";
import { useOcrSettingsStore } from "@/tools/ocr/ocrSettingsStore";
import { ocrActivity, ocrCommands, ocrSession } from "@/tools/ocr/session";
import { useOcrStore } from "@/tools/ocr/ocrStore";
import OcrToolIcon from "@/tools/ocr/OcrToolIcon.vue";
import { scriptsActivity, scriptsCommands, scriptsSession } from "@/tools/scripts/session";
import { useScriptDocStore } from "@/tools/scripts/scriptDocStore";
import { useScriptRunStore } from "@/tools/scripts/scriptRunStore";
import { useScriptsStore } from "@/tools/scripts/scriptsStore";
import ScriptToolIcon from "@/tools/scripts/ScriptToolIcon.vue";

export type { ToolDefinition } from "@/platform/toolTypes";

/** 仅注册已上线工具；未上线不占 Launcher 位。
 *  图标供启动桌面静态使用；工具页面与配置段一律动态 import。 */
export const tools: ToolDefinition[] = [
  {
    id: "ocr",
    labelKey: "tools.ocr",
    descriptionKey: "tools.ocrDesc",
    icon: markRaw(OcrToolIcon),
    order: 10,
    routes: [{ path: "", name: "page:ocr", component: () => import("@/tools/ocr/OcrStage.vue") }],
    persistOnDeactivate: true,
    settingsSection: () => import("@/tools/ocr/OcrSettingsSection.vue"),
    stores: [useOcrStore, useOcrSettingsStore, useInspectorPrefsStore],
    session: ocrSession,
    commands: ocrCommands,
    activity: ocrActivity,
  },
  {
    id: "scripts",
    labelKey: "tools.scripts",
    descriptionKey: "tools.scriptsDesc",
    icon: markRaw(ScriptToolIcon),
    order: 20,
    routes: [
      {
        path: "",
        component: () => import("@/tools/scripts/ScriptsStage.vue"),
        children: [
          {
            path: "",
            name: "page:scripts.list",
            component: () => import("@/tools/scripts/ScriptListPage.vue"),
          },
          {
            path: ":scriptId(\\d+)",
            name: "page:scripts.editor",
            component: () => import("@/tools/scripts/ScriptEditorPage.vue"),
          },
        ],
      },
    ],
    persistOnDeactivate: true,
    settingsSection: () => import("@/tools/scripts/ScriptSettingsSection.vue"),
    stores: [useScriptsStore, useScriptRunStore, useScriptDocStore],
    session: scriptsSession,
    commands: scriptsCommands,
    activity: scriptsActivity,
  },
];
