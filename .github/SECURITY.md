# Security Policy

## Supported Versions

Security fixes target the latest source on `main` and the latest stable release.
Check [Releases](https://github.com/fedetomassini/kapsel/releases/latest), or update your source checkout
before reporting when practical; older snapshots may not receive fixes.

## Report a Vulnerability

Use [GitHub private vulnerability reporting](https://github.com/fedetomassini/kapsel/security/advisories/new).
Do not open a public issue for an unpatched vulnerability.

Include:

- Affected Kapsel version (About / Updates, or `npm run version` for source builds) and commit hash,
  when available.
- Windows version and compiler/toolchain version when relevant.
- Selected provider and its version, when relevant.
- Reproduction steps, impact, and any suggested fix.

Remove credentials, private source names, account names and personal filesystem paths from logs or
screenshots before sharing.

If private reporting is unavailable, open a minimal public issue asking the maintainer for a private
channel. Do not include exploit details in that issue.

## Scope

Kapsel renders a curated local catalog and launches installed package managers. Vulnerabilities in
winget, Chocolatey, catalog publishers or third-party installers belong to those projects unless
Kapsel's handling amplifies the issue, for example through unsafe command construction, unescaped
input or unintended local data exposure.

Report credible evidence of a compromised catalog package privately too, so maintainers can review
distribution risk. Include the exact provider ID/version, official source and existing scan/advisory
links; do not attach or execute a suspected binary. Catalog admission follows the
[selection policy](../docs/CATALOG.md#new-application-selection). Package-manager/store approval,
automated scans and inclusion in Kapsel are not guarantees of safety or publisher endorsement.

## Response

Reports are handled on a best-effort basis; no response-time commitment is offered. Confirmed issues
are fixed in the next release and credited unless you ask to remain anonymous.
