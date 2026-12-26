use super::{download::*, *};
use std::{
    fs,
    path::Path,
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};

pub struct Handoff {
    stage: PathBuf,
    id: String,
    child: Child,
}

#[link(name = "shell32")]
unsafe extern "system" {
    fn IsUserAnAdmin() -> i32;
}
#[link(name = "kernel32")]
unsafe extern "system" {
    fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut std::ffi::c_void;
    fn WaitForSingleObject(handle: *mut std::ffi::c_void, millis: u32) -> u32;
    fn CloseHandle(handle: *mut std::ffi::c_void) -> i32;
    fn SetHandleInformation(handle: *mut std::ffi::c_void, mask: u32, flags: u32) -> i32;
}

pub fn portable_target() -> Result<PathBuf, String> {
    if cfg!(debug_assertions) {
        return Err(
            "Development builds cannot replace themselves. Use the packaged release build.".into(),
        );
    }
    if !cfg!(windows) || unsafe { IsUserAnAdmin() } != 0 {
        return Err("Self-updates require an ordinary, non-elevated Windows session.".into());
    }
    let executable = std::env::current_exe().map_err(|_| "Cannot locate Kapsel.")?;
    if executable
        .file_name()
        .is_none_or(|name| !name.to_string_lossy().eq_ignore_ascii_case("kapsel.exe"))
    {
        return Err(
            "Only the packaged kapsel.exe can update itself; development/simulator builds cannot."
                .into(),
        );
    }
    let data = crate::data::portable_directory()?.ok_or(
        "Self-installation requires portable mode. Download the full ZIP for other installations.",
    )?;
    let root = executable
        .parent()
        .ok_or("Missing executable directory.")?
        .to_owned();
    if data != root.join("Data") {
        return Err("Portable data path mismatch.".into());
    }
    regular(&root, true)?;
    regular(&executable, false)?;
    Ok(root)
}

fn valid_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() < 80
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || byte == b'-')
}

fn stage_root(stage: &Path) -> Result<PathBuf, String> {
    regular(stage, true)?;
    let name = stage
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or("Invalid update stage.")?;
    if !name.strip_prefix(".kapsel-update-").is_some_and(valid_id) {
        return Err("Unexpected staging directory.".into());
    }
    let root = stage.parent().ok_or("Missing update target.")?;
    regular(root, true)?;
    regular(&root.join("kapsel.portable"), false)?;
    if fs::metadata(root.join("kapsel.portable"))
        .map_err(|_| "Missing marker.")?
        .len()
        != 0
    {
        return Err("Invalid portable marker.".into());
    }
    crate::data::check_directory(&root.join("Data"))?;
    Ok(root.to_owned())
}

fn command(executable: &Path) -> Command {
    let mut command = Command::new(executable);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    command
}

pub fn launch_helper(update: &PreparedUpdate) -> Result<Handoff, String> {
    let root = portable_target()?;
    let stage = stage_update(&root, update)?;
    if stage_root(&stage)? != root {
        return Err("Staging directory is not beside this Kapsel executable.".into());
    }
    let id = new_id()?;
    let helper = stage.join(format!("runner-{id}.exe"));
    let source = read_bounded(
        &std::env::current_exe().map_err(|_| "Cannot locate Kapsel.")?,
        MAX_EXPANDED as usize,
    )?;
    write_new(&helper, &source)?;
    let log = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(stage.join(format!("helper-{id}.log")))
        .map_err(|_| "Cannot create update-helper log.")?;
    let mut child = command(&helper)
        .arg("--apply-self-update")
        .arg(std::process::id().to_string())
        .arg(&id)
        .stdin(Stdio::null())
        .stdout(log.try_clone().map_err(|_| "Cannot open helper log.")?)
        .stderr(log)
        .spawn()
        .map_err(|_| "Cannot start update helper. Kapsel has not been closed.")?;
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(15) {
        if stage.join(format!("ready-{id}")).is_file() {
            return Ok(Handoff { stage, id, child });
        }
        if child
            .try_wait()
            .map_err(|_| "Cannot inspect update helper.")?
            .is_some()
        {
            return Err(
                "Update helper refused the package. Review its staging log; nothing was installed."
                    .into(),
            );
        }
        thread::sleep(Duration::from_millis(50));
    }
    // Without the later permit file this helper cannot install, even if it becomes ready late.
    Err("Update helper did not become ready. Kapsel remains open; nothing was authorized.".into())
}

