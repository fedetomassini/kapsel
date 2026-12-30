use super::*;
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    time::{SystemTime, UNIX_EPOCH},
};

const MAX_FILE_BYTES: usize = 1024 * 1024;

pub fn path() -> Result<PathBuf, String> {
    if let Some(directory) = crate::data::portable_directory()? {
        return Ok(directory.join("preferences.json"));
    }
    std::env::var_os("KAPSEL_DATA_DIRECTORY")
        .filter(|value| !value.to_string_lossy().trim().is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("LOCALAPPDATA").map(|value| PathBuf::from(value).join("Kapsel"))
        })
        .filter(|path| path.is_absolute())
        .map(|path| path.join("preferences.json"))
        .ok_or("An absolute preferences directory could not be resolved.".into())
}

fn is_link(metadata: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        metadata.file_attributes() & 0x400 != 0 // FILE_ATTRIBUTE_REPARSE_POINT
    }
    #[cfg(not(windows))]
    {
        metadata.file_type().is_symlink()
    }
}

fn read_source(path: &Path) -> Result<Option<Vec<u8>>, String> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err("Preferences could not be inspected.".into()),
    };
    if !metadata.is_file() || is_link(&metadata) {
        return Err("Preferences must be a regular, non-linked file.".into());
    }
    let file = File::open(path).map_err(|_| "Preferences could not be read.")?;
    let mut source = Vec::new();
    file.take((MAX_FILE_BYTES + 1) as u64)
        .read_to_end(&mut source)
        .map_err(|_| "Preferences could not be read.")?;
    if source.len() > MAX_FILE_BYTES {
        return Err("Preferences exceed the 1 MiB safety limit.".into());
    }
    Ok(Some(source))
}

pub fn load(path: &Path) -> Result<Preferences, String> {
    if !path.is_absolute() {
        return Err("Preferences require an absolute path.".into());
    }
    let source = read_source(path)?;
    let value = match &source {
        Some(source) => {
            parse_json(std::str::from_utf8(source).map_err(|_| "Preferences are not UTF-8.")?)?
        }
        None => serde_json::json!({"SchemaVersion":2,"FavoriteKeys":[]}),
    };
    let document = value
        .as_object()
        .ok_or("Preferences must be an object.")?
        .clone();
    let favorites = favorites(&document)?;
    for name in [
        "ColorTheme",
        "ColorMode",
        "StartupPage",
        "CatalogDensity",
        "CatalogSort",
        "SidebarWidth",
        "LastCategory",
        "LastSearch",
    ] {
        if field(&document, name)?.is_some_and(|value| !value.is_string()) {
            return Err(format!("Invalid {name} preference. File kept unchanged."));
        }
    }
    for name in [
        "RememberWindow",
        "ActivityWordWrap",
        "FocusSearchOnStartup",
        "ShowDetailsOnStartup",
    ]
    .into_iter()
    .chain(CatalogFlag::ALL.map(CatalogFlag::key))
    {
        if field(&document, name)?.is_some_and(|value| !value.is_boolean()) {
            return Err(format!("Invalid {name} preference. File kept unchanged."));
        }
    }
    if field(&document, "LogRetentionDays")?.is_some_and(|value| !value.is_u64()) {
        return Err("Invalid LogRetentionDays preference. File kept unchanged.".into());
    }
    let provider = field(&document, "Provider")?
        .and_then(Value::as_str)
        .and_then(
            |provider| match provider.trim().to_ascii_lowercase().as_str() {
                "winget" => Some(Provider::Winget),
                "choco" => Some(Provider::Chocolatey),
                _ => None,
            },
        );
    let window = window_state(field(&document, "Window")?)?;
    Ok(Preferences {
        favorites,
        provider,
        window,
        document,
        source,
        path: path.to_owned(),
    })
}

