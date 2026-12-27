use std::{
    fs::File,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Provider {
    Winget,
    Chocolatey,
}
impl Provider {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Winget => "WinGet",
            Self::Chocolatey => "Chocolatey",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Winget => "winget",
            Self::Chocolatey => "choco",
        }
    }
    pub fn resolve(self) -> Option<PathBuf> {
        std::env::split_paths(&std::env::var_os("PATH")?)
            .filter(|path| path.is_absolute())
            .map(|path| path.join(format!("{}.exe", self.name())))
            .find(|path| path.is_file())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Install,
    Upgrade,
    Uninstall,
}
impl Action {
    pub fn label(self) -> &'static str {
        match self {
            Self::Install => "Install",
            Self::Upgrade => "Update",
            Self::Uninstall => "Uninstall",
        }
    }
}

#[derive(Clone, Debug)]
pub struct PackageCommand {
    pub provider: Provider,
    pub action: Action,
    arguments: Vec<String>,
}
impl PackageCommand {
    pub fn valid_id(provider: Provider, id: &str) -> bool {
        !id.is_empty()
            && !(provider == Provider::Chocolatey && id.eq_ignore_ascii_case("all"))
            && id.as_bytes()[0].is_ascii_alphanumeric()
            && id
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"._+-".contains(&c))
    }

    pub fn new(provider: Provider, action: Action, id: &str) -> Result<Self, String> {
        if !Self::valid_id(provider, id) {
            return Err("Invalid package identifier.".into());
        }
        let verb = match action {
            Action::Install => "install",
            Action::Upgrade => "upgrade",
            Action::Uninstall => "uninstall",
        };
        let mut args = match provider {
            // A quiet MSI removal can fail with error 1730 before Windows prompts for consent.
            Provider::Winget if action == Action::Uninstall => vec![
                verb,
                "--id",
                id,
                "--exact",
                "--interactive",
                "--accept-source-agreements",
            ],
            Provider::Winget => vec![
                verb,
                "--id",
                id,
                "--exact",
                "--silent",
                "--accept-package-agreements",
                "--accept-source-agreements",
            ],
            Provider::Chocolatey => vec![verb, id, "-y"],
        };
        // Inventory may be stale. Install must never implicitly upgrade an existing package.
        if provider == Provider::Winget && action == Action::Install {
            args.extend(["--source", "winget", "--no-upgrade"]);
        }
        Ok(Self {
            provider,
            action,
            arguments: args.into_iter().map(str::to_owned).collect(),
        })
    }
    pub fn display(&self) -> String {
        format!("{} {}", self.provider.name(), self.arguments.join(" "))
    }
    pub(crate) fn log_stem(&self, timestamp: u128) -> String {
        // Both constructors validate the package identifier as ASCII.
        let id = &self.arguments[match self.provider {
            Provider::Winget => 2,
            Provider::Chocolatey => 1,
        }];
        format!(
            "kapsel-{timestamp}-{}-{}-{}-{}",
            std::process::id(),
            self.provider.name(),
            self.arguments[0],
            &id[..id.len().min(64)]
        )
    }
    pub fn upgrade_to(provider: Provider, id: &str, version: &str) -> Result<Self, String> {
        if !crate::inventory::version_argument(version) {
            return Err("The reported target version cannot be safely selected.".into());
        }
        let mut command = Self::new(provider, Action::Upgrade, id)?;
        command
            .arguments
            .extend(["--version".into(), version.into()]);
        if provider == Provider::Winget {
            command.arguments.extend([
                "--source".into(),
                "winget".into(),
                "--disable-interactivity".into(),
            ]);
        }
        Ok(command)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Completed,
    Unchanged,
    AlreadyInstalled,
    RestartRequired,
    Failed,
}
pub fn classify(provider: Provider, action: Action, code: i32) -> Outcome {
    if provider == Provider::Winget && action != Action::Uninstall {
        match code as u32 {
            0x8A150109..=0x8A15010B => return Outcome::RestartRequired,
            0x8A15010D if action == Action::Install => return Outcome::AlreadyInstalled,
            _ => {}
        }
    }
    match (provider, action, code) {
        (Provider::Winget, Action::Install | Action::Upgrade, -1978335189 | -1978335153)
        | (Provider::Chocolatey, Action::Upgrade, 2) => Outcome::Unchanged,
        (Provider::Winget, Action::Uninstall, -1978335212) => Outcome::Unchanged,
        (Provider::Winget, Action::Install, -1978335135) => Outcome::AlreadyInstalled,
        (Provider::Chocolatey, _, 1641 | 3010) => Outcome::RestartRequired,
        (_, _, 0) => Outcome::Completed,
        _ => Outcome::Failed,
    }
}

