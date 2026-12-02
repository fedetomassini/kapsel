use std::path::{Path, PathBuf};

pub const PORTABLE_MARKER: &str = "kapsel.portable";

/// A marker beside the executable opts in; never resolve portable data against the working directory.
pub fn portable_directory() -> Result<Option<PathBuf>, String> {
    static DIRECTORY: std::sync::OnceLock<Result<Option<PathBuf>, String>> =
        std::sync::OnceLock::new();
    let directory = DIRECTORY
        .get_or_init(|| {
            let executable =
                std::env::current_exe().map_err(|_| "Cannot resolve the executable location.")?;
            portable_directory_at(&executable)
        })
        .clone()?;
    if let Some(path) = &directory {
        check_directory(path)?;
    }
    Ok(directory)
}

fn portable_directory_at(executable: &Path) -> Result<Option<PathBuf>, String> {
    let parent = executable
        .parent()
        .ok_or("Executable has no parent directory.")?;
    let marker = parent.join(PORTABLE_MARKER);
    let metadata = match std::fs::symlink_metadata(&marker) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err("Cannot inspect the portable marker.".into()),
    };
    if !metadata.is_file() || linked(&metadata) || metadata.len() != 0 {
        return Err("Portable marker must be an empty, regular, non-linked file.".into());
    }
    let directory = parent.join("Data");
    check_directory(&directory)?;
    Ok(Some(directory))
}

pub(crate) fn check_directory(path: &Path) -> Result<(), String> {
    match std::fs::symlink_metadata(path) {
        Ok(metadata) if !metadata.is_dir() || linked(&metadata) => {
            Err("Data/log directory must be a regular, non-linked directory.".into())
        }
        Ok(_) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(_) => Err("Cannot inspect the data/log directory.".into()),
    }
}

fn linked(metadata: &std::fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        metadata.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    {
        metadata.file_type().is_symlink()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn portable_process_ignores_working_directory_and_preference_override() {
        const CHILD_ROOT: &str = "KAPSEL_PORTABLE_TEST_ROOT";
        if let Some(root) = std::env::var_os(CHILD_ROOT) {
            let root = PathBuf::from(root);
            assert_eq!(
                crate::preferences::path().unwrap(),
                root.join("Data/preferences.json")
            );
            assert_eq!(crate::logs::directory().unwrap(), root.join("Data/Logs"));
            assert!(!root.join("Data").exists());
            // Storage mode must not change mid-session if the marker is moved/deleted.
            std::fs::remove_file(root.join(PORTABLE_MARKER)).unwrap();
            assert_eq!(crate::logs::directory().unwrap(), root.join("Data/Logs"));
            assert_eq!(
                crate::preferences::path().unwrap(),
                root.join("Data/preferences.json")
            );
            return;
        }
        let root = std::env::temp_dir().join("opencode").join(format!(
            "kapsel-portable-process-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(root.join("other working directory")).unwrap();
        let executable = root.join(if cfg!(windows) { "paths.exe" } else { "paths" });
        std::fs::copy(std::env::current_exe().unwrap(), &executable).unwrap();
        std::fs::write(root.join(PORTABLE_MARKER), b"").unwrap();
        let status = std::process::Command::new(&executable)
            .args([
                "--exact",
                "data::tests::portable_process_ignores_working_directory_and_preference_override",
            ])
            .env(CHILD_ROOT, &root)
            .env(
                "KAPSEL_DATA_DIRECTORY",
                root.join("other working directory"),
            )
            .env("LOCALAPPDATA", root.join("other working directory"))
            .current_dir(root.join("other working directory"))
            .status()
            .unwrap();
        assert!(status.success());
        std::fs::remove_file(executable).unwrap();
        std::fs::remove_dir(root.join("other working directory")).unwrap();
        std::fs::remove_dir(root).unwrap();
    }

    #[test]
    fn portable_paths_follow_executable_and_invalid_markers_never_fall_back() {
        let root = std::env::temp_dir().join("opencode").join(format!(
            "kapsel-portable-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let exe = root.join("kapsel.exe");
        assert_eq!(portable_directory_at(&exe).unwrap(), None);
        assert!(!root.join("Data").exists());
        let marker = root.join(PORTABLE_MARKER);
        std::fs::write(&marker, b"").unwrap();
        assert_eq!(
            portable_directory_at(&exe).unwrap(),
            Some(root.join("Data"))
        );
        assert!(
            !root.join("Data").exists(),
            "Resolving paths must not create user data"
        );
        std::fs::write(root.join("Data"), b"not a directory").unwrap();
        assert!(portable_directory_at(&exe).is_err());
        std::fs::remove_file(root.join("Data")).unwrap();
        std::fs::write(&marker, b"invalid").unwrap();
        assert!(portable_directory_at(&exe).is_err());
        std::fs::remove_file(&marker).unwrap();
        std::fs::create_dir(&marker).unwrap();
        assert!(portable_directory_at(&exe).is_err());
        std::fs::remove_dir(marker).unwrap();
        std::fs::remove_dir(root).unwrap();
    }
}
