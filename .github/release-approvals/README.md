# Portable release approvals

No version is approved merely by having a candidate ZIP or a passing CI build.

After reviewing licensing/runtime/artwork and testing the **exact ZIP** on a clean Windows 11 x64
desktop as a standard user, copy `packaging/release-approval.example.json` to `<version>.json` in
this directory. Fill its exact hashes/source commit, insert the report from
`scripts/Test-Portable.ps1`, and record the explicit reviews. Preserve the report's limitations.
Exceptional package license declarations must be reviewed individually, not silently waived.

Review the approval through a pull request. Do not include machine/user names, private paths,
screenshots or personal data. There is deliberately no pre-approved example version.

The manually dispatched **Portable release** workflow accepts only a successful **Portable candidate**
run from `main`, verifies the artifact against this approval, and creates a **draft by default**.
Explicit `publish=true` plus confirmation of the exact tag enables automated publication after
downloading and verifying the remote draft assets against the approved bytes. This can also resume
a matching draft; mismatched drafts and already-published releases are refused.
It does not rebuild or rename the tested ZIP or overwrite existing assets/releases.
An existing tag pointing to different source is refused. The draft includes the approval record as
a separate asset, preserving the exact archive hash that was tested.
See [Distribution](../../docs/DISTRIBUTION.md#draft-and-publication) for workflow commands.

The report is an operator attestation plus executable checks, not cryptographic proof that an OS
image is clean. Checksums/approval records do not replace a trusted download source or code signing.
