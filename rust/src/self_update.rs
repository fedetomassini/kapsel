//! Kapsel's own updates, deliberately separate from package-provider operations.
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{path::PathBuf, time::SystemTime};

mod download;
#[cfg(windows)]
mod http_windows;
#[cfg(windows)]
mod install;
#[cfg(not(windows))]
#[path = "self_update/unsupported.rs"]
mod install;
mod network;
#[cfg(test)]
mod tests;
pub use download::{PreparedUpdate, download};
pub use install::{
    Handoff, acknowledge_restart, helper_main, launch_helper, permit_restart, portable_target,
};

pub const REPOSITORY: &str = "fedetomassini/kapsel";
pub const NOTICES_FILE: &str = "THIRD-PARTY-NOTICES.txt";
const LATEST_API: &str = "https://api.github.com/repos/fedetomassini/kapsel/releases/latest";
pub(super) const MAX_ZIP: usize = 64 * 1024 * 1024;
pub(super) const MAX_EXPANDED: u64 = 256 * 1024 * 1024;
const MAX_METADATA: usize = 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(pub u16, pub u16, pub u16);

impl Version {
    pub fn parse(value: &str) -> Result<Self, String> {
        let parts: Vec<_> = value.split('.').collect();
        if parts.len() != 3 {
            return Err("Expected a stable major.minor.patch version.".into());
        }
        let mut numbers = [0; 3];
        for (index, part) in parts.iter().enumerate() {
            if part.is_empty()
                || !part.bytes().all(|byte| byte.is_ascii_digit())
                || (part.len() > 1 && part.starts_with('0'))
            {
                return Err("Invalid stable release version.".into());
            }
            numbers[index] = part
                .parse()
                .map_err(|_| "Version exceeds Windows metadata limits.")?;
        }
        Ok(Self(numbers[0], numbers[1], numbers[2]))
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Release {
    pub version: String,
    pub notes: String,
    pub asset_url: String,
    pub sha256: String,
    pub size: usize,
}

impl Release {
    pub fn validate(&self, current: &str) -> Result<(), String> {
        if Version::parse(&self.version)? <= Version::parse(current)? {
            return Err("The release is not newer than this Kapsel build.".into());
        }
        let expected = format!(
            "https://github.com/{REPOSITORY}/releases/download/v{}/",
            self.version
        );
        let name = self
            .asset_url
            .strip_prefix(&expected)
            .ok_or("Unexpected update asset origin or tag.")?;
        if name != asset_name(&self.version)
            || !valid_hash(&self.sha256)
            || self.size == 0
            || self.size > MAX_ZIP
        {
            return Err("Unsupported or unverified portable update asset.".into());
        }
        Ok(())
    }
}

fn asset_name(version: &str) -> String {
    format!("kapsel-{version}-windows-x64-msvc-portable.zip")
}

pub(super) fn valid_hash(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

pub(super) fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

#[derive(Deserialize)]
struct ApiAsset {
    name: String,
    browser_download_url: String,
    size: usize,
    state: String,
    digest: Option<String>,
}

#[derive(Deserialize)]
struct ApiRelease {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    body: Option<String>,
    assets: Vec<ApiAsset>,
}

fn parse_release(bytes: &[u8], current: &str) -> Result<Option<Release>, String> {
    let api: ApiRelease =
        serde_json::from_slice(bytes).map_err(|_| "Invalid GitHub release metadata.")?;
    if api.draft || api.prerelease {
        return Err("Only published stable Kapsel releases are supported.".into());
    }
    let version = api
        .tag_name
        .strip_prefix('v')
        .ok_or("Unsupported release tag.")?;
    if Version::parse(version)? <= Version::parse(current)? {
        return Ok(None);
    }
    let assets: Vec<_> = api
        .assets
        .iter()
        .filter(|asset| asset.name == asset_name(version))
        .collect();
    if assets.len() != 1 {
        return Err("Release has no unique Windows x64 MSVC portable ZIP.".into());
    }
    let asset = assets[0];
    if asset.state != "uploaded" {
        return Err("Release asset upload is incomplete.".into());
    }
    let release = Release {
        version: version.into(),
        notes: api.body.unwrap_or_default(),
        asset_url: asset.browser_download_url.clone(),
        // The digest is obtained from GitHub's authenticated API, not an arbitrary checksum URL.
        sha256: asset
            .digest
            .as_deref()
            .and_then(|digest| digest.strip_prefix("sha256:"))
            .ok_or(
                "GitHub did not provide an asset digest; automatic installation is unavailable.",
            )?
            .into(),
        size: asset.size,
    };
    release.validate(current)?;
    Ok(Some(release))
}

pub fn check() -> Result<Option<Release>, String> {
    let (status, bytes) = network::get(LATEST_API, MAX_METADATA)?;
    match status {
        200 => parse_release(&bytes, env!("CARGO_PKG_VERSION")),
        404 => Err("No published Kapsel release is available yet. This is not an up-to-date certification.".into()),
        403 | 429 => Err("GitHub rate limit or access policy prevented the check. Try again later.".into()),
        _ => Err(format!("GitHub update check failed (HTTP {status}).")),
    }
}

pub(super) fn new_id() -> Result<String, String> {
    let time = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_err(|_| "Invalid system clock.")?;
    Ok(format!("{}-{}", std::process::id(), time.as_nanos()))
}

pub(super) fn regular(path: &std::path::Path, directory: bool) -> Result<(), String> {
    let metadata = std::fs::symlink_metadata(path).map_err(|_| "Cannot inspect update path.")?;
    #[cfg(windows)]
    let linked = {
        use std::os::windows::fs::MetadataExt;
        metadata.file_attributes() & 0x400 != 0
    };
    #[cfg(not(windows))]
    let linked = metadata.file_type().is_symlink();
    if linked || metadata.is_dir() != directory || (!directory && !metadata.is_file()) {
        return Err("Update paths must be regular, non-linked files/directories.".into());
    }
    Ok(())
}

pub fn settings_path() -> Result<PathBuf, String> {
    crate::preferences::path()?
        .parent()
        .map(|path| path.join("update-settings.json"))
        .ok_or("Cannot resolve update settings.".into())
}

// Keep update settings separate so legacy preference schemas and unknown fields are untouched.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CheckFrequency {
    #[default]
    Launch,
    Daily,
    Weekly,
    Manual,
}

impl CheckFrequency {
    pub const OPTIONS: [Self; 4] = [Self::Launch, Self::Daily, Self::Weekly, Self::Manual];

    pub fn name(self) -> &'static str {
        match self {
            Self::Launch => "Every launch",
            Self::Daily => "Daily",
            Self::Weekly => "Weekly",
            Self::Manual => "Manual",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Launch => "launch",
            Self::Daily => "daily",
            Self::Weekly => "weekly",
            Self::Manual => "manual",
        }
    }

    fn parse(value: &str) -> Option<Self> {
        Self::OPTIONS
            .into_iter()
            .find(|option| option.key() == value)
    }

    fn interval_seconds(self) -> Option<u64> {
        match self {
            Self::Launch => Some(0),
            Self::Daily => Some(24 * 60 * 60),
            Self::Weekly => Some(7 * 24 * 60 * 60),
            Self::Manual => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdateSettings {
    pub check_on_startup: bool,
    pub frequency: CheckFrequency,
    pub last_check: Option<u64>,
}

impl Default for UpdateSettings {
    fn default() -> Self {
        Self {
            check_on_startup: true,
            frequency: CheckFrequency::Launch,
            last_check: None,
        }
    }
}

impl UpdateSettings {
    pub fn due(&self, now: u64) -> bool {
        if !self.check_on_startup {
            return false;
        }
        match self.frequency.interval_seconds() {
            None => false,
            Some(0) => true,
            Some(interval) => self
                .last_check
                .is_none_or(|last| now.saturating_sub(last) >= interval),
        }
    }
}

fn parse_update_settings(value: &serde_json::Value) -> Option<UpdateSettings> {
    let map = value.as_object()?;
    let schema = map.get("schema")?.as_u64()?;
    match schema {
        // Legacy schema 1 files remain readable and are upgraded only when safely rewritten.
        1 => {
            if map.len() != 2 {
                return None;
            }
            let check_on_startup = map.get("check_on_startup")?.as_bool()?;
            Some(UpdateSettings {
                check_on_startup,
                frequency: CheckFrequency::Launch,
                last_check: None,
            })
        }
        2 => {
            const KNOWN: [&str; 4] = [
                "schema",
                "check_on_startup",
                "check_frequency",
                "last_check",
            ];
            if map.len() < 3
                || map.len() > KNOWN.len()
                || map.keys().any(|key| !KNOWN.contains(&key.as_str()))
            {
                return None;
            }
            let check_on_startup = map.get("check_on_startup")?.as_bool()?;
            let frequency = CheckFrequency::parse(map.get("check_frequency")?.as_str()?)?;
            let last_check = match map.get("last_check") {
                None | Some(serde_json::Value::Null) => None,
                Some(value) => Some(value.as_u64()?),
            };
            Some(UpdateSettings {
                check_on_startup,
                frequency,
                last_check,
            })
        }
        _ => None,
    }
}

fn serialize_update_settings(settings: &UpdateSettings) -> String {
    let mut map = serde_json::Map::new();
    map.insert("schema".into(), 2.into());
    map.insert("check_on_startup".into(), settings.check_on_startup.into());
    map.insert("check_frequency".into(), settings.frequency.key().into());
    if let Some(last_check) = settings.last_check {
        map.insert("last_check".into(), last_check.into());
    }
    format!("{}\n", serde_json::Value::Object(map))
}

fn read_settings_file(path: &std::path::Path) -> Result<Option<UpdateSettings>, ()> {
    match std::fs::symlink_metadata(path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(()),
        Ok(metadata) => {
            if !metadata.is_file() {
                return Err(());
            }
        }
    }
    let bytes = download::read_bounded(path, 256).map_err(|_| ())?;
    let text = std::str::from_utf8(&bytes).map_err(|_| ())?;
    let value = crate::preferences::parse_json(text).map_err(|_| ())?;
    let settings = parse_update_settings(&value).ok_or(())?;
    Ok(Some(settings))
}

pub fn load_settings() -> UpdateSettings {
    let Ok(path) = settings_path() else {
        return UpdateSettings {
            check_on_startup: false,
            ..Default::default()
        };
    };
    match read_settings_file(&path) {
        Ok(Some(settings)) => settings,
        Ok(None) => UpdateSettings::default(),
        // Damaged, unknown or ambiguous files are preserved and never treated as consent.
        Err(()) => UpdateSettings {
            check_on_startup: false,
            ..Default::default()
        },
    }
}

pub fn startup_enabled() -> bool {
    load_settings().check_on_startup
}

pub fn set_startup_enabled(enabled: bool) -> Result<(), String> {
    write_startup_setting(&settings_path()?, enabled)
}

pub fn set_check_frequency(frequency: CheckFrequency) -> Result<(), String> {
    write_update_settings(&settings_path()?, |settings| settings.frequency = frequency)
}

pub fn record_last_check_unix(seconds: u64) -> Result<(), String> {
    write_update_settings(&settings_path()?, |settings| {
        settings.last_check = Some(seconds)
    })
}

fn write_update_settings(
    path: &std::path::Path,
    change: impl FnOnce(&mut UpdateSettings),
) -> Result<(), String> {
    let parent = path.parent().ok_or("Missing settings directory.")?;
    std::fs::create_dir_all(parent).map_err(|_| "Cannot create update settings directory.")?;
    regular(parent, true)?;
    let (original, mut settings) = match std::fs::symlink_metadata(path) {
        Ok(_) => {
            let bytes = download::read_bounded(path, 256)?;
            let value = std::str::from_utf8(&bytes)
                .map_err(|_| "Update settings are not UTF-8.".to_string())
                .and_then(crate::preferences::parse_json)
                .map_err(|_| "Update settings are damaged; not overwritten.")?;
            let settings = parse_update_settings(&value)
                .ok_or("Unsupported update settings; existing file kept unchanged.")?;
            (Some(bytes), settings)
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            (None, UpdateSettings::default())
        }
        Err(_) => return Err("Cannot inspect update settings.".into()),
    };
    let temporary = parent.join(format!(".update-settings-{}.tmp", new_id()?));
    change(&mut settings);
    download::write_new(&temporary, serialize_update_settings(&settings).as_bytes())?;
    let result = (|| {
        let latest = match std::fs::symlink_metadata(path) {
            Ok(_) => Some(download::read_bounded(path, 256)?),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(_) => return Err("Cannot recheck update settings.".into()),
        };
        if latest != original {
            return Err("Update settings changed externally; not overwritten.".into());
        }
        std::fs::rename(&temporary, path).map_err(|_| "Cannot replace update settings.".into())
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(temporary);
    }
    result
}

#[cfg(test)]
fn read_startup_setting(path: &std::path::Path) -> bool {
    match read_settings_file(path) {
        Ok(Some(settings)) => settings.check_on_startup,
        Ok(None) => true,
        Err(()) => false,
    }
}

fn write_startup_setting(path: &std::path::Path, enabled: bool) -> Result<(), String> {
    write_update_settings(path, |settings| settings.check_on_startup = enabled)
}
