# Distribution

## Unsigned Executables

Lack of a code-signing certificate does not prevent building or distributing a Windows executable.
Unsigned production builds are permitted; signing is optional future work, not a release prerequisite.
Local candidate packaging and manually dispatched, approval-gated draft/publication workflows are available.
No installer is provided. A workflow definition does not mean that a binary release is approved.

From a configured Windows Rust/SDK environment:

```sh
cargo build --locked --release --bin kapsel
```

The output is `target/release/kapsel.exe`. Use MSVC with the Windows SDK for the recommended production
target; `rc.exe` and GPUI's `fxc.exe` must be available (`GPUI_FXC_PATH` can select the latter).
GNU builds use `windres`.
Compiler output remains ignored and no command above publishes an artifact.

The executable embeds product name, description, author, versions, original filename, copyright and
icon. These fields are informational: they do not provide an Authenticode signature or a verified
publisher. Cargo/npm versions must match; the Windows numeric file version appends a zero revision.

SmartScreen may warn about an unknown publisher or block the file; enterprise policy may refuse it.
Do not recommend disabling Defender, SmartScreen or enterprise protections.

## Portable Distribution Scope

### Local candidate

On Windows x64 with Python 3.11+ and the configured Rust/SDK toolchain:

```sh
npm run test:portable
npm run package:portable
```

The script builds a locked release executable for the explicit native target, checks its CLI version
and x64 PE imports, normalizes its application manifest on a temporary copy, and
creates a `dist/kapsel-<version>-windows-x64-<toolchain>-portable-candidate.zip` plus `.zip.sha256`.
The ZIP contains one short `kapsel-<version>/` root to avoid unnecessarily long extraction paths.
Existing outputs are never overwritten; choose a new folder with
`python scripts/Package-Portable.py --candidate --output <directory>`.
Only explicitly selected files enter the ZIP: executable, portable marker, user instructions,
license/provenance texts and audit reports. No personal `Data`, logs, QA, source assets or compiler
intermediates are copied. Catalog, UI assets and logos are embedded.

The empty `kapsel.portable` marker activates executable-relative `Data/preferences.json` and
`Data/Logs/`, without migration or fallback to the per-user directory. Extract before running;
keep the entire folder private/writable and back up `Data` before updating. Portable Kapsel does
not make provider-installed applications portable or contain provider caches/system temporary files.

The package includes a conservative target-filtered Cargo dependency inventory, collected nested
notices, hash-pinned upstream license supplements and the installed Rust toolchain's copyright/license
texts. See [license evidence and exceptions](../packaging/licenses/README.md).
Text coverage is **not a legal approval**: exceptional declarations, native runtime and artwork review
remain explicit gates in `PACKAGE-AUDIT.json` and the separate approval record.
Non-system direct DLL imports block packaging rather than being copied from arbitrary PATH folders.
Direct PE imports do not prove transitive/dynamic dependency completeness.

These unsigned candidates are **not approved for public redistribution**. Initial clean-machine
validation targets Windows 11 x64; this does not certify compatibility on older Windows versions.
The local packaging command creates no installer, updater, PATH registration, tag or artifact upload.

### Application manifest

Rust and GPUI can contribute duplicate manifest resources when GNU links the raw executable.
The packager rebuilds resources only on a temporary unsigned copy, preserving all icon/version
bytes and replacing the manifests with one reviewed manifest: `asInvoker`, Common Controls v6,
PerMonitorV2 DPI and long-path awareness. The result is re-read and verified before archiving.
Signed executables, duplicate non-manifest resources and unsupported named resources are refused.
This resolves the distributed artifact's duplicate resources; it does not hide the original GNU
linker warning or rewrite Cargo's build output.

### Production candidate automation

The manually dispatched **Portable candidate** workflow builds with pinned Rust 1.99.0 / MSVC on
Windows, using static CRT for the target, and retains the exact ZIP/checksum as a temporary Actions
artifact. This is not a clean Windows environment or a public release. GNU candidates are not
accepted by the public-release approval gate until their external runtime provenance is reviewed.

