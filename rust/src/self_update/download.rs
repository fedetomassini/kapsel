use super::*;
use std::{
    collections::BTreeMap,
    fs::{self, OpenOptions},
    io::{Cursor, Read, Write},
    path::Path,
};

pub(super) const ITEMS: [&str; 6] = [
    "LICENSE.txt",
    "README.txt",
    "PACKAGE-AUDIT.json",
    NOTICES_FILE,
    "kapsel.portable",
    "kapsel.exe",
];

#[derive(Clone, Debug)]
pub struct PreparedUpdate {
    pub(super) archive: std::sync::Arc<Vec<u8>>,
    pub release: Release,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Plan {
    pub release: Release,
    pub original_sha256: String,
    pub parent_pid: u32,
}

pub fn download(release: Release) -> Result<PreparedUpdate, String> {
    release.validate(env!("CARGO_PKG_VERSION"))?;
    install::portable_target()?;
    let (status, bytes) = network::get(&release.asset_url, release.size)?;
    if status != 200 {
        return Err(format!("Portable download failed (HTTP {status})."));
    }
    verify_archive(&bytes, &release)?;
    Ok(PreparedUpdate {
        archive: std::sync::Arc::new(bytes),
        release,
    })
}

#[cfg(windows)]
pub(super) fn stage_update(root: &Path, update: &PreparedUpdate) -> Result<PathBuf, String> {
    let stage = root.join(format!(".kapsel-update-{}", new_id()?));
    fs::create_dir(&stage).map_err(|_| "Cannot create private update staging directory.")?;
    write_new(&stage.join("package.zip"), &update.archive)?;
    let mut plan_release = update.release.clone();
    plan_release.notes.clear(); // The helper needs artifact identity, not potentially large UI notes.
    let plan = Plan {
        release: plan_release,
        original_sha256: executable_hash(&root.join("kapsel.exe"))?,
        parent_pid: std::process::id(),
    };
    write_new(
        &stage.join("plan.json"),
        &serde_json::to_vec(&plan).map_err(|_| "Cannot encode update plan.")?,
    )?;
    Ok(stage)
}

#[cfg(windows)]
pub(super) fn executable_hash(path: &Path) -> Result<String, String> {
    regular(path, false)?;
    let mut file = fs::File::open(path)
        .map_err(|_| "Cannot open update executable.")?
        .take(MAX_EXPANDED + 1);
    let mut digest = Sha256::new();
    let size =
        std::io::copy(&mut file, &mut digest).map_err(|_| "Cannot read update executable.")?;
    if size > MAX_EXPANDED {
        return Err("Update executable exceeds its safety limit.".into());
    }
    Ok(format!("{:x}", digest.finalize()))
}

pub(super) fn read_bounded(path: &Path, limit: usize) -> Result<Vec<u8>, String> {
    regular(path, false)?;
    let mut bytes = Vec::new();
    fs::File::open(path)
        .map_err(|_| "Cannot open update file.")?
        .take(limit as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "Cannot read update file.")?;
    if bytes.len() > limit {
        return Err("Update file exceeds its safety limit.".into());
    }
    Ok(bytes)
}

pub(super) fn write_new(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|_| "Cannot create update file; existing files are never overwritten.")?;
    file.write_all(bytes)
        .and_then(|()| file.sync_all())
        .map_err(|_| "Cannot flush update file.".into())
}

/// A partially written/unsynced marker must never authorize replacement or acknowledge startup.
pub(super) fn publish_marker(path: &Path, bytes: &[u8]) -> Result<(), String> {
    match fs::symlink_metadata(path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        _ => return Err("Update handshake marker already exists or cannot be inspected.".into()),
    }
    let pending = path.with_extension("pending");
    write_new(&pending, bytes)?;
    let result =
        fs::rename(&pending, path).map_err(|_| "Cannot publish update handshake marker.".into());
    if result.is_err() {
        let _ = fs::remove_file(pending);
    }
    result
}

fn safe_component(part: &str) -> bool {
    let base = part.split('.').next().unwrap_or("").to_ascii_uppercase();
    !part.is_empty()
        && part
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-' | b'+'))
        && !matches!(part, "." | "..")
        && !part.ends_with([' ', '.'])
        && !matches!(
            base.as_str(),
            "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
        )
        && !(base.len() == 4
            && (base.starts_with("COM") || base.starts_with("LPT"))
            && matches!(base.as_bytes()[3], b'1'..=b'9'))
}