pub(super) fn save(
    preferences: &Preferences,
    provider: Provider,
    window: Option<WindowState>,
) -> Result<Preferences, String> {
    if !cfg!(windows) {
        return Err("Preference writes are supported only on Windows.".into());
    }
    let directory = preferences
        .path
        .parent()
        .ok_or("Preferences have no parent directory.")?;
    fs::create_dir_all(directory).map_err(|_| "Cannot create preferences directory.")?;
    let metadata =
        fs::symlink_metadata(directory).map_err(|_| "Cannot inspect preferences directory.")?;
    if !metadata.is_dir() || is_link(&metadata) {
        return Err("Preferences directory must not be linked.".into());
    }
    let _lock = lock(directory)?;
    if read_source(&preferences.path)? != preferences.source {
        return Err(
            "Preferences changed in another app or editor. The file was not overwritten.".into(),
        );
    }
    let mut document = preferences.document.clone();
    set_field(&mut document, "Provider", provider.name().into());
    let window = window.filter(|_| preferences.remember_window());
    if let Some(window) = window {
        if !window.valid() {
            return Err("Window state is invalid; preferences were not saved.".into());
        }
        let mut object = field(&document, "Window")?
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        let state = serde_json::to_value(window).map_err(|_| "Cannot encode window state.")?;
        for (key, value) in state.as_object().ok_or("Invalid window state.")? {
            set_field(&mut object, key, value.clone());
        }
        set_field(&mut document, "Window", Value::Object(object));
    }
    let bytes = serde_json::to_vec_pretty(&document).map_err(|_| "Cannot encode preferences.")?;
    if bytes.len() > MAX_FILE_BYTES {
        return Err("Updated preferences exceed the 1 MiB safety limit.".into());
    }
    let temporary = directory.join(format!(
        ".preferences-{}-{}.tmp",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| "System clock is invalid.")?
            .as_nanos()
    ));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)
        .map_err(|_| "Cannot create temporary preferences file.")?;
    let result = (|| {
        file.write_all(&bytes)
            .and_then(|_| file.sync_all())
            .map_err(|_| "Cannot write preferences safely.")?;
        drop(file);
        // Recheck immediately before replacement; the lock serializes Kapsel instances.
        if read_source(&preferences.path)? != preferences.source {
            return Err("Preferences changed while saving. The file was not overwritten.".into());
        }
        replace(&temporary, &preferences.path, preferences.source.is_some())
    })();
    if temporary.exists() {
        let _ = fs::remove_file(&temporary);
    }
    result.map(|()| Preferences {
        provider: Some(provider),
        window: window.or(preferences.window),
        document,
        source: Some(bytes),
        ..preferences.clone()
    })
}

#[cfg(windows)]
fn lock(directory: &Path) -> Result<File, String> {
    use std::os::windows::fs::OpenOptionsExt;
    let file = OpenOptions::new().read(true).write(true).create(true).truncate(false)
        .share_mode(0).custom_flags(0x00200000).open(directory.join(".preferences.lock"))
        .map_err(|_| "Preferences are in use or cannot be locked. Try again after closing other instances.")?;
    let metadata = file
        .metadata()
        .map_err(|_| "Cannot inspect preferences lock.")?;
    if !metadata.is_file() || is_link(&metadata) {
        return Err("Preferences lock is not a regular file.".into());
    }
    Ok(file)
}

#[cfg(not(windows))]
fn lock(_: &Path) -> Result<File, String> {
    Err("Preference writes are supported only on Windows.".into())
}

#[cfg(windows)]
fn replace(source: &Path, destination: &Path, existing: bool) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn MoveFileExW(source: *const u16, destination: *const u16, flags: u32) -> i32;
        fn ReplaceFileW(
            destination: *const u16,
            source: *const u16,
            backup: *const u16,
            flags: u32,
            exclude: *const std::ffi::c_void,
            reserved: *const std::ffi::c_void,
        ) -> i32;
    }
    let source: Vec<_> = source.as_os_str().encode_wide().chain(Some(0)).collect();
    let destination: Vec<_> = destination
        .as_os_str()
        .encode_wide()
        .chain(Some(0))
        .collect();
    // SAFETY: vectors are live NUL-terminated UTF-16 paths. ReplaceFileW preserves the existing
    // file's permissions; new files use no-replace rename. All paths stay on the same volume.
    let moved = unsafe {
        if existing {
            ReplaceFileW(
                destination.as_ptr(),
                source.as_ptr(),
                std::ptr::null(),
                0,
                std::ptr::null(),
                std::ptr::null(),
            )
        } else {
            MoveFileExW(source.as_ptr(), destination.as_ptr(), 0)
        }
    };
    if moved == 0 {
        Err("Cannot replace preferences atomically. The previous file was kept.".into())
    } else {
        Ok(())
    }
}

