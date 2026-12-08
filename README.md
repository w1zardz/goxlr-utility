## `w1zardz/goxlr-utility` — Windows-Optimized & Hardened Fork

MIT-licensed fork of [`GoXLR-on-Linux/goxlr-utility`](https://github.com/GoXLR-on-Linux/goxlr-utility) focused on Windows USB/KVM reliability, low idle CPU/RAM footprint, audio fixes, and local API security (fully compatible with `goxlr-utility-ui`, `goxlr-client`, and `MSI DeskSwitch`).

### Key Improvements Over Upstream `v1.2.4`
- **Windows TUSBAudio FFI, warm-restart & KVM stability (`usb/src/device/tusb/`, `daemon/src/primary_worker.rs`):** fixed stack `Vec` header corruption UB in `event_loop`, fixed `&u64 → *mut u32` UB in Win32 PnP enumeration, added `read_len <= buffer.len()` & release-mode USB payload length checks, RAII `CloseHandle` / `DeviceHandle::drop`, full `REG_MULTI_SZ` interface-list change detection for KVM reconnects, warm-restart probe (`is_device_initialised`) that skips audio endpoint teardown when restarting the daemon so OBS/Discord/browsers stay connected, non-blocking `spawn_blocking` device attach with progressive retry (`1s → 2s → 5s → 10s`) + early-input buffering, and eliminated the 100% CPU busy-spin in `await_data()` using `sync_channel` + `recv_timeout`.
- **32× lower Windows idle CPU & 70%+ fewer threads (`daemon/`, `launcher/`):** replaced per-second `sysinfo::ProcessRefreshKind::everything()` scans with zero-alloc Win32 `CreateToolhelp32Snapshot` in `spawn_blocking` (5 s interval), bounded Tokio (`worker_threads = 2`) and Actix (`workers(2)`, `shutdown_timeout(2)`), fixed disconnected WebSocket task leaks, adaptive `update_sleep` (`50 ms` active / `250 ms` idle), skipped JSON tree diffing when 0 WebSocket clients are subscribed, fixed `ignore_list` growth, and replaced the 50 Hz tray timer + `HICON` leak.
- **Data safety, snapshots, diagnostics & CLI Mic Lab (`profile/`, `daemon/`, `client/`, `audio/`):** crash-safe atomic file writes (`profile/src/atomic.rs`) for profiles, mic profiles, and settings without pre-deleting targets; `settings.json.bak` auto-recovery on corruption; versioned profile/mic-profile snapshots (`backups/snapshots/`, last 20 copies); startup diagnostic reports on fatal error; CLI **Mic Lab** (`goxlr-client microphone level-test --duration 10 --interval 50`) for P10/P50/P95/headroom/gate calibration; clamped `to_i24` peaks + RAII `ProducerGuard` in `audio/src/recorder.rs`; fixed rapid sampler `PlayNext` restarts (`#273`), cached encoder/fader-hold sync (`#270`/PR `#271`), corrupt mic-profile backup restore, `NewMicProfile` apply, Mini EQ bounds, `RecoverDefaults` worker exit, and glob escaping.
- **macOS 26 Tahoe CoreAudio discovery (`daemon/src/platform/macos/core_audio.rs`):** preserves legacy `IOAudioEngine` VID/PID discovery and adds a verified CoreAudio HAL fallback for macOS Tahoe's user-space `usbaudiod` driver (strictly matching physical USB `TC-Helicon` `GoXLR` / `GoXLR Mini` while excluding aggregate devices), so a single codebase supports both Windows PC and Apple Silicon MacBook over USB-KVM without separate patches.
- **Local HTTP, WebSocket & Windows IPC security (`daemon/src/servers/`, `events.rs`, `firmware/`):** Windows named pipe (`\\.\pipe\goxlr.socket`) locked via SDDL to current user + SYSTEM (blocking network & other local users); blocked arbitrary command execution via `SetActivatorPath` / `Activate` (restricted to `goxlr-utility-ui`); enforced exact loopback/same-host/`file://` `Origin` & CORS validation; capped `/firmware-upload/{serial}` at 64 MiB and required explicit confirmation for user-uploaded firmware; blocked path traversal across firmware upload, profiles, mic profiles, presets, and samples.
- **Automated GoXLR Ecosystem Monitor & 96-Fork Audit:** tracks upstream commits/releases/issues/PRs, active forks across **all branches**, companion/competitor repositories, and firmware/driver feeds via [`scripts/monitor_ecosystem.py`](scripts/monitor_ecosystem.py), [`scripts/Monitor-GoXlrEcosystem.ps1`](scripts/Monitor-GoXlrEcosystem.ps1), and [`.github/workflows/ecosystem-monitor.yml`](.github/workflows/ecosystem-monitor.yml) → [`docs/ECOSYSTEM-REPORT.md`](docs/ECOSYSTEM-REPORT.md) & [`docs/FORKS-AUDIT.md`](docs/FORKS-AUDIT.md).
- **Engineering rules:** see [`AGENTS.md`](AGENTS.md) and [`CLAUDE.md`](CLAUDE.md).

### Verified Windows Benchmarks (`i9-14900KF`, GoXLR Driver `5.57.0.26390`)

| Metric | Stock `v1.2.4` | This Fork (`--release`, thin LTO) |
|---|---:|---:|
| Idle CPU (per 5 s, 10 s avg) | `500.0 ms` (`10.0%` core) | **`15.6 ms`** (`0.31%` core, **32× lower**) |
| Threads | `74` | **`21`** (`−71.6%`) |
| Private RAM | `18.20 MB` | **`7.14 MB`** (`−60.8%`) |
| Working Set RAM | `33.50 MB` | **`26.17 MB`** (`−21.9%`) |
| Kernel Handles | `450` | **`327`** (`−27.3%`) |
| `goxlr-daemon.exe` size | `23.49 MB` | **`18.48 MB`** (`−21.3%`) |

---

[![Support Server](https://img.shields.io/discord/1124010710138106017.svg?label=Discord&logo=Discord&colorB=7289da&style=flat)](https://discord.gg/BRBjkkbvmZ)
[![GitHub tag (latest SemVer pre-release)](https://img.shields.io/github/v/tag/goxlr-on-linux/goxlr-utility?label=Latest)](http://github.com/goxlr-on-linux/goxlr-utility/releases/latest)
![GitHub Workflow Status (with event)](https://img.shields.io/github/actions/workflow/status/goxlr-on-linux/goxlr-utility/build.yml)

## GoXLR Configuration Utility

An unofficial tool to configure and control a TC-Helicon GoXLR or GoXLR Mini on Linux, MacOS and
Windows. [Click Here](https://discord.gg/BRBjkkbvmZ) to join our discord!

## Features

* Full control over the GoXLR and GoXLR Mini (Similar to the official App)
* Compatibility with profiles created by the official application
* An accessible UI designed to work well with Assistive Technologies
* Remote Access. Control your GoXLR from another computer on your network
* A Sample 'Pre-Buffer'. Record audio from before you press the button
* Exit Actions, including saving profiles and loading other profiles / lighting
* Multiple Device Support. Run more than one GoXLR on one PC
* A CLI and API for basic or advanced scripting and automation
* Streamdeck Integration (
  through [The StreamDeck Repository](https://github.com/FrostyCoolSlug/goxlr-utility-streamdeck))

## Downloads

Downloads are available on the [Releases Page](https://github.com/GoXLR-on-Linux/goxlr-utility/releases/latest) under
the
'Assets' header, we currently provide the following files:

* `.exe` files, usable on Windows<sup>1</sup>
* `.pkg` files, usable on MacOS, both Intel and M1 based packages are available<sup>2</sup>
* `.deb` files, usable on Debian based systems (Ubuntu, Mint, Pop!_OS, etc)
* `.rpm` files, usable on Redhat based systems (CentOS, Fedora, etc)

### OS / Distro Specific Notes

* If you are running Ubuntu 24.04 or a derivitive (such as Linux Mint), please review
  [this issue](https://github.com/GoXLR-on-Linux/goxlr-utility/issues/221)
* If you're running the Mix 2 firmware and are seeing UCM errors, please
  review [this issue](https://github.com/GoXLR-on-Linux/goxlr-utility/issues/223)
* Arch users can install the `goxlr-utility` package from [AUR](https://aur.archlinux.org/packages/goxlr-utility)
* Fedora Atomic or Bazzite users please check the instructions
  [here](https://github.com/GoXLR-on-Linux/goxlr-utility/wiki/Fedora-Atomic-&-Bazzite)
* Windows users can also aquire the GoXLR Utility via `winget`

<sup>1</sup> Windows requires the official device drivers provided by TC-Helicon. If you have the official app
installed you don't need to do anything, otherwise download the latest drivers from 
[here](https://utility.frostycoolslug.com/update-site/drivers/TC-Helicon_GoXLR_Driver_5.57.zip).


<sup>2</sup> MacOS support is still somewhat experimental, and the package may conflict with the existing
GoXLR-MacOS project as they attempt to do the same thing in certain situations.

## Integrations

* [twitchat](https://twitchat.fr/) - Activate and change GoXLR settings based on twitch bits / donations (Thanks Durss!)
* [MacroGraph](https://www.macrograph.app/) - A visual programmer for Streamers. (Thanks JDUDE!)
* [OBS Fader Sync](https://github.com/parzival-space/obs-goxlr-fader-sync-plugin) - An OBS plugin to sync pre-mix
  volumes to fader volumes (Thanks parzival!)
* [Home Assistant](https://github.com/timmo001/homeassistant-integration-goxlr-utility) - A plugin that lets you tie the
  GoXLR into your home automation (Thanks timmmo!)

## Getting Started

Once installed, you can launch the Utility using the `GoXLR Utility` item in your Applications Menu, this will launch
the utility and configuration UI. The UI will then be accessible via the system tray icon, or (if you don't have a tray)
by re-running the `GoXLR Utility` menu item.

If you're running on Linux, a first configuration step should be to enable `Autostart on Login` via System -> Settings.
Windows users will get the choice during installation. If you change your mind, you can change the setting.

If you want to import your profiles from the official app, simply click on the folder icon in the top right of the
relevant profiles pane (either Main or Mic) which will open the directory in your file browser. Copy the profile across
from the Official App's directory (normally `Documents/GoXLR`) and they'll appear in the util ready to load, simply
double click them.

If you're setting up from scratch, the best place to start is configuring your microphone. Head over to the `Mic` tab
and hit `Mic Setup` to configure your microphone type and gain. It may be easier to configure if you first set your
Gate Amount to 0, then reconfigure it once your mic is working. Once done, go explore the UI!

## The UI

The Utility's UI is web based and served directly from the utility to your web browser of choice (if configured, it
can also be served to a web browser on another computer). The Utility also provides an 'Application' which wraps the
web UI into a dedicated app. If you're using the Utility on Windows this option is presented to you during install.
The UI design was modelled around the official application in an attempt to provide a familiar interface for those
moving from Windows to other platforms, rather than forcing people to learn a new configuration paradigm.

![image](https://github.com/GoXLR-on-Linux/goxlr-utility/assets/574943/8f14bd2c-e67a-42e5-bd9f-b3cb367e171d)

If you're running on Linux, the 'Application' isn't provided as part of the base utility installation. If you'd
prefer to use it, check out the [GoXLR UI Repository](https://github.com/frostyCoolSlug/goxlr-utility-ui/), which
provides various builds for distributions. Once installed, you should be able to go to System -> Utility Settings
and change the UI Handler there.

## Building

Build instructions and other useful information can be found on the
project's [wiki](https://github.com/GoXLR-on-Linux/goxlr-utility/wiki/Compilation-Guide).
While it's a little sparse at the moment, over time it should grow, and requests / feedback are always welcome!

## Disclaimer

This project is also not supported by, or affiliated in any way with, TC-Helicon. For the official GoXLR software,
please refer to their website.

In addition, this project accepts no responsibility or liability for use of this software, or any problems which may
occur from its use. Please read the [LICENSE](https://github.com/GoXLR-on-Linux/goxlr-utility/blob/main/LICENSE) for
more information.
