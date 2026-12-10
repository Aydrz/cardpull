import { IconCard, IconFolder, IconRefresh } from "./Icons";
import { formatBytes, formatDateId } from "../lib/format";
import type { DriveInfo, ScanSummary } from "../types";

interface SourcePanelProps {
  drives: DriveInfo[];
  activeSourcePath: string;
  activeSourceLabel: string;
  scanning: boolean;
  scanError: string | null;
  scan: ScanSummary | null;
  includePhoto: boolean;
  includeRaw: boolean;
  includeVideo: boolean;
  selectedDates: string[];
  copying: boolean;
  onSelectDrive: (drive: DriveInfo) => void;
  onRefreshDrives: () => void;
  onPickManualSource: () => void;
  onTogglePhoto: (val: boolean) => void;
  onToggleRaw: (val: boolean) => void;
  onToggleVideo: (val: boolean) => void;
  onToggleDate: (date: string) => void;
  onSelectLatestDate: () => void;
  onSelectAllDates: () => void;
}

export function SourcePanel({
  drives,
  activeSourcePath,
  activeSourceLabel,
  scanning,
  scanError,
  scan,
  includePhoto,
  includeRaw,
  includeVideo,
  selectedDates,
  copying,
  onSelectDrive,
  onRefreshDrives,
  onPickManualSource,
  onTogglePhoto,
  onToggleRaw,
  onToggleVideo,
  onToggleDate,
  onSelectLatestDate,
  onSelectAllDates,
}: SourcePanelProps) {
  const isManualSource =
    activeSourcePath !== "" &&
    !drives.some((d) => d.root_path.toLowerCase() === activeSourcePath.toLowerCase());

  const allDatesSelected =
    scan !== null &&
    scan.date_groups.length > 0 &&
    selectedDates.length === scan.date_groups.length;
  const latestOnlySelected =
    scan !== null &&
    scan.date_groups.length > 0 &&
    selectedDates.length === 1 &&
    selectedDates[0] === scan.date_groups[0].date;

  return (
    <section
      aria-labelledby="source-heading"
      className="source-rail flex flex-col gap-5 px-5 py-4"
    >
      <div className="flex flex-col gap-3">
        <div className="flex flex-col gap-3">
          <h2 id="source-heading" className="text-[15px] font-semibold leading-tight m-0">
            Sumber Media
          </h2>
          <div className="grid grid-cols-2 gap-2">
            <button
              type="button"
              onClick={onRefreshDrives}
              disabled={copying || scanning}
              className="ac-btn w-full"
            >
              <IconRefresh
                className={`w-4 h-4 shrink-0 ${scanning ? "animate-spin" : ""}`}
              />
              <span>Pindai Ulang</span>
            </button>
            <button
              type="button"
              onClick={onPickManualSource}
              disabled={copying}
              className="ac-btn w-full"
            >
              <IconFolder className="w-4 h-4 shrink-0" />
              <span>Pilih Folder</span>
            </button>
          </div>
        </div>

        <div className="flex flex-col gap-2">
          {drives.length === 0 && !isManualSource ? (
            <div
              className="pt-4 text-xs border-t"
              style={{
                borderColor: "var(--border-subtle)",
                color: "var(--text-muted)",
              }}
            >
              <p
                className="text-[13px] font-medium m-0 mb-1"
                style={{ color: "var(--text)" }}
              >
                Belum ada SD Card terdeteksi
              </p>
              <p className="m-0 leading-relaxed">
                Colok kartu memori ke PC atau klik Pilih Folder untuk memindai manual.
              </p>
            </div>
          ) : (
            <>
              {drives.map((drv) => {
                const selected =
                  drv.root_path.toLowerCase() === activeSourcePath.toLowerCase();
                const usedBytes = Math.max(0, drv.total_bytes - drv.free_bytes);
                const usedPct =
                  drv.total_bytes > 0
                    ? Math.min(100, Math.round((usedBytes / drv.total_bytes) * 100))
                    : 0;
                return (
                  <button
                    key={`${drv.letter}-${drv.volume_serial}`}
                    type="button"
                    disabled={copying}
                    onClick={() => onSelectDrive(drv)}
                    aria-pressed={selected}
                    className="drive-row"
                  >
                    <div className="flex items-center justify-between gap-2 w-full">
                      <div className="flex items-center gap-2.5 min-w-0">
                        <IconCard
                          className="w-4 h-4 shrink-0"
                          style={{
                            color: selected
                              ? "var(--accent-text)"
                              : "var(--text-muted)",
                          }}
                        />
                        <div className="min-w-0">
                          <div className="text-[13px] font-semibold leading-tight truncate">
                            {drv.label}
                          </div>
                          <div
                            className="text-xs tabular-nums mt-0.5"
                            style={{ color: "var(--text-muted)" }}
                          >
                            Drive {drv.letter}: {formatBytes(usedBytes)} /{" "}
                            {formatBytes(drv.total_bytes)}
                          </div>
                        </div>
                      </div>
                      {selected && (
                        <span
                          className="text-xs font-medium shrink-0"
                          style={{ color: "var(--accent-text)" }}
                        >
                          Aktif
                        </span>
                      )}
                    </div>
                    <div className="drive-meter" aria-hidden="true">
                      <div
                        className="drive-meter-fill"
                        style={{ width: `${usedPct}%` }}
                      />
                    </div>
                  </button>
                );
              })}

              {isManualSource && (
                <div
                  className="flex items-center justify-between gap-3 p-3 rounded-lg border"
                  style={{
                    backgroundColor: "var(--accent-soft)",
                    borderColor: "var(--accent-border)",
                  }}
                >
                  <div className="min-w-0">
                    <div className="text-[13px] font-medium truncate">
                      {activeSourceLabel}
                    </div>
                    <div
                      className="text-xs truncate mt-0.5"
                      style={{ color: "var(--text-muted)" }}
                      title={activeSourcePath}
                    >
                      {activeSourcePath}
                    </div>
                  </div>
                  <span
                    className="text-xs font-medium shrink-0"
                    style={{ color: "var(--accent-text)" }}
                  >
                    Manual
                  </span>
                </div>
              )}
            </>
          )}
        </div>
      </div>

      {scanning && (
        <div
          role="status"
          className="pt-4 text-xs border-t"
          style={{
            borderColor: "var(--border-subtle)",
            color: "var(--text-muted)",
          }}
        >
          Memindai foto dan video di {activeSourceLabel || activeSourcePath}...
        </div>
      )}

      {scanError && !scanning && (
        <div
          role="alert"
          className="p-3 rounded-lg text-xs border"
          style={{
            backgroundColor: "var(--danger-bg)",
            borderColor: "var(--danger-border)",
            color: "var(--danger)",
          }}
        >
          {scanError}
        </div>
      )}

      {scan && !scanning && (
        <>
          <div
            className="pt-5 border-t flex flex-col gap-2"
            style={{ borderColor: "var(--border-subtle)" }}
          >
            <div className="flex items-center justify-between gap-2">
              <h3 className="text-[13px] font-medium m-0" style={{ color: "var(--text-secondary)" }}>
                Jenis Media
              </h3>
              <span
                className="text-xs tabular-nums"
                style={{ color: "var(--text-muted)" }}
              >
                {scan.files.length} berkas ({formatBytes(scan.total_bytes)})
              </span>
            </div>

            {scan.files.length === 0 ? (
              <p
                className="text-xs m-0 py-2"
                style={{ color: "var(--text-muted)" }}
              >
                Tidak ditemukan foto atau video di folder ini.
              </p>
            ) : (
              <div className="flex flex-col">
                <label className="flex items-center justify-between h-9 text-[13px]">
                  <span className="inline-flex items-center gap-2.5 font-medium">
                    <input
                      type="checkbox"
                      checked={includePhoto}
                      disabled={copying || scan.photo_count === 0}
                      onChange={(e) => onTogglePhoto(e.target.checked)}
                    />
                    <span>Foto</span>
                  </span>
                  <span
                    className="text-xs tabular-nums"
                    style={{ color: "var(--text-muted)" }}
                  >
                    {scan.photo_count} ({formatBytes(scan.photo_bytes)})
                  </span>
                </label>

                <label
                  className="flex items-center justify-between h-9 text-[13px] border-t"
                  style={{ borderColor: "var(--border-subtle)" }}
                >
                  <span className="inline-flex items-center gap-2.5 font-medium">
                    <input
                      type="checkbox"
                      checked={includeRaw}
                      disabled={copying || scan.raw_count === 0}
                      onChange={(e) => onToggleRaw(e.target.checked)}
                    />
                    <span>RAW</span>
                  </span>
                  <span
                    className="text-xs tabular-nums"
                    style={{ color: "var(--text-muted)" }}
                  >
                    {scan.raw_count} ({formatBytes(scan.raw_bytes)})
                  </span>
                </label>

                <label
                  className="flex items-center justify-between h-9 text-[13px] border-t"
                  style={{ borderColor: "var(--border-subtle)" }}
                >
                  <span className="inline-flex items-center gap-2.5 font-medium">
                    <input
                      type="checkbox"
                      checked={includeVideo}
                      disabled={copying || scan.video_count === 0}
                      onChange={(e) => onToggleVideo(e.target.checked)}
                    />
                    <span>Video</span>
                  </span>
                  <span
                    className="text-xs tabular-nums"
                    style={{ color: "var(--text-muted)" }}
                  >
                    {scan.video_count} ({formatBytes(scan.video_bytes)})
                  </span>
                </label>
              </div>
            )}
          </div>

          {scan.date_groups.length > 0 && (
            <div
              className="pt-5 border-t flex flex-col gap-3"
              style={{ borderColor: "var(--border-subtle)" }}
            >
              <div className="flex items-center justify-between gap-2">
                <h3 className="text-[13px] font-medium m-0" style={{ color: "var(--text-secondary)" }}>
                  Filter Tanggal
                </h3>
                <div className="ac-segment" role="group" aria-label="Pilihan cepat tanggal">
                  <button
                    type="button"
                    disabled={copying}
                    aria-pressed={latestOnlySelected}
                    onClick={onSelectLatestDate}
                    className="ac-segment-btn"
                  >
                    Terbaru
                  </button>
                  <button
                    type="button"
                    disabled={copying}
                    aria-pressed={allDatesSelected}
                    onClick={onSelectAllDates}
                    className="ac-segment-btn"
                  >
                    Semua
                  </button>
                </div>
              </div>

              <div className="flex flex-wrap gap-2 max-h-44 overflow-y-auto pr-1">
                {scan.date_groups.map((grp) => {
                  const active = selectedDates.includes(grp.date);
                  const count = grp.photo_count + grp.raw_count + grp.video_count;
                  return (
                    <button
                      key={grp.date}
                      type="button"
                      disabled={copying}
                      aria-pressed={active}
                      onClick={() => onToggleDate(grp.date)}
                      className="ac-chip"
                      data-active={active ? "true" : "false"}
                    >
                      <span>{formatDateId(grp.date)}</span>
                      <span
                        className="tabular-nums text-xs"
                        style={{
                          color: active
                            ? "var(--accent-text)"
                            : "var(--text-muted)",
                        }}
                      >
                        {count}
                      </span>
                    </button>
                  );
                })}
              </div>
            </div>
          )}
        </>
      )}
    </section>
  );
}
