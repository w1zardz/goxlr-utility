/*
This is simply a struct that manages and returns a list of files in various directories.

This will trigger mpsc events whenever a

This has been created as a separate mod primarily because profile.rs is big enough, and
secondly because it's managing different types of files
 */

use std::collections::{BTreeMap, HashSet};
use std::ffi::OsString;
use std::fs;
use std::fs::{File, create_dir_all};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use anyhow::{Context, Result, anyhow, bail};
// use futures::channel::mpsc::{channel, Receiver};
// use futures::{SinkExt, StreamExt};
use log::{debug, info, warn};

use glob::glob;
use goxlr_ipc::PathTypes;
use notify::event::{CreateKind, ModifyKind, RemoveKind, RenameMode};
use notify::{Config, Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use tokio::sync::mpsc;
use tokio::sync::mpsc::{Receiver, Sender};

use crate::{SettingsHandle, Shutdown};

// This should probably be handled with an EnumSet..
#[derive(Debug, Clone)]
pub struct FilePaths {
    pub profiles: PathBuf,
    pub mic_profiles: PathBuf,
    pub presets: PathBuf,
    pub icons: PathBuf,
    pub samples: PathBuf,
    pub backups: PathBuf,
}

#[derive(Debug)]
pub struct FileManager {
    paths: FilePaths,
}

impl FileManager {
    pub async fn new(settings: &SettingsHandle) -> Self {
        let paths = FileManager::get_file_paths_from_settings(settings).await;
        FileManager::create_paths(&paths);

        Self { paths }
    }

    pub async fn get_file_paths_from_settings(settings: &SettingsHandle) -> FilePaths {
        FilePaths {
            profiles: settings.get_profile_directory().await,
            mic_profiles: settings.get_mic_profile_directory().await,
            presets: settings.get_presets_directory().await,
            icons: settings.get_icons_directory().await,
            samples: settings.get_samples_directory().await,
            backups: settings.get_backup_directory().await,
        }
    }

    pub fn create_paths(paths: &FilePaths) {
        if !paths.profiles.exists() {
            if let Err(e) = create_path(&paths.profiles) {
                warn!("Unable to Create Path: {:?}, {}", paths.profiles, e);
            } else if let Err(e) = extract_defaults(PathTypes::Profiles, &paths.profiles) {
                warn!("Unable to Extract Default Profiles: {}", e);
            }
        }

        // Microphone Path..
        if !&paths.mic_profiles.exists() {
            if let Err(e) = create_path(&paths.mic_profiles) {
                warn!("Unable to Create Path: {:?}, {}", paths.mic_profiles, e);
            } else if let Err(e) = extract_defaults(PathTypes::MicProfiles, &paths.mic_profiles) {
                warn!("Unable to Extract Default Mic Profiles {}", e);
            }
        }

        // Presets Path..
        if !&paths.presets.exists() {
            if let Err(e) = create_path(&paths.presets) {
                warn!("Unable to Create Path: {:?}, {}", paths.presets, e);
            } else if let Err(e) = extract_defaults(PathTypes::Presets, &paths.presets) {
                warn!("Unable to Extract Default Presets: {}", e);
            }
        }

        // Icons..
        if !&paths.icons.exists() {
            if let Err(e) = create_path(&paths.icons) {
                warn!("Unable to Create Path: {:?}, {}", paths.icons, e);
            } else if let Err(e) = extract_defaults(PathTypes::Icons, &paths.icons) {
                warn!("Unable to Extract Default Icons: {}", e);
            }
        }

        // This will create the Samples and Samples/Recorded directories
        let recorded_path = &paths.samples.join("Recorded");
        if !recorded_path.exists()
            && let Err(e) = create_path(recorded_path)
        {
            warn!("Unable to Create Path: {:?}, {}", recorded_path, e);
        }

        if !&paths.backups.exists()
            && let Err(e) = create_path(&paths.backups)
        {
            warn!("Unable to Create Path: {:?}, {}", paths.backups, e);
        }
    }

    pub fn get_profiles(&mut self) -> Vec<String> {
        let path = self.paths.profiles.clone();
        let extension = ["goxlr"].to_vec();
        self.get_files_from_path(path, extension, false)
    }

    pub fn get_mic_profiles(&mut self) -> Vec<String> {
        let path = self.paths.mic_profiles.clone();
        let extension = ["goxlrMicProfile"].to_vec();

        self.get_files_from_path(path, extension, false)
    }

    pub fn get_presets(&mut self) -> Vec<String> {
        let path = self.paths.presets.clone();
        let extension = ["preset"].to_vec();

        self.get_files_from_path(path, extension, false)
    }

    pub fn get_samples(&mut self) -> BTreeMap<String, String> {
        let base_path = self.paths.samples.clone();
        let extensions = ["wav", "mp3", "ogg", "flac"].to_vec();

        self.get_recursive_file_list(base_path, extensions)
    }

    pub fn get_icons(&mut self) -> Vec<String> {
        let path = self.paths.icons.clone();
        let extension = ["gif", "jpg", "png"].to_vec();

        self.get_files_from_path(path, extension, true)
    }

    fn get_recursive_file_list(
        &self,
        path: PathBuf,
        extensions: Vec<&str>,
    ) -> BTreeMap<String, String> {
        let mut paths: Vec<PathBuf> = Vec::new();
        let escaped_root = glob::Pattern::escape(&path.to_string_lossy());

        for extension in extensions {
            let format = format!("{escaped_root}/**/*.{extension}");
            if let Ok(files) = glob(format.as_str()) {
                for entry in files.flatten() {
                    paths.push(entry);
                }
            }
        }

        let mut map: BTreeMap<String, String> = BTreeMap::new();
        for file_path in paths {
            if let (Ok(rel), Some(file_name)) =
                (file_path.strip_prefix(&path), file_path.file_name())
            {
                map.insert(
                    rel.to_string_lossy().to_string(),
                    file_name.to_string_lossy().to_string(),
                );
            }
        }
        map
    }

    fn get_files_from_path(
        &self,
        path: PathBuf,
        extensions: Vec<&str>,
        with_extension: bool,
    ) -> Vec<String> {
        let mut result = self.get_files_from_drive(path, extensions.clone(), with_extension);
        result.sort_by_key(|a| a.to_lowercase());
        result.dedup();
        result
    }

    fn get_files_from_drive(
        &self,
        path: PathBuf,
        extensions: Vec<&str>,
        with_extension: bool,
    ) -> Vec<String> {
        if let Ok(list) = path.read_dir() {
            return list
                .filter_map(|entry| {
                    entry
                        .ok()
                        // Make sure this has an extension..
                        .filter(|e| e.path().extension().is_some())
                        // Is it the extension we're looking for?
                        .filter(|e| {
                            let path = e.path();
                            let os_ext = path.extension().unwrap();
                            for extension in extensions.clone() {
                                if extension == os_ext {
                                    return true;
                                }
                            }
                            false
                        })
                        // Get the File Name..
                        .and_then(|e| {
                            if with_extension {
                                e.path()
                                    .file_name()
                                    .and_then(|n| n.to_str().map(String::from))
                            } else {
                                e.path().file_stem().and_then(
                                    // Convert it to a String..
                                    |n| n.to_str().map(String::from),
                                )
                            }
                        })
                    // Collect the result.
                })
                .collect::<Vec<String>>();
        }

        Vec::new()
    }
    pub fn paths(&self) -> &FilePaths {
        &self.paths
    }
}

pub async fn spawn_file_notification_service(
    paths: FilePaths,
    sender: Sender<PathTypes>,
    mut shutdown_signal: Shutdown,
) -> Result<()> {
    let watcher = create_watcher();
    if let Err(error) = watcher {
        warn!("Error Creating the File Watcher, aborting: {:?}", error);
        bail!("Error Creating the File Watcher: {:?}", error);
    }

    // Create the worker..
    let (mut watcher, mut rx) = watcher.unwrap();

    // Add the Paths to the Watcher..
    if let Err(error) = watcher.watch(&paths.profiles, RecursiveMode::NonRecursive) {
        warn!("Unable to Monitor Profiles Path: {:?}", error);
    }
    if let Err(error) = watcher.watch(&paths.mic_profiles, RecursiveMode::NonRecursive) {
        warn!("Unable to Monitor the Microphone Profile Path {:?}", error);
    }
    if let Err(error) = watcher.watch(&paths.presets, RecursiveMode::NonRecursive) {
        warn!("Unable to Monitor the Presets Path: {:?}", error)
    }
    if let Err(error) = watcher.watch(&paths.icons, RecursiveMode::NonRecursive) {
        warn!("Unable to monitor the Icons Path: {:?}", error);
    }
    if let Err(error) = watcher.watch(&paths.samples, RecursiveMode::Recursive) {
        warn!("Unable to Monitor the Samples Path: {:?}", error);
    }

    // Wait for any changes..
    loop {
        tokio::select! {
            () = shutdown_signal.recv() => {
                debug!("Shutdown Signal Received.");
                break;
            },
            result = rx.recv() => {
                if let Some(result) = result {
                    match result {
                        Ok(event) => {
                            match event.kind {
                                // Triggered on the Creation of a file / folder..
                                EventKind::Create(CreateKind::File) |
                                EventKind::Create(CreateKind::Folder) |
                                EventKind::Create(CreateKind::Any) |

                                // Triggered on the Removal of a File / Folder
                                EventKind::Remove(RemoveKind::File) |
                                EventKind::Remove(RemoveKind::Folder) |
                                EventKind::Remove(RemoveKind::Any) |

                                // Triggered on Rename / Move of a file
                                EventKind::Modify(ModifyKind::Name(RenameMode::From)) |
                                EventKind::Modify(ModifyKind::Name(RenameMode::To)) |
                                EventKind::Modify(ModifyKind::Name(RenameMode::Both)) => {

                                    let Some(path) = event.paths.first() else {
                                        continue;
                                    };
                                    if path.starts_with(&paths.profiles) {
                                        let _ = sender.send(PathTypes::Profiles).await;
                                        continue;
                                    }

                                    if path.starts_with(&paths.mic_profiles) {
                                        let _ = sender.send(PathTypes::MicProfiles).await;
                                        continue;
                                    }

                                    if path.starts_with(&paths.icons) {
                                        let _ = sender.send(PathTypes::Icons).await;
                                        continue;
                                    }

                                    if path.starts_with(&paths.presets) {
                                        let _ = sender.send(PathTypes::Presets).await;
                                        continue;
                                    }

                                    if path.starts_with(&paths.samples) {
                                        let _ = sender.send(PathTypes::Samples).await;
                                        continue;
                                    }
                                },

                                _ => {
                                    // Do nothing, not our kind of event!
                                }
                            }
                        },
                        Err(error) => {
                            warn!("Error Reading File Event: {:?}", error);
                        }
                    }
                }
            }
        }
    }
    Ok(())
}

fn create_watcher() -> notify::Result<(RecommendedWatcher, Receiver<notify::Result<Event>>)> {
    let (tx, rx) = mpsc::channel(1);

    let watcher = RecommendedWatcher::new(
        move |res| {
            let _ = tx.blocking_send(res);
        },
        Config::default(),
    )?;

    Ok((watcher, rx))
}

/// Pre-indexed snapshot of files under the samples directory so `validate_sampler`
/// checks every track in O(1) after a single directory traversal instead of running
/// one recursive `glob()` per track.
#[derive(Debug, Default)]
pub struct SampleFileIndex {
    entries: HashSet<String>,
}

impl SampleFileIndex {
    pub fn scan(root: &Path) -> Self {
        let mut entries = HashSet::new();
        let mut stack = vec![root.to_path_buf()];

        while let Some(dir) = stack.pop() {
            let Ok(read_dir) = fs::read_dir(&dir) else {
                continue;
            };
            for entry in read_dir.flatten() {
                let Ok(file_type) = entry.file_type() else {
                    continue;
                };
                let path = entry.path();
                if file_type.is_dir() {
                    stack.push(path);
                } else if file_type.is_file()
                    && let Ok(rel) = path.strip_prefix(root)
                {
                    let parts: Vec<String> = rel
                        .components()
                        .filter_map(|c| match c {
                            std::path::Component::Normal(s) => Some(normalize_sample_component(s)),
                            _ => None,
                        })
                        .collect();
                    for start in 0..parts.len() {
                        entries.insert(parts[start..].join("/"));
                    }
                }
            }
        }

        Self { entries }
    }

    pub fn contains(&self, file: &Path) -> bool {
        let mut parts = Vec::new();
        for part in file.components() {
            match part {
                std::path::Component::Normal(s) => parts.push(normalize_sample_component(s)),
                std::path::Component::CurDir => {}
                std::path::Component::ParentDir
                | std::path::Component::RootDir
                | std::path::Component::Prefix(_) => return false,
            }
        }
        if parts.is_empty() {
            return false;
        }
        self.entries.contains(&parts.join("/"))
    }
}

fn normalize_sample_component(component: &std::ffi::OsStr) -> String {
    let raw = component.to_string_lossy();
    if cfg!(windows) {
        raw.to_lowercase()
    } else {
        raw.into_owned()
    }
}

pub fn find_file_in_path(path: PathBuf, file: PathBuf) -> Option<PathBuf> {
    if file.components().any(|part| {
        matches!(
            part,
            std::path::Component::ParentDir
                | std::path::Component::RootDir
                | std::path::Component::Prefix(_)
        )
    }) {
        return None;
    }

    let escaped_root = glob::Pattern::escape(&path.to_string_lossy());
    let escaped_file = glob::Pattern::escape(&file.to_string_lossy());
    let format = format!("{escaped_root}/**/{escaped_file}");
    if let Ok(files) = glob(format.as_str()) {
        return files.flatten().next();
    }

    None
}

pub fn create_path(path: &Path) -> Result<()> {
    if !path.exists() {
        // Attempt to create the profile directory..
        if let Err(e) = create_dir_all(path) {
            Err(e).context(format!("Could not create path {}", path.to_string_lossy()))?;
        } else {
            info!("Created Path: {}", path.to_string_lossy());
        }
    }
    Ok(())
}

pub fn validate_file_stem(name: &str) -> Result<()> {
    if name.is_empty()
        || name == "."
        || name == ".."
        || name.contains('/')
        || name.contains('\\')
        || name.contains(':')
        || name.contains('\0')
        || name.chars().any(|c| c.is_control())
    {
        bail!("Invalid file name: {:?}", name);
    }
    Ok(())
}

pub fn can_create_new_file(path: PathBuf) -> Result<()> {
    if let Some(parent) = path.parent()
        && !parent.exists()
    {
        bail!("Parent Directory doesn't exist");
    }

    if path.exists() {
        return Err(anyhow!("File already exists."));
    }

    // Attempt to create a file in the path, throw an error if fails..
    File::create(&path)?;

    // Remove the file again.
    fs::remove_file(&path)?;

    Ok(())
}

const DEFAULTS_BINARY: &str = "goxlr-defaults";
pub fn extract_defaults(file_type: PathTypes, path: &Path) -> Result<()> {
    let binary_name = if cfg!(target_os = "windows") {
        format!("{DEFAULTS_BINARY}.exe")
    } else {
        String::from(DEFAULTS_BINARY)
    };

    let mut binary_path = None;

    // There are three possible places to check for this, the CWD, the binary WD, and $PATH
    let cwd = std::env::current_dir()?.join(binary_name.clone());
    if cwd.exists() {
        binary_path.replace(cwd);
    }

    if binary_path.is_none()
        && let Some(parent) = std::env::current_exe()?.parent()
    {
        let bin = parent.join(binary_name.clone());
        if bin.exists() {
            binary_path.replace(bin);
        }
    }

    let final_bin = if let Some(path) = binary_path {
        path.into_os_string()
    } else {
        OsString::from(binary_name)
    };

    let file_type = match file_type {
        PathTypes::Profiles => "profiles",
        PathTypes::MicProfiles => "mic-profiles",
        PathTypes::Presets => "presets",
        PathTypes::Icons => "icons",
        _ => bail!("Invalid File Type Specified"),
    };

    let command = Command::new(final_bin)
        .arg(file_type)
        .arg(path)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .output();

    match command {
        Ok(output) => {
            if !output.status.success()
                && let Some(code) = output.status.code()
            {
                bail!("Unable to extract defaults, Error Code: {}", code);
            }
        }
        Err(error) => {
            bail!("Unable to run Default extractor: {}", error);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{SampleFileIndex, find_file_in_path, validate_file_stem};
    use std::fs;
    use std::path::PathBuf;

    #[test]
    fn validate_file_stem_rejects_traversal_and_allows_normal_names() {
        assert!(validate_file_stem("Color").is_ok());
        assert!(validate_file_stem("02.03.2026 + fresh air obs").is_ok());
        assert!(validate_file_stem("").is_err());
        assert!(validate_file_stem("..").is_err());
        assert!(validate_file_stem("../escape").is_err());
        assert!(validate_file_stem("a\\b").is_err());
        assert!(validate_file_stem("a/b").is_err());
        assert!(validate_file_stem("C:evil").is_err());
        assert!(validate_file_stem("profile:stream").is_err());
    }

    #[test]
    fn find_file_in_path_escapes_glob_chars_and_blocks_traversal() {
        let base =
            std::env::temp_dir().join(format!("goxlr-files-test-{}-dir[1]", std::process::id()));
        let sub = base.join("sub[a]");
        fs::create_dir_all(&sub).unwrap();
        let sample = sub.join("clip[01].wav");
        fs::write(&sample, b"wav").unwrap();

        let found = find_file_in_path(base.clone(), PathBuf::from("clip[01].wav"));
        assert_eq!(found.as_deref(), Some(sample.as_path()));
        assert!(find_file_in_path(base.clone(), PathBuf::from("../clip[01].wav")).is_none());
        assert!(find_file_in_path(base.clone(), sample.clone()).is_none());

        let index = SampleFileIndex::scan(&base);
        assert!(index.contains(&PathBuf::from("clip[01].wav")));
        assert!(index.contains(&PathBuf::from("sub[a]/clip[01].wav")));
        assert!(!index.contains(&PathBuf::from("../clip[01].wav")));
        assert!(!index.contains(&sample));
        assert!(!index.contains(&PathBuf::from("missing.wav")));

        let _ = fs::remove_dir_all(&base);
    }
}
