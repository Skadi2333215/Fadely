<div align="center">

<img src="assets/Fadely.png" width="96" alt="Fadely">

# Fadely

**Capture. Paste. Disappear.**

Temporary screenshots for Windows 11: the image goes to your clipboard, and the file deletes itself after 60 seconds by default (adjustable from 15 seconds to 10 minutes).

English · [简体中文](README.zh-CN.md)

[![Download](https://img.shields.io/badge/Download-v1.2.7_x64-0078D4?logo=windows11)](https://github.com/Skadi2333215/Fadely/releases/latest)
![Platform](https://img.shields.io/badge/Platform-Windows_11_x64-informational)
![Rust](https://img.shields.io/badge/Rust-stable-orange?logo=rust)

<a href="https://cdn.jsdelivr.net/gh/Skadi2333215/Fadely@fbbff74ef5f345cb83d100b7ead4b819c13f786d/docs/demo/Fadely.mp4"><img src="docs/demo/preview.gif" width="720" alt="Fadely demo showing Windows screen capture and paste into an Agent chat"></a>

**[Watch the 39-second demo · Mandarin narration](https://cdn.jsdelivr.net/gh/Skadi2333215/Fadely@fbbff74ef5f345cb83d100b7ead4b819c13f786d/docs/demo/Fadely.mp4)** · [Download MP4](https://github.com/Skadi2333215/Fadely/raw/main/docs/demo/Fadely.mp4)

</div>

---

Share errors, UI details, or before-and-after screenshots with your AI agent. Fadely cleans up the local files automatically.

## Features

- **Native capture**: uses the built-in Windows snipping UI and copies the result to the clipboard.
- **Self-cleaning**: saves a PNG to the system Screenshots folder and deletes it after 60 seconds by default (adjustable from 15 seconds to 10 minutes).
- **Leaves normal screenshots alone**: regular Windows screenshots work as before. Fadely only manages files it created.
- **Quiet**: no main window, just a tray icon. No file scanning, no clipboard history monitoring. Fadely contacts GitHub only when you check for updates.
- **Follows system theme**: installer, uninstaller and tray panel adapt to light and dark mode.

## Screenshots

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/v1.2.6/en/install-dark.png">
    <img src="docs/v1.2.6/en/install.png" width="56%" align="middle" alt="Installer">
  </picture>
  &nbsp;
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/v1.2.6/en/tray-dark.png">
    <img src="docs/v1.2.6/en/tray.png" width="38%" align="middle" alt="Tray menu with default settings">
  </picture>
</p>

<details>
<summary>View shortcut settings and uninstall confirmation</summary>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/v1.2.6/en/shortcut-dark.png">
    <img src="docs/v1.2.6/en/shortcut.png" width="45%" align="middle" alt="Shortcut settings">
  </picture>
  &nbsp;
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/v1.2.6/en/uninstall-dark.png">
    <img src="docs/v1.2.6/en/uninstall.png" width="49%" align="middle" alt="Uninstall confirmation">
  </picture>
</p>

</details>

## Quick start

1. Download and run the [installer](https://github.com/Skadi2333215/Fadely/releases/latest). It installs per user and starts at sign-in by default; you can turn that off during setup.
2. Press **Ctrl + Shift + S** to select a region, or choose "Temporary screenshot" from the tray menu. Press Esc to cancel.
3. Press **Ctrl + V** to paste.
4. Want to keep it? Rename, move, or edit and save the file before it expires. Copying also works, but the original still expires.

> [!TIP]
> If the shortcut conflicts with another app, change it in the tray menu.

Fadely follows the Windows display language by default. Click **Language** in the tray menu to cycle through System default, 简体中文 and English. Your choice takes effect immediately and is saved.

Left- or right-click the tray icon to change the shortcut, set how long files are kept, toggle capture notifications, hide the tray icon, toggle autostart, check for updates, or quit. When changing the shortcut, press the new combination and click Save to save it, or Esc to cancel. Any key works with a modifier; F1–F24, PrintScreen, Pause and Scroll Lock also work alone. The tray panel supports arrow keys, Tab, Enter and Esc. Updates keep your shortcut and autostart settings. If the tray icon is hidden, launch Fadely again from the Start menu to open the menu. Uninstall from Settings → Apps → Installed apps.

## How deletion works

<details>
<summary>How Fadely makes sure it only deletes its own files</summary>

- Each image has its own timer. On expiry, Fadely checks only the registered original path and verifies file ID, creation/write times and SHA-256 on a single exclusive handle. If they match, the file is deleted directly (not sent to the Recycle Bin). Viewing the image or other metadata-only changes won't cancel cleanup. If identity can't be verified, the file is kept.
- Locked files are retried. On exit, Fadely tries to clean up immediately; files still locked are handled on next launch. After a crash, saved records are reloaded and the original deadlines apply. Time spent in sleep counts toward the retention time.
- Pending records live in `%LOCALAPPDATA%\Fadely\Pending` and contain only file names, expiry times and checksums. If files are still locked when you quit and then uninstall, nothing will clean them up.

</details>

> [!IMPORTANT]
> Cleanup covers only managed files on this PC. The clipboard, Win + V history, pasted content and cloud copies are not managed by Fadely. If your Screenshots folder syncs to the cloud, files may be uploaded before deletion.

## Requirements

- Recent Windows 11 x64
- A Microsoft Snipping Tool version that supports `ms-screenclip` 1.2 results

See the [verification notes](验证记录.md) (Chinese) for tested environments and known limits. Local installers are unsigned, so SmartScreen may warn on first run.

## Building from source

Requires stable Rust for Windows x64, `rc.exe` from the Windows SDK, and Unicode NSIS 3. The MSVC toolchain needs the C++ build tools; the GNU toolchain needs MinGW binutils. With the tools on PATH, run in PowerShell:

```powershell
./build.ps1
```

The script runs tests, builds Release, and writes the installer to `dist/`. After replacing the icon PNG, run `./assets/icon.ps1` to regenerate the ICO.

| Source | Responsibility |
| --- | --- |
| [main.rs](src/main.rs) | Message loop, tray, single instance, timers |
| [capture.rs](src/capture.rs) | Native capture request, result validation, clipboard |
| [lifetime.rs](src/lifetime.rs) | File creation, ownership checks, delete retries, recovery |
| [settings.rs](src/settings.rs) | Global hotkey and sign-in startup |
| [panel.rs](src/panel.rs) | Installer, updater, uninstaller, tray, hotkey and notice panels |
| [installer.nsi](installer.nsi) | Install, update and uninstall script |

## Feedback

[Report a bug](https://github.com/Skadi2333215/Fadely/issues/new?template=bug_report.md) · [Suggest a feature](https://github.com/Skadi2333215/Fadely/issues/new?template=feature_request.md) · [Report a vulnerability privately](.github/SECURITY.md)

## License

[MIT](LICENSE)