pub fn permit_restart(handoff: &Handoff) -> Result<(), String> {
    use std::os::windows::io::AsRawHandle;
    stage_root(&handoff.stage)?;
    if unsafe { WaitForSingleObject(handoff.child.as_raw_handle(), 0) } != 258 {
        return Err("Update helper has exited; the application will remain open.".into());
    }
    if !handoff
        .stage
        .join(format!("ready-{}", handoff.id))
        .is_file()
    {
        return Err("Update helper is no longer ready.".into());
    }
    publish_marker(
        &handoff.stage.join(format!("permit-{}", handoff.id)),
        b"apply",
    )
}

/// Called by the new build after its first GUI frame has rendered.
pub fn acknowledge_restart(stage_name: &str, id: &str) -> Result<(), String> {
    if !valid_id(id)
        || !stage_name
            .strip_prefix(".kapsel-update-")
            .is_some_and(valid_id)
    {
        return Err("Invalid update restart request.".into());
    }
    let executable = std::env::current_exe().map_err(|_| "Cannot locate updated Kapsel.")?;
    let stage = executable
        .parent()
        .ok_or("Missing application directory.")?
        .join(stage_name);
    stage_root(&stage)?;
    let plan: Plan = serde_json::from_slice(&read_bounded(&stage.join("plan.json"), MAX_METADATA)?)
        .map_err(|_| "Invalid restart plan.")?;
    if plan.release.version != env!("CARGO_PKG_VERSION") {
        return Err("Restarted executable version does not match the requested update.".into());
    }
    if read_bounded(&stage.join(format!("permit-{id}")), 16)? != b"apply" {
        return Err("Restart was not authorized.".into());
    }
    publish_marker(&stage.join(format!("ack-{id}")), b"started")?;
    // The old helper must finish committing the transaction and exit before
    // Windows will release its executable. Cleanup must never block GUI startup.
    let id = id.to_owned();
    let _ = thread::Builder::new()
        .name("update-cleanup".into())
        .spawn(move || {
            for _ in 0..100 {
                thread::sleep(Duration::from_millis(100));
                if cleanup_completed(&stage, &id) {
                    break;
                }
            }
        });
    Ok(())
}

// Also recognize the completion record written by releases before 1.6.12.
const LEGACY_SUCCESS: &[u8] =
    b"Updated and restarted. Previous managed files retained in backup; Data was not modified.";

fn cleanup_completed(stage: &Path, id: &str) -> bool {
    if stage_root(stage).is_err() || !valid_id(id) {
        return false;
    }
    let Ok(result) = read_bounded(&stage.join("result.txt"), 256) else {
        return false;
    };
    if result != LEGACY_SUCCESS && result != format!("Updated and restarted: {id}").as_bytes() {
        return false;
    }
    let runner = stage.join(format!("runner-{id}.exe"));
    if regular(&runner, false).is_err() || fs::remove_file(runner).is_err() {
        return false;
    }
    // Windows may still hold the log or scanned files briefly after helper exit.
    for _ in 0..30 {
        if stage_root(stage).is_err() || remove_completed_files(stage, id) {
            break;
        }
        thread::sleep(Duration::from_millis(100));
    }
    true
}

fn remove_completed_files(stage: &Path, id: &str) -> bool {
    // Never recursively delete a directory or follow a junction. Unknown files stay put.
    let remove = |path: PathBuf| {
        if regular(&path, false).is_ok() {
            let _ = fs::remove_file(path);
        }
    };
    for folder in ["backup", "payload"] {
        let dir = stage.join(format!("{folder}-{id}"));
        if regular(&dir, true).is_ok() {
            for name in ITEMS {
                remove(dir.join(name));
            }
            let _ = fs::remove_dir(dir);
        }
    }
    for prefix in ["ready", "permit", "ack"] {
        remove(stage.join(format!("{prefix}-{id}")));
    }
    remove(stage.join(format!("helper-{id}.log")));
    for name in ["package.zip", "plan.json", "result.txt"] {
        remove(stage.join(name));
    }
    fs::remove_dir(stage).is_ok()
}

