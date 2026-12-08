// This file primarily handles 'global' events which may occur inside the daemon from a potential
// variety of sources, which affect other parts of the daemon.

use crate::primary_worker::DeviceStateChange;
use crate::{SettingsHandle, Shutdown};
use goxlr_ipc::{HttpSettings, PathTypes};
use log::{debug, warn};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use tokio::sync::mpsc::{Receiver, Sender};
use tokio::sync::oneshot;
use tokio::{select, signal};

#[derive(Debug)]
#[allow(dead_code)]
pub enum EventTriggers {
    TTSMessage(String),
    Stop(bool),
    Sleep(oneshot::Sender<()>),
    Wake(oneshot::Sender<()>),
    Lock,
    Unlock,
    Open(PathTypes),
    Activate,
    OpenUi,
    DevicesStopped,
}

#[derive(Clone)]
pub struct DaemonState {
    pub show_tray: Arc<AtomicBool>,
    pub http_settings: HttpSettings,

    // TTS Output
    pub tts_sender: Sender<String>,

    // Shutdown Handlers
    pub shutdown: Shutdown,
    pub shutdown_blocking: Arc<AtomicBool>,

    // Settings Handle..
    pub settings_handle: SettingsHandle,
}

pub async fn spawn_event_handler(
    state: DaemonState,
    mut rx: Receiver<EventTriggers>,
    device_state_tx: Sender<DeviceStateChange>,
) {
    let mut triggered_device_stop = false;
    debug!("Starting Event Loop..");
    loop {
        select! {
            Ok(()) = signal::ctrl_c() => {
                debug!("Shutdown Phase 1 Triggered..");

                // Ctrl+C is a generic capture, although we should also check for SIGTERM under Linux..
                if !triggered_device_stop {
                    triggered_device_stop = true;
                    if device_state_tx.send(DeviceStateChange::Shutdown(false)).await.is_err() {
                        state.shutdown.trigger();
                        state.shutdown_blocking.store(true, Ordering::Relaxed);
                        break;
                    }
                }
            },
            () = device_state_tx.closed(), if triggered_device_stop => {
                debug!("Device worker closed during shutdown, completing Phase 2.");
                state.shutdown.trigger();
                state.shutdown_blocking.store(true, Ordering::Relaxed);
                break;
            },
            Some(event) = rx.recv() => {
                match event {
                    EventTriggers::TTSMessage(message) => {
                        let _ = state.tts_sender.try_send(message);
                    }
                    EventTriggers::Stop(avoid_write) => {
                        if !triggered_device_stop {
                            debug!("Shutdown Phase 1 Triggered..");
                            triggered_device_stop = true;
                            if device_state_tx.send(DeviceStateChange::Shutdown(avoid_write)).await.is_err() {
                                state.shutdown.trigger();
                                state.shutdown_blocking.store(true, Ordering::Relaxed);
                                break;
                            }
                        } else {
                            debug!("Shutdown Phase 1 already in Progress");
                        }
                    }
                    EventTriggers::DevicesStopped => {
                        debug!("Shutdown Phase 2 Triggered..");

                        // This hits after devices have been stopped..
                        state.shutdown.trigger();
                        state.shutdown_blocking.store(true, Ordering::Relaxed);
                        break;
                    }

                    // In the case of Sleep / Wake, code elsewhere is going to be managing the
                    // things like inhibitors, so we need to pass on a sender so they can be
                    // notified when actions have been completed.
                    EventTriggers::Sleep(sender) => {
                        let _ = device_state_tx.send(DeviceStateChange::Sleep(sender)).await;
                    }
                    EventTriggers::Wake(sender) => {
                        let _ = device_state_tx.send(DeviceStateChange::Wake(sender)).await;
                    }
                    EventTriggers::Lock => {
                        debug!("Received Screen Lock Event..");
                    }
                    EventTriggers::Unlock => {
                        debug!("Received Screen Unlock Event");
                    }

                    EventTriggers::Open(path_type) => {
                        if let Err(error) = open::that(match path_type {
                            PathTypes::Profiles => state.settings_handle.get_profile_directory().await,
                            PathTypes::MicProfiles => state.settings_handle.get_mic_profile_directory().await,
                            PathTypes::Presets => state.settings_handle.get_presets_directory().await,
                            PathTypes::Samples => state.settings_handle.get_samples_directory().await,
                            PathTypes::Icons => state.settings_handle.get_icons_directory().await,
                            PathTypes::Logs => state.settings_handle.get_log_directory().await,
                            PathTypes::Backups => state.settings_handle.get_backup_directory().await,
                        }) {
                            warn!("Error Opening Path: {:?}", error);
                        };
                    },
                    EventTriggers::OpenUi => {
                        if let Err(error) = open::that(get_util_url(&state)) {
                            warn!("Error Opening URL: {:?}", error);
                        }
                    },
                    EventTriggers::Activate => {
                        let activate = state.settings_handle.get_activate().await;
                        let url = get_util_url(&state);

                        // Use the temp directory as the runtime for any launched apps..
                        let tmp_dir = std::env::temp_dir();

                        let verified_exec = activate.as_deref().and_then(|exec| {
                            if let Some(path) = resolve_allowed_activator_path(exec) {
                                Some(path)
                            } else {
                                warn!("Blocked non-UI activator command; falling back to browser URL");
                                None
                            }
                        });

                        // Spawn the validated executable path directly with zero arguments (no
                        // shell or command-line splitting) to close argument-injection RCE.
                        match verified_exec {
                            Some(exec_path) if Path::new(exec_path).is_file() => {
                                debug!("Attempting to Execute UI wrapper: {}", exec_path);
                                let result = Command::new(exec_path)
                                    .current_dir(tmp_dir)
                                    .stdout(Stdio::null())
                                    .stderr(Stdio::null())
                                    .spawn();

                                if let Err(error) = result {
                                    warn!("Error Executing UI wrapper: {:?}, falling back", error);
                                    if let Err(error) = open::that(url) {
                                        warn!("Error Opening URL: {:?}", error);
                                    }
                                }
                            }
                            Some(exec_path) => {
                                warn!(
                                    "Configured UI wrapper not found at '{}', falling back to browser URL",
                                    exec_path
                                );
                                if let Err(error) = open::that(url) {
                                    warn!("Error Opening URL: {:?}", error);
                                }
                            }
                            None => {
                                if let Err(error) = open::that(url) {
                                    warn!("Error Opening URL: {:?}", error);
                                }
                            }
                        }
                    }
                }
            },
        }
    }
}

