use crate::device::Device;
use crate::events::{EventTriggers, is_allowed_activator};
use crate::files::extract_defaults;
use crate::firmware::firmware_update::{
    FirmwareMessages, FirmwareRequest, FirmwareUpdateDevice, FirmwareUpdateSettings,
    do_firmware_update, start_firmware_update,
};
use crate::platform::{get_ui_app_path, has_autostart, set_autostart};
use crate::{
    FIRMWARE_PATHS, FileManager, PatchEvent, SYSTEM_LOCALE, SettingsHandle, Shutdown, VERSION,
};
use anyhow::{Result, anyhow};
use enum_map::EnumMap;
use goxlr_ipc::{
    Activation, ColourWay, DaemonCommand, DaemonConfig, DaemonStatus, DriverDetails, Files,
    FirmwareSource, FirmwareStatus, GoXLRCommand, HardwareStatus, HttpSettings, Locale, PathTypes,
    SampleFile, UpdateState, UsbProductInformation,
};
use goxlr_types::{DeviceType, FirmwareDetails, VersionNumber};
use goxlr_usb::device::base::{FullGoXLRDevice, GoXLRDevice};
use goxlr_usb::device::{find_devices, from_device, get_version};
use goxlr_usb::{PID_GOXLR_FULL, PID_GOXLR_MINI};
use json_patch::diff;
use log::{debug, error, info, warn};
use reqwest::{ClientBuilder, StatusCode};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::env;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use tokio::sync::broadcast::Sender as BroadcastSender;
use tokio::sync::mpsc::{Receiver, Sender};
use tokio::sync::{mpsc, oneshot};
use tokio::time::sleep;
use xmltree::Element;

const IGNORE_DEVICE_DURATION: Duration = Duration::from_secs(10);
const APP_CHECK_INTERVAL: Duration = Duration::from_secs(30);

type DeviceKey = (u8, u8, Option<String>);
type AttachResult = (DeviceKey, u64, Instant, Result<Box<Device>>);

/// Moves `sleep`'s deadline earlier if `target` is sooner than the currently scheduled wake-up,
/// without ever pushing an already-pending timer further into the future (prevents rapid fader
/// input from starving button hold-time detection).
fn shorten_sleep_deadline(
    sleep: std::pin::Pin<&mut tokio::time::Sleep>,
    target: tokio::time::Instant,
) {
    if target < sleep.deadline() {
        sleep.reset(target);
    }
}

/// Encodes `(serial, generation)` into the unique identifier passed to USB event threads so a
/// delayed disconnect or input event from a previous KVM/USB handle can never evict a live one.
fn encode_device_instance(serial: &str, generation: u64) -> String {
    format!("{serial}#{generation}")
}

/// Decodes an encoded `serial#generation` identifier back into `(serial, Some(generation))`.
fn decode_device_instance(raw: &str) -> (&str, Option<u64>) {
    if let Some((serial, gen_str)) = raw.rsplit_once('#')
        && !serial.is_empty()
        && let Ok(generation) = gen_str.parse::<u64>()
    {
        return (serial, Some(generation));
    }
    (raw, None)
}

fn is_stale_generation(active: Option<u64>, incoming: Option<u64>) -> bool {
    matches!((active, incoming), (Some(cur), Some(inc)) if cur != inc)
        || matches!((active, incoming), (None, Some(_)))
}

/// Progressive retry delay for devices that fail initial attach (e.g. driver still waking after KVM/boot).
fn retry_delay(failures: u32) -> Duration {
    match failures {
        0 | 1 => Duration::from_secs(1),
        2 => Duration::from_secs(2),
        3 => Duration::from_secs(5),
        _ => IGNORE_DEVICE_DURATION,
    }
}

// Adding a third entry has tripped enum_variant_names, I'll probably need to rename
// RunDeviceCommand, but that'll need to be in a separate commit, for now, suppress.
#[allow(clippy::enum_variant_names)]
pub enum DeviceCommand {
    SendDaemonStatus(oneshot::Sender<DaemonStatus>),
    RunDaemonCommand(DaemonCommand, oneshot::Sender<Result<()>>),
    RunDeviceCommand(String, GoXLRCommand, oneshot::Sender<Result<()>>),
    GetDeviceMicLevel(String, oneshot::Sender<Result<f64>>),
    RunFirmwareUpdate(String, Option<PathBuf>, bool, oneshot::Sender<Result<()>>),
    ContinueFirmwareUpdate(String, oneshot::Sender<Result<()>>),
    ClearFirmwareState(String, oneshot::Sender<Result<()>>),
}

#[allow(dead_code)]
pub enum DeviceStateChange {
    Shutdown(bool),
    Sleep(oneshot::Sender<()>),
    Wake(oneshot::Sender<()>),
}

#[derive(Clone)]
struct FirmwareUpdateState {
    settings: FirmwareUpdateSettings,
    status: FirmwareStatus,
}

pub type DeviceSender = Sender<DeviceCommand>;
pub type DeviceReceiver = Receiver<DeviceCommand>;