### Clean-machine test

Copy the ZIP, its `.zip.sha256` and `scripts/Test-Portable.ps1` onto an unlocked, clean Windows 11
x64 VM or physical machine without development tools. Run **64-bit Windows PowerShell as a standard
user**, not an elevated administrator:

```powershell
.\Test-Portable.ps1 -ZipPath .\candidate.zip -ChecksumPath .\candidate.zip.sha256 `
  -ReportPath .\portable-evidence.json -ConfirmCleanMachine `
  -EnvironmentDescription "Fresh Windows 11 x64 VM from the documented installation image"
```

The script checks checksums/metadata, CLI no-writes, GUI startup, loaded module locations, normal
close/save, isolation and relocation/restart with system-only PATH. It uses a new temporary fixture;
no real provider is invoked. It refuses to overwrite reports. Review visual rendering as well.
The clean-machine declaration must be truthful: a restricted PATH on a development machine is not
a substitute. The report records this limitation and cannot prove OS-image provenance by itself.
The script does not install/enable Sandbox, change host virtualization or disable security policy.

### Draft and publication

Commit a reviewed [approval record](../.github/release-approvals/README.md) for the exact tested ZIP.
The manually dispatched **Portable release** workflow verifies version, trusted candidate-run
source commit, ZIP/EXE hashes, clean-machine evidence and explicit licensing/runtime/artwork reviews.
It creates a draft with the unchanged ZIP, checksum and approval record by default. To automate public
publication, select **publish** and confirm the exact `v<version>` tag. The workflow downloads the
uploaded assets again and compares every byte hash with the approved files before publishing.
The release body includes only the selected version's dated changelog entry and portable instructions,
both read from the exact candidate source commit rather than a later working tree.
An existing draft can be resumed with the same inputs; its source, tag and complete asset set must
match exactly. Published releases and mismatched drafts are refused, never overwritten.
Do not create a passing approval merely to bypass unresolved checks.

From GitHub Actions, run **Portable candidate** on `main`, test/review that artifact, merge its approval
record, then run **Portable release** on `main` with the product version and candidate run ID.
The equivalent commands (GitHub CLI with repository access required) are:

```powershell
gh workflow run portable-candidate.yml --ref main
# After testing and merging the exact approval record; replace the example run ID:
gh workflow run portable-release.yml --ref main -f version=1.6.5 -f candidate_run=123456789 -F publish=true -f confirmation=v1.6.5
```

Omit `publish` and `confirmation` to prepare a draft only. Candidate and publication are separate
so clean-machine testing and review apply to the exact bytes eventually published, with no rebuild.
Concurrent releases of the same version are serialized. Runs from branches other than `main` cannot
release. Failed uploads/verification leave the release unpublished for inspection; retries never replace
assets. An interrupted draft with missing assets must be repaired or removed explicitly by a maintainer.
No signing certificate is required. The supported download is the complete portable ZIP (containing
`kapsel.exe`, its marker and required notices), not a loose EXE that omits redistribution files.
Expired candidate artifacts must be rebuilt and reviewed again; an old approval does not authorize
new hashes. Pending licensing and clean-Windows reviews remain blockers, not automatically approved.

### Publication gate

Before publishing an unsigned portable ZIP:

- Validate the release executable on a clean Windows machine without the development toolchain.
- Verify runtime dependencies, product metadata, icon and ordinary-user startup.
- Include a short user-facing README, relevant operating/configuration instructions, MIT LICENSE
  and required third-party license/notices. Audit native dependencies before choosing the notice set.
- Do not bundle development guides, tests/fixtures, source assets, QA scripts/captures, local planning
  files, compiler intermediates or personal configuration/logs.
- Label the executable unsigned, state its Windows/architecture requirements and publish SHA-256
  checksums. Checksums establish integrity against a trusted reference, not publisher identity.
- Publish only on explicit maintainer authorization; do not publish debug executables as releases.

Source checkouts still run via `npm start` or `kapsel.cmd`. There is no self-update or PATH installer.
Signing, if introduced later, does not replace provider safety checks or user confirmation.
