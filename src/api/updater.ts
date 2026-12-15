import { invoke } from "@tauri-apps/api/core";

export function isInstalledBuild(): Promise<boolean> {
  return invoke("is_installed_build");
}