// Fix this later..
#[allow(clippy::too_many_arguments)]
pub async fn spawn_usb_handler(
    mut command_rx: DeviceReceiver,
    mut file_rx: Receiver<PathTypes>,
    mut device_state_rx: Receiver<DeviceStateChange>,
    broadcast_tx: BroadcastSender<PatchEvent>,
    global_tx: Sender<EventTriggers>,
    ready_tx: oneshot::Sender<()>,
    mut shutdown: Shutdown,
    settings: SettingsHandle,
    http_settings: HttpSettings,
    mut file_manager: FileManager,
) {
    let mut firmware_version = None;

    // We can probably either merge these, or struct them..
    let (disconnect_sender, mut disconnect_receiver) = mpsc::channel(16);
    let (event_sender, mut event_receiver) = mpsc::channel(16);
    let (firmware_sender, mut firmware_receiver) = mpsc::channel(1);

    // The channel size depends on how many GoXLRs are simultaneously connected and performing
    // firmware updates.. Let's say.. 6?
    let (firmware_update_sender, mut firmware_update_receiver) = mpsc::channel(6);

    // Spawn a task in the background to check for the latest firmware versions.
    tokio::spawn(check_firmware_versions(
        firmware_sender.clone(),
        settings.get_firmware_source().await,
    ));

    // Create the device detection Sleep Timer..
    let detection_duration = Duration::from_millis(1000);
    let detection_sleep = sleep(Duration::from_millis(0));
    tokio::pin!(detection_sleep);

    // Create the State update Sleep Timer (50ms when active, 250ms when idle)..
    let fast_update_duration = Duration::from_millis(50);
    let idle_update_duration = Duration::from_millis(250);
    let update_sleep = sleep(fast_update_duration);
    tokio::pin!(update_sleep);

    // Timer for checking whether the UI App has appeared
    let mut app_check: Option<String> = None;
    get_app_path(&mut app_check);

    let app_duration = APP_CHECK_INTERVAL;
    let app_sleep = sleep(app_duration);
    tokio::pin!(app_sleep);

    // Get the Driver Type and Details..
    let (interface, version) = get_version();
    let mut driver_interface = DriverDetails { interface, version };

    // Create the Primary Device List, generation map, and 'Ignore' list with progressive backoff..
    let mut devices: HashMap<String, Device> = HashMap::new();
    let mut device_generations: HashMap<String, u64> = HashMap::new();
    let mut next_generation: u64 = 0;
    let mut devices_firmware: HashMap<String, FirmwareUpdateState> = HashMap::new();
    let mut ignore_list: HashMap<DeviceKey, (Instant, u32)> = HashMap::new();

    // Cache autostart state so status rebuilds on fader/encoder moves don't stat() the filesystem.
    let mut autostart_enabled = has_autostart();

    // Run blocking USB open/handshake off the async loop so UI/IPC stay responsive on KVM reconnects.
    let (attach_tx, mut attach_rx) = mpsc::channel::<AttachResult>(1);
    let mut attaching_generation: Option<u64> = None;
    let mut pending_disconnect_generation: Option<u64> = None;
    let mut early_input: HashSet<(String, Option<u64>)> = HashSet::new();

    let mut files = get_files(&mut file_manager, &settings).await;
    let mut daemon_status = get_daemon_status(
        &devices,
        &settings,
        &http_settings,
        &driver_interface,
        &firmware_version,
        &devices_firmware,
        files.clone(),
        &app_check,
        autostart_enabled,
    )
    .await;
    let mut last_status_json: Option<serde_json::Value> = None;

    let mut shutdown_triggered = false;
    let _ = ready_tx.send(());

    loop {
        let mut change_found = false;
        tokio::select! {
            Some(version) = firmware_receiver.recv() => {
                firmware_version = Some(version);
                change_found = true;
            },
            Some(received) = firmware_update_receiver.recv() => {
                match received {
                    FirmwareRequest::SetUpdateState(serial,status) => {
                        if let Some(state) = devices_firmware.get_mut(&serial) {
                            state.status.state = status;
                            state.status.progress = 0;
                            change_found = true;
                        } else {
                            // Only log if the firmware entry wasn't initialized yet instead of panicking.
                            if devices.contains_key(&serial) {
                                warn!("Update state received before firmware state was registered for {}", serial);
                            }
                        }
                    }
                    FirmwareRequest::SetStateProgress(serial, progress) => {
                        if let Some(state) = devices_firmware.get_mut(&serial) {
                            state.status.progress = progress;
                            change_found = true;
                        } else {
                            error!("Update State does not exist! Ignoring.");
                        }
                    }
                    FirmwareRequest::SetError(serial, error) => {
                        debug!("Setting Error: {}", error);
                        if let Some(state) = devices_firmware.get_mut(&serial) {
                            state.status.error = Some(error);
                            change_found = true;
                        } else {
                            error!("Update State does not exist! Ignoring..");
                        }
                    }
                    FirmwareRequest::FirmwareMessage(serial,message) => {
                        if let Some(device) = devices.get_mut(&serial) {
                            // Pass this to the device; progress/state updates emit SetUpdateState /
                            // SetStateProgress explicitly without forcing full status diffs per chunk.
                            device.handle_firmware_message(message).await;
                        } else {
                            // We need to locate the sender, and inform it that the device is gone, these
                            // will pop back a SetError.
                            match message {
                                FirmwareMessages::EnterDFUMode(sender) => {
                                    let _ = sender.send(Err(anyhow!("Device Not Found!")));
                                }
                                FirmwareMessages::BeginEraseNVR(sender) => {
                                    let _ = sender.send(Err(anyhow!("Device Not Found!")));
                                }
                                FirmwareMessages::PollEraseNVR(sender) => {
                                    let _ = sender.send(Err(anyhow!("Device Not Found!")));
                                }
                                FirmwareMessages::UploadFirmwareChunk(_,sender) => {
                                    let _ = sender.send(Err(anyhow!("Device Not Found!")));
                                }
                                FirmwareMessages::ValidateUploadChunk(_,sender) => {
                                    let _ = sender.send(Err(anyhow!("Device Not Found!")));
                                }
                                FirmwareMessages::BeginHardwareVerify(sender) => {
                                    let _ = sender.send(Err(anyhow!("Device Not Found!")));
                                }
                                FirmwareMessages::PollHardwareVerify(sender) => {
                                    let _ = sender.send(Err(anyhow!("Device Not Found!")));
                                }
                                FirmwareMessages::BeginHardwareWrite(sender) => {
                                    let _ = sender.send(Err(anyhow!("Device Not Found!")));
                                }
                                FirmwareMessages::PollHardwareWrite(sender) => {
                                    let _ = sender.send(Err(anyhow!("Device Not Found!")));
                                }
                                FirmwareMessages::RebootGoXLR(sender) => {
                                    let _ = sender.send(Err(anyhow!("Device Not Found!")));
                                }
                            }
                        }
                    }
                }
            }
            Some((key, generation, started, attach_result)) = attach_rx.recv() => {
                attaching_generation = None;
                let disconnected_during_attach = pending_disconnect_generation.take() == Some(generation);
                let (bus_number, address, _) = &key;
                if disconnected_during_attach {
                    early_input.clear();
                    info!(
                        "Device on bus {} address {} (gen {}) disconnected during attach; skipping registration",
                        bus_number, address, generation
                    );
                    continue;
                }
                match attach_result {
                    Ok(mut device) => {
                        let serial_number = device.serial().to_owned();
                        settings
                            .set_device_profile_name(&serial_number, device.profile().name())
                            .await;
                        settings
                            .set_device_mic_profile_name(&serial_number, device.mic_profile().name())
                            .await;
                        settings.save().await;

                        if early_input.remove(&(serial_number.clone(), Some(generation)))
                            || early_input.remove(&(serial_number.clone(), None))
                        {
                            let _ = device.monitor_inputs().await;
                        }
                        info!(
                            "[{}] Device attached (gen {}) in {:?}",
                            serial_number,
                            generation,
                            started.elapsed()
                        );
                        device_generations.insert(serial_number.clone(), generation);
                        devices.insert(serial_number, *device);
                        ignore_list.remove(&key);
                        change_found = true;

                        // Thesycon only reports driver version once a device is connected.
                        if driver_interface.version.is_none() {
                            let (_, version) = get_version();
                            if let Some(version) = version {
                                debug!("Driver Version found, updating.. {}", version);
                                driver_interface.version = Some(version);
                            }
                        }
                    }
                    Err(e) => {
                        early_input.clear();
                        let failures = ignore_list.get(&key).map_or(0, |(_, f)| *f).saturating_add(1);
                        error!(
                            "Couldn't load/initialize GoXLR on bus {} address {} (attempt {}): {}",
                            bus_number, address, failures, e
                        );
                        ignore_list.insert(key, (Instant::now() + retry_delay(failures), failures));
                    }
                }
            },
            () = &mut detection_sleep => {
                let now = Instant::now();
                ignore_list.retain(|_, (expires, failures)| *expires > now || *failures > 0 && now.duration_since(*expires) < Duration::from_secs(60));
                if attaching_generation.is_none() && let Some(device) = find_new_device(&daemon_status, &ignore_list) {
                    let existing_serials: Vec<String> = get_all_serials(&devices);
                    let key: DeviceKey = (
                        device.bus_number(),
                        device.address(),
                        device.identifier().clone(),
                    );
                    let tx = attach_tx.clone();
                    let d_tx = disconnect_sender.clone();
                    let e_tx = event_sender.clone();
                    let attach_settings = settings.clone();
                    let attach_global_tx = global_tx.clone();
                    next_generation = next_generation.wrapping_add(1);
                    if next_generation == 0 {
                        next_generation = 1;
                    }
                    let generation = next_generation;
                    let started = Instant::now();
                    attaching_generation = Some(generation);
                    pending_disconnect_generation = None;

                    // Run both USB open/handshake and Device::new (profile load/backup/apply) off
                    // the primary worker loop so GetStatus stays responsive during KVM attach.
                    tokio::spawn(async move {
                        let opened = tokio::task::spawn_blocking(move || {
                            open_and_identify_device(
                                device,
                                existing_serials,
                                generation,
                                d_tx,
                                e_tx,
                            )
                        })
                        .await
                        .map_err(|e| anyhow!("Device open task panicked: {e}"))
                        .and_then(|res| res);

                        let result = match opened {
                            Ok((handled_device, hardware)) => {
                                Device::new(
                                    handled_device,
                                    hardware,
                                    attach_settings,
                                    attach_global_tx,
                                )
                                .await
                                .map(Box::new)
                            }
                            Err(e) => Err(e),
                        };
                        let _ = tx.send((key, generation, started, result)).await;
                    });
                }
                detection_sleep.as_mut().reset(tokio::time::Instant::now() + detection_duration);
            },
            () = &mut update_sleep => {
                let mut needs_fast = false;
                for device in devices.values_mut() {
                    let updated = device.update_state().await;

                    if let Ok(result) = updated {
                        change_found |= result;
                    }

                    if let Err(error) = updated {
                        warn!("Error Received from {} while updating state: {}", device.serial(), error);
                    }

                    if device.needs_fast_update() {
                        needs_fast = true;
                    }
                }
                let next_interval = if needs_fast {
                    fast_update_duration
                } else {
                    idle_update_duration
                };
                update_sleep.as_mut().reset(tokio::time::Instant::now() + next_interval);
            },
            () = &mut app_sleep => {
                if get_app_path(&mut app_check) {
                    change_found = true;
                }
                app_sleep.as_mut().reset(tokio::time::Instant::now() + APP_CHECK_INTERVAL);
            },
            Some(raw_id) = disconnect_receiver.recv() => {
                let (serial, generation) = decode_device_instance(&raw_id);
                let serial = serial.to_owned();
                if let Some(incoming_gen) = generation && attaching_generation == Some(incoming_gen) {
                    debug!(
                        "[{}] Disconnect arrived while generation {} is still attaching; deferring eviction",
                        serial, incoming_gen
                    );
                    pending_disconnect_generation = Some(incoming_gen);
                    continue;
                }
                if is_stale_generation(device_generations.get(&serial).copied(), generation) {
                    debug!(
                        "[{}] Ignoring stale disconnect for generation {:?} (active: {:?})",
                        serial,
                        generation,
                        device_generations.get(&serial)
                    );
                    continue;
                }
                info!("[{}] Device Disconnected", serial);
                device_generations.remove(&serial);
                devices.remove(&serial);

                // If this device was actively doing a firmware update that's not complete, we should scream
                // INCREDIBLY loudly (in the logs).. We will keep this device around though, the error will
                // be handled by the firmware updater, and presented accordingly.
                if devices_firmware.contains_key(&serial) {
                    let state = devices_firmware.get(&serial).unwrap();
                    match state.status.state {
                        UpdateState::Failed | UpdateState::Pause(_) | UpdateState::Complete => info!("Restarting device after firmware update"),
                        _ => warn!("DEVICE REMOVED BEFORE UPDATE COMPLETE")
                    }
                }
                change_found = true;
            },
            Some(raw_id) = event_receiver.recv() => {
                let (serial, generation) = decode_device_instance(&raw_id);
                let serial = serial.to_owned();
                if let Some(&active_gen) = device_generations.get(&serial)
                    && let Some(incoming_gen) = generation
                    && active_gen != incoming_gen
                {
                    debug!(
                        "[{}] Ignoring stale input event for generation {} (active: {})",
                        serial, incoming_gen, active_gen
                    );
                    continue;
                }
                if let Some(device) = devices.get_mut(&serial) {
                    let result = device.monitor_inputs().await;
                    if let Ok(changed) = result {
                        change_found |= changed;
                    }

                    if let Err(error) = result {
                        warn!("Error Received from {}: {}", device.serial(), error);
                    }

                    if device.needs_fast_update() {
                        shorten_sleep_deadline(
                            update_sleep.as_mut(),
                            tokio::time::Instant::now() + fast_update_duration,
                        );
                    }
                } else if attaching_generation.is_some() {
                    debug!("Input from {} while device is attaching; deferring until ready", serial);
                    early_input.insert((serial, generation));
                } else {
                    warn!("Cannot find registered device with serial: {}", serial);
                }
            }
            Some(event) = device_state_rx.recv() => {
                match event {
                    DeviceStateChange::Shutdown(avoid_write) => {
                        // Make sure this only happens once..
                        if shutdown_triggered {
                            continue;
                        }
                        shutdown_triggered = true;

                        // Flip through all the devices, send a shutdown signal..
                        for device in devices.values_mut() {
                            device.shutdown(avoid_write).await;
                        }

                        // Send a notification that we're done here..
                        let _ = global_tx.send(EventTriggers::DevicesStopped).await;
                    },
                    DeviceStateChange::Sleep(sender) => {
                        debug!("Received Sleep Notification");
                        for device in devices.values_mut() {
                            device.sleep().await;
                        }
                        let _ = sender.send(());
                    },
                    DeviceStateChange::Wake(sender) => {
                        debug!("Received Wake Notification");
                        for device in devices.values_mut() {
                            device.wake().await;
                        }
                        let _ = sender.send(());

                        // We'll set this regardless and refresh the Status object, this
                        // allows the UI to update when waking up.
                        change_found = true;
                    }
                }


            }
            () = shutdown.recv() => {
                info!("Shutting down device worker");
                return;
            },
            Some(command) = command_rx.recv() => {
                match command {
                    DeviceCommand::SendDaemonStatus(sender) => {
                        let _ = sender.send(daemon_status.clone());
                    }

                    DeviceCommand::RunDaemonCommand(command, sender) => {
                        match command {
                            DaemonCommand::StopDaemon => {
                                // These should probably be moved upstream somewhere, they're not
                                // device specific!
                                let _ = global_tx.send(EventTriggers::Stop(false)).await;
                                let _ = sender.send(Ok(()));
                            }
                            DaemonCommand::OpenUi => {
                                let _ = global_tx.send(EventTriggers::OpenUi).await;
                                let _ = sender.send(Ok(()));
                            }
                            DaemonCommand::Activate => {
                                let _ = global_tx.send(EventTriggers::Activate).await;
                                let _ = sender.send(Ok(()));
                            }
                            DaemonCommand::RecoverDefaults(path_type) => {
                                let path = match path_type {
                                    PathTypes::Profiles => settings.get_profile_directory().await,
                                    PathTypes::Presets => settings.get_presets_directory().await,
                                    PathTypes::Icons => settings.get_icons_directory().await,
                                    PathTypes::MicProfiles => settings.get_mic_profile_directory().await,
                                    _ => {
                                        let _ = sender.send(Err(anyhow!("Invalid Path type Sent")));
                                        continue;
                                    }
                                };
                                let _ = sender.send(extract_defaults(path_type, &path));
                            }
                            DaemonCommand::SetAutoStartEnabled(enabled) => {
                                let res = set_autostart(enabled);
                                autostart_enabled = has_autostart();
                                let _ = sender.send(res);
                                change_found = true;
                            }
                            DaemonCommand::SetLogLevel(level) => {
                                settings.set_log_level(level).await;
                                settings.save().await;
                                change_found = true;
                                let _ = sender.send(Ok(()));
                            }
                            DaemonCommand::SetFirmwareSource(source) => {
                                settings.set_firmware_source(source).await;
                                settings.save().await;

                                // Respawn the firmware checker with the new data
                                tokio::spawn(check_firmware_versions(
                                    firmware_sender.clone(),
                                    source,
                                ));

                                let _ = sender.send(Ok(()));
                                change_found = true;
                            }
                            DaemonCommand::SetLocale(language) => {
                                settings.set_selected_locale(language).await;
                                settings.save().await;
                                change_found = true;
                                let _ = sender.send(Ok(()));
                            }
                            DaemonCommand::SetUiLaunchOnLoad(value) => {
                                settings.set_open_ui_on_launch(value).await;
                                settings.save().await;
                                change_found = true;

                                let _ = sender.send(Ok(()));
                            }
                            DaemonCommand::SetShowTrayIcon(enabled) => {
                                settings.set_show_tray_icon(enabled).await;
                                settings.save().await;
                                change_found = true;
                                let _ = sender.send(Ok(()));
                            }
                            DaemonCommand::SetTTSEnabled(enabled) => {
                                settings.set_tts_enabled(enabled).await;
                                settings.save().await;
                                change_found = true;
                                let _ = sender.send(Ok(()));
                            }
                            DaemonCommand::SetAllowNetworkAccess(enabled) => {
                                settings.set_allow_network_access(enabled).await;
                                settings.save().await;
                                change_found = true;
                                let _ = sender.send(Ok(()));
                            }
                            DaemonCommand::OpenPath(path_type) => {
                                // There's nothing we can really do if this errors..
                                let _ = global_tx.send(EventTriggers::Open(path_type)).await;
                                let _ = sender.send(Ok(()));
                            }
                            DaemonCommand::SetSampleGainPct(sample, gain) => {
                                settings.set_sample_gain_percent(sample, gain).await;
                                let _ = sender.send(Ok(()));
                            }
                            DaemonCommand::ApplySampleChange => {
                                // Change is committed, save it..
                                settings.save().await;

                                // Resend the value.
                                files = update_files(files, PathTypes::Samples, &mut file_manager, &settings).await;
                                change_found = true;
                                let _ = sender.send(Ok(()));
                            }
                            DaemonCommand::SetActivatorPath(path) => {
                                if let Some(path) = path {
                                    let raw = path.to_string_lossy().to_string();
                                    if !is_allowed_activator(&raw) {
                                        let _ = sender.send(Err(anyhow!(
                                            "Activator path must point to the GoXLR Utility UI executable"
                                        )));
                                    } else {
                                        settings.set_activate(Some(raw)).await;
                                        settings.save().await;
                                        change_found = true;
                                        let _ = sender.send(Ok(()));
                                    }
                                } else {
                                    settings.set_activate(None).await;
                                    settings.save().await;
                                    change_found = true;
                                    let _ = sender.send(Ok(()));
                                }
                            }
                            DaemonCommand::HandleMacOSAggregates(value) => {
                                settings.set_macos_handle_aggregates(value).await;
                                settings.save().await;

                                change_found = true;
                                let _ = sender.send(Ok(()));
                            }
                        }
                    },

                    DeviceCommand::RunDeviceCommand(serial, command, sender) => {
                        if let Some(device) = devices.get_mut(&serial) {
                            let result = match device.perform_command(command.clone()).await {
                                Ok(result) => {
                                    Ok(result)
                                }
                                Err(error) => {
                                    warn!("Error Executing: {:?}, {}", command, error);
                                    Err(error)
                                }
                            };
                            let _ = sender.send(result);
                            change_found = true;
                            if device.needs_fast_update() {
                                shorten_sleep_deadline(
                                    update_sleep.as_mut(),
                                    tokio::time::Instant::now() + fast_update_duration,
                                );
                            }
                        } else {
                            let _ = sender.send(Err(anyhow!("Device {} is not connected", serial)));
                        }
                    },

                    DeviceCommand::GetDeviceMicLevel(serial, sender) => {
                        if let Some(device) = devices.get_mut(&serial) {
                            let _ = sender.send(device.get_mic_level().await);
                        } else {
                            let _ = sender.send(Err(anyhow!("Device {} is not connected", serial)));
                        }
                    },

                    DeviceCommand::RunFirmwareUpdate(serial, file, force, sender) => {
                        let mut start_update = true;
                        if let Some(device) = devices.get_mut(&serial) {
                            if let Some(state) = devices_firmware.get(&serial) {
                                match state.status.state {
                                    UpdateState::Failed | UpdateState::Complete | UpdateState::Pause(_) => {
                                        warn!("Update attempted before previous update was cleared, continuing because safe.");
                                    }
                                    _ => {
                                        start_update = false;
                                    }
                                }
                            }

                            if start_update {
                                let device_type = device.get_hardware_type();
                                let current_firmware = device.get_firmware_version();

                                // Create and run a firmware updater for this device
                                let update_settings = FirmwareUpdateSettings {
                                    sender: firmware_update_sender.clone(),
                                    device: FirmwareUpdateDevice {
                                        source: settings.get_firmware_source().await,
                                        serial: serial.clone(),
                                        device_type,
                                        current_firmware,
                                    },
                                    file,
                                    force,
                                };
                                let update_state = FirmwareUpdateState {
                                    settings: update_settings.clone(),
                                    status: FirmwareStatus {
                                        state: UpdateState::Starting,
                                        progress: 0,
                                        error: None
                                    },
                                };

                                devices_firmware.insert(serial, update_state);
                                tokio::spawn(start_firmware_update(update_settings));

                                let _ = sender.send(Ok(()));
                                change_found = true;
                            } else {
                                let _ = sender.send(Err(anyhow!("Update Already in progress!")));
                            }
                        } else {
                            let _ = sender.send(Err(anyhow!("Device {} is not connected", serial)));
                        }
                    },
                    DeviceCommand::ContinueFirmwareUpdate(serial, sender) => {
                        if let Some(state) = devices_firmware.get_mut(&serial) {
                            match &state.status.state {
                                UpdateState::Pause(file_info) => {
                                    let file_info = file_info.to_owned();
                                    let update_settings = state.settings.clone();
                                    // Transition out of Pause synchronously so a double-click cannot
                                    // spawn a second concurrent DFU flash task.
                                    state.status.state = UpdateState::Starting;
                                    state.status.progress = 0;
                                    change_found = true;
                                    info!("Continuing Firmware Update..");
                                    tokio::spawn(do_firmware_update(update_settings, file_info));
                                    let _ = sender.send(Ok(()));
                                }
                                _ => {
                                    let _ = sender.send(Err(anyhow!("Update not in Paused State!")));
                                }
                            }
                        } else {
                            let _ = sender.send(Err(anyhow!("Device not performing firmware update.")));
                        }
                    },

                    DeviceCommand::ClearFirmwareState(serial, sender) => {
                        if let Some(device) = devices_firmware.get(&serial) {
                            match &device.status.state {
                                UpdateState::Complete | UpdateState::Failed | UpdateState::Pause(_) => {
                                    if let Some(path) = &device.settings.file {
                                        crate::firmware::firmware_update::cleanup_uploaded_temp_file(path);
                                    }
                                    // We're at a point where this update can be stopped, nuke it from the firmware list..
                                    devices_firmware.remove(&serial);
                                    change_found = true;

                                    let _ = sender.send(Ok(()));
                                },
                                _ => {
                                    // Can't stop it just yet.. :D
                                    let _ = sender.send(Err(anyhow!("Cannot Clear, update in progress..")));
                                }
                            };
                        } else {
                            let _ = sender.send(Err(anyhow!("Device not performing firmware update.")));
                        }
                    }
                }
            },
            Some(path) = file_rx.recv() => {
                // Notify devices if Samples have changed..
                if path == PathTypes::Samples {
                    for device in devices.values_mut() {
                        let _ = device.validate_sampler().await;
                    }
                }

                files = update_files(files, path, &mut file_manager, &settings).await;
                change_found = true;
            }
        }

        if change_found {
            let new_status = get_daemon_status(
                &devices,
                &settings,
                &http_settings,
                &driver_interface,
                &firmware_version,
                &devices_firmware,
                files.clone(),
                &app_check,
                autostart_enabled,
            )
            .await;

            // Only serialize and diff full DaemonStatus when at least one UI subscriber is listening,
            // caching the previous JSON DOM so each change serializes DaemonStatus once instead of twice.
            if broadcast_tx.receiver_count() > 0 {
                if let (Ok(json_old), Ok(json_new)) = (
                    match last_status_json.take() {
                        Some(cached) => Ok(cached),
                        None => serde_json::to_value(&daemon_status),
                    },
                    serde_json::to_value(&new_status),
                ) {
                    let patch = diff(&json_old, &json_new);
                    if !patch.0.is_empty() {
                        let _ = broadcast_tx.send(PatchEvent { data: patch });
                    }
                    last_status_json = Some(json_new);
                }
            } else {
                last_status_json = None;
            }

            daemon_status = new_status;
        }
    }
}

