# Distribution

## Unsigned Executables

Lack of a code-signing certificate does not prevent building or distributing a Windows executable.
Unsigned production builds are permitted; signing is optional future work, not a release prerequisite.
Version tags publish a verified ZIP, checksum and changelog in one GitHub Actions workflow.
No installer is provided.

From a configured Windows Rust/SDK environment:

```sh
cargo build --locked --release --bin kapsel
```

The output is `target/release/kapsel.exe`. Use MSVC with the Windows SDK for the recommended production
target; `rc.exe` and GPUI's `fxc.exe` must be available (`GPUI_FXC_PATH` can select the latter).
GNU builds use `windres`.
Compiler output remains ignored and no command above publishes an artifact.

The Windows version resource uses `Kapsel` for FileDescription, ProductName and InternalName.
Comments contains the Cargo description, license and repository URL. The executable also embeds
the author, versions, original filename, copyright and icon. These fields are informational:
they do not provide an Authenticode signature or a verified publisher. Cargo/npm versions
must match; the Windows numeric file version appends a zero revision.

SmartScreen may warn about an unknown publisher or block the file; enterprise policy may refuse it.
Do not recommend disabling Defender, SmartScreen or enterprise protections.

### Signing options

Signing is not configured. If a signing service is added later, it must keep the private key in
a hardware token or cloud HSM and support signing with a timestamp from a public
RFC 3161 service. Options that do not require Microsoft services:

- **SignPath Foundation**: free for qualifying open-source projects, with a
  certificate issued to the Foundation and HSM-backed signing through a GitHub Action. Approval is
  discretionary and requires a public code-signing policy and per-release approval. The
  publisher shown is SignPath Foundation.
- **Certum Open Source Code Signing**: paid individual open-source certificate available in
  SimplySign cloud HSM or token form. The signer is shown as `Open Source Developer` followed
  by the holder's name, and the terms restrict commercial distribution; review them before use.
  Cloud signing may require an interactive mobile confirmation or a supported client tool.
- **Commercial OV certificates** from Certum, SSL.com (eSigner), DigiCert (KeyLocker), Sectigo or
  GlobalSign: paid identity-validated certificates with cloud HSM or token options. EV
  certificates no longer bypass SmartScreen faster than OV certificates.
- Self-signed certificates, OpenPGP/Sigstore signatures and GitHub artifact attestations do not
  establish a Windows Authenticode publisher or remove SmartScreen warnings. They may complement
  SHA-256 verification but are not a substitute for a trusted code-signing certificate.

If signing is adopted, normalize the manifest on the temporary unsigned copy first, then sign the
executable, timestamp the signature, and package and hash the signed bytes. Publish the signer
identity and verification steps in the release notes and notices, keep SHA-256 verification in the
updater, and leave releases unsigned when signing credentials are unavailable. Signing does not
replace provider safety checks or user confirmation.

## Portable Distribution Scope

### Local package

On Windows x64 with Python 3.11+ and the configured Rust/SDK toolchain:

```sh
npm run test:portable
npm run package:portable
```

The script builds a locked release executable for the explicit native target, checks its CLI version
and x64 PE imports, normalizes its application manifest on a temporary copy, and
creates a `dist/kapsel-<version>-windows-x64-<toolchain>-portable.zip` plus `.zip.sha256`.
The ZIP contains one short `kapsel-<version>/` root to avoid unnecessarily long extraction paths.
Existing outputs are never overwritten; choose a new folder with
`python scripts/Package-Portable.py --output <directory>`.
Only explicitly selected files enter the ZIP: executable, portable marker, user instructions,
license/provenance texts and audit reports. No personal `Data`, logs, QA, source assets or compiler
intermediates are copied. Catalog, UI assets and logos are embedded.

The empty `kapsel.portable` marker activates executable-relative `Data/preferences.json` and
`Data/Logs/`, without migration or fallback to the per-user directory. Extract before running;
keep the entire folder private/writable and back up `Data` before updating. Portable Kapsel does
not make provider-installed applications portable or contain provider caches/system temporary files.

The package includes one plain `THIRD-PARTY-NOTICES.txt` containing collected dependency notices,
source supplements, artwork/font attribution and Rust toolchain copyright/license texts.
The packager joins the texts under source labels; there is no custom section format, index,
per-section digest, reversible archive or separate license-validation script.
See [license evidence and exceptions](../packaging/licenses/README.md).
Missing dependency notice sources are reported rather than silently omitted. Known unresolved
exceptions remain documented; packaging does not create missing permissions or grant legal approval.
Non-system direct DLL imports block packaging rather than being copied from arbitrary PATH folders.
Direct PE imports do not prove transitive/dynamic dependency completeness.

Local packaging does not publish a release. Initial clean-machine validation targets
Windows 11 x64; compatibility has not yet been certified.
The local packaging command creates no installer, PATH registration, tag or artifact upload.

### Application manifest

For x64 GNU desktop builds, the build script supplies an empty `default-manifest.o` in a
private MinGW search directory so the linker keeps only the manifest embedded by GPUI.
The published portable build uses MSVC and does not use this override.
The packager rebuilds resources only on a temporary unsigned copy, preserving all icon/version
bytes and replacing the embedded manifest with one reviewed manifest: `asInvoker`, Common Controls v6,
PerMonitorV2 DPI and long-path awareness. The result is re-read and verified before archiving.
Signed executables, duplicate non-manifest resources and unsupported named resources are refused.

### Optional clean-machine test