struct Parent(*mut std::ffi::c_void);
impl Drop for Parent {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}

pub fn helper_main(pid: u32, id: &str) -> Result<(), String> {
    if !valid_id(id) || pid == 0 || pid == std::process::id() || unsafe { IsUserAnAdmin() } != 0 {
        return Err("Invalid/elevated helper request.".into());
    }
    // Hold the original process handle, not a PID that might later be recycled.
    let parent = Parent(unsafe { OpenProcess(0x0010_0000, 0, pid) });
    if parent.0.is_null() {
        return Err("The parent application is no longer available.".into());
    }
    let helper = std::env::current_exe().map_err(|_| "Cannot locate update helper.")?;
    let stage = helper.parent().ok_or("Missing stage.")?;
    let root = stage_root(stage)?;
    let plan: Plan = serde_json::from_slice(&read_bounded(&stage.join("plan.json"), MAX_METADATA)?)
        .map_err(|_| "Invalid update plan.")?;
    plan.release.validate(env!("CARGO_PKG_VERSION"))?;
    if plan.parent_pid != pid
        || !valid_hash(&plan.original_sha256)
        || hash(&read_bounded(&helper, MAX_EXPANDED as usize)?) != plan.original_sha256
    {
        return Err("Helper does not match the original application/plan.".into());
    }
    let payload = extract(stage, id, &plan.release)?;
    publish_marker(&stage.join(format!("ready-{id}")), b"ready")?;
    if unsafe { WaitForSingleObject(parent.0, 120_000) } != 0 {
        return Err("Kapsel did not exit; nothing was installed. Try again.".into());
    }
    if read_bounded(&stage.join(format!("permit-{id}")), 16)? != b"apply" {
        return Err("No saved-close authorization; nothing was installed.".into());
    }
    if hash(&read_bounded(
        &root.join("kapsel.exe"),
        MAX_EXPANDED as usize,
    )?) != plan.original_sha256
    {
        return Err(
            "Application changed since download; refusing to overwrite another installation."
                .into(),
        );
    }
    let backup = stage.join(format!("backup-{id}"));
    let transaction = apply_payload(&root, &payload, &backup)?;
    let stage_name = stage
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or("Invalid stage name.")?;
    // Redirecting the child's standard streams alone can still pass the helper's
    // original inheritable log handles to the restarted process on Windows.
    use std::os::windows::io::AsRawHandle;
    const HANDLE_FLAG_INHERIT: u32 = 1;
    for handle in [
        std::io::stdout().as_raw_handle(),
        std::io::stderr().as_raw_handle(),
    ] {
        // SAFETY: only clear inheritance on this helper's standard handles.
        unsafe { SetHandleInformation(handle, HANDLE_FLAG_INHERIT, 0) };
    }
    let restarted = command(&root.join("kapsel.exe"))
        .arg("--update-restart")
        .arg(stage_name)
        .arg(id)
        .current_dir(&root)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    match restarted {
        Ok(mut child) => {
            let started = Instant::now();
            while started.elapsed() < Duration::from_secs(30) {
                if stage.join(format!("ack-{id}")).is_file() {
                    write_new(
                        &stage.join("result.txt"),
                        format!("Updated and restarted: {id}").as_bytes(),
                    )?;
                    return Ok(());
                }
                if exited(&mut child)? {
                    transaction.rollback(&root, &payload, &backup)?;
                    let _ = command(&root.join("kapsel.exe")).current_dir(&root).spawn();
                    return Err("Updated application failed before GUI startup; previous managed files restored.".into());
                }
                thread::sleep(Duration::from_millis(100));
            }
            // Never terminate an active app: it may already be running a provider operation.
            Err("Updated process is still running without startup confirmation. Backup retained; inspect manually before retrying.".into())
        }
        Err(_) => {
            transaction.rollback(&root, &payload, &backup)?;
            let _ = command(&root.join("kapsel.exe")).current_dir(&root).spawn();
            Err("Cannot start update; previous managed files restored.".into())
        }
    }
}

