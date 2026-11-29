# Security Policy

## Supported Versions

Security fixes target the latest source on `main`. Update your checkout before reporting an issue;
older snapshots may not receive fixes.

## Report a Vulnerability

Use [GitHub private vulnerability reporting](https://github.com/fedetomassini/kapsel/security/advisories/new).
Do not open a public issue for an unpatched vulnerability.

Include:

- Affected Kapsel version (`npm run version`) and commit hash, when available.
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

## Response

Reports are handled on a best-effort basis; no response-time commitment is offered. Confirmed issues
are fixed in the next release and credited unless you ask to remain anonymous.
