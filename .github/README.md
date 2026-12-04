# Kapsel

<img src="../assets/logo.png" alt="Kapsel logo" width="96">

Kapsel is a native Windows application for browsing a curated software catalog and explicitly
installing or updating an application through winget or Chocolatey.

![Kapsel application showing the software catalog and application details](../assets/app.png)

## Run

From a source checkout with the native compiler toolchain installed:

```sh
npm start
```

`kapsel.cmd` opens the same application. `npm run help` and `npm run version` provide CLI information.
See [Development](../docs/DEVELOPMENT.md) for prerequisites. There are no npm dependencies to install.

## Current Features

- Literal catalog search, category/FOSS filters, and editable favorites.
- Add/remove favorites from Details or the row action menu; changes are saved on normal close.
- Floating search with `Ctrl+K`, keyboard navigation, and collapsible application details.
- Visible Install, Update and Activity controls; right-click an application for its action menu.
- Provider selection, explicit confirmation, background execution, elapsed time and numeric outcomes.
- Separate provider stdout/stderr logs, including unchanged and restart-required results.
- On-demand stdout/stderr previews in Activity after completion, limited to the first 64 KiB.
- Explicitly reviewed cleanup of native logs older than 30 days; no automatic deletion.
- Closing and overlapping operations are blocked while a provider is running.
- Restore the selected provider and safe window position/size; save them on normal close while
  preserving favorites and unknown preference fields.

The provider manages downloads and installer/elevation prompts. Kapsel does not elevate itself,
kill installers, retry automatically, or claim that a package is installed without inventory evidence.

Installed/update views use on-demand provider checks, exact catalog IDs, timestamps and explicit
unknown/stale/error states. Confirmed updates target a verified version, not an unreviewed upgrade-all.
See [query scope and limitations](../docs/USER_GUIDE.md#installed-applications-and-available-updates).

**Not currently available:** multi-app batches, standalone installer
downloads, diagnostics export and live console output.

## Verify

```sh
npm run check
```

Checks do not install or update software. Interactive checks use a simulated provider; real-provider
testing requires a deliberate manual confirmation.

## Documentation

[User guide](../docs/USER_GUIDE.md) · [Development](../docs/DEVELOPMENT.md) ·
[Architecture](../docs/ARCHITECTURE.md) · [Testing](../docs/TESTING.md) ·
[Catalog](CATALOG.md) · [Contributing](CONTRIBUTING.md) · [Support](SUPPORT.md) ·
[Security](SECURITY.md) · [Distribution](../docs/DISTRIBUTION.md) · [Changelog](CHANGELOG.md)

Unsigned production executables can be built locally; see [Distribution](../docs/DISTRIBUTION.md).
Pushing a version tag builds and publishes the portable ZIP, checksum and changelog. **About / Updates**
supports startup checks (on by default, can be disabled), manual checks and confirmed portable
download/apply/restart; nothing installs silently. No installer is provided.
Product metadata does not replace a code signature. Preserve required third-party notices.
