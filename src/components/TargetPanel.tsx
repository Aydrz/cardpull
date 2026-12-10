import {
  IconAlert,
  IconCheck,
  IconClose,
  IconEject,
  IconFolder,
} from "./Icons";
import { formatBytes, formatEta, formatSpeedMb } from "../lib/format";
import type { CopyPlan, CopyProgress, CopyResult } from "../types";

interface TargetPanelProps {
  eventName: string;
  favoriteEvents: string[];
  destinationRoot: string;
  recentDestinations: string[];
  separateRaw: boolean;
  verifyHash: boolean;
  plan: CopyPlan | null;
  planError: string | null;
  copying: boolean;
  cancelling: boolean;
  progress: CopyProgress | null;
  result: CopyResult | null;
  activeDriveLetter: string | null;
  ejecting: boolean;
  ejectStatus: string | null;
  folderActionError: string | null;
  onEventChange: (value: string) => void;
  onAddFavoriteEvent: () => void;
  onRemoveFavoriteEvent: (name: string) => void;
  onPickDestination: () => void;
  onSelectRecentDestination: (path: string) => void;
  onToggleSeparateRaw: (value: boolean) => void;
  onStartCopy: () => void;
  onCancelCopy: () => void;
  onOpenResultFolder: (path: string) => void;
  onEjectDrive: () => void;
  onResetResult: () => void;
}

