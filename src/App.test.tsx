import { describe, expect, it, vi, beforeEach } from "vitest";
import { render, screen, fireEvent, waitFor } from "@testing-library/react";
import App from "./App";
import * as api from "./lib/tauri";

vi.mock("./lib/tauri", () => ({
  isTauriEnv: vi.fn(() => true),
  listRemovableDrives: vi.fn(),
  scanSource: vi.fn(),
  buildCopyPlan: vi.fn(),
  startCopy: vi.fn(),
  cancelCopy: vi.fn(),
  ejectDrive: vi.fn(),
  openFolder: vi.fn(),
  pickDestinationFolder: vi.fn(),
  pickSourceFolder: vi.fn(),
  getConfig: vi.fn(),
  saveConfig: vi.fn(),
  getHistory: vi.fn(),
  clearHistory: vi.fn(),
  getWatcherPaused: vi.fn(),
  setWatcherPaused: vi.fn(),
  setAutostart: vi.fn(),
  subscribeBackendEvents: vi.fn(() => Promise.resolve(() => {})),
}));

const mockDrive = {
  letter: "E",
  root_path: "E:\\",
  label: "SONY_A7IV",
  volume_serial: 123456,
  total_bytes: 64_000_000_000,
  free_bytes: 40_000_000_000,
};

const mockScan = {
  source_path: "E:\\",
  files: [
    {
      source_path: "E:\\DCIM\\100MSDCF\\DSC0001.JPG",
      file_name: "DSC0001.JPG",
      extension: "jpg",
      category: "photo" as const,
      size_bytes: 5_000_000,
      modified_date: "2026-11-28",
      modified_unix: 1795800000,
    },
    {
      source_path: "E:\\PRIVATE\\M4ROOT\\CLIP\\C0001.MP4",
      file_name: "C0001.MP4",
      extension: "mp4",
      category: "video" as const,
      size_bytes: 120_000_000,
      modified_date: "2026-11-28",
      modified_unix: 1795800100,
    },
    {
      source_path: "E:\\DCIM\\100MSDCF\\DSC0099.ARW",
      file_name: "DSC0099.ARW",
      extension: "arw",
      category: "raw" as const,
      size_bytes: 40_000_000,
      modified_date: "2026-11-27",
      modified_unix: 1795700000,
    },
  ],
  date_groups: [
    {
      date: "2026-11-28",
      photo_count: 1,
      raw_count: 0,
      video_count: 1,
      total_bytes: 125_000_000,
    },
    {
      date: "2026-11-27",
      photo_count: 0,
      raw_count: 1,
      video_count: 0,
      total_bytes: 40_000_000,
    },
  ],
  photo_count: 1,
  raw_count: 1,
  video_count: 1,
  photo_bytes: 5_000_000,
  raw_bytes: 40_000_000,
  video_bytes: 120_000_000,
  total_bytes: 165_000_000,
};

const mockConfig = {
  favorite_events: ["Rapat Paripurna", "Wisuda"],
  recent_destinations: ["D:\\Liputan"],
  separate_raw: true,
  verify_hash: true,
  auto_popup: true,
  autostart: false,
  theme: "light" as const,
};

const mockPlan = {
  sanitized_event: "Rapat Paripurna",
  target_root: "D:\\Liputan\\Rapat Paripurna",
  items: [
    {
      source_path: "E:\\DCIM\\100MSDCF\\DSC0001.JPG",
      destination_path: "D:\\Liputan\\Rapat Paripurna\\Foto\\DSC0001.JPG",
      subfolder: "Foto",
      category: "photo" as const,
      size_bytes: 5_000_000,
      action: "copy_new" as const,
    },
    {
      source_path: "E:\\PRIVATE\\M4ROOT\\CLIP\\C0001.MP4",
      destination_path: "D:\\Liputan\\Rapat Paripurna\\Video\\C0001.MP4",
      subfolder: "Video",
      category: "video" as const,
      size_bytes: 120_000_000,
      action: "copy_new" as const,
    },
  ],
  subfolders: [
    { name: "Foto", file_count: 1, total_bytes: 5_000_000 },
    { name: "Video", file_count: 1, total_bytes: 120_000_000 },
  ],
  new_count: 2,
  potential_skip_count: 0,
  rename_count: 0,
  bytes_to_copy: 125_000_000,
  total_selected_bytes: 125_000_000,
  available_dest_bytes: 50_000_000_000,
  enough_space: true,
};

