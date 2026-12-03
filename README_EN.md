# TeleDrive

**Turns your Telegram account into a real drive on your computer.**

TeleDrive mounts Telegram cloud storage as a drive letter in Windows Explorer.
Every file you drop on the drive is uploaded to your Telegram account and read
back from it. No extra storage to buy.

Türkçe belge: [README.md](README.md)

---

## What it does

- **A real drive:** WinFsp makes `T:` behave like any other disk in Explorer.
- **Real Telegram:** connects directly over MTProto; there is no relay server.
- **Two sign-in paths:** QR code or phone + code. Two-step verification supported.
- **Smart sync:** the local folder is polled and a single run starts when something changes.
- **Chunked uploads:** files above 2 GB are split automatically and reassembled on download.
- **Turkish and English UI:** add a JSON file to add another language.

## Drive

A letter such as `T:` exposes the local folder as a Windows drive (`subst`).
File operations go through the operating system's own file system, so listing is
instant and the drive keeps working even if the engine stops.

Telegram sync runs in the background: what you drop into the folder is uploaded,
what other devices upload is downloaded.

WinFsp is not required. If you installed it earlier you can remove it.

## Install

Distribution goes through GitHub Releases:

1. Download `TeleDrive.exe` from the Releases page.
2. Double-click it. No installer wizard, no dependencies.
3. The virtual drive needs WinFsp; the drive page starts the installation when missing.

## Usage

1. Open the app.
2. In the **QR Code** tab, scan with your phone: Telegram → Settings → Devices → Link Desktop Device.
3. After approving, press **I scanned it, connect**.
4. If two-step verification is enabled, enter your password.
5. In **Settings → Drive**, pick a letter and press **Mount drive**.

Local folder: `%USERPROFILE%\TeleDriveVirtual`. Files copied there upload automatically.

## Install

Download `TeleDrive_x.y.z_x64-setup.exe` from the
[latest release](https://github.com/burkimen/teledrive/releases/latest). The
installer does not bundle WinFsp; the app points you at it on first launch when
it is missing.

Portable use needs a single file: `TeleDrive.exe`.

## Transfer visibility

The overview shows live speed and remaining time for large files. If Telegram
rate-limits the account (`FLOOD_WAIT`) the transfer does not fail: it waits for
the requested pause and retries.

Files that could not be transferred do not disappear silently: the **failure
ledger** lists what failed and why, and survives restarts. The files stay on
disk and are retried on the next sync.

## Gateway engine

The window is only a shell. The Telegram session and the virtual drive live in
a background **gateway** process. Closing the window does not stop the engine:
the drive stays mounted and sync keeps running. Reopen from the tray icon.

Control the engine from a terminal:

```bash
Teledrive.exe gateway status                 # is it running
Teledrive.exe gateway stop --allowed-yes     # unmount, sign out, stop
```

Without `--allowed-yes` the shutdown is refused: leaving a mounted drive behind
risks data loss. The order is always the same: unmount first, then sign out.

While the engine is down the interface says so in a red banner and restarts it
with one button.

## Development

```bash
npm install
npm run build          # interface
cd src-tauri
cargo test             # engine tests
cargo build --release  # application
```

### Project layout

```
src/
├── components/     UI parts (icon, modal, tabs)
├── views/          Pages and settings panels
├── state/          Engine and authentication state
├── i18n/           Central translation system + locales/
├── theme/          Central theme system + palettes
├── styles/         Structural CSS (colours come from the theme)
└── format/         Formatting helpers

src-tauri/src/
├── engine/         Telegram engine (auth, sync, cache, manifest)
├── virtual_tree.rs Virtual folder tree
└── winfsp_fs.rs    WinFsp file system
```

### Adding a language

Drop `{code}.json` into `src/i18n/locales/`. The first key must be `_label`
(the name shown in the language menu). Nothing else changes.

### Adding a theme

Add a palette object to `src/theme/palettes.js`. Components never write a
colour directly; everything reads from CSS variables.

## License

MIT — [LICENSE](LICENSE)