// Dis getting big..
#[allow(clippy::too_many_arguments)]
async fn get_daemon_status(
    devices: &HashMap<String, Device>,
    settings: &SettingsHandle,
    http_settings: &HttpSettings,
    driver_details: &DriverDetails,
    firmware_versions: &Option<EnumMap<DeviceType, Option<FirmwareDetails>>>,
    firmware_state: &HashMap<String, FirmwareUpdateState>,
    files: Files,
    app_check: &Option<String>,
    autostart_enabled: bool,
) -> DaemonStatus {
    let snapshot = settings.snapshot_daemon_status().await;
    let mut status = DaemonStatus {
        config: DaemonConfig {
            http_settings: http_settings.clone(),
            daemon_version: String::from(VERSION),
            driver_interface: driver_details.clone(),
            latest_firmware: firmware_versions.clone(),
            locale: Locale {
                user_locale: snapshot.selected_locale,
                system_locale: SYSTEM_LOCALE.clone(),
            },
            autostart_enabled,
            show_tray_icon: snapshot.show_tray_icon,
            tts_enabled: snapshot.tts_enabled,
            allow_network_access: snapshot.allow_network_access,
            log_level: snapshot.log_level,
            firmware_source: snapshot.firmware_source,
            open_ui_on_launch: snapshot.open_ui_on_launch,
            activation: Activation {
                active_path: snapshot.activate,
                app_path: app_check.clone(),
            },
            platform: env::consts::OS.to_string(),
            handle_macos_aggregates: snapshot.macos_handle_aggregates,
        },
        paths: snapshot.paths,
        files,
        ..Default::default()
    };

    for (serial, state) in firmware_state {
        status
            .firmware
            .insert(serial.to_owned(), state.status.clone());
    }

    for (serial, device) in devices {
        status
            .mixers
            .insert(serial.to_owned(), device.status().await);
    }

    status
}

