use anyhow::{Result, anyhow};
use std::fs::{self, File, OpenOptions};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Atomically writes a file via a unique sibling temp file, fsync, and rename.
/// Never deletes the destination first, so crashes/BSODs leave either the old or new file intact.
pub fn atomic_write<F>(path: impl AsRef<Path>, write: F) -> Result<()>
where
    F: FnOnce(&File) -> Result<()>,
{
    let path = path.as_ref();
    let file_name = path
        .file_name()
        .ok_or_else(|| anyhow!("Invalid file path: {:?}", path))?;
    let directory = match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    };

    let count = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let temp_path = directory.join(format!(
        ".{}.{}-{}.tmp",
        file_name.to_string_lossy(),
        std::process::id(),
        count
    ));

    let result: Result<()> = (|| {
        let file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp_path)?;
        write(&file)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temp_path, path)?;
        Ok(())
    })();

    if result.is_err() {
        let _ = fs::remove_file(&temp_path);
        return result;
    }

    #[cfg(unix)]
    if let Ok(dir) = File::open(directory) {
        let _ = dir.sync_all();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::atomic_write;
    use anyhow::bail;
    use std::fs;
    use std::io::Write;

    #[test]
    fn atomic_write_replaces_target_and_cleans_temp_on_failure() {
        let dir = std::env::temp_dir().join(format!("goxlr-atomic-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.json");

        atomic_write(&path, |mut f| Ok(f.write_all(b"v1")?)).unwrap();
        atomic_write(&path, |mut f| Ok(f.write_all(b"v2")?)).unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"v2");

        let failed = atomic_write(&path, |mut f| {
            f.write_all(b"partial")?;
            bail!("simulated crash");
        });
        assert!(failed.is_err());
        assert_eq!(fs::read(&path).unwrap(), b"v2");

        let leftovers: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(leftovers.is_empty());

        let _ = fs::remove_dir_all(&dir);
    }
}