pub(super) fn verify_archive(
    bytes: &[u8],
    release: &Release,
) -> Result<BTreeMap<String, Vec<u8>>, String> {
    release.validate(env!("CARGO_PKG_VERSION"))?;
    if bytes.len() != release.size || bytes.len() > MAX_ZIP || hash(bytes) != release.sha256 {
        return Err(
            "Downloaded ZIP does not match GitHub's release digest/size. Nothing was installed."
                .into(),
        );
    }
    let mut archive =
        zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| "Invalid update ZIP.")?;
    if archive.len() != ITEMS.len() {
        return Err("Unexpected file count in update ZIP.".into());
    }
    let prefix = format!("kapsel-{}/", release.version);
    let mut files = BTreeMap::new();
    let mut total = 0u64;
    for index in 0..archive.len() {
        let mut file = archive
            .by_index(index)
            .map_err(|_| "Cannot read ZIP directory.")?;
        let name = file
            .name()
            .map_err(|_| "ZIP entry name is not valid UTF-8.")?
            .strip_prefix(&prefix)
            .ok_or("Unexpected update package root.")?
            .to_owned();
        if file.is_dir()
            || !ITEMS.contains(&name.as_str())
            || !safe_component(&name)
            || file
                .unix_mode()
                .is_some_and(|mode| mode & 0o170000 != 0 && mode & 0o170000 != 0o100000)
        {
            return Err("Unsafe, linked or unsupported update package entry.".into());
        }
        // The exact allowlist above rejects case variants before Windows sees the paths.
        if files.contains_key(&name) {
            return Err("Duplicate update paths.".into());
        }
        total = total
            .checked_add(file.size())
            .ok_or("Expanded ZIP size overflow.")?;
        if total > MAX_EXPANDED {
            return Err("Expanded update exceeds its size limit.".into());
        }
        let size = file.size();
        if (name == "PACKAGE-AUDIT.json" && size > MAX_METADATA as u64)
            || (name == "kapsel.portable" && size != 0)
        {
            return Err("Invalid update metadata or portable marker size.".into());
        }
        let mut contents = Vec::new();
        contents
            .try_reserve_exact(size as usize + 1)
            .map_err(|_| "Insufficient memory to verify the update.")?;
        (&mut file)
            .take(size + 1)
            .read_to_end(&mut contents)
            .map_err(|_| "Corrupt update ZIP data/CRC.")?;
        if contents.len() as u64 != size {
            return Err("ZIP entry size mismatch.".into());
        }
        files.insert(name, contents);
    }
    let audit = crate::preferences::parse_json(
        std::str::from_utf8(&files["PACKAGE-AUDIT.json"])
            .map_err(|_| "Invalid update audit encoding.")?,
    )?;
    if audit["version"] != release.version
        || audit["target"] != "x86_64-pc-windows-msvc"
        || audit["source_dirty"] != false
        || audit["executable_sha256"] != hash(&files["kapsel.exe"])
    {
        return Err("Update package audit does not match the executable/version.".into());
    }
    if files[NOTICES_FILE].is_empty() {
        return Err("Empty third-party notices.".into());
    }
    let exe = &files["kapsel.exe"];
    let pe = exe
        .get(0x3c..0x40)
        .map(|bytes| u32::from_le_bytes(bytes.try_into().unwrap()) as usize)
        .ok_or("Truncated update executable.")?;
    if !exe.starts_with(b"MZ") || exe.get(pe..pe.saturating_add(6)) != Some(b"PE\0\0\x64\x86") {
        return Err("Update executable is not Windows x64.".into());
    }
    Ok(files)
}

pub(super) fn extract(stage: &Path, id: &str, release: &Release) -> Result<PathBuf, String> {
    let files = verify_archive(&read_bounded(&stage.join("package.zip"), MAX_ZIP)?, release)?;
    let payload = stage.join(format!("payload-{id}"));
    fs::create_dir(&payload).map_err(|_| "Cannot create fresh update payload directory.")?;
    for (name, bytes) in files {
        let destination = payload.join(name);
        fs::create_dir_all(destination.parent().ok_or("Invalid package path.")?)
            .map_err(|_| "Cannot create package directory.")?;
        write_new(&destination, &bytes)?;
    }
    Ok(payload)
}
