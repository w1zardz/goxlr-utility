# Full Audit of All `GoXLR-on-Linux/goxlr-utility` Forks

Audit date: `2026-12-08` (UTC)
Upstream baseline: `GoXLR-on-Linux/goxlr-utility` (`main` @ `49ab4e434f`)
Scope: **100% of GitHub forks** (`96` total including `w1zardz/goxlr-utility`; `95` external forks analyzed across **every branch** and **every open PR/issue**, with `0` API compare errors).

## Executive Summary

| Category | Count | Summary |
|---|---:|---|
| External forks analyzed | **95** | All pages fetched from GitHub API (`+ 1` our fork = `96` total) |
| Forks with `>= 1` commit ahead of upstream (on ANY branch) | **28** | Inspected branch-by-branch; top technical commits diff-reviewed |
| Forks with `0` commits ahead (exact/stale mirrors or already merged PRs) | **67** | Includes `8` forks whose feature branches were merged upstream (e.g. `RytisLT`, `KindarConrath`, `PaoloTK`) |
| Open PRs inside external forks | **6** | Across `4` forks (`7ejal` ×3, `timmo001` ×1, `iMAboud` ×1, `AZIIZALOYIBI` ×1) |

---

## Tier 1 — High-Value Technical & Engineering Forks

These forks contain substantial Rust daemon, USB/TUSBAudio, audio, security, CI, or hardware DSP engineering work.

### 1. [`powange/goxlr-desk`](https://github.com/powange/goxlr-desk) (`main`: `+102/-0`, `232` files, pushed `2026-10-22`)
- **Focus:** Full rebrand (`GoXLR Desk`) + **3 full rounds of systematic code & security audits** across daemon, USB, audio, profiles, HTTP/WS, IPC, and Windows installer.
- **Key findings verified in code:**
  - `196d311cd1` / `d44131ec48`: Same TUSBAudio FFI UB fixes (`&buffer` pointer bug, `CM_Get_Device_Interface_List_SizeA`, `await_data` busy-spin, handle leaks) + critical **mic profile backup restore bug** (`self.profile.save` overwriting mic profile dir instead of `self.mic_profile.save`).
  - `e1d621c6ab`: `NewMicProfile` not applying defaults to hardware; Mini EQ frequency bounds copy-paste bug (`90Hz` vs `1KHz`, `8KHz` vs `250Hz`); multi-device `change_found` overwrite; `RecoverDefaults` `return` killing the entire device worker; shutdown hang when device worker is closed.
  - `0c70c4e29f` / `a0a1621576`: WebSocket handler task leak on disconnect + 30s Actix shutdown hang; exact loopback CORS matching; `file://` origin support for Stream Deck; `null`-origin allowlist.
  - `ef27fa9a58`: Atomic file writes (`profile/src/atomic.rs`), `settings.json.bak` recovery, `to_i24` peak clamping + RAII `ProducerGuard` in `audio/src/recorder.rs`.
  - `bf31ddadf2`: Escaped glob patterns in `daemon/src/files.rs`, release-mode USB response length checks, non-panicking profile colour/enum parsers.
  - `ba1499e1e7` / `2669268a63` / `fcdce75b1e`: Non-blocking device attach, Windows named-pipe SDDL restricted to current user, firmware CRC pre-upload check (`d548d5cd25`).
- **Action taken in `w1zardz/goxlr-utility`:** Ported all high-impact daemon/USB/HTTP/WS/IPC/recorder/files/EQ/mic-backup fixes cleanly (including atomic writes, `settings.json.bak` auto-recovery, Windows named-pipe SDDL, non-blocking `spawn_blocking` attach + progressive retry + early-input buffering, profile name traversal protection, and user-file firmware confirmation) while preserving full `goxlr-utility-ui.exe` and `MSI DeskSwitch` compatibility.

### 2. [`laforetbrut/goxlr-utility`](https://github.com/laforetbrut/goxlr-utility) (★3, `main`: `+3/-3`, `4` files, pushed `2026-06-12`)
- **Focus:** Targeted, high-impact Windows fix — explains why it is the highest-starred fork.
- **Key commit:** `1b938bbaa3` (*Skip audio init when the GoXLR is already running*, `usb/src/device/tusb/device.rs`) — probes `Command::ResetCommandIndex` before running vendor audio init (`read_response(0,0,0,24)` + soft reset). Prevents Windows from tearing down and rebuilding all 8 GoXLR audio endpoints whenever `goxlr-daemon.exe` restarts (stopping OBS, Discord, Wave Link, and browser audio breaks).
- **Other commit:** `bb26c77270` — switches Windows release workflow NSIS install to Chocolatey and macOS Packages mount glob.
- **Action taken in `w1zardz/goxlr-utility`:** **Ported** warm-restart probe (`is_device_initialised`) into `usb/src/device/tusb/device.rs` with `Mutex::get_mut()` stale-event draining and response-length check.

