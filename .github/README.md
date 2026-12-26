# Kapsel

<img src="../assets/logo.png" alt="Kapsel logo" width="96">

Kapsel is a native Windows application for browsing a curated software catalog and explicitly
installing, updating or uninstalling an application through winget or Chocolatey.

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

`kapsel.cmd` opens the same application. `npm run help` and `npm run version` provide CLI information.
See [Development](../docs/DEVELOPMENT.md) for prerequisites. There are no npm dependencies to install.

## Current Features

- Literal catalog search, category/FOSS filters, and editable favorites.
- Add/remove favorites from Details or the row action menu; changes are saved on normal close.
- Floating search with `Ctrl+K`, keyboard navigation, and collapsible application details.
- Main menu and Settings (`Ctrl+,`) for provider, window, update and Activity preferences.
- Eleven color themes with light, dark and Windows system modes in Settings → Appearance.
- Offline logos for 80 applications, including all 19 browsers.
- Sidebar views for All applications, Installed, Updates and Favorites, with embedded Lucide controls.
- Install, Update and confirmed Uninstall actions; right-click an application for its action menu.
- Provider selection, explicit confirmation, background execution, elapsed time and numeric outcomes.
- Separate provider stdout/stderr logs, including unchanged and restart-required results.
- Live Activity previews with Pause/Resume, word wrap and expandable technical details.
  Output and Diagnostics show the latest 64 KiB while preserving full local logs.
- Review all native logs or just those older than 30 days before deletion. Inspect and clear the search cache in Settings.
- Closing and overlapping operations are blocked while a provider is running.
- Restore the selected provider and safe window position/size; save them on normal close while
  preserving favorites and unknown preference fields.

The provider manages downloads and installer/elevation prompts. Kapsel does not elevate itself,
kill installers, retry automatically, or claim that a package is installed without inventory evidence.

Installed/update views use automatic background discovery at startup, fresh per-provider snapshots,
exact catalog IDs, timestamps and explicit unknown/stale/error states. Check for updates forces a refresh.
Confirmed updates target a verified version, not an unreviewed upgrade-all. Uninstall requires fresh,
exact installed evidence and a destructive confirmation; the uninstaller may remove application data.
See [query scope and limitations](../docs/USER_GUIDE.md#installed-applications-and-available-updates).

Open [Activity](../docs/USER_GUIDE.md#activity) from the bottom status bar to inspect the latest operation.

**Not currently available:** multi-app batches, standalone installer downloads and diagnostics export.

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
Suggest established apps in [Discussions / Ideas](https://github.com/fedetomassini/kapsel/discussions/new?category=ideas).
Maintainers select candidates for metadata checks and PR review under the
[catalog policy](../docs/CATALOG.md#new-application-selection). Issues are for bugs, product
improvements and existing catalog corrections; general usage questions belong in
[Q&A](https://github.com/fedetomassini/kapsel/discussions/categories/q-a).

Unsigned production executables can be built locally; see [Distribution](../docs/DISTRIBUTION.md).
Pushing a version tag builds and publishes the portable ZIP, checksum and changelog. **Settings → Updates**
supports startup checks (on by default, can be disabled), manual checks and confirmed portable
download/apply/restart; nothing installs silently. No installer is provided.
Product metadata does not replace a code signature. Preserve required third-party notices.
