import {
  IconHistory,
  IconMoon,
  IconPause,
  IconPlay,
  IconSliders,
  IconSun,
} from "./Icons";

interface HeaderBarProps {
  copying: boolean;
  watcherPaused: boolean;
  theme: "light" | "dark";
  historyCount: number;
  onToggleWatcher: () => void;
  onToggleTheme: () => void;
  onOpenHistory: () => void;
  onOpenSettings: () => void;
}

export function HeaderBar({
  copying,
  watcherPaused,
  theme,
  historyCount,
  onToggleWatcher,
  onToggleTheme,
  onOpenHistory,
  onOpenSettings,
}: HeaderBarProps) {
  const statusLabel = copying
    ? "Menyalin"
    : watcherPaused
      ? "Dijeda"
      : "Siaga";
  const statusDotColor = copying
    ? "var(--accent)"
    : watcherPaused
      ? "var(--warn)"
      : "var(--success)";

  return (
    <header
      className="header-bar flex flex-wrap items-center justify-between gap-3 px-5 py-3 border-b"
      style={{
        backgroundColor: "var(--surface)",
        borderColor: "var(--border-subtle)",
      }}
    >
      <div className="flex items-center gap-3">
        <img
          src="/autocopy-logo.svg"
          alt="Logo Auto Copy"
          width={32}
          height={32}
          className="w-8 h-8 rounded-md shrink-0"
        />
        <div className="flex flex-col">
          <h1 className="text-[16px] font-semibold leading-tight m-0">
            Auto Copy
          </h1>
          <p
            className="text-xs leading-tight m-0 mt-0.5"
            style={{ color: "var(--text-muted)" }}
          >
            Salin foto dan video SD Card
          </p>
        </div>
      </div>

      <nav aria-label="Kontrol utama" className="header-nav flex flex-wrap items-center gap-2">
        <button
          type="button"
          onClick={onToggleWatcher}
          disabled={copying}
          className="ac-btn ac-btn-sm"
          title={
            watcherPaused
              ? "Aktifkan deteksi SD Card"
              : "Jeda deteksi SD Card"
          }
        >
          <span
            aria-hidden="true"
            className="w-2 h-2 rounded-full shrink-0"
            style={{ backgroundColor: statusDotColor }}
          />
          <span>{statusLabel}</span>
          {!copying &&
            (watcherPaused ? (
              <IconPlay className="w-4 h-4 shrink-0" />
            ) : (
              <IconPause className="w-4 h-4 shrink-0" />
            ))}
        </button>

        <button
          type="button"
          onClick={onOpenHistory}
          className="ac-btn ac-btn-sm"
        >
          <IconHistory className="w-4 h-4 shrink-0" />
          <span>Riwayat</span>
          {historyCount > 0 && (
            <span
              className="tabular-nums text-xs"
              style={{ color: "var(--text-muted)" }}
            >
              {historyCount}
            </span>
          )}
        </button>

        <button
          type="button"
          onClick={onOpenSettings}
          className="ac-btn ac-btn-sm"
        >
          <IconSliders className="w-4 h-4 shrink-0" />
          <span>Pengaturan</span>
        </button>

        <button
          type="button"
          onClick={onToggleTheme}
          aria-label={theme === "dark" ? "Mode Terang" : "Mode Gelap"}
          title={theme === "dark" ? "Ganti ke Mode Terang" : "Ganti ke Mode Gelap"}
          className="ac-btn ac-btn-icon"
        >
          {theme === "dark" ? (
            <IconSun className="w-4 h-4" />
          ) : (
            <IconMoon className="w-4 h-4" />
          )}
        </button>
      </nav>
    </header>
  );
}
