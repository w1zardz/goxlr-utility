# GoXLR Ecosystem Monitor Report

Updated (UTC): `2026-12-19T14:47:29Z`

## Changes Since Previous Run

- Active fork updated: nichtlegacy/goxlr-utility (+61 ahead) — Use native macOS sampler blocks and a lock-free recorder queue with Audio Health counters
- Watched repo updated: nichtlegacy/goxlr-utility (d28375c) — Use native macOS sampler blocks and a lock-free recorder queue with Audio Health counters
- Watched repo updated: CafeConFenix/MegaMixer (85d6f0b) — fix: plugins no longer switched off after PC restart; routing panics no longer close the app (0.3.3)

## Upstream vs Our Fork

- **Upstream:** `GoXLR-on-Linux/goxlr-utility` (`main` @ `86241e4`, 2026-12-08T22:26:32Z): Merge pull request #271 from AnthonyFuller/fix/stale-encoder-states
- **Latest Release:** `v1.2.4` (2026-02-23T23:11:23Z)
- **Our Fork:** `w1zardz/goxlr-utility` — ahead `20`, behind `3`

### Open Upstream PRs

_None._

### Open Upstream Issues

| # | Author | Updated | Comments | Title |
|---:|---|---|---:|---|
| [#274](https://github.com/GoXLR-on-Linux/goxlr-utility/issues/274) | `lexwebb` | 2026-11-19 | 0 | macOS: IPC `GetStatus` slows to 1–4 s after the daemon has run for days (wake from sleep), with ~0% CPU |
| [#273](https://github.com/GoXLR-on-Linux/goxlr-utility/issues/273) | `CatbotTsumi` | 2026-11-14 | 0 | [Windows] Sampler: rapid PlayNext presses are silently dropped near the end of a sample (restart flag ignored during flush) |
| [#265](https://github.com/GoXLR-on-Linux/goxlr-utility/issues/265) | `GameMakerGeorge` | 2026-07-05 | 0 | GoXLR Mini Utility crashes immediately on Windows 10 and Windows 11 |
| [#264](https://github.com/GoXLR-on-Linux/goxlr-utility/issues/264) | `Crazyboyki` | 2026-08-18 | 2 | Audio Choppy and cutting out randomly on windows 11 |
| [#258](https://github.com/GoXLR-on-Linux/goxlr-utility/issues/258) | `FIREXDF` | 2026-05-22 | 0 | Audio stuttering on Nobara Linux 43 |
| [#256](https://github.com/GoXLR-on-Linux/goxlr-utility/issues/256) | `DennisBauer97` | 2026-04-27 | 0 | Equalizer for headphones |
| [#254](https://github.com/GoXLR-on-Linux/goxlr-utility/issues/254) | `StraydogLP` | 2026-04-12 | 1 | no mic monitoring if submixs are enabled |
| [#252](https://github.com/GoXLR-on-Linux/goxlr-utility/issues/252) | `flug` | 2026-05-06 | 6 | macOS: Choppy mic audio and routing issues with GoXLR (Telegram vs Telegram Lite comparison) |
| [#251](https://github.com/GoXLR-on-Linux/goxlr-utility/issues/251) | `VictorHuff` | 2026-04-30 | 1 | Broadcast Stream Mix Channel Recieving No Input |
| [#248](https://github.com/GoXLR-on-Linux/goxlr-utility/issues/248) | `maxurby` | 2026-02-28 | 0 | Error after restarting Mac Book M4 Pro on macOS 26.1 |
| [#246](https://github.com/GoXLR-on-Linux/goxlr-utility/issues/246) | `7JEO` | 2026-02-09 | 0 | cachyos - Mic static when game is in focus |
| [#221](https://github.com/GoXLR-on-Linux/goxlr-utility/issues/221) | `FrostyCoolSlug` | 2026-08-19 | 13 | Ubuntu 24.04 and Linux Mint |

## Driver & Firmware Feeds

| Feed | Details |
|---|---|
| Firmware `stable` | Full `1.4.3.110`, Mini `1.2.1.49` |
| Firmware `beta` | Full `1.5.1.901`, Mini `1.3.1.050` |
| TC-Helicon GoXLR Driver 5.57 (stable) | HTTP `200`, `4278628` bytes, `Wed, 21 Jan 2026 19:08:01 GMT` |

## Active Forks Ahead of Upstream

| Fork | Top Branch | Ahead / Behind | Last Push | Latest Commit |
|---|---|---:|---|---|
| [nichtlegacy/goxlr-utility](https://github.com/nichtlegacy/goxlr-utility) | `macos-virtual-audio` | +61 / -0 | 2026-12-19 | Use native macOS sampler blocks and a lock-free recorder queue with Audio Health counters |
| [Hoax017/goxlr-utility](https://github.com/Hoax017/goxlr-utility) | `feat/streamdeck-official-plugin` | +1 / -0 | 2026-12-16 | feat: support the official TC-Helicon Stream Deck plugin |
| [TheAntVenom/GoXLRGB](https://github.com/TheAntVenom/GoXLRGB) | `goxlrgb` | +25 / -13 | 2026-12-16 | Update the README's pictures for the look picker |
| [powange/goxlr-desk](https://github.com/powange/goxlr-desk) | `main` (+7 more) | +120 / -3 | 2026-12-13 | Merge pull request #14 from powange/release/1.0.3 |
| [sg448/goxlr-utility](https://github.com/sg448/goxlr-utility) | `local-changes` | +38 / -3 | 2026-12-05 | Split this Mac's notes out of the public notes |
| [Anthrasys/GoXLR-Studio](https://github.com/Anthrasys/GoXLR-Studio) | `main` | +4 / -3 | 2026-11-29 | fix(audio): clean SM7B gain-staging, anti-buzz EQ, and balanced studio compressor |
| [7ejal/goxlr-utility](https://github.com/7ejal/goxlr-utility) | `codex/native-mic-eq` (+2 more) | +36 / -3 | 2026-11-21 | Guard profile persistence test against uncached live compressor settings |
| [Yolo-TM/goxlr-utility](https://github.com/Yolo-TM/goxlr-utility) | `feature/fader-paging` (+1 more) | +16 / -3 | 2026-11-20 | Bump Web Content to goxlr-ui 51ae7e4 (Pad Actions, channel names on fader screens) |
| [Crosant/goxlr-utility](https://github.com/Crosant/goxlr-utility) | `fix/macos-coreaudio-device-detection` | +1 / -3 | 2026-11-19 | Fix GoXLR detection for aggregate devices on macOS 26+ |
| [timmo001/goxlr-utility](https://github.com/timmo001/goxlr-utility) | `dependabot/cargo/zip-2.3.0` (+1 more) | +7 / -130 | 2026-11-04 | Bump zip from 2.1.5 to 2.3.0 |
| [MyNamesEMurray/goxlr-utility](https://github.com/MyNamesEMurray/goxlr-utility) | `main` | +15 / -3 | 2026-11-04 | Audit fixes: remove activator RCE, firmware/locale/macOS UI, single instance, timeouts, ranges, tests |
| [DennisBauer97/goxlr-utility-renew](https://github.com/DennisBauer97/goxlr-utility-renew) | `main` (+1 more) | +4 / -3 | 2026-10-22 | Merge pull request #1 from DennisBauer97/claude/jolly-allen-ukq8np |
| [iMAboud/goxlr-utility](https://github.com/iMAboud/goxlr-utility) | `main` (+11 more) | +56 / -3 | 2026-10-17 | . |
| [xThePumaZ/goxlr-utility](https://github.com/xThePumaZ/goxlr-utility) | `macos_26_fix` (+1 more) | +4 / -35 | 2026-10-03 | Fixed recursion which would occur due to adding goxlr devices in create_devices |
| [kajusnau/goxlr-utility](https://github.com/kajusnau/goxlr-utility) | `feat/lighting-off-on-sleep-shutdown` | +2 / -3 | 2026-09-30 | chore: update web content to 02a529d |
| [parzival-space/goxlr-utility](https://github.com/parzival-space/goxlr-utility) | `feature/winget-release-pipeline` (+1 more) | +1 / -632 | 2026-09-18 | added winget publish pipeline |
| [wiifhub/goxlr-utility](https://github.com/wiifhub/goxlr-utility) | `codex/utility-plus-v3-hardware-preview` (+2 more) | +4 / -6 | 2026-09-03 | Consolidate UI source into utility repository |
| [DavidIlie/goxlr-utility](https://github.com/DavidIlie/goxlr-utility) | `fix/macos-tray-menu-item-panic` | +3 / -17 | 2026-07-27 | Improve macOS tray device handling |
| [Jefedi/goxlr-utility](https://github.com/Jefedi/goxlr-utility) | `main` (+1 more) | +21 / -6 | 2026-07-24 | ci: add Windows build workflow |
| [takashiski/goxlr-utility](https://github.com/takashiski/goxlr-utility) | `fix-windows-status` | +1 / -6 | 2026-07-08 | 仮修正第2段 |
| [laforetbrut/goxlr-utility](https://github.com/laforetbrut/goxlr-utility) | `main` | +3 / -6 | 2026-06-12 | Fix release builds |

## Watched Companion & Competitor Repositories

| Repository | Category | Last Push | Latest Commit |
|---|---|---|---|
| [GoXLR-on-Linux/goxlr-ui](https://github.com/GoXLR-on-Linux/goxlr-ui) | companion | 2026-09-17 | Sync 'Load Profile' dropdown on change |
| [GoXLR-on-Linux/goxlr-utility-ui-wrapper-app](https://github.com/GoXLR-on-Linux/goxlr-utility-ui-wrapper-app) | companion | 2025-03-20 | Merge pull request #7 from JulanDeAlb/fix/single_instance |
| [GoXLR-on-Linux/goxlr-aspl](https://github.com/GoXLR-on-Linux/goxlr-aspl) | companion | 2026-07-18 | Updated the plugin to simply create audio pairs. Demo app creates them |
| [GoXLR-on-Linux/goxlr-utility-streamdeck](https://github.com/GoXLR-on-Linux/goxlr-utility-streamdeck) | companion | 2026-06-11 | Merge pull request #13 from KindarConrath/setMonitorMix |
| [pipeweaver/pipeweaver](https://github.com/pipeweaver/pipeweaver) | successor | 2026-12-02 | Merge pull request #41 from Snake1Byte/fix-ui-stuck-on-connecting |
| [FrostyCoolSlug/sd-sampler](https://github.com/FrostyCoolSlug/sd-sampler) | successor | 2026-12-02 | Moved Bundle filename from .sdPlugin -> .streamDeckPlugin |
| [Skolastico/SlopXLR](https://github.com/Skolastico/SlopXLR) | competitor_fork | 2026-12-14 | Capture initial GoXLR Mini fader positions and recover missed input events on Windows |
| [MyNamesEMurray/goxlr-utility](https://github.com/MyNamesEMurray/goxlr-utility) | competitor_fork | 2026-11-04 | Audit fixes: remove activator RCE, firmware/locale/macOS UI, single instance, timeouts, ranges, tests |
| [HELLOZOYEAH/goxlr-excellent](https://github.com/HELLOZOYEAH/goxlr-excellent) | competitor_fork | 2026-11-29 | GoXLR Excellent 2026.11.29.9 |
| [RussianSanta12/GoXLR-Reviveware](https://github.com/RussianSanta12/GoXLR-Reviveware) | competitor | 2026-12-04 | feat(autotune): v2 - louder, fuller, keyboard-aware, mic profile export (#2) |
| [iammrwrath/NovaXLR](https://github.com/iammrwrath/NovaXLR) | competitor | 2026-12-08 | Update README: point download to releases page, remove redundancy, add UI preview |
| [Anthrasys/GoXLR-Studio](https://github.com/Anthrasys/GoXLR-Studio) | competitor_fork | 2026-11-29 | fix(audio): clean SM7B gain-staging, anti-buzz EQ, and balanced studio compressor |
| [powange/goxlr-desk](https://github.com/powange/goxlr-desk) | competitor_fork | 2026-12-13 | Merge pull request #14 from powange/release/1.0.3 |
| [nichtlegacy/goxlr-utility](https://github.com/nichtlegacy/goxlr-utility) | competitor_fork | 2026-12-19 | Use native macOS sampler blocks and a lock-free recorder queue with Audio Health counters |
| [sg448/goxlr-utility](https://github.com/sg448/goxlr-utility) | competitor_fork | 2026-12-05 | Split this Mac's notes out of the public notes |
| [laforetbrut/goxlr-utility](https://github.com/laforetbrut/goxlr-utility) | competitor_fork | 2026-06-12 | Fix release builds |
| [7ejal/goxlr-utility](https://github.com/7ejal/goxlr-utility) | competitor_fork | 2026-11-21 | Merge pull request #269 from RytisLT/fix-loop-gap |
| [Yolo-TM/goxlr-utility](https://github.com/Yolo-TM/goxlr-utility) | competitor_fork | 2026-11-20 | Merge pull request #269 from RytisLT/fix-loop-gap |
| [wiifhub/goxlr-utility](https://github.com/wiifhub/goxlr-utility) | competitor_fork | 2026-09-03 | Consolidate UI source into utility repository |
| [kajusnau/goxlr-utility](https://github.com/kajusnau/goxlr-utility) | competitor_fork | 2026-09-30 | Merge pull request #269 from RytisLT/fix-loop-gap |
| [Jefedi/goxlr-utility](https://github.com/Jefedi/goxlr-utility) | competitor_fork | 2026-07-24 | ci: add Windows build workflow |
| [takashiski/goxlr-utility](https://github.com/takashiski/goxlr-utility) | competitor_fork | 2026-07-08 | Merge pull request #259 from KindarConrath/sampler-bank-switch |
| [CafeConFenix/MegaMixer](https://github.com/CafeConFenix/MegaMixer) | competitor | 2026-12-19 | fix: plugins no longer switched off after PC restart; routing panics no longer close the app (0.3.3) |
| [parzival-space/obs-goxlr-fader-sync-plugin](https://github.com/parzival-space/obs-goxlr-fader-sync-plugin) | ecosystem | 2026-11-22 | feat(mute behaviour): Improve Mute Behaviour Implementation (#46) |

## Newly Discovered Active GoXLR Repositories

| Repository | Lang | Stars | Last Push | Description |
|---|---|---:|---|---|
| [WEEEEED/InizioXlr](https://github.com/WEEEEED/InizioXlr) | Rust | 0 | 2026-12-19 | Open-source controller app for the GoXLR and GoXLR Mini, a replacement for the official GoXLR App |
| [AboveConstraints/above-go-xlr](https://github.com/AboveConstraints/above-go-xlr) | Rust | 0 | 2026-12-17 | For of the open source Go XLR Utility, after GoXLR official app / drivers discontinuation, gives a new UI and new featur |
| [ferenyl/goxlrutil_api](https://github.com/ferenyl/goxlrutil_api) | Python | 0 | 2026-12-16 | Async Python library for the GoXLR Utility daemon over Unix socket, HTTP or WebSocket, with typed models and live state. |
| [ferenyl/homeassistant-integration-goxlr-utility](https://github.com/ferenyl/homeassistant-integration-goxlr-utility) | Python | 0 | 2026-12-16 | Home Assistant integration (HACS) for GoXLR Utility: volume, mute, profiles, routing and lighting. |
| [AstralBenefactorKind/Goxlr-Full-Setup](https://github.com/AstralBenefactorKind/Goxlr-Full-Setup) | — | 8 | 2026-12-16 | goxlr setup — goxlr setup — Windows setup and configuration. Windows install walkthrough, configuration notes, and daily |
| [NerdyTeK/NerdyTeK-GoXLR](https://github.com/NerdyTeK/NerdyTeK-GoXLR) | PowerShell | 1 | 2026-12-15 | A small, clean control panel for the TC-Helicon GoXLR (beta). Works with GoXLR Utility. Pairs with NerdyTeK Music. |
| [LordAccy/GoXLR-Mayhem-Releases](https://github.com/LordAccy/GoXLR-Mayhem-Releases) | — | 0 | 2026-12-14 | Public downloads and update files for GoXLR Mayhem, an independent GoXLR Utility companion. |
| [Dev-BigDaemon/goxlr-linux-native](https://github.com/Dev-BigDaemon/goxlr-linux-native) | — | 0 | 2026-12-13 |  |
| [EtrAZycho/reverna-releases](https://github.com/EtrAZycho/reverna-releases) | — | 1 | 2026-12-13 | REVERNA: a modern control app for the TC-Helicon GoXLR and GoXLR Mini on Windows. Interactive mixer, lighting, Guided EQ |
| [Daaboulex/goxlr-hm-nix](https://github.com/Daaboulex/goxlr-hm-nix) | Nix | 0 | 2026-12-13 | GoXLR Utility Home Manager module for NixOS - declarative mixer state (faders, routing, mic, effects) via goxlr-client |
| [nodewright/goxlr-mini-rs](https://github.com/nodewright/goxlr-mini-rs) | Rust | 0 | 2026-12-13 | Clean-room pure-Rust daemon, CLI, protocol, Kani proofs, and Wayland GPUI controller for TC-Helicon GoXLR Mini (1220:8fe |
| [xPatrick096/tastendeck](https://github.com/xPatrick096/tastendeck) | JavaScript | 0 | 2026-12-13 | Eigene Steuer-App für das Elgato Stream Deck XL (v1): Editor, Font-Awesome-Icons, GoXLR, Spotify, OBS – entstanden mit C |
| [mrpoundsign/TownCrier-GoXLR](https://github.com/mrpoundsign/TownCrier-GoXLR) | Go | 0 | 2026-12-13 | GoXLR Utility WebAssembly plugin for TownCrier |
| [RealSchnobel/GoXLR-PAD](https://github.com/RealSchnobel/GoXLR-PAD) | Python | 0 | 2026-12-12 |  |
| [YTW111/Vino-GoXLR](https://github.com/YTW111/Vino-GoXLR) | — | 0 | 2026-12-10 | VINO Software Updates |
