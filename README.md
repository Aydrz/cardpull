<p align="center">
  <img src="public/autocopy-logo.svg" alt="Logo Auto Copy" width="72" height="72" />
</p>

<h1 align="center">Auto Copy</h1>

<p align="center">
  Aplikasi desktop Windows untuk mendeteksi SD Card dan USB card reader secara otomatis, lalu menyalin foto, berkas RAW, dan video ke folder acara.
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Platform-Windows%2010%2F11-1e6bf1?style=flat-square" alt="Windows 10/11" />
  <img src="https://img.shields.io/badge/Core-Rust-0f172a?style=flat-square" alt="Rust" />
  <img src="https://img.shields.io/badge/Desktop-Tauri%20v2-0f172a?style=flat-square" alt="Tauri v2" />
  <img src="https://img.shields.io/badge/UI-React%2019%20%2B%20Tailwind%20v4-0f172a?style=flat-square" alt="React 19 dan Tailwind v4" />
  <img src="https://img.shields.io/badge/Distribusi-Single%20EXE%20(Offline)-15803d?style=flat-square" alt="Single EXE Offline" />
</p>

<p align="center">
  <a href="https://github.com/Aydrz/auto-copy-public/releases/latest">
    <img src="https://img.shields.io/badge/Unduh-AutoCopy.exe%20v1.0.0-1e6bf1?style=for-the-badge" alt="Unduh AutoCopy.exe v1.0.0" />
  </a>
</p>

---

## Unduh dan jalankan