#[allow(const_item_mutation)]
fn get_app_path(app_check: &mut Option<String>) -> bool {
    if let Some(path) = get_ui_app_path() {
        let mut changed = false;

        // We need to escape the value..
        let wrap = if cfg!(windows) { "\"" } else { "'" };
        let path = format!("{}{}{}", wrap, path.to_string_lossy(), wrap);

        if let Some(old_path) = app_check {
            if *old_path != path {
                app_check.replace(path);
                changed = true;
            }
        } else {
            app_check.replace(path);
            changed = true
        }

        changed
    } else {
        let mut changed = false;
        if app_check.is_some() {
            changed = true;
        }
        app_check.take();
        changed
    }
}

async fn get_sample_files(
    file_manager: &mut FileManager,
    settings: &SettingsHandle,
) -> BTreeMap<String, SampleFile> {
    let file_samples = file_manager.get_samples();
    let config_samples = settings.get_sample_gain_list().await;

    // We need to pair the two together, starting with the file samples..
    let mut samples: BTreeMap<String, SampleFile> = Default::default();
    for (key, value) in file_samples {
        let mut gain = 100;

        if let Some(config_gain) = config_samples.get(&*value) {
            gain = *config_gain;
        }

        samples.insert(
            key,
            SampleFile {
                name: value,
                gain_pct: gain,
            },
        );
    }
    samples
}

