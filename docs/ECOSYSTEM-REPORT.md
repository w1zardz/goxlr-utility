# GoXLR Ecosystem Monitor Report

Updated (UTC): `2026-12-08T19:28:15Z`

## Changes Since Previous Run

- No new commits, releases, issues, PRs, or driver/firmware updates detected.

## Upstream vs Our Fork

- **Upstream:** `GoXLR-on-Linux/goxlr-utility` (`main` @ `49ab4e4`, 2026-09-18T16:44:02Z): Merge pull request #269 from RytisLT/fix-loop-gap
- **Latest Release:** `v1.2.4` (2026-02-23T23:11:23Z)
- **Our Fork:** `w1zardz/goxlr-utility` — ahead `2`, behind `0`

### Open Upstream PRs

| # | Author | Updated | Title |
|---:|---|---|---|
| [#271](https://github.com/GoXLR-on-Linux/goxlr-utility/pull/271) | `AnthonyFuller` | 2026-10-26 | Fix UI state not updating when encoder values are set or a fader button is held |

### Open Upstream Issues

| # | Author | Updated | Comments | Title |
|---:|---|---|---:|---|
| [#274](https://github.com/GoXLR-on-Linux/goxlr-utility/issues/274) | `lexwebb` | 2026-11-19 | 0 | macOS: IPC `GetStatus` slows to 1–4 s after the daemon has run for days (wake from sleep), with ~0% CPU |
| [#273](https://github.com/GoXLR-on-Linux/goxlr-utility/issues/273) | `CatbotTsumi` | 2026-11-14 | 0 | [Windows] Sampler: rapid PlayNext presses are silently dropped near the end of a sample (restart flag ignored during flush) |
| [#270](https://github.com/GoXLR-on-Linux/goxlr-utility/issues/270) | `AnthonyFuller` | 2026-10-26 | 0 | Effect encoder positions don't immediately update in the UI when a preset is loaded |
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
| [sg448/goxlr-utility](https://github.com/sg448/goxlr-utility) | `local-changes` | +38 / -0 | 2026-12-05 | Split this Mac's notes out of the public notes |
| [Anthrasys/GoXLR-Studio](https://github.com/Anthrasys/GoXLR-Studio) | `main` | +4 / -0 | 2026-11-29 | fix(audio): clean SM7B gain-staging, anti-buzz EQ, and balanced studio compressor |
| [nichtlegacy/goxlr-utility](https://github.com/nichtlegacy/goxlr-utility) | `macos-virtual-audio` | +53 / -0 | 2026-11-22 | Document the macOS audio incident and add regression tools |
| [7ejal/goxlr-utility](https://github.com/7ejal/goxlr-utility) | `codex/native-mic-eq` (+2 more) | +36 / -0 | 2026-11-21 | Guard profile persistence test against uncached live compressor settings |
| [Yolo-TM/goxlr-utility](https://github.com/Yolo-TM/goxlr-utility) | `feature/fader-paging` (+1 more) | +16 / -0 | 2026-11-20 | Bump Web Content to goxlr-ui 51ae7e4 (Pad Actions, channel names on fader screens) |
| [Crosant/goxlr-utility](https://github.com/Crosant/goxlr-utility) | `fix/macos-coreaudio-device-detection` | +1 / -0 | 2026-11-19 | Fix GoXLR detection for aggregate devices on macOS 26+ |
| [timmo001/goxlr-utility](https://github.com/timmo001/goxlr-utility) | `dependabot/cargo/zip-2.3.0` (+1 more) | +7 / -127 | 2026-11-04 | Bump zip from 2.1.5 to 2.3.0 |
| [MyNamesEMurray/goxlr-utility](https://github.com/MyNamesEMurray/goxlr-utility) | `main` | +15 / -0 | 2026-11-04 | Audit fixes: remove activator RCE, firmware/locale/macOS UI, single instance, timeouts, ranges, tests |
| [AnthonyFuller/goxlr-utility](https://github.com/AnthonyFuller/goxlr-utility) | `fix/stale-encoder-states` | +2 / -0 | 2026-10-26 | Fix UI state not updating when a fader button is held |
| [DennisBauer97/goxlr-utility-renew](https://github.com/DennisBauer97/goxlr-utility-renew) | `main` (+1 more) | +4 / -0 | 2026-10-22 | Merge pull request #1 from DennisBauer97/claude/jolly-allen-ukq8np |
| [powange/goxlr-desk](https://github.com/powange/goxlr-desk) | `main` (+1 more) | +102 / -0 | 2026-10-22 | Merge pull request #8 from powange/release/without-macos |
| [iMAboud/goxlr-utility](https://github.com/iMAboud/goxlr-utility) | `main` (+11 more) | +56 / -0 | 2026-10-17 | . |
| [xThePumaZ/goxlr-utility](https://github.com/xThePumaZ/goxlr-utility) | `macos_26_fix` (+1 more) | +4 / -32 | 2026-10-03 | Fixed recursion which would occur due to adding goxlr devices in create_devices |
| [kajusnau/goxlr-utility](https://github.com/kajusnau/goxlr-utility) | `feat/lighting-off-on-sleep-shutdown` | +2 / -0 | 2026-09-30 | chore: update web content to 02a529d |
| [parzival-space/goxlr-utility](https://github.com/parzival-space/goxlr-utility) | `feature/winget-release-pipeline` (+1 more) | +1 / -629 | 2026-09-18 | added winget publish pipeline |
| [wiifhub/goxlr-utility](https://github.com/wiifhub/goxlr-utility) | `codex/utility-plus-v3-hardware-preview` (+2 more) | +4 / -3 | 2026-09-03 | Consolidate UI source into utility repository |
| [DavidIlie/goxlr-utility](https://github.com/DavidIlie/goxlr-utility) | `fix/macos-tray-menu-item-panic` | +3 / -14 | 2026-07-27 | Improve macOS tray device handling |
| [Jefedi/goxlr-utility](https://github.com/Jefedi/goxlr-utility) | `main` (+1 more) | +21 / -3 | 2026-07-24 | ci: add Windows build workflow |
| [takashiski/goxlr-utility](https://github.com/takashiski/goxlr-utility) | `fix-windows-status` | +1 / -3 | 2026-07-08 | 仮修正第2段 |
| [laforetbrut/goxlr-utility](https://github.com/laforetbrut/goxlr-utility) | `main` | +3 / -3 | 2026-06-12 | Fix release builds |
| [AZIIZALOYIBI/goxlr-utility](https://github.com/AZIIZALOYIBI/goxlr-utility) | `claude/develop-high-fidelity-music` (+3 more) | +6 / -768 | 2026-04-18 | Fix C installer string escaping and verify compilation |
| [sergiogallegos/macxlr](https://github.com/sergiogallegos/macxlr) | `main` | +8 / -10 | 2026-04-06 | Fix MacXLR desktop daemon startup |

## Watched Companion & Competitor Repositories

| Repository | Category | Last Push | Latest Commit |
|---|---|---|---|
| [GoXLR-on-Linux/goxlr-ui](https://github.com/GoXLR-on-Linux/goxlr-ui) | companion | 2026-09-17 | Sync 'Load Profile' dropdown on change |
| [GoXLR-on-Linux/goxlr-utility-ui-wrapper-app](https://github.com/GoXLR-on-Linux/goxlr-utility-ui-wrapper-app) | companion | 2025-03-20 | Merge pull request #7 from JulanDeAlb/fix/single_instance |
| [GoXLR-on-Linux/goxlr-aspl](https://github.com/GoXLR-on-Linux/goxlr-aspl) | companion | 2026-07-18 | Updated the plugin to simply create audio pairs. Demo app creates them |
| [GoXLR-on-Linux/goxlr-utility-streamdeck](https://github.com/GoXLR-on-Linux/goxlr-utility-streamdeck) | companion | 2026-06-11 | Merge pull request #13 from KindarConrath/setMonitorMix |
| [pipeweaver/pipeweaver](https://github.com/pipeweaver/pipeweaver) | successor | 2026-12-02 | Merge pull request #41 from Snake1Byte/fix-ui-stuck-on-connecting |
| [FrostyCoolSlug/sd-sampler](https://github.com/FrostyCoolSlug/sd-sampler) | successor | 2026-12-02 | Moved Bundle filename from .sdPlugin -> .streamDeckPlugin |
| [Skolastico/SlopXLR](https://github.com/Skolastico/SlopXLR) | competitor_fork | 2026-12-07 | Fix control security, soundboard playback and settings persistence |
| [MyNamesEMurray/goxlr-utility](https://github.com/MyNamesEMurray/goxlr-utility) | competitor_fork | 2026-11-04 | Audit fixes: remove activator RCE, firmware/locale/macOS UI, single instance, timeouts, ranges, tests |
| [HELLOZOYEAH/goxlr-excellent](https://github.com/HELLOZOYEAH/goxlr-excellent) | competitor_fork | 2026-11-29 | GoXLR Excellent 2026.11.29.9 |
| [RussianSanta12/GoXLR-Reviveware](https://github.com/RussianSanta12/GoXLR-Reviveware) | competitor | 2026-12-04 | feat(autotune): v2 - louder, fuller, keyboard-aware, mic profile export (#2) |
| [iammrwrath/NovaXLR](https://github.com/iammrwrath/NovaXLR) | competitor | 2026-12-08 | Update README: point download to releases page, remove redundancy, add UI preview |
| [Anthrasys/GoXLR-Studio](https://github.com/Anthrasys/GoXLR-Studio) | competitor_fork | 2026-11-29 | fix(audio): clean SM7B gain-staging, anti-buzz EQ, and balanced studio compressor |
| [powange/goxlr-desk](https://github.com/powange/goxlr-desk) | competitor_fork | 2026-10-22 | Merge pull request #8 from powange/release/without-macos |
| [nichtlegacy/goxlr-utility](https://github.com/nichtlegacy/goxlr-utility) | competitor_fork | 2026-11-22 | Document the macOS audio incident and add regression tools |
| [sg448/goxlr-utility](https://github.com/sg448/goxlr-utility) | competitor_fork | 2026-12-05 | Split this Mac's notes out of the public notes |
| [laforetbrut/goxlr-utility](https://github.com/laforetbrut/goxlr-utility) | competitor_fork | 2026-06-12 | Fix release builds |
| [7ejal/goxlr-utility](https://github.com/7ejal/goxlr-utility) | competitor_fork | 2026-11-21 | Merge pull request #269 from RytisLT/fix-loop-gap |
| [Yolo-TM/goxlr-utility](https://github.com/Yolo-TM/goxlr-utility) | competitor_fork | 2026-11-20 | Merge pull request #269 from RytisLT/fix-loop-gap |
| [wiifhub/goxlr-utility](https://github.com/wiifhub/goxlr-utility) | competitor_fork | 2026-09-03 | Consolidate UI source into utility repository |
| [kajusnau/goxlr-utility](https://github.com/kajusnau/goxlr-utility) | competitor_fork | 2026-09-30 | Merge pull request #269 from RytisLT/fix-loop-gap |
| [Jefedi/goxlr-utility](https://github.com/Jefedi/goxlr-utility) | competitor_fork | 2026-07-24 | ci: add Windows build workflow |
| [takashiski/goxlr-utility](https://github.com/takashiski/goxlr-utility) | competitor_fork | 2026-07-08 | Merge pull request #259 from KindarConrath/sampler-bank-switch |
| [CafeConFenix/MegaMixer](https://github.com/CafeConFenix/MegaMixer) | competitor | 2026-12-01 | Add files via upload |
| [parzival-space/obs-goxlr-fader-sync-plugin](https://github.com/parzival-space/obs-goxlr-fader-sync-plugin) | ecosystem | 2026-11-22 | feat(mute behaviour): Improve Mute Behaviour Implementation (#46) |

## Newly Discovered Active GoXLR Repositories

| Repository | Lang | Stars | Last Push | Description |
|---|---|---:|---|---|
| [NerdyTeK/NerdyTeK-Apps](https://github.com/NerdyTeK/NerdyTeK-Apps) | Batchfile | 1 | 2026-12-07 | NerdyTeK Music + NerdyTeK GoXLR in one download. Two small Windows apps for gaming and streaming that work alone or toge |
| [NerdyTeK/NerdyTeK-GoXLR](https://github.com/NerdyTeK/NerdyTeK-GoXLR) | PowerShell | 1 | 2026-12-07 | A small, clean control panel for the TC-Helicon GoXLR (beta). Works with GoXLR Utility. Pairs with NerdyTeK Music. |
| [ferenyl/homeassistant-integration-goxlr-utility](https://github.com/ferenyl/homeassistant-integration-goxlr-utility) | Python | 0 | 2026-12-06 | Home Assistant integration (HACS) for GoXLR Utility: volume, mute, profiles, routing and lighting. |
| [Daaboulex/goxlr-hm-nix](https://github.com/Daaboulex/goxlr-hm-nix) | Nix | 0 | 2026-12-06 | GoXLR Utility Home Manager module for NixOS - declarative mixer state (faders, routing, mic, effects) via goxlr-client |
| [TunnelJumperFurnace/TC-Helicon-GoXLR-Download-Windows-11-Setup-2026](https://github.com/TunnelJumperFurnace/TC-Helicon-GoXLR-Download-Windows-11-Setup-2026) | — | 10 | 2026-12-06 | tc helicon goxlr setup windows — TC Helicon GoXLR for Windows 11 and 10. Direct download, install steps and setup guide. |
| [ereyes-jr/XLR-Studio](https://github.com/ereyes-jr/XLR-Studio) | C# | 0 | 2026-12-06 | GoXLR mini is no longer getting updates, and I had some issues with the software. So I threw it away Kobe style, reverse |
| [raevibe/tuxlr](https://github.com/raevibe/tuxlr) | Rust | 0 | 2026-12-04 | Standalone Linux desktop app for the TC-Helicon GoXLR and GoXLR Mini, written in Rust (built on GoXLR Utility) |
| [ferenyl/goxlrutil_api](https://github.com/ferenyl/goxlrutil_api) | Python | 0 | 2026-12-02 | Async Python library for the GoXLR Utility daemon over Unix socket, HTTP or WebSocket, with typed models and live state. |
| [aaronr7734/goxlr-devices-macos](https://github.com/aaronr7734/goxlr-devices-macos) | C++ | 0 | 2026-12-02 | macOS audio devices for each channel pair of a full-size GoXLR |
| [Faulto/hyperx-goxlr-volume](https://github.com/Faulto/hyperx-goxlr-volume) | Python | 0 | 2026-11-25 | Use a HyperX Cloud Alpha 2 Wireless wheel and playback mute to control GoXLR headphones on Linux. |
| [AstralBenefactorKind/Goxlr-Full-Setup](https://github.com/AstralBenefactorKind/Goxlr-Full-Setup) | — | 8 | 2026-11-23 | goxlr setup — goxlr setup — Windows setup and configuration. Windows install walkthrough, configuration notes, and daily |
| [rselbo/goxlr_pulse](https://github.com/rselbo/goxlr_pulse) | C++ | 0 | 2026-11-20 | goxlr-pulse is a small daemon that mirrors GoXLR fader state to PulseAudio sink inputs. |
| [MineMax6543/ha-goxlr-control-plus](https://github.com/MineMax6543/ha-goxlr-control-plus) | Python | 2 | 2026-11-16 | Resilient Home Assistant Custom integration to control a GoXLR via the GoXLR Utility |
