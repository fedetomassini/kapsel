# Kapsel

<img src="../assets/logo.png" alt="Kapsel logo" width="96">

Kapsel is a native Windows application for browsing a curated software catalog and explicitly
installing, updating or uninstalling an application through winget or Chocolatey.

[Website](https://fedetomassini.github.io/kapsel/) ·
[Browse apps](https://fedetomassini.github.io/kapsel/#catalog) ·
[Release history](https://fedetomassini.github.io/kapsel/#changelog)

![Kapsel application showing the software catalog and application details](../assets/app.png)

## Run

Download the unsigned Windows x64 portable ZIP and its checksum from
[GitHub Releases](https://github.com/fedetomassini/kapsel/releases/latest). Extract the entire ZIP
to a private writable folder before running `kapsel.exe`; keep `kapsel.portable` beside it.
No Node.js, Python or Rust toolchain is needed to run the portable app.
See [Distribution](../docs/DISTRIBUTION.md) for verification, storage and unsigned-build limitations.

Alternatively, from a source checkout with the native compiler toolchain installed:

```sh
npm start
```

`npm run help` and `npm run version` provide CLI information.
See [Development](../docs/DEVELOPMENT.md) for prerequisites. There are no npm dependencies to install.

## Current Features

- Literal catalog search, category/FOSS filters, and editable favorites.
- Add/remove favorites from Details or the row action menu; changes are saved on normal close.
- Floating search with `Ctrl+K`, keyboard navigation, and collapsible application details.
- Search Settings (`Ctrl+,`) to customize startup, catalog layout, appearance, updates and Activity.
- Fifteen color themes with light, dark and Windows system modes in Settings → Appearance.
- 247 distinct applications across nine categories, with offline logos for 174 applications, including all 19 browsers.
- Sidebar views for All applications, Installed, Updates and Favorites, with embedded Lucide controls.
- Install, Update and confirmed Uninstall actions; right-click an application for its action menu.
- Provider selection, explicit confirmation, background execution, elapsed time and numeric outcomes.
- Separate provider stdout/stderr logs, including unchanged and restart-required results.
- Live Activity previews with Pause/Resume, word wrap and expandable technical details.
  Output and Diagnostics show the latest 64 KiB while preserving full local logs.
- Review all native logs or choose an age threshold (7, 14, 30, 60 or 90 days) before deletion.
  Inspect and clear the search cache in Settings.
- Closing and overlapping operations are blocked while a provider is running.
- Restore the selected provider and safe window position/size; save them on normal close while
  preserving favorites and unknown preference fields.

The provider manages downloads and installer/elevation prompts. Kapsel does not elevate itself,
kill installers, retry automatically, or claim that a package is installed without inventory evidence.

By default, Kapsel checks the selected provider at startup and shows Installed and Update labels
when results are fresh. You can skip the scan when starting on All or Favorites.
**Check for updates** forces a provider refresh.
Confirmed updates target a verified version, not an unreviewed upgrade-all. Uninstall requires fresh,
exact installed evidence and a destructive confirmation; the uninstaller may remove application data.
See [query scope and limitations](../docs/USER_GUIDE.md#installed-applications-and-available-updates).

Open [Activity](../docs/USER_GUIDE.md#activity) from the bottom status bar to inspect the latest operation.

Use the catalog checkboxes to [install or update several apps](../docs/USER_GUIDE.md#batch-operations)
in sequence. Review commands first, cancel pending items or retry failed packages.

**Not currently available:** standalone installer downloads and diagnostics export.

## Verify

```sh
npm run check
```

Checks do not install, update or remove software. Interactive checks use a simulated provider; real-provider
testing requires a deliberate manual confirmation.

## Documentation

[User guide](../docs/USER_GUIDE.md) · [Development](../docs/DEVELOPMENT.md) ·
[Architecture](../docs/ARCHITECTURE.md) · [Testing](../docs/TESTING.md) ·
[Catalog](CATALOG.md) · [Contributing](CONTRIBUTING.md) · [Support](SUPPORT.md) ·
[Security](SECURITY.md) · [Distribution](../docs/DISTRIBUTION.md) · [Changelog](CHANGELOG.md)

The catalog is curated, not a guarantee of third-party software safety.
Start any public contribution by finding or [opening an issue](https://github.com/fedetomassini/kapsel/issues/new/choose).
Use the [app suggestion form](https://github.com/fedetomassini/kapsel/issues/new?template=app-suggestion.yml) for new apps.
Maintainers select candidates for metadata checks and PR review under the
[catalog policy](../docs/CATALOG.md#new-application-selection).

Unsigned production executables can be built locally; see [Distribution](../docs/DISTRIBUTION.md).
Pushing a version tag builds and publishes the portable ZIP, checksum and changelog. **Settings → Updates**
lets you check at every launch (default), daily, weekly or manually. Downloading and applying a
portable update require confirmation. No installer is provided.
Product metadata does not replace a code signature. Preserve required third-party notices.
