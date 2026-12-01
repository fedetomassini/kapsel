use std::{
    fs::{self, File},
    io::Read,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const LIMIT: u64 = 4 * 1024 * 1024;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
const TIMEOUT: Duration = Duration::from_secs(90);

pub(super) struct Output {
    pub code: i32,
    pub text: String,
    pub errors: String,
}

struct QueryFiles(PathBuf);
impl Drop for QueryFiles {
    fn drop(&mut self) {
        for name in ["stdout", "stderr"] {
            let _ = fs::remove_file(self.0.join(name));
        }
        let _ = fs::remove_dir(&self.0);
    }
}

pub(super) fn run(
    executable: &Path,
    args: &[&str],
    cancel: &Arc<AtomicBool>,
) -> Result<Output, String> {
    if cancel.load(Ordering::Relaxed) {
        return Err("Query cancelled.".into());
    }
    let root = std::env::temp_dir().join(format!(
        "kapsel-query-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|e| e.to_string())?
            .as_nanos()
    ));
    fs::create_dir(&root).map_err(|e| format!("Cannot create isolated query directory: {e}"))?;
    let files = QueryFiles(root);
    let output = File::options()
        .write(true)
        .create_new(true)
        .open(files.0.join("stdout"))
        .map_err(|e| e.to_string())?;
    let errors = File::options()
        .write(true)
        .create_new(true)
        .open(files.0.join("stderr"))
        .map_err(|e| e.to_string())?;
    let mut command = Command::new(executable);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(output.try_clone().map_err(|e| e.to_string())?)
        .stderr(errors.try_clone().map_err(|e| e.to_string())?);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let mut child = command
        .spawn()
        .map_err(|e| format!("Cannot start provider query: {e}"))?;
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {}
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("Provider query status failed: {error}"));
            }
        }
        let oversized = [&output, &errors]
            .iter()
            .any(|file| file.metadata().map_or(true, |m| m.len() > LIMIT));
        if oversized || started.elapsed() >= TIMEOUT || cancel.load(Ordering::Relaxed) {
            // Only this read-only query is stopped. Package installation workers never use this path.
            let _ = child.kill();
            let _ = child.wait();
            return Err(if cancel.load(Ordering::Relaxed) {
                "Query cancelled."
            } else if oversized {
                "Provider query exceeded the output limit."
            } else {
                "Provider query timed out after 90 seconds."
            }
            .into());
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    drop(output);
    drop(errors);
    let read = |name| -> Result<String, String> {
        let mut bytes = Vec::new();
        File::open(files.0.join(name))
            .map_err(|e| e.to_string())?
            .take(LIMIT + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        if bytes.len() > LIMIT as usize {
            return Err("Provider query exceeded the output limit.".into());
        }
        let text = crate::logs::decode(&bytes);
        if text.contains('\u{fffd}') {
            return Err(
                "Provider query output has unsupported encoding or terminal escapes.".into(),
            );
        }
        clean_terminal(&text)
    };
    Ok(Output {
        code: status
            .code()
            .ok_or("Provider query returned no exit code.")?,
        text: read("stdout")?,
        errors: read("stderr")?,
    })
}

fn clean_terminal(text: &str) -> Result<String, String> {
    let mut result = String::new();
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '\x1b' {
            if c == '\0' {
                return Err("Unsupported provider output encoding.".into());
            }
            result.push(c);
            continue;
        }
        if chars.next() != Some('[') {
            return Err("Unsupported provider terminal sequence.".into());
        }
        let mut complete = false;
        for _ in 0..64 {
            let Some(c) = chars.next() else {
                break;
            };
            if ('@'..='~').contains(&c) {
                complete = true;
                break;
            }
            if !(' '..='?').contains(&c) {
                break;
            }
        }
        if !complete {
            return Err("Invalid provider terminal sequence.".into());
        }
    }
    Ok(result
        .lines()
        .map(|line| line.rsplit('\r').next().unwrap_or_default())
        .collect::<Vec<_>>()
        .join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn read_only_queries_capture_output_and_honor_cancel_before_spawn() {
        let cancel = Arc::new(AtomicBool::new(false));
        let output = run(&std::env::current_exe().unwrap(), &["--list"], &cancel).unwrap();
        assert_eq!(output.code, 0);
        assert!(output.text.contains("candidate_requires_fresh"));
        cancel.store(true, Ordering::Relaxed);
        assert!(
            run(Path::new("must-not-be-executed"), &[], &cancel)
                .err()
                .unwrap()
                .contains("cancelled")
        );
    }
    #[test]
    fn terminal_cleanup_preserves_unicode_but_refuses_unknown_escape_sequences() {
        assert_eq!(
            clean_terminal("\x1b[?25l-\rNombre  火狐\x1b[0m").unwrap(),
            "Nombre  火狐"
        );
        assert!(clean_terminal("\x1b]bad").is_err());
    }
}
