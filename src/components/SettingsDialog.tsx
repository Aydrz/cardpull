import { useEffect, useRef } from "react";
import { IconClose } from "./Icons";
import type { AppConfig } from "../types";

interface SettingsDialogProps {
  open: boolean;
  config: AppConfig;
  statusMessage: string | null;
  onClose: () => void;
  onUpdateConfig: (partial: Partial<AppConfig>) => void;
  onToggleAutostart: (enabled: boolean) => void;
}

export function SettingsDialog({
  open,
  config,
  statusMessage,
  onClose,
  onUpdateConfig,
  onToggleAutostart,
}: SettingsDialogProps) {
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
      aria-labelledby="settings-dialog-title"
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
        <h2 id="settings-dialog-title" className="text-[15px] font-semibold m-0">
          Pengaturan
        </h2>
        <button
          type="button"
          onClick={() => dialogRef.current?.close()}
          aria-label="Tutup pengaturan"
          className="ac-btn ac-btn-icon"
        >
          <IconClose className="w-4 h-4" />
        </button>
      </div>

      <div className="p-5 flex flex-col">
        <label className="flex items-start justify-between gap-4 pb-4">
          <div>
            <div className="font-medium text-[13px]">Popup Otomatis</div>
            <div className="text-xs mt-0.5" style={{ color: "var(--text-muted)" }}>
              Buka jendela otomatis saat SD Card dicolok.
            </div>
          </div>
          <input
            type="checkbox"
            checked={config.auto_popup}
            onChange={(e) => onUpdateConfig({ auto_popup: e.target.checked })}
            className="mt-1"
          />
        </label>

        <label
          className="flex items-start justify-between gap-4 py-4 border-t"
          style={{ borderColor: "var(--border-subtle)" }}
        >
          <div>
            <div className="font-medium text-[13px]">Cek Hash SHA-256</div>
            <div className="text-xs mt-0.5" style={{ color: "var(--text-muted)" }}>
              Periksa SHA-256 setelah disalin agar berkas tidak rusak.
            </div>
          </div>
          <input
            type="checkbox"
            checked={config.verify_hash}
            onChange={(e) => onUpdateConfig({ verify_hash: e.target.checked })}
            className="mt-1"
          />
        </label>

        <label
          className="flex items-start justify-between gap-4 pt-4 border-t"
          style={{ borderColor: "var(--border-subtle)" }}
        >
          <div>
            <div className="font-medium text-[13px]">Jalan Saat Startup</div>
            <div className="text-xs mt-0.5" style={{ color: "var(--text-muted)" }}>
              Siaga di system tray saat Windows menyala.
            </div>
          </div>
          <input
            type="checkbox"
            checked={config.autostart}
            onChange={(e) => onToggleAutostart(e.target.checked)}
            className="mt-1"
          />
        </label>

        {statusMessage && (
          <p
            className="m-0 mt-4 pt-3 border-t text-xs"
            style={{
              borderColor: "var(--border-subtle)",
              color: "var(--accent-text)",
            }}
          >
            {statusMessage}
          </p>
        )}
      </div>
    </dialog>
  );
}
