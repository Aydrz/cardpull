import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type {
  AppConfig,
  CopyPlan,
  CopyProgress,
  CopyResult,
  DriveInfo,
  HistoryEntry,
  PlanRequest,
  ScanSummary,
} from "../types";

export function isTauriEnv(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

const DEFAULT_CONFIG: AppConfig = {
  favorite_events: [],
  recent_destinations: [],
  separate_raw: true,
  verify_hash: true,
  auto_popup: true,
  autostart: false,
  theme: "light",
};

let browserConfig: AppConfig = { ...DEFAULT_CONFIG };
let browserPaused = false;

export async function listRemovableDrives(): Promise<DriveInfo[]> {
  if (!isTauriEnv()) return [];
  return invoke<DriveInfo[]>("list_removable_drives");
}

export async function scanSource(sourcePath: string): Promise<ScanSummary> {
  if (!isTauriEnv()) {
    throw new Error("Pemindaian folder hanya berjalan di aplikasi desktop Auto Copy.");
  }
  return invoke<ScanSummary>("scan_source", { sourcePath });
}

export async function buildCopyPlan(request: PlanRequest): Promise<CopyPlan> {
  if (!isTauriEnv()) {
    throw new Error("Pratinjau salin hanya berjalan di aplikasi desktop Auto Copy.");
  }
  return invoke<CopyPlan>("build_copy_plan", { request });
}

export async function startCopy(
  request: PlanRequest,
  sourceLabel: string
): Promise<void> {
  if (!isTauriEnv()) {
    throw new Error("Proses salin hanya berjalan di aplikasi desktop Auto Copy.");
  }
  return invoke<void>("start_copy", { request, sourceLabel });
}

export async function cancelCopy(): Promise<void> {
  if (!isTauriEnv()) return;
  return invoke<void>("cancel_copy");
}

export async function ejectDrive(driveLetter: string): Promise<void> {
  if (!isTauriEnv()) return;
  return invoke<void>("eject_drive", { driveLetter });
}

export async function openFolder(path: string): Promise<void> {
  if (!isTauriEnv()) return;
  return invoke<void>("open_folder", { path });
}

export async function pickDestinationFolder(): Promise<string | null> {
  if (!isTauriEnv()) return null;
  return invoke<string | null>("pick_destination_folder");
}

export async function pickSourceFolder(): Promise<string | null> {
  if (!isTauriEnv()) return null;
  return invoke<string | null>("pick_source_folder");
}

export async function getConfig(): Promise<AppConfig> {
  if (!isTauriEnv()) return { ...browserConfig };
  return invoke<AppConfig>("get_config");
}

export async function saveConfig(config: AppConfig): Promise<AppConfig> {
  if (!isTauriEnv()) {
    browserConfig = { ...config };
    return { ...browserConfig };
  }
  return invoke<AppConfig>("save_config_cmd", { config });
}

export async function getHistory(): Promise<HistoryEntry[]> {
  if (!isTauriEnv()) return [];
  return invoke<HistoryEntry[]>("get_history");
}

export async function clearHistory(): Promise<void> {
  if (!isTauriEnv()) return;
  return invoke<void>("clear_history");
}

export async function getWatcherPaused(): Promise<boolean> {
  if (!isTauriEnv()) return browserPaused;
  return invoke<boolean>("get_watcher_paused");
}

export async function setWatcherPaused(paused: boolean): Promise<boolean> {
  if (!isTauriEnv()) {
    browserPaused = paused;
    return paused;
  }
  return invoke<boolean>("set_watcher_paused", { paused });
}

export async function setAutostart(enabled: boolean): Promise<boolean> {
  if (!isTauriEnv()) {
    browserConfig = { ...browserConfig, autostart: enabled };
    return enabled;
  }
  return invoke<boolean>("set_autostart", { enabled });
}

export interface BackendEventHandlers {
  onDriveArrived: (drive: DriveInfo) => void;
  onDriveRemoved: (letters: string[]) => void;
  onCopyProgress: (progress: CopyProgress) => void;
  onCopyFinished: (result: CopyResult) => void;
  onWatcherStateChanged: (paused: boolean) => void;
}

export async function subscribeBackendEvents(
  handlers: BackendEventHandlers
): Promise<() => void> {
  if (!isTauriEnv()) {
    return () => {};
  }
  const unlisteners = await Promise.all([
    listen<DriveInfo>("drive-arrived", (e) => handlers.onDriveArrived(e.payload)),
    listen<string[]>("drive-removed", (e) => handlers.onDriveRemoved(e.payload)),
    listen<CopyProgress>("copy-progress", (e) =>
      handlers.onCopyProgress(e.payload)
    ),
    listen<CopyResult>("copy-finished", (e) =>
      handlers.onCopyFinished(e.payload)
    ),
    listen<boolean>("watcher-state-changed", (e) =>
      handlers.onWatcherStateChanged(e.payload)
    ),
  ]);
  return () => {
    for (const unlisten of unlisteners) {
      unlisten();
    }
  };
}
