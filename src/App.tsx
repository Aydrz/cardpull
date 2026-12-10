import { useCallback, useEffect, useRef, useState } from "react";
import { HeaderBar } from "./components/HeaderBar";
import { HistoryDialog } from "./components/HistoryDialog";
import { SettingsDialog } from "./components/SettingsDialog";
import { SourcePanel } from "./components/SourcePanel";
import { TargetPanel } from "./components/TargetPanel";
import * as api from "./lib/tauri";
import type {
  AppConfig,
  CopyPlan,
  CopyProgress,
  CopyResult,
  DriveInfo,
  HistoryEntry,
  ScanSummary,
} from "./types";

const INITIAL_CONFIG: AppConfig = {
  favorite_events: [],
  recent_destinations: [],
  separate_raw: true,
  verify_hash: true,
  auto_popup: true,
  autostart: false,
  theme: "light",
};

function applyDocumentTheme(theme: "light" | "dark") {
  document.documentElement.dataset.theme = theme;
  const meta = document.querySelector('meta[name="color-scheme"]');
  if (meta) {
    meta.setAttribute("content", theme);
  }
  try {
    localStorage.setItem("autocopy-theme", theme);
  } catch {
    // Storage may be blocked in sandboxed preview environments.
  }
}

export function App() {
  const [config, setConfig] = useState<AppConfig>(INITIAL_CONFIG);
  const [history, setHistory] = useState<HistoryEntry[]>([]);
  const [watcherPaused, setWatcherPaused] = useState(false);

  const [drives, setDrives] = useState<DriveInfo[]>([]);
  const [activeSourcePath, setActiveSourcePath] = useState("");
  const [activeSourceLabel, setActiveSourceLabel] = useState("");
  const [activeDriveLetter, setActiveDriveLetter] = useState<string | null>(null);

  const [scanning, setScanning] = useState(false);
  const [scanError, setScanError] = useState<string | null>(null);
  const [scan, setScan] = useState<ScanSummary | null>(null);

  const [includePhoto, setIncludePhoto] = useState(true);
  const [includeRaw, setIncludeRaw] = useState(true);
  const [includeVideo, setIncludeVideo] = useState(true);
  const [selectedDates, setSelectedDates] = useState<string[]>([]);

  const [eventName, setEventName] = useState("");
  const [destinationRoot, setDestinationRoot] = useState("");
  const [plan, setPlan] = useState<CopyPlan | null>(null);
  const [planError, setPlanError] = useState<string | null>(null);
  const [planVersion, setPlanVersion] = useState(0);

  const [copying, setCopying] = useState(false);
  const [cancelling, setCancelling] = useState(false);
  const [progress, setProgress] = useState<CopyProgress | null>(null);
  const [result, setResult] = useState<CopyResult | null>(null);
  const [ejecting, setEjecting] = useState(false);
  const [ejectStatus, setEjectStatus] = useState<string | null>(null);
  const [folderActionError, setFolderActionError] = useState<string | null>(null);

  const [historyOpen, setHistoryOpen] = useState(false);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [settingsStatus, setSettingsStatus] = useState<string | null>(null);

  // Mirror volatile flags so backend event callbacks never read stale closures.
  const copyingRef = useRef(false);
  const watcherPausedRef = useRef(false);
  const activeDriveLetterRef = useRef<string | null>(null);
  const configRef = useRef<AppConfig>(INITIAL_CONFIG);
  const scanSeqRef = useRef(0);

  useEffect(() => {
    copyingRef.current = copying;
  }, [copying]);

  useEffect(() => {
    watcherPausedRef.current = watcherPaused;
  }, [watcherPaused]);

  useEffect(() => {
    activeDriveLetterRef.current = activeDriveLetter;
  }, [activeDriveLetter]);

  useEffect(() => {
    configRef.current = config;
  }, [config]);

  const runScan = useCallback(
    async (sourcePath: string, label: string, driveLetter: string | null) => {
      const seq = ++scanSeqRef.current;
      setActiveSourcePath(sourcePath);
      setActiveSourceLabel(label);
      setActiveDriveLetter(driveLetter);
      setScanning(true);
      setScanError(null);
      setResult(null);
      setEjectStatus(null);
      setFolderActionError(null);
      try {
        const summary = await api.scanSource(sourcePath);
        if (scanSeqRef.current !== seq) return;
        setScan(summary);
        setIncludePhoto(summary.photo_count > 0);
        setIncludeRaw(summary.raw_count > 0);
        setIncludeVideo(summary.video_count > 0);
        if (summary.date_groups.length > 0) {
          setSelectedDates([summary.date_groups[0].date]);
        } else {
          setSelectedDates([]);
        }
      } catch (err) {
        if (scanSeqRef.current !== seq) return;
        setScan(null);
        setSelectedDates([]);
        setScanError(err instanceof Error ? err.message : String(err));
      } finally {
        if (scanSeqRef.current === seq) {
          setScanning(false);
        }
      }
    },
    []
  );

  const refreshDrives = useCallback(async () => {
    try {
      const detected = await api.listRemovableDrives();
      setDrives(detected);

      const isManual =
        activeSourcePath !== "" && activeDriveLetter === null;
      if (isManual) {
        await runScan(activeSourcePath, activeSourceLabel, null);
        return;
      }

      const currentStillPresent = activeDriveLetter
        ? detected.find(
            (d) => d.letter.toUpperCase() === activeDriveLetter.toUpperCase()
          )
        : undefined;

      if (currentStillPresent) {
        await runScan(
          currentStillPresent.root_path,
          currentStillPresent.label,
          currentStillPresent.letter
        );
      } else if (detected.length > 0) {
        const first = detected[0];
        await runScan(first.root_path, first.label, first.letter);
      } else {
        setActiveSourcePath("");
        setActiveSourceLabel("");
        setActiveDriveLetter(null);
        setScan(null);
        setPlan(null);
      }
    } catch {
      // Retain current drive list if Windows enumeration transiently fails.
    }
  }, [activeDriveLetter, activeSourceLabel, activeSourcePath, runScan]);

  useEffect(() => {
    let active = true;
    async function init() {
      try {
        const [cfg, hist, paused, detected] = await Promise.all([
          api.getConfig(),
          api.getHistory(),
          api.getWatcherPaused(),
          api.listRemovableDrives(),
        ]);
        if (!active) return;
        configRef.current = cfg;
        setConfig(cfg);
        applyDocumentTheme(cfg.theme);
        setHistory(hist);
        setWatcherPaused(paused);
        setDrives(detected);
        if (cfg.recent_destinations.length > 0) {
          setDestinationRoot(cfg.recent_destinations[0]);
        }
        if (detected.length > 0) {
          const first = detected[0];
          await runScan(first.root_path, first.label, first.letter);
        }
      } catch (err) {
        if (!active) return;
        setScanError(err instanceof Error ? err.message : String(err));
      }
    }
    init();
    return () => {
      active = false;
    };
  }, [runScan]);

  useEffect(() => {
    let disposed = false;
    let cleanup: (() => void) | undefined;

    api
      .subscribeBackendEvents({
        onDriveArrived: (drive) => {
          setDrives((prev) => {
            const filtered = prev.filter((d) => d.letter !== drive.letter);
            return [drive, ...filtered];
          });
          if (!copyingRef.current && !watcherPausedRef.current) {
            void runScan(drive.root_path, drive.label, drive.letter);
          }
        },
        onDriveRemoved: (letters) => {
          const removedSet = new Set(letters.map((l) => l.toUpperCase()));
          setDrives((prev) =>
            prev.filter((d) => !removedSet.has(d.letter.toUpperCase()))
          );
          const currLetter = activeDriveLetterRef.current;
          if (currLetter && removedSet.has(currLetter.toUpperCase())) {
            scanSeqRef.current += 1;
            setActiveDriveLetter(null);
            setActiveSourcePath("");
            setActiveSourceLabel("");
            setScan(null);
            setPlan(null);
          }
        },
        onCopyProgress: (p) => {
          setProgress(p);
        },
        onCopyFinished: (res) => {
          setCopying(false);
          setCancelling(false);
          setResult(res);
          setPlanVersion((v) => v + 1);
          void api.getHistory().then(setHistory);
          void api.getConfig().then((cfg) => {
            configRef.current = cfg;
            setConfig(cfg);
          });
        },
        onWatcherStateChanged: (paused) => {
          setWatcherPaused(paused);
        },
      })
      .then((unsub) => {
        if (disposed) {
          unsub();
        } else {
          cleanup = unsub;
        }
      });

    return () => {
      disposed = true;
      if (cleanup) cleanup();
    };
  }, [runScan]);

  useEffect(() => {
    if (
      !scan ||
      !activeSourcePath ||
      !destinationRoot.trim() ||
      !eventName.trim()
    ) {
      setPlan(null);
      setPlanError(null);
      return;
    }

    let cancelled = false;
    const timer = window.setTimeout(() => {
      api
        .buildCopyPlan({
          source_path: activeSourcePath,
          destination_root: destinationRoot,
          event_name: eventName,
          selected_dates: selectedDates,
          include_photo: includePhoto,
          include_raw: includeRaw,
          include_video: includeVideo,
          separate_raw: config.separate_raw,
        })
        .then((p) => {
          if (!cancelled) {
            setPlan(p);
            setPlanError(null);
          }
        })
        .catch((err) => {
          if (!cancelled) {
            setPlan(null);
            setPlanError(err instanceof Error ? err.message : String(err));
          }
        });
    }, 120);

    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [
    scan,
    activeSourcePath,
    destinationRoot,
    eventName,
    selectedDates,
    includePhoto,
    includeRaw,
    includeVideo,
    config.separate_raw,
    planVersion,
  ]);

  const updateConfig = async (partial: Partial<AppConfig>) => {
    const next: AppConfig = { ...configRef.current, ...partial };
    configRef.current = next;
    setConfig(next);
    if (partial.theme) {
      applyDocumentTheme(partial.theme);
    }
    try {
      const saved = await api.saveConfig(next);
      configRef.current = saved;
      setConfig(saved);
    } catch {
      // Keep in-memory state if config file write transiently fails.
    }
  };

  const handleToggleTheme = () => {
    const nextTheme = configRef.current.theme === "dark" ? "light" : "dark";
    void updateConfig({ theme: nextTheme });
  };

  const handleToggleWatcher = async () => {
    try {
      const next = await api.setWatcherPaused(!watcherPaused);
      setWatcherPaused(next);
    } catch {
      // Keep prior watcher state on IPC failure.
    }
  };

  const handlePickManualSource = async () => {
    const folder = await api.pickSourceFolder();
    if (!folder) return;
    const parts = folder.split(/[\\/]/).filter(Boolean);
    const label = parts[parts.length - 1] || folder;
    await runScan(folder, label, null);
  };

  const handlePickDestination = async () => {
    const folder = await api.pickDestinationFolder();
    if (!folder) return;
    setDestinationRoot(folder);
    const recents = [
      folder,
      ...configRef.current.recent_destinations.filter(
        (d) => d.toLowerCase() !== folder.toLowerCase()
      ),
    ].slice(0, 5);
    await updateConfig({ recent_destinations: recents });
  };

  const handleAddFavoriteEvent = async () => {
    const cleaned = eventName
      .replace(/[<>:"/\\|?*]/g, " ")
      .replace(/\s+/g, " ")
      .trim()
      .replace(/^\.+|\.+$/g, "");
    if (!cleaned) return;
    const exists = configRef.current.favorite_events.some(
      (r) => r.toLowerCase() === cleaned.toLowerCase()
    );
    if (exists) return;
    await updateConfig({
      favorite_events: [...configRef.current.favorite_events, cleaned],
    });
  };

  const handleRemoveFavoriteEvent = async (name: string) => {
    await updateConfig({
      favorite_events: configRef.current.favorite_events.filter(
        (r) => r !== name
      ),
    });
  };

  const handleToggleDate = (date: string) => {
    setSelectedDates((prev) =>
      prev.includes(date) ? prev.filter((d) => d !== date) : [...prev, date]
    );
  };

  const handleSelectLatestDate = () => {
    if (scan && scan.date_groups.length > 0) {
      setSelectedDates([scan.date_groups[0].date]);
    }
  };

  const handleSelectAllDates = () => {
    if (scan) {
      setSelectedDates(scan.date_groups.map((g) => g.date));
    }
  };

  const handleStartCopy = async () => {
    if (!plan || copying) return;
    setResult(null);
    setEjectStatus(null);
    setFolderActionError(null);
    setCancelling(false);
    setCopying(true);
    setProgress({
      current_file: "Menyiapkan berkas...",
      processed_files: 0,
      total_files: plan.items.length,
      copied_bytes: 0,
      total_bytes: plan.bytes_to_copy,
      speed_mb_per_sec: 0,
      eta_seconds: null,
    });
    try {
      await api.startCopy(
        {
          source_path: activeSourcePath,
          destination_root: destinationRoot,
          event_name: eventName,
          selected_dates: selectedDates,
          include_photo: includePhoto,
          include_raw: includeRaw,
          include_video: includeVideo,
          separate_raw: configRef.current.separate_raw,
        },
        activeSourceLabel || activeSourcePath
      );
    } catch (err) {
      setCopying(false);
      setPlanError(err instanceof Error ? err.message : String(err));
    }
  };

  const handleCancelCopy = async () => {
    if (cancelling) return;
    setCancelling(true);
    await api.cancelCopy();
  };

  const handleOpenFolder = async (path: string) => {
    setFolderActionError(null);
    try {
      await api.openFolder(path);
    } catch (err) {
      setFolderActionError(err instanceof Error ? err.message : String(err));
    }
  };

  const handleEjectDrive = async () => {
    if (!activeDriveLetter || ejecting) return;
    const targetLetter = activeDriveLetter;
    setEjecting(true);
    setEjectStatus("Melepas kartu secara aman...");
    try {
      await api.ejectDrive(targetLetter);
      setDrives((prev) =>
        prev.filter((d) => d.letter.toUpperCase() !== targetLetter.toUpperCase())
      );
      setActiveDriveLetter(null);
      setActiveSourcePath("");
      setActiveSourceLabel("");
      setScan(null);
      setPlan(null);
      setEjectStatus(
        `Drive ${targetLetter}: aman dilepas. Kartu memori boleh dicabut.`
      );
    } catch (err) {
      setEjectStatus(err instanceof Error ? err.message : String(err));
    } finally {
      setEjecting(false);
    }
  };

  const handleToggleAutostart = async (enabled: boolean) => {
    setSettingsStatus(null);
    try {
      const saved = await api.setAutostart(enabled);
      configRef.current = { ...configRef.current, autostart: saved };
      setConfig(configRef.current);
      setSettingsStatus(
        saved
          ? "Auto Copy akan jalan saat Windows menyala."
          : "Startup otomatis dinonaktifkan."
      );
    } catch (err) {
      setSettingsStatus(err instanceof Error ? err.message : String(err));
    }
  };

  const handleClearHistory = async () => {
    await api.clearHistory();
    setHistory([]);
  };

  return (
    <div className="app-shell">
      <HeaderBar
        copying={copying}
        watcherPaused={watcherPaused}
        theme={config.theme}
        historyCount={history.length}
        onToggleWatcher={handleToggleWatcher}
        onToggleTheme={handleToggleTheme}
        onOpenHistory={() => setHistoryOpen(true)}
        onOpenSettings={() => {
          setSettingsStatus(null);
          setSettingsOpen(true);
        }}
      />

      {!api.isTauriEnv() && (
        <div
          role="status"
          className="px-4 py-1.5 text-xs border-b"
          style={{
            backgroundColor: "var(--warn-bg)",
            borderColor: "var(--warn-border)",
            color: "var(--warn)",
          }}
        >
          Mode pratinjau browser aktif. Jalankan AutoCopy.exe untuk deteksi SD Card dan salin berkas nyata.
        </div>
      )}

      <main className="workbench-grid">
        <SourcePanel
          drives={drives}
          activeSourcePath={activeSourcePath}
          activeSourceLabel={activeSourceLabel}
          scanning={scanning}
          scanError={scanError}
          scan={scan}
          includePhoto={includePhoto}
          includeRaw={includeRaw}
          includeVideo={includeVideo}
          selectedDates={selectedDates}
          copying={copying}
          onSelectDrive={(drv) =>
            void runScan(drv.root_path, drv.label, drv.letter)
          }
          onRefreshDrives={() => void refreshDrives()}
          onPickManualSource={() => void handlePickManualSource()}
          onTogglePhoto={setIncludePhoto}
          onToggleRaw={setIncludeRaw}
          onToggleVideo={setIncludeVideo}
          onToggleDate={handleToggleDate}
          onSelectLatestDate={handleSelectLatestDate}
          onSelectAllDates={handleSelectAllDates}
        />

        <TargetPanel
          eventName={eventName}
          favoriteEvents={config.favorite_events}
          destinationRoot={destinationRoot}
          recentDestinations={config.recent_destinations}
          separateRaw={config.separate_raw}
          verifyHash={config.verify_hash}
          plan={plan}
          planError={planError}
          copying={copying}
          cancelling={cancelling}
          progress={progress}
          result={result}
          activeDriveLetter={activeDriveLetter}
          ejecting={ejecting}
          ejectStatus={ejectStatus}
          folderActionError={folderActionError}
          onEventChange={setEventName}
          onAddFavoriteEvent={() => void handleAddFavoriteEvent()}
          onRemoveFavoriteEvent={(n) => void handleRemoveFavoriteEvent(n)}
          onPickDestination={() => void handlePickDestination()}
          onSelectRecentDestination={setDestinationRoot}
          onToggleSeparateRaw={(v) => void updateConfig({ separate_raw: v })}
          onStartCopy={() => void handleStartCopy()}
          onCancelCopy={() => void handleCancelCopy()}
          onOpenResultFolder={(p) => void handleOpenFolder(p)}
          onEjectDrive={() => void handleEjectDrive()}
          onResetResult={() => {
            setResult(null);
            setEjectStatus(null);
            setFolderActionError(null);
            setPlanVersion((v) => v + 1);
          }}
        />
      </main>

      <HistoryDialog
        open={historyOpen}
        entries={history}
        folderError={folderActionError}
        onClose={() => setHistoryOpen(false)}
        onOpenFolder={(p) => void handleOpenFolder(p)}
        onClearHistory={() => void handleClearHistory()}
      />

      <SettingsDialog
        open={settingsOpen}
        config={config}
        statusMessage={settingsStatus}
        onClose={() => setSettingsOpen(false)}
        onUpdateConfig={(p) => void updateConfig(p)}
        onToggleAutostart={(e) => void handleToggleAutostart(e)}
      />
    </div>
  );
}

export default App;