#[cfg(not(windows))]
fn replace(_: &Path, _: &Path, _: bool) -> Result<(), String> {
    Err("Preference writes are supported only on Windows.".into())
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::os::windows::fs::OpenOptionsExt;

    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            let root = std::env::temp_dir().join(format!(
                "kapsel-preferences-store-{}-{}",
                std::process::id(),
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            fs::create_dir(&root).unwrap();
            Self(root)
        }
        fn path(&self) -> PathBuf {
            self.0.join("preferences.json")
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            // Only test-owned files inside this newly created isolated fixture.
            for name in ["preferences.json", ".preferences.lock"] {
                let path = self.0.join(name);
                if path.exists() {
                    fs::remove_file(path).unwrap();
                }
            }
            fs::remove_dir(&self.0).unwrap();
        }
    }
    fn state() -> WindowState {
        WindowState {
            bounds: WindowRect {
                left: -1200,
                top: 20,
                width: 1280,
                height: 800,
            },
            maximized: true,
        }
    }

    #[test]
    fn saves_supported_schemas_without_losing_favorites_unknown_keys_or_window_extensions() {
        let fixture = Fixture::new();
        for version in [None, Some(1), Some(2)] {
            let mut document = serde_json::json!({
                "favoritekeys":["7Zip","unknown","  firefox  "], "provider":"winget",
                "window":{"Future":{"keep":[1,true,null]}}, "Extra":{"opaque":"preserve"}
            });
            if let Some(version) = version {
                document["SchemaVersion"] = version.into();
            }
            fs::write(fixture.path(), serde_json::to_vec(&document).unwrap()).unwrap();
            let preferences = load(&fixture.path()).unwrap();
            assert_eq!(preferences.provider, Some(Provider::Winget));
            preferences
                .save(Provider::Chocolatey, Some(state()))
                .unwrap();
            let result: Value = serde_json::from_slice(&fs::read(fixture.path()).unwrap()).unwrap();
            assert_eq!(result["favoritekeys"], document["favoritekeys"]);
            assert_eq!(result["Extra"], document["Extra"]);
            assert_eq!(result["window"]["Future"], document["window"]["Future"]);
            assert_eq!(result.get("SchemaVersion"), document.get("SchemaVersion"));
            assert_eq!(result["provider"], "choco");
            let restored = load(&fixture.path()).unwrap();
            assert_eq!(restored.window, Some(state()));
            assert_eq!(restored.provider, Some(Provider::Chocolatey));
            let mut edited = restored;
            assert_eq!(edited.density(), Density::Default);
            assert!(edited.catalog_flag(CatalogFlag::Icons));
            assert!(edited.catalog_flag(CatalogFlag::InstalledIndicator));
            edited.set_catalog_flag(CatalogFlag::InstalledIndicator, false);
            assert!(!edited.catalog_flag(CatalogFlag::FavoritesFirst));
            assert!(!edited.catalog_flag(CatalogFlag::HideUnsupported));
            assert!(edited.catalog_flag(CatalogFlag::ActivityAutoScroll));
            assert!(!edited.catalog_flag(CatalogFlag::ReopenActivityOnFailure));
            assert_eq!(edited.retention_days(), 30);
            edited.set_retention_days(14);
            edited.set_retention_days(0);
            edited.set_catalog_flag(CatalogFlag::RememberLastSearch, true);
            edited.set_last_search("private query");
            edited.set_catalog_flag(CatalogFlag::RememberLastSearch, false);
            edited.set_density(Density::Compact);
            edited.set_catalog_flag(CatalogFlag::Icons, false);
            edited.set_catalog_flag(CatalogFlag::FavoritesFirst, true);
            edited.set_catalog_flag(CatalogFlag::HideUnsupported, true);
            use crate::preferences::StartupPage;
            assert_eq!(edited.startup_page(), StartupPage::All);
            assert!(edited.focus_search_on_startup() && edited.show_details_on_startup());
            edited.set_startup_page(StartupPage::Updates);
            edited.set_focus_search_on_startup(false);
            edited.set_show_details_on_startup(false);
            assert!(edited.remember_window() && !edited.word_wrap());
            edited.set_remember_window(false);
            edited.set_word_wrap(true);
            edited.set_appearance("Everforest", "System");
            let mut moved = state();
            moved.bounds.left += 20;
            edited.save(Provider::Winget, Some(moved)).unwrap();
            let saved = load(&fixture.path()).unwrap();
            assert!(!saved.remember_window() && saved.word_wrap());
            assert_eq!(saved.density(), Density::Compact);
            assert!(!saved.catalog_flag(CatalogFlag::Icons));
            assert!(!saved.catalog_flag(CatalogFlag::InstalledIndicator));
            assert!(saved.catalog_flag(CatalogFlag::FavoritesFirst));
            assert!(saved.catalog_flag(CatalogFlag::HideUnsupported));
            assert_eq!(saved.retention_days(), 14);
            assert!(saved.document.get("LastSearch").is_none());
            assert_eq!(saved.startup_page(), StartupPage::Updates);
            assert!(!saved.focus_search_on_startup() && !saved.show_details_on_startup());
            assert_eq!(saved.appearance(), ("Everforest", "System"));
            assert_eq!(saved.window, Some(state()));
            assert_eq!(
                saved.document["window"]["Future"],
                document["window"]["Future"]
            );
        }
    }

    #[test]
    fn legacy_favorites_resolve_once_and_can_be_removed_by_current_key() {
        let fixture = Fixture::new();
        for &(old, current) in crate::catalog::LEGACY_KEYS {
            let source = serde_json::json!({
                "FavoriteKeys": [format!(" {} ", old.to_uppercase()), "Unknown.Key"]
            });
            fs::write(fixture.path(), source.to_string()).unwrap();
            let mut session = load(&fixture.path()).unwrap();
            assert!(session.favorites.contains(current));
            session.set_favorite(current, true);
            assert_eq!(session.document["FavoriteKeys"], source["FavoriteKeys"]);
            session.set_favorite(current, false);
            assert_eq!(
                session.document["FavoriteKeys"],
                serde_json::json!(["Unknown.Key"])
            );
            session.set_favorite(old, true);
            assert_eq!(
                session.document["FavoriteKeys"],
                serde_json::json!(["Unknown.Key", current])
            );
        }
    }

    #[test]
    fn edits_favorites_without_rewriting_unrelated_entries_and_refuses_external_changes() {
        let fixture = Fixture::new();
        for version in [None, Some(1), Some(2)] {
            let mut document = serde_json::json!({
                "favoritekeys": [" FireFox ", "FIREFOX", "Unknown.Key", " Unknown.Key ", ""],
                "Extra": {"keep": [true, 42]}
            });
            if let Some(version) = version {
                document["SchemaVersion"] = version.into();
            }
            fs::write(fixture.path(), serde_json::to_vec(&document).unwrap()).unwrap();
            let mut session = load(&fixture.path()).unwrap();
            session.set_favorite("firefox", false);
            session.set_favorite("7zip", true);
            session.set_favorite("7ZIP", true);
            session.save(Provider::Winget, None).unwrap();
            let saved: Value = serde_json::from_slice(&fs::read(fixture.path()).unwrap()).unwrap();
            assert_eq!(
                saved["favoritekeys"],
                serde_json::json!(["Unknown.Key", " Unknown.Key ", "", "7zip"])
            );
            assert_eq!(saved["Extra"], document["Extra"]);
            assert_eq!(saved.get("SchemaVersion"), document.get("SchemaVersion"));
            let mut restarted = load(&fixture.path()).unwrap();
            assert_eq!(
                restarted.favorites,
                BTreeSet::from(["7zip".into(), "unknown.key".into()])
            );
            restarted.set_favorite("firefox", true);
            fs::write(fixture.path(), b"external edit").unwrap();
            assert!(restarted.save(Provider::Winget, None).is_err());
            assert_eq!(fs::read(fixture.path()).unwrap(), b"external edit");
        }
    }

    #[test]
    fn saved_snapshot_can_resume_after_aborted_update_without_accepting_external_edits() {
        let fixture = Fixture::new();
        fs::write(
            fixture.path(),
            br#"{"FavoriteKeys":["Unknown.Key"],"Extra":{"keep":true}}"#,
        )
        .unwrap();
        let session = load(&fixture.path()).unwrap();
        let saved = session
            .save_snapshot(Provider::Winget, Some(state()))
            .unwrap();
        let saved = saved.save_snapshot(Provider::Chocolatey, None).unwrap();
        assert!(saved.favorites.contains("unknown.key"));
        let external = br#"{"FavoriteKeys":["External.Key"],"Extra":{"keep":"external"}}"#;
        fs::write(fixture.path(), external).unwrap();
        assert!(saved.save(Provider::Winget, Some(state())).is_err());
        assert_eq!(fs::read(fixture.path()).unwrap(), external);
    }

    #[test]
    fn creates_missing_preferences_and_rejects_conflicts_invalid_and_future_documents() {
        let fixture = Fixture::new();
        let session = load(&fixture.path()).unwrap();
        assert!(!fixture.path().exists());
        session.save(Provider::Winget, Some(state())).unwrap();
        assert_eq!(load(&fixture.path()).unwrap().window, Some(state()));
        for source in [
            "broken",
            r#"{"SchemaVersion":3,"FavoriteKeys":[]}"#,
            r#"{"FavoriteKeys":[],"Window":{"Left":0,"left":2}}"#,
            r#"{"FavoriteKeys":[],"Extra":{"duplicate":1,"duplicate":2}}"#,
        ] {
            let before_change = load(&fixture.path()).unwrap();
            fs::write(fixture.path(), source).unwrap();
            assert!(
                before_change
                    .save(Provider::Chocolatey, Some(state()))
                    .is_err()
            );
            assert!(load(&fixture.path()).is_err());
            assert_eq!(fs::read_to_string(fixture.path()).unwrap(), source);
            fs::write(fixture.path(), r#"{"FavoriteKeys":[]}"#).unwrap();
        }
        let older_instance = load(&fixture.path()).unwrap();
        let newer_instance = load(&fixture.path()).unwrap();
        newer_instance
            .save(Provider::Chocolatey, Some(state()))
            .unwrap();
        let saved = fs::read(fixture.path()).unwrap();
        assert!(older_instance.save(Provider::Winget, None).is_err());
        assert_eq!(fs::read(fixture.path()).unwrap(), saved);
        let oversized = serde_json::to_vec(&serde_json::json!({
            "FavoriteKeys": [], "Extra": "x".repeat(MAX_FILE_BYTES)
        }))
        .unwrap();
        fs::write(fixture.path(), &oversized).unwrap();
        assert!(load(&fixture.path()).is_err());
        assert_eq!(
            fs::metadata(fixture.path()).unwrap().len(),
            oversized.len() as u64
        );
    }

    #[test]
    fn lock_and_failed_atomic_replacement_leave_previous_file_and_no_temporary_files() {
        let fixture = Fixture::new();
        let source = r#"{"FavoriteKeys":["unknown"],"Provider":"winget"}"#;
        fs::write(fixture.path(), source).unwrap();
        let mut preferences = load(&fixture.path()).unwrap();
        preferences.set_favorite("firefox", true);
        let locked = lock(&fixture.0).unwrap();
        assert!(
            preferences
                .save(Provider::Chocolatey, Some(state()))
                .is_err()
        );
        drop(locked);
        let target = OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(fixture.path())
            .unwrap();
        assert!(
            preferences
                .save(Provider::Chocolatey, Some(state()))
                .is_err()
        );
        assert_eq!(fs::read_to_string(fixture.path()).unwrap(), source);
        assert!(!fs::read_dir(&fixture.0).unwrap().any(|entry| {
            entry
                .unwrap()
                .file_name()
                .to_string_lossy()
                .ends_with(".tmp")
        }));
        drop(target);
        preferences
            .save(Provider::Chocolatey, Some(state()))
            .unwrap();
        assert!(load(&fixture.path()).unwrap().favorites.contains("firefox"));
    }
}