1. Buka halaman [Releases terbaru](https://github.com/Aydrz/auto-copy-public/releases/latest) dan unduh `AutoCopy.exe` (single-file portable untuk Windows 10/11 x64, tanpa instalasi dan tanpa file DLL tambahan).
2. Jalankan `AutoCopy.exe`. Jika Microsoft Defender SmartScreen muncul karena biner belum bertanda tangan sertifikat komersial, pilih **More info** lalu **Run anyway**, atau bangun langsung dari kode sumber di bagian bawah.
3. Opsional: cocokkan integritas berkas dengan `SHA256SUMS.txt` di halaman rilis melalui PowerShell (`Get-FileHash .\AutoCopy.exe -Algorithm SHA256`).

## Tampilan aplikasi

Auto Copy berjalan di system tray Windows dan membuka jendela kerja saat kartu memori masuk. Pengaturan tema terang dan gelap serta font `Poppins` dibundel penuh di dalam aplikasi tanpa koneksi internet.

| Mode terang | Mode gelap |
| :---: | :---: |
| ![Antarmuka Auto Copy mode terang](docs/screenshots/ui-light.png) | ![Antarmuka Auto Copy mode gelap](docs/screenshots/ui-dark.png) |

<sub>Pratinjau antarmuka memakai contoh kartu memori dan folder liputan.</sub>

## Alur kerja

Saat `AutoCopy.exe` aktif di system tray, watcher Win32 memantau pesan `WM_DEVICECHANGE` dari sistem operasi sekaligus perubahan media di dalam USB card reader yang sudah tertancap. Begitu kartu terbaca, jendela utama muncul membawa hasil pindai media yang dikelompokkan berdasarkan tanggal modifikasi berkas.

```mermaid
flowchart LR
    A["SD Card / USB Reader masuk"] --> B["Deteksi WM_DEVICECHANGE + poll media"]
    B --> C["Pindai media dan filter proxy/sidecar"]
    C --> D["Pilih tanggal, jenis media, nama acara, dan folder tujuan"]
    D --> E["Tulis ke .autocopy.tmp dan cek SHA-256"]
    E --> F["Rename ke folder acara (Foto / RAW / Video)"]
    F --> G["Buka folder hasil atau Lepas Aman"]
```

Secara bawaan, Auto Copy memilih tanggal liputan terbaru agar rekaman lama yang masih tersimpan di kartu tidak ikut tersalin kecuali dipilih manual.

## Struktur folder hasil

Hasil salinan ditata berdasarkan nama acara dan kategori media:

```text
<Folder Tujuan>/
  <Nama Acara>/
    Foto/
    RAW/      <- dibuat jika opsi "Pisahkan RAW" aktif; jika tidak, RAW masuk ke Foto/
    Video/
```

Subfolder yang tidak memiliki berkas terpilih tidak akan dibuat. Nama acara yang mengandung karakter ilegal Windows atau nama terlarang seperti `CON`, `PRN`, `AUX`, `NUL`, dan `COM1` dibersihkan otomatis sebelum folder dibuat.

## Format kamera yang dikenali

Pemindai di `crates/autocopy-core/src/scanner.rs` mengelompokkan ekstensi tanpa membedakan huruf besar atau kecil:

| Kategori | Jumlah | Ekstensi |
| :--- | :---: | :--- |
| Foto | 8 | `.jpg`, `.jpeg`, `.png`, `.heic`, `.heif`, `.webp`, `.tif`, `.tiff` |
| RAW | 11 | `.arw`, `.cr2`, `.cr3`, `.nef`, `.nrw`, `.dng`, `.raf`, `.orf`, `.rw2`, `.pef`, `.srw` |
| Video | 8 | `.mp4`, `.mov`, `.mts`, `.m2ts`, `.mxf`, `.avi`, `.mkv`, `.3gp` |

Folder proxy dan thumbnail kamera Sony (`PRIVATE/M4ROOT/SUB/`, `PRIVATE/M4ROOT/THMBNL/`), berkas sidecar (`.xml`, `.thm`, `.lrv`), folder tersembunyi (`.thumbnails/`, `._*`), serta berkas sistem Windows (`System Volume Information`, `$RECYCLE.BIN`, `desktop.ini`, `Thumbs.db`) dilewati agar hanya berkas master yang disalin.

## Perlindungan berkas dan kendali perangkat

| Aspek | Perilaku di aplikasi |
| :--- | :--- |
| Salin saja | Aplikasi tidak pernah menghapus, memindah (*cut*), atau memformat isi SD Card. |
| Tulis atomik dan cek SHA-256 | Berkas ditulis dulu ke nama sementara `.autocopy.tmp`, diverifikasi ukuran serta hash SHA-256, baru diganti ke nama akhir. Berkas sementara langsung dibersihkan jika proses dibatalkan di tengah jalan. |
| Tanpa menimpa berkas lama | Berkas dengan nama dan hash identik di folder tujuan dilewati. Berkas bernama sama dengan isi berbeda otomatis diberi akhiran `_2`, `_3`, dan seterusnya. |
| Cek ruang disk dan tumpang tindih jalur | Rencana salin menolak folder tujuan yang berada di dalam atau menumpuk folder sumber, lalu menahan tombol salin jika sisa ruang drive tujuan tidak mencukupi. |
| Lepas aman tanpa hak Admin | Memakai media-level volume IOCTL (`FSCTL_LOCK_VOLUME`, `FSCTL_DISMOUNT_VOLUME`, `IOCTL_STORAGE_EJECT_MEDIA`) agar USB card reader tetap menyala untuk kartu berikutnya, dengan fallback `CM_Request_Device_EjectW` via SetupAPI/CfgMgr32. |
| System tray dan instance tunggal | Menutup jendela menyembunyikan aplikasi ke tray. Membuka `AutoCopy.exe` untuk kedua kalinya langsung memfokuskan jendela yang sudah aktif melalui mutex Windows. |

## Arsitektur proyek

```text
auto-copy-public/
  crates/
    autocopy-core/        Mesin Rust murni: scanner, planner, copier, config, dan Win32 drives/eject
  src-tauri/
    src/                  Shell Tauri v2: tray, watcher WM_DEVICECHANGE, state, dan 16 command IPC
    native/               webview2_loader_shim.c untuk menanam WebView2Loader.dll ke dalam .exe
    icons/                Ikon aplikasi Windows (.ico dan .png)
  src/
    components/           HeaderBar, SourcePanel, TargetPanel, HistoryDialog, SettingsDialog, Icons
    lib/                  Bridge IPC Tauri dan formatter ukuran/tanggal/ETA
  public/
    autocopy-logo.svg     Logo vektor aplikasi
    fonts/                8 berkas font Poppins WOFF2 luring (latin dan latin-ext)
  scripts/
    generate-icons.mjs    Generator ulang seluruh PNG dan ICO dari logo SVG
```

Kompilasi rilis menanamkan `WebView2Loader.dll` lewat `src-tauri/build.rs` dan `src-tauri/native/webview2_loader_shim.c`, lalu mengekstraknya saat dijalankan ke `%LOCALAPPDATA%\AutoCopy\runtime\`. Hasil akhirnya adalah satu berkas `AutoCopy.exe` (~4,83 MB) tanpa file DLL pendamping di folder yang sama.

## Data lokal dan argumen CLI

- Konfigurasi disimpan di `%APPDATA%\AutoCopy\config.json` (maksimal 30 nama acara favorit dan 5 folder tujuan terakhir).
- Riwayat penyalinan disimpan di `%APPDATA%\AutoCopy\history.json` (maksimal 50 catatan terbaru).
- Jalankan `AutoCopy.exe --minimized` jika ingin aplikasi langsung aktif di system tray tanpa menampilkan jendela utama (dipakai juga oleh opsi mulai otomatis saat masuk Windows).

## Membangun dari sumber

### Prasyarat (Windows x64 GNU)

- Rust toolchain target `x86_64-pc-windows-gnu` dan MinGW-W64 `gcc`
- Node.js 22 dan npm
- Microsoft Edge WebView2 Runtime (tersedia bawaan di Windows 10/11 modern)

### Kompilasi dan pengujian

Jika jalur folder proyek mengandung spasi, arahkan `CARGO_TARGET_DIR` ke folder tanpa spasi agar `windres` pada MinGW berjalan normal:

```powershell
git clone https://github.com/Aydrz/auto-copy-public.git
cd auto-copy-public

$env:CARGO_TARGET_DIR = "C:\temp\autocopy-target"

# Pasang dependensi frontend
npm.cmd install

# Jalankan 21 unit test Rust dan 8 test frontend
cargo test -p autocopy-core
npm.cmd test

# Bangun frontend dan kompilasi single executable AutoCopy.exe
npm.cmd run build
cargo build --release -p autocopy --bin AutoCopy
Copy-Item "C:\temp\autocopy-target\release\AutoCopy.exe" ".\AutoCopy.exe" -Force
```

Untuk memperbarui semua ukuran ikon aplikasi setelah mengubah `public/autocopy-logo.svg`, jalankan `npm.cmd run icons`.