async fn get_files(file_manager: &mut FileManager, settings: &SettingsHandle) -> Files {
    Files {
        profiles: file_manager.get_profiles(),
        mic_profiles: file_manager.get_mic_profiles(),
        presets: file_manager.get_presets(),
        samples: get_sample_files(file_manager, settings).await,
        icons: file_manager.get_icons(),
    }
}

async fn update_files(
    files: Files,
    file_type: PathTypes,
    file_manager: &mut FileManager,
    settings: &SettingsHandle,
) -> Files {
    // Only re-poll for the changed type.
    Files {
        profiles: if file_type != PathTypes::Profiles {
            files.profiles
        } else {
            file_manager.get_profiles()
        },

        mic_profiles: if file_type != PathTypes::MicProfiles {
            files.mic_profiles
        } else {
            file_manager.get_mic_profiles()
        },

        presets: if file_type != PathTypes::Presets {
            files.presets
        } else {
            file_manager.get_presets()
        },

        samples: if file_type != PathTypes::Samples {
            files.samples
        } else {
            get_sample_files(file_manager, settings).await
        },

        icons: if file_type != PathTypes::Icons {
            files.icons
        } else {
            file_manager.get_icons()
        },
    }
}

fn find_new_device(
    current_status: &DaemonStatus,
    devices_to_ignore: &HashMap<DeviceKey, (Instant, u32)>,
) -> Option<GoXLRDevice> {
    let now = Instant::now();

    let goxlr_devices = find_devices();
    goxlr_devices.into_iter().find(|device| {
        // Check the Mixers on the existing DaemonStatus..
        !current_status.mixers.values().any(|d| {
            if let Some(identifier) = device.identifier()
                && let Some(device_identifier) = &d.hardware.usb_device.identifier
            {
                return identifier.clone() == device_identifier.clone();
            }

            d.hardware.usb_device.bus_number == device.bus_number()
                && d.hardware.usb_device.address == device.address()
        }) && !devices_to_ignore
            .iter()
            .any(|((bus_number, address, identifier), (expires, _))| {
                if let Some(identifier) = identifier
                    && let Some(device_identifier) = device.identifier()
                {
                    return identifier == device_identifier && expires > &now;
                }

                *bus_number == device.bus_number() && *address == device.address() && expires > &now
            })
    })
}