fn get_util_url(state: &DaemonState) -> String {
    let mut host = String::from("localhost");
    if state.http_settings.bind_address != "localhost"
        && &state.http_settings.bind_address != "0.0.0.0"
    {
        host.clone_from(&state.http_settings.bind_address);
    }

    format!("http://{}:{}/", host, state.http_settings.port)
}

/// Extracts and validates an activator path pointing strictly to an absolute, non-UNC,
/// non-traversal `goxlr-utility-ui(.exe)` binary for the target OS with no extra arguments.
pub(crate) fn resolve_allowed_activator_path(raw: &str) -> Option<&str> {
    resolve_allowed_activator_path_for_os(raw, cfg!(windows))
}

fn resolve_allowed_activator_path_for_os(raw: &str, windows: bool) -> Option<&str> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.chars().any(|c| c.is_control()) {
        return None;
    }

    let unquoted = if (trimmed.starts_with('"') && trimmed.ends_with('"') && trimmed.len() >= 2)
        || (trimmed.starts_with('\'') && trimmed.ends_with('\'') && trimmed.len() >= 2)
    {
        &trimmed[1..trimmed.len() - 1]
    } else {
        trimmed
    };

    if unquoted.is_empty() || unquoted.contains('"') || unquoted.contains('\'') {
        return None;
    }

    // Reject UNC / device / mixed-separator network paths (`\\`, `//`, `/\`, `\/`).
    let bytes = unquoted.as_bytes();
    if matches!(bytes.get(..2), Some([b'/' | b'\\', b'/' | b'\\'])) {
        return None;
    }

    if windows {
        let is_windows_abs = bytes.len() >= 3
            && bytes[0].is_ascii_alphabetic()
            && bytes[1] == b':'
            && (bytes[2] == b'\\' || bytes[2] == b'/');
        if !is_windows_abs || unquoted[2..].contains(':') {
            return None;
        }
    } else if bytes.first() != Some(&b'/') || unquoted.contains('\\') {
        return None;
    }

    // Reject parent-directory traversal components.
    if unquoted.split(['/', '\\']).any(|part| part == "..") {
        return None;
    }

    let file_name = unquoted.rsplit(['/', '\\']).next()?;
    if (windows && file_name.eq_ignore_ascii_case("goxlr-utility-ui.exe"))
        || (!windows && file_name.eq_ignore_ascii_case("goxlr-utility-ui"))
    {
        Some(unquoted)
    } else {
        None
    }
}

pub(crate) fn is_allowed_activator(raw: &str) -> bool {
    resolve_allowed_activator_path(raw).is_some()
}

#[cfg(test)]
mod tests {
    use super::resolve_allowed_activator_path_for_os;

    #[test]
    fn allows_native_ui_wrapper_and_blocks_arbitrary_commands() {
        assert!(
            resolve_allowed_activator_path_for_os(
                "\"C:\\Users\\example\\AppData\\Local\\Programs\\GoXLR Utility\\goxlr-utility-ui.exe\"",
                true
            )
            .is_some()
        );
        assert!(
            resolve_allowed_activator_path_for_os("/usr/bin/goxlr-utility-ui", false).is_some()
        );

        // Cross-OS, UNC, mixed-separator UNC, relative, and argument-injection bypasses.
        for (payload, win) in [
            ("cmd.exe /c calc.exe", true),
            ("cmd.exe /c calc.exe /goxlr-utility-ui.exe", true),
            ("sh -c id /goxlr-utility-ui", false),
            ("\\\\attacker\\share\\goxlr-utility-ui.exe", true),
            ("/\\attacker\\share\\goxlr-utility-ui.exe", true),
            ("\\/attacker/share/goxlr-utility-ui.exe", true),
            ("//attacker/share/goxlr-utility-ui", false),
            ("/usr/bin/goxlr-utility-ui.exe", true),
            ("C:/goxlr-utility-ui", false),
            ("C:\\foo:bar\\goxlr-utility-ui.exe", true),
            ("C:\\Users\\..\\goxlr-utility-ui.exe", true),
            (
                "\"C:\\Users\\example\\goxlr-utility-ui.exe\" --extra-arg",
                true,
            ),
            (
                "\"C:\\Windows\\System32\\WindowsPowerShell\\v1.0\\powershell.exe\"",
                true,
            ),
            ("goxlr-utility-ui.exe", true),
            ("", true),
            ("", false),
        ] {
            assert!(
                resolve_allowed_activator_path_for_os(payload, win).is_none(),
                "expected blocked activator for payload={payload:?} windows={win}"
            );
        }
    }
}
