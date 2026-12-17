<div align="center">

<p>
  <img src="public/cardpull-logo.svg" alt="CardPull Logo" width="72" height="72" />
</p>

<h1>CardPull</h1>

<p>
  <strong>Offline Windows desktop app that detects SD cards and USB readers, then copies photos, RAW files, and videos into event folders.</strong>
</p>

<p>
  <a href="https://github.com/Aydrz/cardpull/releases/latest"><img src="https://img.shields.io/badge/Release-v1.0.0-1E6BF1?style=flat-square&logo=github&logoColor=FFFFFF" alt="Release v1.0.0" /></a>
  <img src="https://img.shields.io/badge/Platform-Windows_10%2F11_x64-0F172A?style=flat-square" alt="Windows 10/11 x64" />
  <img src="https://img.shields.io/badge/Rust-Tauri_v2-0F172A?style=flat-square&logo=rust&logoColor=FFFFFF" alt="Rust and Tauri v2" />
  <img src="https://img.shields.io/badge/React-19_%2B_Tailwind_4-0F172A?style=flat-square&logo=react&logoColor=61DAFB" alt="React 19 and Tailwind 4" />
  <img src="https://img.shields.io/badge/Binary-4.83_MB_(0_DLL)-0F172A?style=flat-square" alt="4.83 MB Single EXE" />
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-15803D?style=flat-square" alt="MIT License" /></a>
</p>

<p>
  <a href="https://github.com/Aydrz/cardpull/releases/latest"><img src="https://img.shields.io/badge/Download-CardPull.exe_v1.0.0-1E6BF1?style=for-the-badge&logo=github&logoColor=FFFFFF" alt="Download CardPull.exe v1.0.0" /></a>
  &nbsp;
  <a href="https://github.com/Aydrz/cardpull/releases/download/v1.0.0/cardpull-promo.mp4"><img src="https://img.shields.io/badge/Watch-Promo_Video_(25s)-0F172A?style=for-the-badge" alt="Watch CardPull Promo Video" /></a>
</p>

<p>
  <a href="#promo-video">Preview</a> &middot;
  <a href="#download-and-run">Download</a> &middot;
  <a href="#interface">Interface</a> &middot;
  <a href="#workflow">Workflow</a> &middot;
  <a href="#supported-camera-formats">Formats</a> &middot;
  <a href="#file-safety-and-device-controls">Safety</a> &middot;
  <a href="#build-from-source">Build</a>
</p>

</div>

## Promo Video

<p align="center">
  <a href="https://github.com/Aydrz/cardpull/releases/download/v1.0.0/cardpull-promo.mp4">
    <img src="docs/media/cardpull-preview.gif" alt="CardPull 25-Second Promo Video Preview" width="100%" />
  </a>
</p>

<p align="center">
  <sub>Auto-playing animated preview. Click the preview to watch or download the full 1080p HD MP4 with audio (<a href="https://github.com/Aydrz/cardpull/releases/download/v1.0.0/cardpull-promo.mp4">Direct HD MP4</a> | <a href="docs/media/cardpull-promo.mp4">Repository MP4</a>).</sub>
</p>

## Download and run