fn get_all_serials(existing_devices: &HashMap<String, Device>) -> Vec<String> {
    let mut serials: Vec<String> = vec![];

    for device in existing_devices {
        serials.push(device.0.clone());
    }

    serials
}

fn open_and_identify_device(
    device: GoXLRDevice,
    existing_serials: Vec<String>,
    generation: u64,
    disconnect_sender: Sender<String>,
    event_sender: Sender<String>,
) -> Result<(Box<dyn FullGoXLRDevice>, HardwareStatus)> {
    let device_copy = device.clone();

    let mut handled_device = from_device(device, disconnect_sender, event_sender, false)?;
    let descriptor = handled_device.get_descriptor()?;

    let device_type = match descriptor.product_id() {
        PID_GOXLR_FULL => DeviceType::Full,
        PID_GOXLR_MINI => DeviceType::Mini,
        _ => DeviceType::Unknown,
    };
    let device_version = descriptor.device_version();
    let version = (device_version.0, device_version.1, device_version.2);
    let usb_device = UsbProductInformation {
        manufacturer_name: descriptor.device_manufacturer(),
        product_name: descriptor.product_name(),
        bus_number: device_copy.bus_number(),
        address: device_copy.address(),
        identifier: device_copy.identifier().clone(),
        version,
    };
    let (mut serial_number, manufactured_date) = handled_device.get_serial_number()?;
    if serial_number.is_empty() {
        let mut serial = String::from("");
        for i in 0..=24 {
            serial = format!("UNKNOWN-SN-{i}");
            if !existing_serials.contains(&serial) {
                break;
            }
        }

        warn!(
            "This GoXLR isn't reporting a serial number, this may cause issues if you're running with multiple devices."
        );
        serial_number = serial;
        warn!("Generated Internal Serial Number: {}", serial_number);
    }
    handled_device.set_unique_identifier(encode_device_instance(&serial_number, generation));

    let colour_way = if serial_number.ends_with("AAI") || serial_number.ends_with("3AA") {
        ColourWay::White
    } else {
        ColourWay::Black
    };

    let hardware = HardwareStatus {
        versions: handled_device.get_firmware_version()?,
        serial_number,
        manufactured_date,
        device_type,
        colour_way,
        usb_device,
    };
    Ok((handled_device, hardware))
}

