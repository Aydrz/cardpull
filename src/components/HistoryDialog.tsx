import { useEffect, useRef } from "react";
import { IconClose, IconFolder, IconTrash } from "./Icons";
import { formatBytes, formatTimestampId } from "../lib/format";
import type { HistoryEntry } from "../types";

interface HistoryDialogProps {
  open: boolean;
  entries: HistoryEntry[];
  folderError: string | null;
  onClose: () => void;
  onOpenFolder: (path: string) => void;
  onClearHistory: () => void;
}

function getStatusBadge(status: string): {
  label: string;
  color: string;
  bg: string;
  border: string;
} {
  if (status === "dibatalkan") {
    return {
      label: "Dibatalkan",
      color: "var(--warn)",
      bg: "var(--warn-bg)",
      border: "var(--warn-border)",
    };
  }
  if (status === "sebagian_gagal") {
    return {
      label: "Sebagian gagal",
      color: "var(--danger)",
      bg: "var(--danger-bg)",
      border: "var(--danger-border)",
    };
  }
  return {
    label: "Selesai",
    color: "var(--success)",
    bg: "var(--success-bg)",
    border: "var(--success-border)",
  };
}

export function HistoryDialog({
  open,
  entries,
  folderError,
  onClose,
  onOpenFolder,
  onClearHistory,
}: HistoryDialogProps) {
  const dialogRef = useRef<HTMLDialogElement>(null);

  useEffect(() => {
    const el = dialogRef.current;
    if (!el) return;
    if (open && !el.open) {
      el.showModal();
    } else if (!open && el.open) {
      el.close();
    }
  }, [open]);

  const handleBackdropPointer = (e: React.PointerEvent<HTMLDialogElement>) => {
    const el = dialogRef.current;
    if (!el) return;
    const rect = el.getBoundingClientRect();
    const isOutside =
      e.clientX < rect.left ||
      e.clientX > rect.right ||
      e.clientY < rect.top ||
      e.clientY > rect.bottom;
    if (isOutside) {
      el.close();
    }
  };

  return (
    <dialog
      ref={dialogRef}
      aria-labelledby="history-dialog-title"
      className="ac-dialog"
      {...({ closedby: "any" } as Record<string, string>)}
      onClose={onClose}
      onPointerDown={(e) => {
        if (!("closedBy" in HTMLDialogElement.prototype)) {
          handleBackdropPointer(e);
        }
      }}
    >
      <div
        className="flex items-center justify-between gap-3 px-5 py-4 border-b"
        style={{ borderColor: "var(--border-subtle)" }}
      >
        <h2 id="history-dialog-title" className="text-[15px] font-semibold m-0">
          Riwayat Salin
        </h2>
        <div className="flex items-center gap-2">
          {entries.length > 0 && (
            <button
              type="button"
              onClick={onClearHistory}
              className="ac-btn-danger"
            >
              <IconTrash className="w-4 h-4 shrink-0" />
              <span>Bersihkan</span>
            </button>
          )}
          <button
            type="button"
            onClick={() => dialogRef.current?.close()}
            aria-label="Tutup riwayat"
            className="ac-btn ac-btn-icon"
          >
            <IconClose className="w-4 h-4" />
          </button>
        </div>
      </div>

      <div className="p-5 overflow-y-auto flex-1 flex flex-col">
        {folderError && (
          <div
            role="alert"
            className="p-3 mb-4 rounded-lg border text-xs"
            style={{
              backgroundColor: "var(--danger-bg)",
              borderColor: "var(--danger-border)",
              color: "var(--danger)",
            }}
          >
            {folderError}
          </div>
        )}

        {entries.length === 0 ? (
          <p
            className="text-[13px] m-0 py-8 text-center"
            style={{ color: "var(--text-muted)" }}
          >
            Belum ada riwayat salin. Hasil salinan akan tampil di sini.
          </p>
        ) : (
          entries.map((entry, idx) => {
            const badge = getStatusBadge(entry.status);
            return (
              <div
                key={entry.id}
                className={`flex items-start justify-between gap-4 py-3 first:pt-0 last:pb-0 ${
                  idx > 0 ? "border-t" : ""
                }`}
                style={{ borderColor: "var(--border-subtle)" }}
              >
                <div className="min-w-0 flex-1">
                  <div className="flex flex-wrap items-center gap-2 text-[13px] font-medium">
                    <span>{entry.event_name}</span>
                    {entry.source_label && (
                      <span
                        className="font-normal text-xs"
                        style={{ color: "var(--text-muted)" }}
                      >
                        ({entry.source_label})
                      </span>
                    )}
                    <span
                      className="px-2 py-0.5 rounded text-xs font-medium border"
                      style={{
                        color: badge.color,
                        backgroundColor: badge.bg,
                        borderColor: badge.border,
                      }}
                    >
                      {badge.label}
                    </span>
                  </div>
                  <div
                    className="truncate text-xs mt-1"
                    style={{ color: "var(--text-muted)" }}
                    title={entry.target_root}
                  >
                    {entry.target_root}
                  </div>
                  <div
                    className="flex flex-wrap gap-x-4 gap-y-0.5 mt-1 text-xs tabular-nums"
                    style={{ color: "var(--text-muted)" }}
                  >
                    <span>{formatTimestampId(entry.timestamp_iso)}</span>
                    <span>Salin: {entry.copied_count}</span>
                    <span>Lewati: {entry.skipped_count}</span>
                    {entry.failed_count > 0 && (
                      <span style={{ color: "var(--danger)" }}>
                        Gagal: {entry.failed_count}
                      </span>
                    )}
                    <span>{formatBytes(entry.total_bytes)}</span>
                  </div>
                </div>
                <button
                  type="button"
                  onClick={() => onOpenFolder(entry.target_root)}
                  className="ac-btn ac-btn-sm shrink-0"
                >
                  <IconFolder className="w-4 h-4 shrink-0" />
                  <span>Buka</span>
                </button>
              </div>
            );
          })
        )}
      </div>
    </dialog>
  );
}