Copy the ZIP, its `.zip.sha256` and `scripts/Test-Portable.ps1` onto an unlocked, clean Windows 11
x64 VM or physical machine without development tools. Run **64-bit Windows PowerShell as a standard
user**, not an elevated administrator:

```powershell
.\Test-Portable.ps1 -ZipPath .\portable.zip -ChecksumPath .\portable.zip.sha256 `
  -ReportPath .\portable-evidence.json -ConfirmCleanMachine `
  -EnvironmentDescription "Fresh Windows 11 x64 VM from the documented installation image"
```

The script checks checksums/metadata, CLI no-writes, GUI startup, loaded module locations, normal
close/save, isolation and relocation/restart with system-only PATH. It uses a new temporary fixture;
no real provider is invoked. It refuses to overwrite reports. Review visual rendering as well.
The clean-machine declaration must be truthful: a restricted PATH on a development machine is not
a substitute. The report records this limitation and cannot prove OS-image provenance by itself.
The script does not install/enable Sandbox, change host virtualization or disable security policy.

### Publish a release

After committing the intended version and changelog, create and push its tag:

```sh
git tag vX.Y.Z
git push origin vX.Y.Z
```

Replace `X.Y.Z` with the intended committed product version; never retag a published release.
Pushing the tag authorizes publication. **Portable release** builds that exact source with pinned
MSVC/static CRT, runs repository checks, verifies the ZIP/EXE hashes and manifest,
and publishes the ZIP plus `.zip.sha256` with the selected version's changelog and portable instructions.
The tag must match Cargo/npm versions. No approval JSON, candidate run ID or separate manual step.

An internal draft stages uploads only: the same run downloads and verifies their hashes before
publishing. Failed verification leaves it unpublished for inspection. Existing releases/assets are
never overwritten; an interrupted draft must be inspected before an explicit repair or retry.
Concurrent runs for a tag are serialized. Local builds and branch pushes do not publish anything.

On publication, the same API request creates a linked discussion in the existing **Announcements**
category. GitHub supplies the release notes as its discussion content; Kapsel verifies the returned
repository discussion URL, category and notes. The workflow needs `contents: write` and
`discussions: write`. There is no separate `release: published` trigger (events emitted by the
workflow token need not trigger another workflow), and no independently maintained second changelog.
Keep Announcements as an **Announcement** category for maintainer-authored releases; Ideas is for
app proposals, Q&A for help and General for broader conversation.

Discussion creation/verification is not transactional with release publication. If the release is
already public but the discussion check fails, the workflow fails explicitly. Inspect that release
and its discussion before repair; do not retag, overwrite assets or rerun publication blindly.
This integration applies to future tags built from this source, not older published releases.

Only the six application files are packaged; `Data`, private QA, screenshots, roadmap and build
intermediates stay out. Signing is optional. Download the complete portable ZIP, not a loose EXE.
Unperformed clean-Windows/native-runtime checks and unresolved notice exceptions remain documented
limitations, not approval forms or claims that verification occurred.

Run source checkouts via `npm start`. There is no PATH installer.
Signing, if introduced later, does not replace provider safety checks or user confirmation.

### VirusTotal review of the final executable

`Verify-PortableRelease.py` prints the SHA-256 of `kapsel.exe` inside the verified ZIP
and a VirusTotal lookup URL. It performs no upload or network lookup.

After publication, verify the downloaded ZIP and compare the extracted executable's
SHA-256 with `EXE_SHA256` and `PACKAGE-AUDIT.json`. Look up that hash first. If a scan
is needed, submit only the matching public executable with maintainer authorization.
Public submissions may be shared with third parties.

Before linking a completed report in the release discussion, match its SHA-256 again.
Include the version, scan date (UTC), detection count, engine total and any suspicious
or incomplete results. Investigate detections before drawing conclusions. A scan is
a point-in-time observation and cannot guarantee safety or predict SmartScreen behavior.

### In-app portable updates

The native **Settings → Updates** panel checks the latest published stable GitHub Release.
Checks run at every launch by default. Daily and weekly schedules are evaluated on launch;
manual mode disables automatic requests. Downloading and applying an update require confirmation.
Checking and downloading use public GitHub endpoints without login or tokens. GitHub's anonymous
rate limits and connectivity errors are reported; neither causes an installation.
Keep the exact MSVC archive filename produced by the packager. The release asset must have GitHub's
`sha256:` digest, the expected version/tag/repository URL and supported size. A missing digest or
ambiguous/renamed archive disables in-app download instead of trusting an arbitrary checksum URL.
The ZIP/audit/executable must agree on Windows x64 MSVC and product version; never include user Data.

The updater uses Windows WinHTTP/TLS and SHA-256, not code-signing or an independently signed
update manifest. GitHub/repository account compromise is outside this trust model. It performs no
elevation and refuses an elevated session. Replacement/rollback only covers the known application
files including `THIRD-PARTY-NOTICES.txt`, never portable `Data` or unrelated top-level files.
Old `licenses/` directories from earlier packages are left intact. Verified downloads stay in
memory until apply. The restarted app cleans the current `.kapsel-update-*` directory after
the helper confirms success and releases its executable. Failed transactions retain recovery files. All active
package/inventory/maintenance tasks and preference-save errors block apply.

Older builds without the updater, including pre-updater development candidates, need a first manual
replacement with a complete published ZIP. Published 1.6.5 and later releases include the updater.
Artifacts in Actions are not discoverable through the public release API.
Creating a release is a separate maintainer action (pushing a version tag);
checking for updates never publishes anything.
