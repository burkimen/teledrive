# TeleDrive

**Turns your Telegram account into a real drive on your PC.**

TeleDrive mounts Telegram's cloud storage as a drive letter in Windows Explorer.
Every file you drop on the drive is uploaded to your Telegram account and read
back from there. No extra storage purchase required.

Türkçe belge: [README.md](README.md)

---

## What it does

- **A real drive:** our own file system engine on top of WinFsp makes `T:` an
  ordinary disk in Explorer, reporting 1 PB of capacity.
- **Real Telegram:** connects straight to Telegram over MTProto — no relay
  server, no cloud broker, no account sharing.
- **On-demand download:** a file that is not cached still shows up in the
  listing; opening it pulls it from Telegram. The local folder is a cache, not
  the archive.
- **Folders:** subfolders are created and their paths are preserved in Telegram.
- **Cache limit:** 10 GB by default. When the limit is exceeded the oldest files
  leave the disk while their Telegram copies stay.
- **Self-update:** the new version is downloaded in the background, verified with
  SHA-256 and installed with one click. Updating never signs you out.
- **Turkish and English UI:** add a locale file to add a language.

## The drive

The drive is mounted by **our own** file system engine over the WinFsp kernel
driver (`src-tauri/src/native/`). Windows treats it as a normal disk: copy, cut,
delete, rename, create folder, drag and drop all work.

Opening a file that is not cached downloads it; writes land in the local cache
first and the sync moves them to Telegram. If the engine crashes, the mounted
drive keeps working.

WinFsp must be installed. If it is missing, the app offers to install it from
**Settings → Drive**.

## Install

Download `TeleDrive_x.y.z_x64-setup.exe` from the
[latest release](https://github.com/burkimen/teledrive/releases/latest) and run it.

- The installer targets your **user profile** (`%LOCALAPPDATA%\TeleDrive`) and
  does not require administrator rights, which is what allows silent updates.
- For portable use a single file is enough: `TeleDrive.exe`.
- WinFsp is not bundled; the app points you to it when needed.

## First sign-in

1. Open the app. The QR code appears **on its own**; no button to press.
2. Scan it from your phone: Telegram → Settings → Devices → Link Desktop Device.
3. Confirm on the phone. The app polls every two seconds and completes the login
   by itself.
4. If two-step verification is enabled, a password screen appears. Enter your
   **Two-Step Verification** password, not your Telegram account password; your
   hint is shown on screen.

If you prefer, the **Phone + Code** tab does the same job.

> Telegram's QR code lives for 30 seconds. The app never replaces a code before
> it expires and remembers recent codes, so the code cannot die under your finger
> while you approve it.

## Device name and application identity

Telegram's device list shows two fields: the **app name** (derived from api_id)
and the **device name**. TeleDrive sends `TeleDrive` as the device name.

For the app name to read `TeleDrive` as well you need your own `api_id` /
`api_hash` pair. Those values are **never compiled into the source**; they live
only on your machine:

```
%APPDATA%\TeleDrive\api.json
{
  "api_id": 12345678,
  "api_hash": "0123456789abcdef0123456789abcdef"
}
```

A missing or malformed file falls back to the built-in default; the app never
fails to start because of it. Which identity is in use is written to the log:

```
Telegram kimliği: api.json (özel)
Telegram kimliği: varsayılan 2040
```

You can create your own identity at [my.telegram.org](https://my.telegram.org) →
*API development tools*. Changing the identity invalidates the current session,
so one more sign-in is required.

## Updates

The app checks GitHub at start-up and every 30 minutes. When a new version
exists it downloads the installer **in the background** and verifies it with
SHA-256; nothing is interrupted while that happens.

A small badge appears in the corner: `v3.9.0 ready · Install`. It never blocks
your work. On **Install** the order is fixed:

```
drive unmounted → engine stopped → main process exits
→ silent install → new version starts
```

If the install fails, the previous version is restarted; no half-finished state
is left behind. **Updating does not sign you out.**

From a terminal:

```bash
Teledrive.exe update status      # current state
Teledrive.exe update check       # check and download
Teledrive.exe update apply       # install what was downloaded
```

## Data and cache

Local folder: `%USERPROFILE%\TeleDriveVirtual`. Anything you drop there is
uploaded automatically.

Deleting that folder is not data loss: the listing comes from the index stored in
Telegram and files return as they are opened. Measured: with a 237 MB archive
deleted entirely, the drive opened in **3.5 seconds** and the full cache refilled
in about two minutes.

The cache limit is set in **Settings → General**. When it is exceeded the oldest
files leave the disk; their Telegram copies stay.

## Transfer visibility

For large files the remaining time and current speed appear on the overview. If
Telegram rate-limits the client (`FLOOD_WAIT`) the transfer is not dropped; the
requested delay is honoured and the transfer retried.

Files that cannot be transferred do not vanish quietly: the **failure ledger**
names each file and the reason, and survives restarts.

## Gateway engine

The window is only a shell. The Telegram session and the virtual drive live in a
background **gateway** process. Closing the window does not stop the engine: the
drive stays mounted and syncing continues. The tray icon brings the window back.

```bash
Teledrive.exe gateway status                 # is it running
Teledrive.exe gateway stop --allowed-yes     # unmount, sign out, stop
```

Without `--allowed-yes` the shutdown is refused: leaving a mounted drive behind
silently risks data loss. The order is always the same — the drive is unmounted
first, the session is closed second.

If the engine dies the shell recovers within ten seconds; the stale record is
cleared and a single process remains.

## Diagnostics

```bash
Teledrive.exe qr-diag          # where the QR sign-in gets stuck
Teledrive.exe update status
```

`qr-diag` prints three lines: token export, an unapproved import and a
deliberately broken import. That separates an identity problem from a code
problem.

Logs: `%APPDATA%\TeleDrive\logs\`.

## Development

```bash
npm install
npm run build          # front end
cd src-tauri
cargo test             # engine tests
cargo build --release  # application
```

### Project layout

```
src/
├── components/     UI parts (icon, modal, tabs, update badge)
├── views/          Pages and settings panels
├── state/          Engine, auth and update state
├── i18n/           Central i18n + locales/
├── theme/          Central theme system + palettes
├── styles/         Structural CSS (colours come from the theme)
└── format/         Formatting helpers

src-tauri/src/
├── engine/         Telegram engine (auth, sync, cache, manifest, identity)
├── native/         WinFsp file system engine (11 files, one job each)
├── gateway/        HTTP surface of the background engine
├── update/         Version check, download, safe hand-over
└── virtual_tree.rs Virtual folder tree
```

No file exceeds 300 lines; every module has a single responsibility. No
user-owned secret is ever written into the source.

### Adding a language

Drop `{code}.json` into `src/i18n/locales/`. The first key must be `_label`
(the name shown in the language menu). Nothing else changes.

### Adding a theme

Add a palette object to `src/theme/palettes.js`. Components never hard-code a
colour; everything comes from CSS variables.

## Licence

MIT — [LICENSE](LICENSE)