/// Provider exit codes, never inferred from localized output or a generic MSI failure.
pub fn failure_hint(provider: Provider, action: Action, code: i32) -> &'static str {
    match (provider, action, code as u32) {
        (_, _, 0x80070005) => {
            "Access denied. Check permissions and system policy before trying again."
        }
        (_, _, 0x800704C7) | (Provider::Winget, _, 0x8A15010C) => {
            "The operation was canceled. Check the installed version before trying again."
        }
        (Provider::Winget, _, 0x8A150008 | 0x8A150107) => {
            "The download or network connection failed. Check connectivity and the URL in Output."
        }
        (Provider::Winget, _, 0x8A150011) => {
            "The downloaded file did not match the expected hash. Do not bypass verification. Check for an updated package."
        }
        (Provider::Winget, _, 0x8A150019) => {
            "WinGet requires administrator permissions for this operation. Check your organization's policy."
        }
        (Provider::Winget, _, 0x8A150010 | 0x8A150113) => {
            "No compatible installer was found. Check the application's Windows and processor requirements."
        }
        (Provider::Winget, _, 0x8A150014) => {
            "WinGet could not find this package. Check the catalog ID and the WinGet source."
        }
        (Provider::Winget, Action::Uninstall, 0x8A150030) => {
            "WinGet could not remove the application. Check Output and Diagnostics. For MSI errors, see Windows Event Viewer → Application → MsiInstaller."
        }
        (Provider::Winget, _, 0x8A150102) | (Provider::Chocolatey, _, 1618) => {
            "Another installation is in progress. Wait for it to finish before trying again."
        }
        (Provider::Winget, _, 0x8A150105) => {
            "The installer reported insufficient disk space. Check free space on the target drive."
        }
        (Provider::Winget, _, 0x8A15010F) => {
            "System policy blocked the installation. Contact your administrator."
        }
        _ => {
            "Check Output and Diagnostics for the provider's explanation. Verify the installed version before trying again."
        }
    }
}

pub struct ProcessResult {
    pub outcome: Outcome,
    pub exit_code: i32,
    pub stdout: PathBuf,
    pub stderr: PathBuf,
}

pub struct ProcessLogs {
    pub stdout: PathBuf,
    pub stderr: PathBuf,
}

pub type Runner = fn(&PackageCommand, &dyn Fn(ProcessLogs)) -> Result<ProcessResult, String>;

/// Direct executable invocation: no PowerShell, command shell, automatic elevation or forced timeout.
pub fn execute(
    command: &PackageCommand,
    report_logs: &dyn Fn(ProcessLogs),
) -> Result<ProcessResult, String> {
    let executable = command
        .provider
        .resolve()
        .ok_or_else(|| format!("{} is not available on PATH.", command.provider.name()))?;
    let root = crate::logs::directory()?;
    std::fs::create_dir_all(&root).map_err(|e| format!("Cannot create log directory: {e}"))?;
    let stem = command.log_stem(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| e.to_string())?
            .as_nanos(),
    );
    let stdout = root.join(format!("{stem}.stdout.log"));
    let stderr = root.join(format!("{stem}.stderr.log"));
    let out = File::options()
        .write(true)
        .create_new(true)
        .open(&stdout)
        .map_err(|e| format!("Cannot create stdout log: {e}"))?;
    let err = File::options()
        .write(true)
        .create_new(true)
        .open(&stderr)
        .map_err(|e| format!("Cannot create stderr log: {e}"))?;
    // Publish only paths of logs already created; output continues directly to these files.
    report_logs(ProcessLogs {
        stdout: stdout.clone(),
        stderr: stderr.clone(),
    });
    let exit_code = run_process(&executable, &command.arguments, out, err)?;
    Ok(ProcessResult {
        outcome: classify(command.provider, command.action, exit_code),
        exit_code,
        stdout,
        stderr,
    })
}

