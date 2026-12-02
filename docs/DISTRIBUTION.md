# Distribution

## Unsigned Executables

Lack of a code-signing certificate does not prevent building or distributing a Windows executable.
Unsigned production builds are permitted; signing is optional future work, not a release prerequisite.
Local portable candidate packaging is available; there is no public-release workflow or installer.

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

The script builds a locked release executable, checks its CLI version and x64 PE imports, and
creates a `dist/kapsel-<version>-windows-x64-<toolchain>-portable-candidate.zip` plus `.zip.sha256`.
Existing outputs are never overwritten; choose a new folder with
`python scripts/Package-Portable.py --candidate --output <directory>`.
Only explicitly selected files enter the ZIP: executable, portable marker, user instructions,
license/provenance texts and audit reports. No personal `Data`, logs, QA, source assets or compiler
intermediates are copied. Catalog, UI assets and logos are embedded.

The empty `kapsel.portable` marker activates executable-relative `Data/preferences.json` and
`Data/Logs/`, without migration or fallback to the per-user directory. Extract before running;
keep the entire folder private/writable and back up `Data` before updating. Portable Kapsel does
not make provider-installed applications portable or contain provider caches/system temporary files.

The package includes a conservative target-filtered Cargo dependency inventory and collected
license/notice texts, including build dependencies and nested native components. This is **evidence
for review, not a completed license audit**. Missing notice files, native runtime review, standard
library/compiler notices and clean-machine validation are explicitly recorded in `PACKAGE-AUDIT.json`.
Non-system direct DLL imports block packaging rather than being copied from arbitrary PATH folders.
Direct PE imports do not prove transitive/dynamic dependency completeness.

These unsigned candidates are **not approved for public redistribution**. Initial clean-machine
validation targets Windows 11 x64; this does not certify compatibility on older Windows versions.
No installer, updater, PATH registration, release tag or artifact upload is performed.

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