type FwSender = Sender<EnumMap<DeviceType, Option<FirmwareDetails>>>;
async fn check_firmware_versions(x: FwSender, source: FirmwareSource) {
    let full_key = "version";
    let mini_key = "miniVersion";

    let full_changelog = "GoXLRFirmwareUpdateInfo";
    let mini_changelog = "MiniFirmwareUpdateInfo";

    let mut map: EnumMap<DeviceType, Option<FirmwareDetails>> = EnumMap::default();

    let client = if let Ok(client) = ClientBuilder::new()
        .connect_timeout(Duration::from_secs(2))
        .timeout(Duration::from_secs(5))
        .tcp_keepalive(Duration::from_secs(30))
        .tcp_nodelay(true)
        .pool_idle_timeout(Duration::from_secs(30))
        .pool_max_idle_per_host(1)
        .build()
    {
        client
    } else {
        // This shouldn't happen, but just in case
        warn!("Unable to Build HTTP Client");
        return;
    };

    debug!("Performing Firmware Version Check..");
    let url = format!("{}{}", FIRMWARE_PATHS[source], "UpdateManifest_v3.xml");
    if let Ok(response) = client.get(url).send().await {
        if response.status() != StatusCode::OK {
            warn!(
                "Firmware Version Check Failed, Invalid Response Code: {}",
                response.status()
            );
            let _ = x.send(map).await;
            return;
        }

        if let Ok(text) = response.text().await {
            // Parse this into an XML tree...
            if let Ok(root) = Element::parse(text.as_bytes()) {
                if root.attributes.contains_key(mini_key) {
                    let change_log = if root.attributes.contains_key(mini_changelog) {
                        Some(root.attributes[mini_changelog].clone())
                    } else {
                        None
                    };
                    map[DeviceType::Mini] = Some(FirmwareDetails {
                        version: VersionNumber::from(root.attributes[mini_key].clone()),
                        change_log,
                    });
                } else {
                    warn!("{mini_key} node not found in result");
                }

                // We can probably abstract this slightly, the mini and full behaviours are the same.
                if root.attributes.contains_key(full_key) {
                    let change_log = if root.attributes.contains_key(full_changelog) {
                        Some(root.attributes[full_changelog].clone())
                    } else {
                        None
                    };
                    map[DeviceType::Full] = Some(FirmwareDetails {
                        version: VersionNumber::from(root.attributes[full_key].clone()),
                        change_log,
                    });
                } else {
                    warn!("{full_key} node not found in result");
                }
            } else {
                warn!("Unable to Parse the XML Response from the TC-Helicon Update Server");
            }
        } else {
            warn!("Failed to Fetch a Response from the TC-Helicon Update Server");
        }
    } else {
        warn!("Unable to connect to the TC-Helicon Update Server");
    }

    debug!("Firmware Update Process Finished");
    let _ = x.send(map).await;
}