export function TargetPanel({
  eventName,
  favoriteEvents,
  destinationRoot,
  recentDestinations,
  separateRaw,
  verifyHash,
  plan,
  planError,
  copying,
  cancelling,
  progress,
  result,
  activeDriveLetter,
  ejecting,
  ejectStatus,
  folderActionError,
  onEventChange,
  onAddFavoriteEvent,
  onRemoveFavoriteEvent,
  onPickDestination,
  onSelectRecentDestination,
  onToggleSeparateRaw,
  onStartCopy,
  onCancelCopy,
  onOpenResultFolder,
  onEjectDrive,
  onResetResult,
}: TargetPanelProps) {
  const canStartCopy =
    !copying &&
    plan !== null &&
    plan.items.length > 0 &&
    plan.enough_space &&
    !planError;

  const progressPct =
    progress && progress.total_bytes > 0
      ? Math.min(100, Math.round((progress.copied_bytes / progress.total_bytes) * 100))
      : progress && progress.total_files > 0
        ? Math.min(100, Math.round((progress.processed_files / progress.total_files) * 100))
        : 0;

  return (
    <section
      aria-labelledby="target-heading"
      className="target-stage flex flex-col justify-between"
    >
      <div className="px-5 pt-4 pb-2 flex flex-col gap-3 overflow-y-auto flex-1 min-h-0">
        <div className="flex flex-col gap-3">
          <h2 id="target-heading" className="text-[15px] font-semibold leading-tight m-0">
            Tujuan dan Acara
          </h2>

          <div className="flex flex-col gap-1.5">
            <label
              htmlFor="event-input"
              className="text-[13px] font-medium"
              style={{ color: "var(--text-secondary)" }}
            >
              Nama Acara
            </label>
            <div className="flex items-center gap-2">
              <input
                id="event-input"
                type="text"
                value={eventName}
                disabled={copying}
                onChange={(e) => onEventChange(e.target.value)}
                placeholder="Ketik nama acara"
                className="ac-input flex-1 min-w-0"
              />
              <button
                type="button"
                disabled={copying || eventName.trim().length === 0}
                onClick={onAddFavoriteEvent}
                className="ac-btn shrink-0"
                title="Simpan ke acara favorit"
              >
                Simpan
              </button>
            </div>

            {favoriteEvents.length > 0 && (
              <div className="flex flex-wrap gap-2 pt-0.5">
                {favoriteEvents.map((name) => {
                  const active =
                    name.toLowerCase() === eventName.trim().toLowerCase();
                  return (
                    <div
                      key={name}
                      className="event-chip"
                      data-active={active ? "true" : "false"}
                    >
                      <button
                        type="button"
                        disabled={copying}
                        aria-pressed={active}
                        onClick={() => onEventChange(name)}
                        className="event-chip-select"
                      >
                        {name}
                      </button>
                      <button
                        type="button"
                        disabled={copying}
                        onClick={() => onRemoveFavoriteEvent(name)}
                        aria-label={`Hapus ${name}`}
                        className="event-chip-remove"
                      >
                        <IconClose className="w-3 h-3" />
                      </button>
                    </div>
                  );
                })}
              </div>
            )}
          </div>

          <div className="flex flex-col gap-1.5">
            <label
              htmlFor="dest-display"
              className="text-[13px] font-medium"
              style={{ color: "var(--text-secondary)" }}
            >
              Folder Tujuan
            </label>
            <div className="flex items-center gap-2">
              <input
                id="dest-display"
                type="text"
                readOnly
                value={destinationRoot}
                title={destinationRoot || undefined}
                placeholder="Pilih folder tujuan"
                className="ac-input flex-1 min-w-0"
              />
              <button
                type="button"
                disabled={copying}
                onClick={onPickDestination}
                className="ac-btn shrink-0"
              >
                <IconFolder className="w-4 h-4 shrink-0" />
                <span>Pilih Folder</span>
              </button>
            </div>

            {recentDestinations.length > 0 && (
              <div className="flex flex-wrap gap-2 pt-0.5">
                {recentDestinations.map((dest) => {
                  const active =
                    dest.toLowerCase() === destinationRoot.toLowerCase();
                  const shortLabel =
                    dest.length > 40 ? `...${dest.slice(-37)}` : dest;
                  return (
                    <button
                      key={dest}
                      type="button"
                      disabled={copying}
                      title={dest}
                      onClick={() => onSelectRecentDestination(dest)}
                      className="ac-chip truncate max-w-full"
                      data-active={active ? "true" : "false"}
                    >
                      {shortLabel}
                    </button>
                  );
                })}
              </div>
            )}
          </div>

          <div className="flex flex-wrap items-center justify-between gap-3 text-[13px]">
            <label className="inline-flex items-center gap-2.5 font-medium">
              <input
                type="checkbox"
                checked={separateRaw}
                disabled={copying}
                onChange={(e) => onToggleSeparateRaw(e.target.checked)}
              />
              <span>Pisahkan RAW</span>
            </label>
            <span className="text-xs" style={{ color: "var(--text-muted)" }}>
              {verifyHash ? "Salin dengan cek SHA-256" : "Salin cepat tanpa hash"}
            </span>
          </div>
        </div>

        <div
          className="pt-3.5 border-t flex flex-col gap-2"
          style={{ borderColor: "var(--border-subtle)" }}
        >
          <div className="flex items-center justify-between gap-2">
            <h3
              className="text-[13px] font-medium m-0"
              style={{ color: "var(--text-secondary)" }}
            >
              Pratinjau Folder
            </h3>
            {plan && plan.available_dest_bytes !== null && (
              <span
                className="text-xs tabular-nums"
                style={{
                  color: plan.enough_space ? "var(--text-muted)" : "var(--danger)",
                }}
              >
                Sisa ruang {formatBytes(plan.available_dest_bytes)}
              </span>
            )}
          </div>

          {planError ? (
            <div
              role="alert"
              className="flex items-start gap-2.5 text-xs p-3 rounded-lg border"
              style={{
                backgroundColor: "var(--danger-bg)",
                borderColor: "var(--danger-border)",
                color: "var(--danger)",
              }}
            >
              <IconAlert className="w-4 h-4 shrink-0 mt-0.5" />
              <span>{planError}</span>
            </div>
          ) : !plan ? (
            <p className="text-[13px] m-0" style={{ color: "var(--text-muted)" }}>
              Isi nama acara dan pilih folder tujuan untuk melihat susunan hasil.
            </p>
          ) : plan.items.length === 0 ? (
            <p className="text-[13px] m-0" style={{ color: "var(--text-muted)" }}>
              Tidak ada berkas yang cocok dengan pilihan tanggal dan jenis media.
            </p>
          ) : (
            <div className="flex flex-col gap-2">
              <div
                className="flex items-center gap-2.5 text-[13px] font-medium break-all px-3 py-2 rounded-lg border"
                style={{
                  backgroundColor: "var(--surface-rail)",
                  borderColor: "var(--border-subtle)",
                }}
              >
                <IconFolder
                  className="w-4 h-4 shrink-0"
                  style={{ color: "var(--accent-text)" }}
                />
                <span>{plan.target_root}</span>
              </div>

              <div className="flex flex-col pl-4">
                {plan.subfolders.map((sub, idx) => (
                  <div
                    key={sub.name}
                    className={`flex items-center justify-between gap-2 h-7 text-[13px] ${
                      idx > 0 ? "border-t" : ""
                    }`}
                    style={{ borderColor: "var(--border-subtle)" }}
                  >
                    <span className="font-medium">{sub.name}\</span>
                    <span
                      className="text-xs tabular-nums"
                      style={{ color: "var(--text-muted)" }}
                    >
                      {sub.file_count} berkas ({formatBytes(sub.total_bytes)})
                    </span>
                  </div>
                ))}
              </div>

              <div
                className="pt-2 border-t flex flex-wrap gap-x-5 gap-y-1 text-xs tabular-nums"
                style={{
                  borderColor: "var(--border-subtle)",
                  color: "var(--text-muted)",
                }}
              >
                <span>Baru: {plan.new_count}</span>
                {plan.potential_skip_count > 0 && (
                  <span>Lewati sama: {plan.potential_skip_count}</span>
                )}
                {plan.rename_count > 0 && (
                  <span>Ganti nama (_2): {plan.rename_count}</span>
                )}
                <span>Ukuran salin: {formatBytes(plan.bytes_to_copy)}</span>
              </div>

              {!plan.enough_space && (
                <div
                  role="alert"
                  className="flex items-start gap-2.5 text-xs p-3 rounded-lg border"
                  style={{
                    backgroundColor: "var(--danger-bg)",
                    borderColor: "var(--danger-border)",
                    color: "var(--danger)",
                  }}
                >
                  <IconAlert className="w-4 h-4 shrink-0 mt-0.5" />
                  <span>
                    Ruang penyimpanan tujuan tidak cukup. Kurangi tanggal atau
                    pilih drive lain.
                  </span>
                </div>
              )}
            </div>
          )}
        </div>
      </div>

      <div
        className="px-5 py-3 border-t shrink-0"
        style={{
          backgroundColor: "var(--surface-rail)",
          borderColor: "var(--border-subtle)",
        }}
      >
        {copying && progress ? (
          <div className="flex flex-col gap-2.5">
            <div className="flex items-center justify-between gap-2 text-[13px] font-medium">
              <span className="truncate">
                Menyalin {progress.current_file || "berkas..."}
              </span>
              <span className="tabular-nums shrink-0">{progressPct}%</span>
            </div>
            <progress
              className="copy-progress"
              max={100}
              value={progressPct}
              aria-label="Kemajuan menyalin berkas"
            />
            <div className="flex flex-wrap items-center justify-between gap-2 text-xs tabular-nums">
              <span style={{ color: "var(--text-muted)" }}>
                {progress.processed_files} / {progress.total_files} berkas (
                {formatBytes(progress.copied_bytes)} /{" "}
                {formatBytes(progress.total_bytes)})
              </span>
              <div className="flex items-center gap-3">
                <span style={{ color: "var(--text-muted)" }}>
                  {formatSpeedMb(progress.speed_mb_per_sec)} | Sisa{" "}
                  {formatEta(progress.eta_seconds)}
                </span>
                <button
                  type="button"
                  disabled={cancelling}
                  onClick={onCancelCopy}
                  className="ac-btn-danger"
                >
                  {cancelling ? "Membatalkan..." : "Batalkan"}
                </button>
              </div>
            </div>
          </div>
        ) : result ? (
          <div className="flex flex-col gap-3">
            <div className="flex items-center justify-between gap-2">
              <div className="flex items-center gap-2 text-[13px] font-semibold">
                {result.failed_count > 0 || result.cancelled ? (
                  <IconAlert
                    className="w-4 h-4 shrink-0"
                    style={{ color: "var(--warn)" }}
                  />
                ) : (
                  <IconCheck
                    className="w-4 h-4 shrink-0"
                    style={{ color: "var(--success)" }}
                  />
                )}
                <span>
                  {result.cancelled
                    ? "Proses salin dibatalkan"
                    : result.failed_count > 0
                      ? "Salin selesai dengan kendala"
                      : "Selesai disalin"}
                </span>
              </div>
              <button
                type="button"
                onClick={onResetResult}
                className="ac-text-btn"
              >
                Salin Lagi
              </button>
            </div>

            <div className="flex flex-wrap gap-x-5 gap-y-1 text-xs tabular-nums" style={{ color: "var(--text-secondary)" }}>
              <span>Disalin: {result.copied_count}</span>
              <span>Dilewati: {result.skipped_count}</span>
              {result.renamed_count > 0 && (
                <span>Ganti nama: {result.renamed_count}</span>
              )}
              {result.failed_count > 0 && (
                <span style={{ color: "var(--danger)" }}>
                  Gagal: {result.failed_count}
                </span>
              )}
              <span>Total: {formatBytes(result.total_copied_bytes)}</span>
            </div>

            {result.errors.length > 0 && (
              <ul
                className="m-0 pl-4 text-xs max-h-20 overflow-y-auto"
                style={{ color: "var(--danger)" }}
              >
                {result.errors.slice(0, 5).map((err, i) => (
                  <li key={i}>{err}</li>
                ))}
              </ul>
            )}

            {ejectStatus && (
              <p className="text-xs m-0" style={{ color: "var(--text-muted)" }}>
                {ejectStatus}
              </p>
            )}

            {folderActionError && (
              <p
                role="alert"
                className="text-xs m-0"
                style={{ color: "var(--danger)" }}
              >
                {folderActionError}
              </p>
            )}

            <div className="flex flex-wrap items-center gap-2">
              <button
                type="button"
                onClick={() => onOpenResultFolder(result.target_root)}
                className="ac-btn-primary ac-btn-primary-sm"
              >
                <IconFolder className="w-4 h-4 shrink-0" />
                <span>Buka Folder</span>
              </button>

              {activeDriveLetter && (
                <button
                  type="button"
                  disabled={ejecting}
                  onClick={onEjectDrive}
                  className="ac-btn"
                >
                  <IconEject className="w-4 h-4 shrink-0" />
                  <span>{ejecting ? "Melepas..." : "Lepas Aman"}</span>
                </button>
              )}
            </div>
          </div>
        ) : (
          <button
            type="button"
            disabled={!canStartCopy}
            onClick={onStartCopy}
            className="ac-btn-primary w-full"
          >
            Salin Sekarang
          </button>
        )}
      </div>
    </section>
  );
}