fn exited(child: &mut Child) -> Result<bool, String> {
    child
        .try_wait()
        .map(|status| status.is_some())
        .map_err(|_| "Cannot inspect restarted process.".into())
}

struct Transaction {
    old: Vec<&'static str>,
    new: Vec<&'static str>,
}
impl Transaction {
    fn rollback(&self, root: &Path, payload: &Path, backup: &Path) -> Result<(), String> {
        let mut failures = Vec::new();
        // Restore the executable first. A locked notice must not prevent recovery of other files.
        for name in ITEMS
            .into_iter()
            .rev()
            .filter(|name| *name != "kapsel.portable")
        {
            if self.new.contains(&name) && fs::rename(root.join(name), payload.join(name)).is_err()
            {
                failures.push(name);
                continue;
            }
            if self.old.contains(&name) && fs::rename(backup.join(name), root.join(name)).is_err() {
                failures.push(name);
            }
        }
        if failures.is_empty() {
            Ok(())
        } else {
            Err(format!(
                "Recovery is incomplete for {}. Preserve backup at {} for manual recovery.",
                failures.join(", "),
                backup.display()
            ))
        }
    }
}

fn apply_payload(root: &Path, payload: &Path, backup: &Path) -> Result<Transaction, String> {
    regular(root, true)?;
    regular(payload, true)?;
    fs::create_dir(backup).map_err(|_| "Cannot create fresh rollback directory.")?;
    let mut transaction = Transaction {
        old: Vec::new(),
        new: Vec::new(),
    };
    let result: Result<(), String> = (|| {
        // Preserve the original portable marker. Never enumerate/move/delete Data or unrelated files.
        for name in ITEMS.into_iter().filter(|name| *name != "kapsel.portable") {
            regular(&payload.join(name), false)?;
            match fs::symlink_metadata(root.join(name)) {
                Ok(_) => {
                    regular(&root.join(name), false)?;
                    fs::rename(root.join(name), backup.join(name))
                        .map_err(|_| format!("{name} is locked or not writable."))?;
                    transaction.old.push(name);
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(_) => return Err("Cannot inspect installation target.".into()),
            }
            fs::rename(payload.join(name), root.join(name))
                .map_err(|_| format!("Cannot install {name}."))?;
            transaction.new.push(name);
        }
        Ok(())
    })();
    if let Err(error) = result {
        transaction.rollback(root, payload, backup)?;
        return Err(format!("Update rolled back: {error}"));
    }
    Ok(transaction)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::self_update::tests::{managed_fixture, temporary};

    #[test]
    fn cleanup_requires_success_and_preserves_unrelated_files() {
        let root = temporary("cleanup");
        fs::write(root.join("kapsel.portable"), b"").unwrap();
        let stage = root.join(".kapsel-update-1-2");
        let backup = stage.join("backup-3-4");
        fs::create_dir_all(&backup).unwrap();
        fs::write(backup.join("kapsel.exe"), b"old").unwrap();
        fs::write(backup.join("personal.txt"), b"keep").unwrap();
        fs::write(stage.join("runner-3-4.exe"), b"helper").unwrap();
        assert!(!cleanup_completed(&stage, "3-4"));
        fs::write(stage.join("result.txt"), b"Updated and restarted: 5-6").unwrap();
        assert!(!cleanup_completed(&stage, "3-4"));
        assert!(backup.join("kapsel.exe").exists());
        fs::write(stage.join("result.txt"), LEGACY_SUCCESS).unwrap();
        assert!(cleanup_completed(&stage, "3-4"));
        assert!(!backup.join("kapsel.exe").exists());
        assert_eq!(fs::read(backup.join("personal.txt")).unwrap(), b"keep");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn replacement_and_rollback_preserve_data_unrelated_files_and_the_marker() {
        let base = temporary("transaction");
        let root = base.join("application");
        let payload = base.join("payload");
        let backup = base.join("backup");
        managed_fixture(&root, "old");
        managed_fixture(&payload, "new");
        fs::create_dir(root.join("Data")).unwrap();
        fs::write(
            root.join("Data/preferences.json"),
            b"private favorite keys and unknown fields",
        )
        .unwrap();
        fs::write(root.join("my-private-file.txt"), b"keep").unwrap();
        let transaction = apply_payload(&root, &payload, &backup).unwrap();
        assert_eq!(fs::read(root.join("kapsel.exe")).unwrap(), b"new");
        assert_eq!(fs::read(root.join(NOTICES_FILE)).unwrap(), b"new");
        assert_eq!(fs::read(root.join("licenses/NOTICE.txt")).unwrap(), b"old");
        assert_eq!(
            fs::read(root.join("Data/preferences.json")).unwrap(),
            b"private favorite keys and unknown fields"
        );
        assert_eq!(fs::read(root.join("my-private-file.txt")).unwrap(), b"keep");
        assert!(fs::read(root.join("kapsel.portable")).unwrap().is_empty());
        transaction.rollback(&root, &payload, &backup).unwrap();
        assert_eq!(fs::read(root.join("kapsel.exe")).unwrap(), b"old");
        assert_eq!(fs::read(root.join("licenses/NOTICE.txt")).unwrap(), b"old");
        assert_eq!(
            fs::read(root.join("Data/preferences.json")).unwrap(),
            b"private favorite keys and unknown fields"
        );
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn legacy_notice_tree_is_preserved_when_upgrading_to_the_single_notice_file() {
        let base = temporary("legacy-notices");
        let root = base.join("application");
        let payload = base.join("payload");
        managed_fixture(&root, "old");
        managed_fixture(&payload, "new");
        fs::remove_file(root.join(NOTICES_FILE)).unwrap();
        let backup = base.join("backup");
        let transaction = apply_payload(&root, &payload, &backup).unwrap();
        assert_eq!(fs::read(root.join("licenses/NOTICE.txt")).unwrap(), b"old");
        assert_eq!(fs::read(root.join(NOTICES_FILE)).unwrap(), b"new");
        transaction.rollback(&root, &payload, &backup).unwrap();
        assert!(!root.join(NOTICES_FILE).exists());
        assert_eq!(fs::read(root.join("licenses/NOTICE.txt")).unwrap(), b"old");
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn rollback_restores_executable_even_if_a_notice_cannot_be_restored() {
        use std::os::windows::fs::OpenOptionsExt;
        let base = temporary("partial-recovery");
        let root = base.join("application");
        let payload = base.join("payload");
        let backup = base.join("backup");
        managed_fixture(&root, "old");
        managed_fixture(&payload, "new");
        let transaction = apply_payload(&root, &payload, &backup).unwrap();
        let lock = fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(root.join("README.txt"))
            .unwrap();
        assert!(transaction.rollback(&root, &payload, &backup).is_err());
        assert_eq!(fs::read(root.join("kapsel.exe")).unwrap(), b"old");
        assert_eq!(fs::read(root.join("LICENSE.txt")).unwrap(), b"old");
        assert_eq!(fs::read(backup.join("README.txt")).unwrap(), b"old");
        drop(lock);
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn failure_after_partial_replacement_rolls_back_and_locked_executable_is_never_forced() {
        for locked in [false, true] {
            let base = temporary("failure");
            let root = base.join("application");
            let payload = base.join("payload");
            managed_fixture(&root, "old");
            managed_fixture(&payload, "new");
            let lock = if locked {
                use std::os::windows::fs::OpenOptionsExt;
                Some(
                    fs::OpenOptions::new()
                        .read(true)
                        .share_mode(1)
                        .open(root.join("kapsel.exe"))
                        .unwrap(),
                )
            } else {
                fs::remove_file(payload.join("README.txt")).unwrap();
                None
            };
            assert!(apply_payload(&root, &payload, &base.join("backup")).is_err());
            assert_eq!(fs::read(root.join("kapsel.exe")).unwrap(), b"old");
            assert_eq!(fs::read(root.join("LICENSE.txt")).unwrap(), b"old");
            assert_eq!(fs::read(root.join("licenses/NOTICE.txt")).unwrap(), b"old");
            drop(lock);
            fs::remove_dir_all(base).unwrap();
        }
    }
}
