# Distribution

## Unsigned Executables

Lack of a code-signing certificate does not prevent building or distributing a Windows executable.
Unsigned production builds are permitted; signing is optional future work, not a release prerequisite.
The current repository has no automated portable packaging/release workflow or installer.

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
