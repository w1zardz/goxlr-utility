use anyhow::{Context, Result};
use chrono::Utc;
use log::{debug, warn};
use std::fs;
use std::path::{Path, PathBuf};

const SNAPSHOT_LIMIT_PER_PROFILE: usize = 20;

#[derive(Clone, Copy)]
pub enum SnapshotKind {
    Device,
    Microphone,
}

impl SnapshotKind {
    fn directory(self) -> &'static str {
        match self {
            Self::Device => "profiles",
            Self::Microphone => "mic-profiles",
        }
    }

    fn extension(self) -> &'static str {
        match self {
            Self::Device => "goxlr",
            Self::Microphone => "goxlrMicProfile",
        }
    }
}

/// Saves a timestamped snapshot copy of an on-disk profile before modifying or deleting it.
/// Retains the most recent 20 snapshots per profile under `<backup_dir>/snapshots/`.
pub fn create_profile_snapshot(
    source_directory: &Path,
    backup_directory: &Path,
    profile_name: &str,
    kind: SnapshotKind,
    reason: &str,
) -> Result<Option<PathBuf>> {
    let source = source_directory.join(format!("{profile_name}.{}", kind.extension()));
    if !source.is_file() {
        return Ok(None);
    }

    let safe_name = safe_component(profile_name);
    let snapshot_directory = backup_directory
        .join("snapshots")
        .join(kind.directory())
        .join(&safe_name);
    fs::create_dir_all(&snapshot_directory).with_context(|| {
        format!(
            "Unable to create snapshot directory {}",
            snapshot_directory.display()
        )
    })?;

    let timestamp = Utc::now().format("%Y%m%dT%H%M%S%6fZ");
    let destination = snapshot_directory.join(format!(
        "{timestamp}-{}-{safe_name}.{}",
        safe_component(reason),
        kind.extension()
    ));
    fs::copy(&source, &destination).with_context(|| {
        format!(
            "Unable to snapshot {} to {}",
            source.display(),
            destination.display()
        )
    })?;

    if let Err(error) = prune_snapshots(&snapshot_directory, SNAPSHOT_LIMIT_PER_PROFILE) {
        warn!("Unable to prune old profile snapshots: {error:#}");
    }
    debug!("Created profile snapshot at {}", destination.display());
    Ok(Some(destination))
}

fn prune_snapshots(snapshot_directory: &Path, keep: usize) -> Result<()> {
    let mut entries: Vec<PathBuf> = fs::read_dir(snapshot_directory)?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_file())
        .collect();
    if entries.len() <= keep {
        return Ok(());
    }
    entries.sort();
    let remove_count = entries.len() - keep;
    for old in &entries[..remove_count] {
        let _ = fs::remove_file(old);
    }
    Ok(())
}

fn safe_component(value: &str) -> String {
    let cleaned: String = value
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = cleaned.trim_matches('_');
    if trimmed.is_empty() {
        "profile".to_string()
    } else {
        trimmed.chars().take(64).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::{SnapshotKind, create_profile_snapshot, prune_snapshots};
    use std::fs;

    #[test]
    fn creates_and_prunes_versioned_profile_snapshots() {
        let root = std::env::temp_dir().join(format!("goxlr-snap-test-{}", std::process::id()));
        let src = root.join("mic-profiles");
        let bak = root.join("backups");
        fs::create_dir_all(&src).unwrap();
        fs::write(src.join("Lewitt 440.goxlrMicProfile"), b"<MicProfileTree/>").unwrap();

        let snap =
            create_profile_snapshot(&src, &bak, "Lewitt 440", SnapshotKind::Microphone, "save")
                .unwrap()
                .expect("snapshot created");
        assert!(snap.is_file());

        let dir = snap.parent().unwrap();
        for i in 0..5 {
            fs::write(
                dir.join(format!("20260101T00000{i}Z-old.goxlrMicProfile")),
                b"x",
            )
            .unwrap();
        }
        prune_snapshots(dir, 3).unwrap();
        let remaining = fs::read_dir(dir).unwrap().count();
        assert_eq!(remaining, 3);

        let _ = fs::remove_dir_all(&root);
    }
}