fn run_process(
    executable: &Path,
    arguments: &[String],
    stdout: File,
    stderr: File,
) -> Result<i32, String> {
    let mut command = Command::new(executable);
    command
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(stdout)
        .stderr(stderr);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000); // CREATE_NO_WINDOW; installer/elevation prompts remain provider-owned.
    }
    let status = command
        .status()
        .map_err(|e| format!("Provider process failed: {e}"))?;
    status
        .code()
        .ok_or("Provider exited without an exit code.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn commands_keep_identifiers_separate_and_reject_shell_syntax() {
        let command = PackageCommand::new(Provider::Winget, Action::Upgrade, "7zip.7zip").unwrap();
        assert_eq!(
            command.arguments,
            [
                "upgrade",
                "--id",
                "7zip.7zip",
                "--exact",
                "--silent",
                "--accept-package-agreements",
                "--accept-source-agreements"
            ]
        );
        assert_eq!(
            PackageCommand::new(Provider::Chocolatey, Action::Install, "7zip")
                .unwrap()
                .arguments,
            ["install", "7zip", "-y"]
        );
        assert_eq!(
            PackageCommand::new(Provider::Winget, Action::Uninstall, "dotPDN.PaintDotNet")
                .unwrap()
                .arguments,
            [
                "uninstall",
                "--id",
                "dotPDN.PaintDotNet",
                "--exact",
                "--interactive",
                "--accept-source-agreements"
            ]
        );
        assert_eq!(
            PackageCommand::new(Provider::Chocolatey, Action::Uninstall, "firefox")
                .unwrap()
                .arguments,
            ["uninstall", "firefox", "-y"]
        );
        for id in ["", "--all", "foo bar", "a;shutdown", "a\"b", "../foo"] {
            assert!(PackageCommand::new(Provider::Winget, Action::Install, id).is_err());
            for provider in [Provider::Winget, Provider::Chocolatey] {
                assert!(PackageCommand::new(provider, Action::Uninstall, id).is_err());
            }
        }
        for id in ["all", "ALL"] {
            assert!(PackageCommand::upgrade_to(Provider::Chocolatey, id, "1.2.3").is_err());
            assert!(PackageCommand::new(Provider::Chocolatey, Action::Install, id).is_err());
            assert!(
                PackageCommand::new(Provider::Chocolatey, Action::Uninstall, id).is_err(),
                "Chocolatey's special all target must never remove the whole package set"
            );
        }
        let pinned_target =
            PackageCommand::upgrade_to(Provider::Winget, "Mozilla.Firefox", "131.0").unwrap();
        assert!(
            pinned_target
                .arguments
                .windows(2)
                .any(|pair| pair == ["--version", "131.0"])
        );
        assert!(
            pinned_target
                .arguments
                .windows(2)
                .any(|pair| pair == ["--source", "winget"])
        );
        assert!(PackageCommand::upgrade_to(Provider::Chocolatey, "firefox", "--all").is_err());
        let command =
            PackageCommand::upgrade_to(Provider::Winget, "Mozilla.Firefox", "131.0").unwrap();
        assert!(
            command
                .arguments
                .windows(2)
                .any(|pair| pair == ["--version", "131.0"])
        );
        assert!(
            command
                .arguments
                .windows(2)
                .any(|pair| pair == ["--source", "winget"])
        );
        for target in ["--all", "1;exit", "Unknown", "131..."] {
            assert!(
                PackageCommand::upgrade_to(Provider::Winget, "Mozilla.Firefox", target).is_err()
            );
        }
    }
    #[test]
    fn winget_install_cannot_turn_into_an_implicit_update() {
        let command = PackageCommand::new(Provider::Winget, Action::Install, "7zip.7zip").unwrap();
        assert!(command.arguments.ends_with(&[
            "--source".into(),
            "winget".into(),
            "--no-upgrade".into()
        ]));
    }

    #[test]
    fn hints_and_restart_codes_are_provider_specific() {
        use Action::Install;
        use Provider::{Chocolatey, Winget};
        let mismatch = 0x8A150011_u32 as i32;
        assert!(failure_hint(Winget, Install, mismatch).contains("hash"));
        assert!(!failure_hint(Chocolatey, Install, mismatch).contains("hash"));
        assert!(!failure_hint(Chocolatey, Action::Uninstall, 1603).contains("administrator"));
        for code in 0x8A150109_u32..=0x8A15010B {
            assert_eq!(
                classify(Winget, Install, code as i32),
                Outcome::RestartRequired
            );
            assert_eq!(classify(Chocolatey, Install, code as i32), Outcome::Failed);
            assert_eq!(
                classify(Winget, Action::Uninstall, code as i32),
                Outcome::Failed
            );
        }
    }

    #[test]
    fn outcomes_use_numeric_contracts_not_console_language() {
        for (provider, action, code, expected) in [
            (Provider::Winget, Action::Install, 0, Outcome::Completed),
            (
                Provider::Winget,
                Action::Upgrade,
                -1978335189,
                Outcome::Unchanged,
            ),
            (
                Provider::Winget,
                Action::Install,
                -1978335153,
                Outcome::Unchanged,
            ),
            (
                Provider::Winget,
                Action::Install,
                -1978335135,
                Outcome::AlreadyInstalled,
            ),
            (Provider::Chocolatey, Action::Upgrade, 2, Outcome::Unchanged),
            (Provider::Chocolatey, Action::Install, 2, Outcome::Failed),
            (
                Provider::Chocolatey,
                Action::Install,
                3010,
                Outcome::RestartRequired,
            ),
            (
                Provider::Chocolatey,
                Action::Install,
                1641,
                Outcome::RestartRequired,
            ),
            (Provider::Winget, Action::Install, 3010, Outcome::Failed),
            (Provider::Winget, Action::Uninstall, 0, Outcome::Completed),
            (
                Provider::Chocolatey,
                Action::Uninstall,
                0,
                Outcome::Completed,
            ),
            (
                Provider::Winget,
                Action::Uninstall,
                -1978335212,
                Outcome::Unchanged,
            ),
            (
                Provider::Winget,
                Action::Uninstall,
                -1978335189,
                Outcome::Failed,
            ),
            (Provider::Chocolatey, Action::Uninstall, 2, Outcome::Failed),
            (
                Provider::Chocolatey,
                Action::Uninstall,
                3010,
                Outcome::RestartRequired,
            ),
            (Provider::Winget, Action::Uninstall, 1, Outcome::Failed),
        ] {
            assert_eq!(classify(provider, action, code), expected);
        }
    }
    #[test]
    fn adapter_executes_only_a_read_only_test_binary_and_redirects_output() {
        let root = std::env::temp_dir()
            .join("opencode")
            .join(format!("kapsel-process-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let stdout = root.join("out.log");
        let stderr = root.join("err.log");
        let code = run_process(
            &std::env::current_exe().unwrap(),
            &["--list".into()],
            File::create(&stdout).unwrap(),
            File::create(&stderr).unwrap(),
        )
        .unwrap();
        assert_eq!(code, 0);
        assert!(
            std::fs::read_to_string(&stdout)
                .unwrap()
                .contains("outcomes_use_numeric_contracts")
        );
        std::fs::remove_file(stdout).unwrap();
        std::fs::remove_file(stderr).unwrap();
        std::fs::remove_dir(root).unwrap();
    }
}