1. Open the [latest release](https://github.com/Aydrz/cardpull/releases/latest) and download `CardPull.exe` (a single portable file for Windows 10/11 x64, with no installer and no extra DLL files).
2. Run `CardPull.exe`. If Microsoft Defender SmartScreen appears because the binary is not signed with a commercial code-signing certificate, select **More info** and then **Run anyway**, or build directly from source below.
3. Optional: verify the binary against `SHA256SUMS.txt` on the release page using PowerShell (`Get-FileHash .\CardPull.exe -Algorithm SHA256`).

## Interface

CardPull stays in the Windows system tray and opens its main window when a memory card is inserted. Light mode, dark mode, and the `Poppins` font files are bundled inside the executable for offline use.

| Light mode | Dark mode |
| :---: | :---: |
| ![CardPull light mode interface](docs/screenshots/ui-light.png) | ![CardPull dark mode interface](docs/screenshots/ui-dark.png) |

<sub>Screenshots show sample memory card media and event folders.</sub>

## Workflow

While `CardPull.exe` runs in the system tray, a Win32 watcher listens for `WM_DEVICECHANGE` events from Windows and polls media state inside already-plugged USB card readers. As soon as a card becomes readable, the main window opens with scanned media grouped by file modification date.

```mermaid
flowchart LR
    A["SD Card / USB Reader inserted"] --> B["Detect via WM_DEVICECHANGE + media poll"]
    B --> C["Scan media and filter proxy/sidecar files"]
    C --> D["Pick dates, media types, event name, and destination"]
    D --> E["Write to .cardpull.tmp and verify SHA-256"]
    E --> F["Rename into event folder (Foto / RAW / Video)"]
    F --> G["Open output folder or Safe Eject"]
```

By default, CardPull preselects the most recent shooting date so older clips still on the card are not copied unless you check them manually.

## Output folder structure

Copied files are sorted by event name and media type into the app's category folders (`Foto`, `RAW`, and `Video`):

```text
<Destination Folder>/
  <Event Name>/
    Foto/
    RAW/      <- created when "Separate RAW" is enabled; otherwise RAW files go into Foto/
    Video/
```

Empty category folders are not created. Event names containing illegal Windows characters or reserved device names (`CON`, `PRN`, `AUX`, `NUL`, `COM1`, and similar) are sanitized automatically before folder creation.

## Supported camera formats

The scanner in `crates/autocopy-core/src/scanner.rs` matches extensions case-insensitively:

| Category | Count | Extensions |
| :--- | :---: | :--- |
| Photo (`Foto`) | 8 | `.jpg`, `.jpeg`, `.png`, `.heic`, `.heif`, `.webp`, `.tif`, `.tiff` |
| RAW | 11 | `.arw`, `.cr2`, `.cr3`, `.nef`, `.nrw`, `.dng`, `.raf`, `.orf`, `.rw2`, `.pef`, `.srw` |
| Video | 8 | `.mp4`, `.mov`, `.mts`, `.m2ts`, `.mxf`, `.avi`, `.mkv`, `.3gp` |

Sony camera proxy and thumbnail directories (`PRIVATE/M4ROOT/SUB/`, `PRIVATE/M4ROOT/THMBNL/`), sidecar files (`.xml`, `.thm`, `.lrv`), hidden folders (`.thumbnails/`, `._*`), and Windows system entries (`System Volume Information`, `$RECYCLE.BIN`, `desktop.ini`, `Thumbs.db`) are skipped so only master files are copied.

## File safety and device controls

| Area | Behavior |
| :--- | :--- |
| Copy only | Never deletes, moves (cuts), or formats files on the SD card. |
| Atomic writes with SHA-256 verification | Writes each file to a temporary `.cardpull.tmp` path, checks byte size and SHA-256 hash, then renames it to the final filename. Temporary files are removed immediately if a copy is canceled mid-run. |
| No silent overwrites | Skips destination files with an identical name and SHA-256 hash. Files sharing a name with different contents automatically receive `_2`, `_3`, and subsequent suffixes. |
| Free-space and path-overlap checks | Blocks destination folders nested inside or overlapping the source drive, and disables copying when the target drive lacks enough free space. |
| Safe eject without Administrator rights | Uses media-level volume IOCTLs (`FSCTL_LOCK_VOLUME`, `FSCTL_DISMOUNT_VOLUME`, `IOCTL_STORAGE_EJECT_MEDIA`) so USB card readers stay powered for the next card, falling back to `CM_Request_Device_EjectW` via SetupAPI/CfgMgr32. |
| System tray and single instance | Closing the window minimizes the app to the tray. Launching `CardPull.exe` a second time focuses the existing window via a Windows named mutex. |

## Project architecture

```text
cardpull/
  crates/
    autocopy-core/        Pure Rust crate (cardpull-core): scanner, planner, copier, config, Win32 drives/eject
  src-tauri/
    src/                  Tauri v2 shell: tray, WM_DEVICECHANGE watcher, app state, and 16 IPC commands
    native/               webview2_loader_shim.c to embed WebView2Loader.dll inside the .exe
    icons/                Windows application icons (.ico and .png)
  src/
    components/           HeaderBar, SourcePanel, TargetPanel, HistoryDialog, SettingsDialog, Icons
    lib/                  Tauri IPC bridge and size/date/ETA formatters
  public/
    cardpull-logo.svg     Vector application logo
    fonts/                8 offline Poppins WOFF2 font files (latin and latin-ext)
  scripts/
    generate-icons.mjs    Regenerates all PNG and ICO assets from the SVG logo
```

Release builds embed `WebView2Loader.dll` through `src-tauri/build.rs` and `src-tauri/native/webview2_loader_shim.c`, extracting it at runtime to `%LOCALAPPDATA%\CardPull\runtime\`. The build produces a single `CardPull.exe` (~4.83 MB) with no companion DLLs needed in the same directory.

## Local data and CLI flags

- Configuration is stored in `%APPDATA%\CardPull\config.json` (up to 30 favorite event names and 5 recent destination folders).
- Copy history is stored in `%APPDATA%\CardPull\history.json` (up to 50 most recent records).
- Pass `CardPull.exe --minimized` to start directly in the system tray without opening the main window (also used by the Windows startup option).

## Build from source

### Prerequisites (Windows x64 GNU)

- Rust toolchain targeting `x86_64-pc-windows-gnu` and MinGW-W64 `gcc`
- Node.js 22 and npm
- Microsoft Edge WebView2 Runtime (preinstalled on modern Windows 10/11)

### Compile and test

If your workspace path contains spaces, point `CARGO_TARGET_DIR` to a path without spaces so MinGW `windres` runs cleanly:

```powershell
git clone https://github.com/Aydrz/cardpull.git
cd cardpull

$env:CARGO_TARGET_DIR = "C:\temp\cardpull-target"

# Install frontend dependencies
npm.cmd install

# Run 22 Rust unit tests and 8 frontend tests
cargo test -p cardpull-core
npm.cmd test

# Build frontend and compile the single executable CardPull.exe
npm.cmd run build
cargo build --release -p cardpull --bin CardPull
Copy-Item "C:\temp\cardpull-target\release\CardPull.exe" ".\CardPull.exe" -Force
```

To regenerate all application icon sizes after editing `src/assets/cardpull-logo.svg`, run `npm.cmd run icons`.

## License

Released under the [MIT License](LICENSE).
