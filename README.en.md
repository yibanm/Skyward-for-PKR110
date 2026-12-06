![Skyward Recovery](assets/hero.jpg)

# Skyward for PKR110

English | [简体中文](README.md)

Skyward is a recovery written in Rust, from scratch. This repository builds an image only for the OnePlus Ace 5 Pro (PKR110) on `PKR110_16.0.5.701(CN01)`.

> **Status: physical-device testing on the PKR110 is incomplete.** GitHub Actions has completed compilation, automated tests and image packaging. That does not confirm that the image boots or that its features work on the phone. See [Not implemented and not yet verified](#not-implemented-and-not-yet-verified).

<p align="center">
  <img src="assets/home.png" width="30%" alt="Home">
  <img src="assets/settings-dark.png" width="30%" alt="Settings in dark mode">
  <img src="assets/time-zone.png" width="30%" alt="Time zone">
</p>

## Android interface preview

`preview-android/` builds an installable `0.5.1-preview.9` APK using the existing lock icon. JNI runs this project's Rust `skyward-ui::App`, sharing the Recovery's MIUI-style pages, MiSans fonts, icons, keyboard and touch handling. Navigation, edge-back gestures, virtual button order, sliders, inputs, swipe confirmation and module state are interactive.

Recovery operations use fixture state and the file manager is confined to an app sandbox. Android runs a real read-only MCP HTTP service with system clipboard, sharing, text configuration export, and a computer connection page with copy and download controls. Root is not required. Separate `arm64-v8a` and `armeabi-v7a` APKs are built. See the [preview project instructions](preview-android/README.md).

Clearing passwords and destructive actions require confirmation, followed by password verification when configured. Device customization contact details appear below the About avatar. The MCP menu can copy the configuration or export it to the primary user's Download folder. Android reports the actual filename if an earlier installation already used `skyward-mcp.txt`. The APK also offers Android system sharing. File, sort and capture menus open immediately. Open Settings → Logs or tap Export logs in an error dialog to save a diagnostic report to the phone's Download folder.

This preview adds an independent operation password, Wi-Fi deletion confirmation, backup long-press sharing and deletion, yellow favourite markers, a dedicated favourites page, a “Do not show again” notice option, and floating capture animations. “Support my work” below the About-page avatar opens the supplied appreciation code. New pages reuse the Recovery UI. Time, battery and charging state come from Android.

Brightness defaults to 10%, and the floating capture ball starts enabled and supports fast dragging without a long press. New operation passwords require six digits, offer an eye control, and return after a successful save. “Forgot password?” appears only when an existing password is being verified and opens Settings. The confirmed “Reset all settings” action clears credentials and preferences while preserving files, partitions, modules and backups. Android and Recovery share this flow.

MCP exposes 18 status queries. The page inventory classifies risk separately; destructive operations are never classified as read-only or offered for remote execution. Long-press editing changes the actual endpoint and key, and explicit edits persist. Export the active configuration to the phone's Download folder or download it on the computer connection page. Android and Recovery keep separate configurations.

See the [preview verification record](preview-android/README.md#本次产物与验收). Sandbox testing does not verify ARM hardware execution or Recovery boot.

## Features

### Dual boot

![One phone holds two systems](slides/en/out/01-dual-boot.png)

![A switch rewrites only two partitions](slides/en/out/02-dual-boot-partitions.png)

How a second system is packaged and started is in
[How dual boot works](#how-dual-boot-works).

### Decryption

![Decrypt data with the screen lock](slides/en/out/03-decrypt.png)

The recovery first tries to open the data partition in the background, and shows the decrypt page when manual input is needed. The page can remember the screen lock in `/metadata/skyward/unlock`, readable by root alone. The next start tries it automatically; a saved lock that no longer works is deleted before asking for input. A Security section in Settings removes the saved lock.

### Installing

![Four kinds of packages from three places](slides/en/out/04-install.png)

Install scripts get `7za` and `zstd`, which ROMs with a super image compressed by
zstd use to flash it, and an `unzip` whose `-p` streams the image as it reads it.
They also get `avbctl` and `resetprop`, to turn off verified boot's checks and to
read and set properties.

A partition image is told by what it holds. Images of boot, init_boot,
vendor_boot, recovery, dtbo, vbmeta and of a whole super each go to their own
partition. One that holds an erofs, ext4 or f2fs filesystem goes to any logical
partition the running slot has in super, which is first made as large as the
image, as fastbootd makes it. An image that tells nothing of itself goes to the
partition its file is named after, as `modem.img` goes to modem, where the phone
has that partition in both slots or as a logical one in super. An image in the
sparse format is expanded as it is written. While a system update waits to be
merged, super and the logical partitions in it are not flashed.

### Online updates

![Update the system and Skyward online](slides/en/out/05-updates.png)

### Backup and restore

![Back up the system, apps, photos and IMEI](slides/en/out/06-backup.png)

### File manager

![Manage the phone's files in Skyward](slides/en/out/07-files.png)

### Terminal

![Run a root shell right on the phone](slides/en/out/08-terminal.png)

### Root modules

Once the data partition is decrypted, the modules of the root solution the system runs (Magisk, KernelSU or APatch, with the forks of KernelSU — SukiSU among them — read as KernelSU) are managed here: turned on and off, marked for removal, installed from a zip, or all turned off at once when a module keeps the system from starting.

Installing follows ksud's own steps: the zip is unpacked (`META-INF` left out, and only the script where it says `SKIPUNZIP=1`), the files are given the bits and the SELinux label the installers give them (`u:object_r:system_file:s0`, with `system/bin` and `system/xbin` owned by the shell, and `system/vendor` labelled `vendor_file`), the module's script runs in the busybox the solution carries (`/data/adb/ksu/bin/busybox`, or Magisk's) with `MODPATH`, `ZIPFILE`, `ARCH` and `API`, `KSU` or `MAGISK_VER` in its environment and the `ui_print`, `abort` and `set_perm` functions it expects, and what it asks to replace or remove is marked as that solution marks it — a `.replace` file for Magisk, an overlay's opaque folder for APatch, nothing for KernelSU's mount — before the module goes into `modules/`. A module that fails leaves nothing behind, and the modules of old with an `install.sh` install too.

### Connecting a computer

![Move files and flash partitions over USB](slides/en/out/09-computer.png)

The recovery offers read-only MCP diagnostics over LAN Streamable HTTP and USB ADB stdio. Open **Settings > Debugging > MCP** after joining Wi-Fi to enable the LAN service and see its address and temporary access key. The phone's Copy client configuration button puts a complete `mcpServers.skyward` JSON object on the Recovery clipboard. The computer connection page copies the complete configuration to the system clipboard using the current address and entered key; separate address/key buttons and a connection test remain available. See the [MCP guide](docs/en/mcp.md).

### Wiping data

![Every choice says what it wipes](slides/en/out/10-wipe.png)

### Replacing the stock recovery

![Skyward does what the system asks](slides/en/out/11-requests.png)

### Search

![Type a few letters to find a feature](slides/en/out/12-search.png)

### Advanced

![When something breaks, fix it here first](slides/en/out/13-tools.png)

### About phone

![Check battery health and charge cycles](slides/en/out/14-specs.png)

### Other features

- Reboot to system, recovery, fastboot, bootloader or EDL, and switch slots
- Light and dark themes
- Choose gestures or virtual buttons under Settings > Navigation, then choose button placement on its own page. Keyboards and bottom action bars reserve space for navigation.
- Enable the blue capture shortcut in Settings. Tap for screenshots or 10 fps GIF recording. Long-press to drag, then release in the red bottom area to remove it.
- GIF recordings use up to 720 pixels of width, preserve aspect ratio and use a 256-color palette. Stop recording from the shortcut to save alongside PNG screenshots in DCIM/Screenshots. Turning off the screen or removing the shortcut ends recording. Captures wait in recovery memory while storage is locked, then move to the same folder after unlocking.
- Wi-Fi credentials are saved only when Remember joined networks is enabled, which defaults to off. Turning it off clears saved records. Credentials are stored in clear text in the root-only recovery settings file.
- The file manager starts at /storage/emulated/0/, with a switch to /, folder favourites and name, size, modified-time and file-type sorting in both directions.
- 15 languages: 简体中文, 繁體中文, English, Türkçe, Русский, Українська, Español,
  Português (Brasil), Bahasa Indonesia, Tiếng Việt, Deutsch, Français, Italiano,
  Polski and 日本語. Skyward starts in the system's language where it speaks it,
  and in English otherwise

### Without a system

![Skyward starts even without a system](slides/en/out/15-no-system.png)

## Build target in this repository

| Device | Firmware used | Status |
| --- | --- | --- |
| OnePlus Ace 5 Pro | PKR110_16.0.5.701(CN01) (ColorOS 16 / Android 16) | Image built; not tested on the phone |

### Theoretical compatibility references

These are devices the top-level Skyward upstream lists as supported. They are compatibility references only; this repository does not build images for them, and they do not show that PKR110 has been tested.

| Device | Upstream system version | Android version |
| --- | --- | --- |
| Xiaomi 17 Ultra | OS4.0.4.0.XPACNXM | Android 17 |
| Xiaomi 13 Ultra | OS3.0.308.0.WMACNXM | Android 16 |
| REDMI K60 Pro | OS4.0.0.24.XMKCNXM | Android 17 |

## Installing Skyward for PKR110

Skyward needs an unlocked bootloader. Download the `.img` and `SHA256SUMS` from
[Releases](https://github.com/yibanm/Skyward-for-PKR110/releases). GitHub normalizes parentheses to periods in the downloaded filename while
keeping them in the displayed asset label. If your download ends in `.CN01.img`,
rename it to the parenthesized filename below before checking it.
After checking the image, flash it to the recovery partition of the slot the
phone runs from while the phone is in fastboot mode:

```sh
sha256sum -c SHA256SUMS
fastboot flash recovery "skyward-v0.5.1-hummer-PKR110_16.0.5.701(CN01).img"
fastboot reboot recovery
```

Afterwards Skyward updates itself over Wi-Fi from its newest release, on the
Skyward update page in Settings; a newer `.img` also installs directly from its own
Install page. With **Flash Skyward again** on, a system update or zip that writes
over the recovery partitions gets Skyward back in them.

adb in Skyward is a root shell that needs no authorization on the phone: anyone
with the phone and a cable can reach its storage while it is in recovery.

## Not implemented and not yet verified

### Not implemented

No PKR110-specific feature gap has been confirmed so far. Any confirmed missing feature will be listed under the corresponding release; this does not mean that existing features have all been adapted or tested.

### Not yet verified on a physical phone

- Whether the image boots on the PKR110, and whether the display, touch and vibration work.
- ColorOS 16 data decryption, remembered credentials and file access.
- Wi-Fi, USB file transfer and adb behavior in recovery.
- Partition discovery, backup and restore, root-module management, slot switching and dual boot.
- The initial fastboot flash, installing an `.img` from recovery and Skyward's online update.

Each item needs testing on a PKR110. So far, only CI checks and image building have been confirmed.

## Latest release

### v0.5.1

**Target device and system version**

- OnePlus Ace 5 Pro (PKR110): `PKR110_16.0.5.701(CN01)`, ColorOS 16 / Android 16.

**Theoretical compatibility references**

These are upstream-supported devices and versions. They are references only; this repository does not build images for them, and they do not indicate that PKR110 has been tested.

| Device | Upstream system version | Android version |
| --- | --- | --- |
| Xiaomi 17 Ultra | OS4.0.4.0.XPACNXM | Android 17 |
| Xiaomi 13 Ultra | OS3.0.308.0.WMACNXM | Android 16 |
| REDMI K60 Pro | OS4.0.0.24.XMKCNXM | Android 17 |

**Changes**

- Added a OnePlus Ace 5 Pro build based on the stock recovery image from `PKR110_16.0.5.701(CN01)`.
- Added LAN Streamable HTTP diagnostics with temporary Bearer keys and a computer connection page, alongside USB ADB stdio.
- Fixed diagonal movement stealing left- and right-edge back swipes while retaining vertical scrolling from the edges.
- Added an MCP entry under Settings → Debugging, a gesture/virtual-button switch and a left/right Back-button layout choice.
- Changed the maintainer credit on the About page to RichKobe; the recovery remains named Skyward.
- Kept the parentheses in `PKR110_16.0.5.701(CN01)` in the image filename. Published the uncompressed `.img` and SHA-256 file; the installer and in-recovery updater handle `.img` directly.
- Pointed the fork, update checks and download links to `Skyward-for-PKR110`.

**Validation:** GitHub Actions lint, automated tests and image build passed; the image has not been tested on a PKR110.

**Not implemented:** No PKR110-specific feature gap has been confirmed so far; any confirmed gap will be listed in its release notes.

**Not yet verified:** Boot, display, touch, vibration, the MCP connection and its status-query tools, virtual-button touch handling, decryption, networking, flashing, backup and restore, slot switching and dual boot on this device.

See the [MCP guide](docs/en/mcp.md) for the computer connection and tools.

## How dual boot works

Dual boot keeps the second system and its boot images in the data partition. See [the dual-boot details](docs/en/dual-boot.md) for the package format, switching flow and recovery behavior. These operations have not been tested on a PKR110.

## Building

The Rust toolchain, stock recovery preparation, image packaging, automated tests and translation preview commands are in the [build guide](docs/en/build.md).

## License

[GPL-3.0-or-later](LICENSE)