describe("Auto Copy App", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    vi.mocked(api.getConfig).mockResolvedValue(mockConfig);
    vi.mocked(api.getHistory).mockResolvedValue([]);
    vi.mocked(api.getWatcherPaused).mockResolvedValue(false);
    vi.mocked(api.listRemovableDrives).mockResolvedValue([mockDrive]);
    vi.mocked(api.scanSource).mockResolvedValue(mockScan);
    vi.mocked(api.buildCopyPlan).mockResolvedValue(mockPlan);
    vi.mocked(api.saveConfig).mockImplementation(async (c) => c);
    vi.mocked(api.startCopy).mockResolvedValue(undefined);
  });

  it("loads detected SD card, selects newest date by default, and renders Option-A preview on event selection", async () => {
    render(<App />);

    expect(await screen.findByText("SONY_A7IV")).toBeInTheDocument();
    expect(await screen.findByText("28 Nov 2026")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Rapat Paripurna" }));

    await waitFor(() => {
      expect(api.buildCopyPlan).toHaveBeenCalledWith(
        expect.objectContaining({
          event_name: "Rapat Paripurna",
          destination_root: "D:\\Liputan",
          selected_dates: ["2026-11-28"],
          separate_raw: true,
        })
      );
    });

    expect(
      await screen.findByText("D:\\Liputan\\Rapat Paripurna")
    ).toBeInTheDocument();
    const copyBtn = screen.getByRole("button", { name: /Salin Sekarang/i });
    expect(copyBtn).toBeEnabled();
  });

  it("blocks Salin Sekarang and shows clear warning when destination disk space is insufficient", async () => {
    vi.mocked(api.buildCopyPlan).mockResolvedValue({
      ...mockPlan,
      available_dest_bytes: 1_000_000,
      enough_space: false,
    });

    render(<App />);
    await screen.findByText("SONY_A7IV");
    fireEvent.click(screen.getByRole("button", { name: "Rapat Paripurna" }));

    expect(
      await screen.findByText(/Ruang penyimpanan tujuan tidak cukup/i)
    ).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Salin Sekarang/i })).toBeDisabled();
  });

  it("toggles Light and Dark theme and persists config", async () => {
    render(<App />);
    await screen.findByText("SONY_A7IV");

    const themeBtn = screen.getByRole("button", { name: /Mode Gelap/i });
    fireEvent.click(themeBtn);

    await waitFor(() => {
      expect(document.documentElement.dataset.theme).toBe("dark");
      expect(api.saveConfig).toHaveBeenCalledWith(
        expect.objectContaining({ theme: "dark" })
      );
    });
  });

  it("re-scans active source when Pindai Ulang is clicked", async () => {
    render(<App />);
    await screen.findByText("SONY_A7IV");
    expect(api.scanSource).toHaveBeenCalledTimes(1);

    fireEvent.click(screen.getByRole("button", { name: /Pindai Ulang/i }));

    await waitFor(() => {
      expect(api.scanSource).toHaveBeenCalledTimes(2);
    });
  });

  it("renders session status and failed count inside HistoryDialog", async () => {
    vi.mocked(api.getHistory).mockResolvedValue([
      {
        id: "h-1",
        timestamp_iso: "2026-11-28T13:10:00+08:00",
        source_label: "SONY_A7IV",
        event_name: "Rapat Paripurna",
        target_root: "D:\\Liputan\\Rapat Paripurna",
        copied_count: 5,
        skipped_count: 1,
        failed_count: 2,
        total_bytes: 5_000_000,
        status: "sebagian_gagal",
      },
    ]);

    render(<App />);
    await screen.findByText("SONY_A7IV");

    // jsdom lacks native HTMLDialogElement.prototype.showModal
    HTMLDialogElement.prototype.showModal = vi.fn(function (
      this: HTMLDialogElement
    ) {
      this.setAttribute("open", "");
    });
    HTMLDialogElement.prototype.close = vi.fn(function (
      this: HTMLDialogElement
    ) {
      this.removeAttribute("open");
    });

    fireEvent.click(screen.getByRole("button", { name: /Riwayat/i }));

    expect(await screen.findByText("Sebagian gagal")).toBeInTheDocument();
    expect(screen.getByText("Gagal: 2")).toBeInTheDocument();
  });
});