### 3. [`7ejal/goxlr-utility`](https://github.com/7ejal/goxlr-utility) (`3` open PRs on non-default branches, pushed `2026-11-21`)
- **Branches & open PRs:**
  - PR #1 `feat/headphone-eq-control-bridge` (`+13/-0`, `24` files): 20-band stereo Headphone EQ editor, Equalizer APO export, offline preview.
  - PR #2 `codex/mic-eq-bandwidth` (`+14/-0`, `40` files): Native full-size mic EQ bandwidth profile controls + offline USB packet decoder.
  - PR #3 `codex/native-mic-eq` (`+36/-0`, `123` files): **Hardware ARM DSP reverse-engineering** (`907` → `908` → `909` → `910` ARM bridge) unlocking 12-band native hardware mic EQ and native dynamics readback/persistence.
- **CI/Windows fix discovered:** `af7ddd9110` — explains and fixes `tolk-sys 0.2.2` build failure on Rust 1.100+ Windows CI (`target/debug/examples` + `target/debug/build/examples`) without downgrading Rust toolchain, plus `2c3bde25e0` (`clippy::needless_bool` in `windows.rs`).
- **Action taken in `w1zardz/goxlr-utility`:** **Ported** the `tolk-sys` Windows CI fix into `.github/workflows/build.yml` and `clippy::needless_bool` fixes. ARM firmware bridge is experimental hardware-flashing research — kept on watchlist only (not merged).

### 4. [`MyNamesEMurray/goxlr-utility`](https://github.com/MyNamesEMurray/goxlr-utility) (`main`: `+15/-0`, `58` files, pushed `2026-11-04`)
- **Focus:** Replaces web UI & Tauri/WebView2 wrapper with a native **Slint** Rust desktop UI (`goxlr-ui`, v1.3.0) + security & reliability audit (`885eaaaf2f`).
- **Key findings:** Removed activator RCE, added IPC 3s request timeout in UI, single-instance local-socket lock (`ui/src/instance.rs`), dynamic Pitch/Gender effect slider ranges, official app profile import, optional `reqwest` feature in `ipc/Cargo.toml`.
- **Action taken in `w1zardz/goxlr-utility`:** Activator RCE already closed in Round 2 while keeping `goxlr-utility-ui.exe` compatibility; kept on watchlist for native Slint UI ideas.

### 5. [`Yolo-TM/goxlr-utility`](https://github.com/Yolo-TM/goxlr-utility) (`feature/fader-paging`: `+16/-0`, `27` files, pushed `2026-11-20`)
- **Focus:** Major feature additions + NixOS flake + Rust 1.100 CI fixes.
- **Key findings:**
  - **Fader Paging** (`daemon/src/fader_pages.rs`): Multiple fader pages/banks with dynamic channel names on scribble strips.
  - **Sampler Pad Actions** (`daemon/src/sampler_actions.rs`, `sampler-actions.json`).
  - `4a2492248c` & `0587d576c4`: Exact list of 4 upstream `clippy::needless_bool` warnings triggered by Rust 1.100+ (`daemon/src/profile.rs`, `daemon/src/platform/windows.rs`, `audio/src/cpal/cpal_config.rs`, `profile/src/components/colours.rs`).
- **Action taken in `w1zardz/goxlr-utility`:** **Ported** all 4 Rust 1.100 `clippy::needless_bool` fixes so Linux/macOS/Windows CI passes on latest stable Rust. Fader paging & pad actions remain on watchlist.

### 6. [`wiifhub/goxlr-utility`](https://github.com/wiifhub/goxlr-utility) (★1, `codex/utility-plus-v1..v3`: `+4/-3`, `158` files, pushed `2026-09-03`)
- **Focus:** Usability & safety enhancements (`38511eab3a` + consolidated responsive console UI).
- **Key findings:**
  - CLI **Mic Lab** (`goxlr-client microphone level-test`) measuring P10 noise floor, median, P95 speech peak, dynamic range, and near-clipping samples.
  - **Versioned profile snapshots** (`daemon/src/snapshots.rs`, retaining last 20 copies before load/save/delete).
  - **Startup diagnostic report** (`daemon/src/diagnostics.rs`) saved to log directory on fatal startup error.
- **Action taken in `w1zardz/goxlr-utility`:** **Ported** CLI **Mic Lab** (`goxlr-client microphone level-test` with gain & gate recommendations), **versioned profile/mic-profile snapshots** (`daemon/src/snapshots.rs`), and **startup diagnostic reports** (`daemon/src/diagnostics.rs`).

