# Support

Start with the [User guide](../docs/USER_GUIDE.md) and [Troubleshooting](../docs/TROUBLESHOOTING.md).
For development setup, use [Development](../docs/DEVELOPMENT.md).

## Ask for Help or Report a Bug

Use the [GitHub issue forms](https://github.com/fedetomassini/kapsel/issues/new/choose).
Choose bug report, feature request, or existing catalog correction according to the problem.
For new apps use [Discussions / Ideas](https://github.com/fedetomassini/kapsel/discussions/new?category=ideas);
for general usage questions use [Q&A](https://github.com/fedetomassini/kapsel/discussions/categories/q-a).
Suggestions are not accepted work until maintainer review. Read the [catalog policy](../docs/CATALOG.md#new-application-selection).
Search existing issues first and reproduce with the latest `main` checkout when possible.

Include:

- Kapsel version (About / Updates, or `npm run version` for source builds) and commit hash if available.
- Windows version and compiler/toolchain version when relevant.
- Selected provider and its version (`winget --version` or `choco --version`).
- Application key and package identifier, when package-related.
- Reproduction steps, expected outcome, and actual Activity result.
- Relevant stdout/stderr excerpts from the path shown in Activity, if needed:
  portable builds use `Data/Logs` beside the executable; normal builds use `%LOCALAPPDATA%\Kapsel\Logs`.

Review logs before sharing: provider output can include usernames, filesystem paths, private
source names, and other local details. Attach only the relevant excerpt. Screenshots help with
layout issues; include display scale and window size.

Support is maintained on a best-effort basis; no response-time commitment is currently offered.

For security vulnerabilities, follow the [security policy](SECURITY.md) and use private reporting
instead of a public issue.

## Feature Proposals

Describe the user problem and observable outcome, and check existing issues for similar proposals.
Proposed features are not available until implemented and released.