#[cfg(test)]
mod tests {
    use super::{
        decode_device_instance, encode_device_instance, is_stale_generation, shorten_sleep_deadline,
    };
    use std::time::Duration;

    #[test]
    fn device_instance_generation_round_trip_and_stale_guard() {
        let encoded = encode_device_instance("S190900000AAA", 7);
        assert_eq!(decode_device_instance(&encoded), ("S190900000AAA", Some(7)));
        assert_eq!(
            decode_device_instance("S190900000AAA"),
            ("S190900000AAA", None)
        );
        assert_eq!(
            decode_device_instance("SN#weird#42"),
            ("SN#weird", Some(42))
        );

        // Active generation 7: disconnect for gen 6 is stale, gen 7 is current.
        assert!(is_stale_generation(Some(7), Some(6)));
        assert!(!is_stale_generation(Some(7), Some(7)));
        assert!(!is_stale_generation(Some(7), None));
        // Device already removed: delayed disconnect for gen 6 is stale.
        assert!(is_stale_generation(None, Some(6)));
    }

    #[tokio::test]
    async fn shorten_sleep_deadline_pulls_earlier_but_never_pushes_later() {
        let base = tokio::time::Instant::now();
        let sleep = tokio::time::sleep_until(base + Duration::from_millis(250));
        tokio::pin!(sleep);

        // Pulling idle (250ms) earlier to 50ms succeeds.
        let earlier = base + Duration::from_millis(50);
        shorten_sleep_deadline(sleep.as_mut(), earlier);
        assert_eq!(sleep.deadline(), earlier);

        // Subsequent event trying to reset to 80ms must NOT push the 50ms deadline back.
        let later = base + Duration::from_millis(80);
        shorten_sleep_deadline(sleep.as_mut(), later);
        assert_eq!(sleep.deadline(), earlier);
    }
}