### 7. [`kajusnau/goxlr-utility`](https://github.com/kajusnau/goxlr-utility) (`feat/lighting-off-on-sleep-shutdown`: `+2/-0`, `11` files, pushed `2026-09-30`)
- **Focus:** Clean, minimal 2-commit feature (`1ebcde32f6`) adding `lighting_off_on_sleep` and `lighting_off_on_shutdown` device settings + CLI commands + UI toggle.
- **Status:** Watchlisted; easy future opt-in feature (note: upstream already supports custom `sleep_commands` / `shutdown_commands`, this adds a one-click dedicated toggle).

### 8. [`takashiski/goxlr-utility`](https://github.com/takashiski/goxlr-utility) (`fix-windows-status`: `+1/-3`, `2` files, pushed `2026-07-08`)
- **Focus:** Windows tray sleep/wake handling (`de7b504c3a` in `daemon/src/tray/windows.rs`) using `RegisterSuspendResumeNotification` (`Win32_System_Power`) + 1500ms wake-apply delay to avoid missed or premature wake triggers on Windows Modern Standby.
- **Status:** Watchlisted; worth testing separately if Modern Standby sleep/wake issues appear on Windows.

---

## Tier 2 — Platform-Specific (macOS) & Specialized Forks

| Fork | Branch / Delta | Pushed | What It Does | Windows Relevance |
|---|---|---:|---|---|
| [`sg448/goxlr-utility`](https://github.com/sg448/goxlr-utility) | `local-changes` (`+38/-0`) | `2026-12-05` | macOS TTS/mic permission, keeps macOS sample stream open, replaces `tts`+`tolk` with `prism`, adds `GOXLR_RECORD_NORMALISE` opt-in for sampler recording gain (`52c392e45e`), fixes `clippy::needless_bool`. | Clippy fix ported; sampler gain note useful reference. |
| [`nichtlegacy/goxlr-utility`](https://github.com/nichtlegacy/goxlr-utility) | `macos-virtual-audio` (`+53/-0`) | `2026-11-22` | Full macOS virtual audio router using CoreAudio Process Taps, extra mic forwarding, menubar sliders, macOS idle-sleep & timestamped capture fixes. | macOS-only. |
| [`sergiogallegos/macxlr`](https://github.com/sergiogallegos/macxlr) | `main` (`+8/-10`) | `2026-04-06` | Rebranded `MacXLR` native macOS `.app` bundle & distribution tooling. | macOS-only. |
| [`xThePumaZ/goxlr-utility`](https://github.com/xThePumaZ/goxlr-utility) | `macos_26_fix` (`+4/-32`), `macos-fix` (`+1/-0`) | `2026-10-03` | Fixes CoreAudio device enumeration & recursion on macOS 26 Tahoe. | macOS-only. |
| [`Crosant/goxlr-utility`](https://github.com/Crosant/goxlr-utility) | `fix/macos-coreaudio-device-detection` (`+1/-0`) | `2026-11-19` | Fixes GoXLR aggregate device detection on macOS 26+. | macOS-only. |
| [`DavidIlie/goxlr-utility`](https://github.com/DavidIlie/goxlr-utility) | `fix/macos-tray-menu-item-panic` (`+3/-14`) | `2026-07-27` | Fixes macOS tray panic + adds macOS tray mixer controls. | macOS-only. |
| [`anthonybaldwin/goxlr-utility`](https://github.com/anthonybaldwin/goxlr-utility) | `fix/macos-audio-devices` (`+2/-10`) | `2026-03-04` | CoreAudio HAL + IOKit VID/PID verification on macOS Tahoe. | macOS-only. |
| [`Jefedi/goxlr-utility`](https://github.com/Jefedi/goxlr-utility) | `main` (`+21/-3`), `gopoteto` (`+19/-3`) | `2026-07-24` | Builds a full Rust **GoXLR ↔ Voicemeeter Potato bridge** (`gopoteto`) with WebSocket diffing, synoptic dashboard, backpressure tests, and Windows workflow. | Separate Voicemeeter workflow; not needed for direct GoXLR setup. |

---

## Tier 3 — UI Redesigns, Single-Fix, Personal & Historical Forks

| Fork | Branch / Delta | Pushed | Summary & Status |
|---|---|---:|---|
| [`AnthonyFuller/goxlr-utility`](https://github.com/AnthonyFuller/goxlr-utility) | `fix/stale-encoder-states` (`+2/-0`) | `2026-10-26` | Upstream PR `#271` (stale `encoder_states` + button hold UI refresh). **Already ported in commit `9549f20`.** |
| [`Anthrasys/GoXLR-Studio`](https://github.com/Anthrasys/GoXLR-Studio) | `main` (`+4/-0`) | `2026-11-29` | Obsidian Studio UI skin, Shure SM7B EQ preset, Edge/Chrome `--app` fallback launcher (`7d22f64c04`). We already use native `goxlr-utility-ui.exe`. |
| [`DennisBauer97/goxlr-utility-renew`](https://github.com/DennisBauer97/goxlr-utility-renew) | `main` (`+4/-0`) | `2026-10-22` | Vue 3 + TypeScript animated gaming web UI rewrite embedded in daemon; no daemon/driver bugfixes. |
| [`iMAboud/goxlr-utility`](https://github.com/iMAboud/goxlr-utility) | `main` (`+56/-0`, `11` branches, `1` open PR) | `2026-10-17` | Windows-only UI/installer fork (built via Jules): Instant Jump fader takeover, shutdown LEDs off, custom routing modal, commits binaries/`.` directly into repo; drops Linux/macOS. |
| [`parzival-space/goxlr-utility`](https://github.com/parzival-space/goxlr-utility) | `feature/winget-release-pipeline` (`+1/-629`), `firmware-update-workaround` (`+1/-204`) | `2026-09-18` | Old Winget publish workflow (2024) + `todo!()` panic workaround on firmware disconnect (already fixed upstream). |
| [`timmo001/goxlr-utility`](https://github.com/timmo001/goxlr-utility) | `main` (`+6/-127`, `1` open Dependabot PR) | `2026-11-04` | Personal hook calling `go-automate` on mute toggle + stale Dependabot `zip` bump. |
| [`AZIIZALOYIBI/goxlr-utility`](https://github.com/AZIIZALOYIBI/goxlr-utility) | `main` (`+5/-10`, `1` open PR) | `2026-04-18` | Singing mic profile XML + small C installer + `SECURITY.md`; no Rust daemon changes. |
| [`JulanDeAlb/goxlr-utility`](https://github.com/JulanDeAlb/goxlr-utility) | `audio-ducking` (`+2/-768`), `vod-track` (`+3/-251`) | `2025-07-09` | Stale 2023–2024 prototypes for `SetRoutingVolume` audio ducking and advanced routing (`vod-track` superseded upstream). |
| [`xieta/goxlr-utility`](https://github.com/xieta/goxlr-utility) | `dev-1.0.1` (`+1/-696`) | `2023-11-27` | Version string bump only (2023). |
| [`thomas-louvigne/goxlr-utility`](https://github.com/thomas-louvigne/goxlr-utility) | `improve-doc-for-web-ui` (`+4/-1914`) | `2022-08-22` | Early 2022 docs/packaging fork. |
| [`ANARCYPHER/GoXLR-Utility`](https://github.com/ANARCYPHER/GoXLR-Utility) | `colour_map` (`+21/-2183`) | `2022-02-25` | Pre-merge 2022 upstream feature branches. |
| [`lm41/GoXLR-Utility`](https://github.com/lm41/GoXLR-Utility) | `main` (`+6/-2284`) | `2022-01-12` | Historical 2022 early CLI fork. |

---

## Tier 4 — Zero-Ahead Forks (`67` total: Merged PRs & Unmodified Mirrors)

### Merged Upstream PR Forks (`8`)
Their feature branches are already `0` commits ahead of `upstream/main`:
- `RytisLT/goxlr-utility` (`fix-loop-gap` → merged as upstream PR `#269`)
- `KindarConrath/goxlr-utility` (`sampler-bank-switch` → merged upstream)
- `PaoloTK/goxlr-utility` (`system-tray-profile-selection` → merged upstream)
- `Braastos/goxlr-utility` (`patch-1`), `KBorupH/goxlr-utility-ExternalSoundDevice` (`ExternalSoundDevice`), `aero7348/goxlr-utility`, `Sirs0ri/goxlr-utility`, `1310f/goxlr-utility`

### Exact / Stale Unmodified Mirrors (`59`)
Zero unique commits on any branch (including synced mirrors such as `amishakov/goxlr-utility`, `a2hsh/goxlr-utility`, `SGTGunner/goxlr-utility`, `Coldblackice/goxlr-utility`, `giedrel1s/goxlr-utility-plus`, `t12lve/goxlr-utilityEX`, `iamfatness/goxlr-utility_AI_Friendly`, `dieserrtim/goxlr-utility-butbetter`, `eggzited/goxlr-utility-layers`, `BugErbse/goxlr-utility-midi-plugin`, and `49` other unmodified clones).
