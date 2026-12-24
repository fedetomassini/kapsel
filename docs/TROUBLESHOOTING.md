# Troubleshooting

## Startup

For portable builds, obtain the complete ZIP and checksum from
[official Releases](https://github.com/fedetomassini/kapsel/releases/latest), verify it and extract all
files to a private writable folder before opening `kapsel.exe`. Keep the portable marker beside it.
The build is unsigned; do not disable Defender, SmartScreen or enterprise policy to run it.
See [Distribution](DISTRIBUTION.md) for limitations and manual replacement instructions.

For source builds, run `npm run help` to check compilation and CLI dispatch. Install compiler
prerequisites manually as described in [Development](DEVELOPMENT.md).

## Inventory and Updates

Startup discovery checks the remembered provider. A missing provider, unaccepted source agreements
or an unsupported output format can leave inventory unknown; setup belongs to the provider.
Use **Check for updates** after resolving provider setup, and review the displayed error.
Not detected is not proof of absence, and no update reported is not a safety/current-version guarantee.

Install is disabled for a fresh detected installation. Update and Uninstall require fresh exact
provider evidence; refresh expired results and review the confirmation again.
Kapsel does not kill an active installer to resolve a stale or slow operation.

**Settings → Updates** checks Kapsel releases separately from application-package updates. Anonymous GitHub rate
limits, offline errors, missing assets or an unsupported installation can block download/apply.
See [the update guide](USER_GUIDE.md#settings-and-kapsel-updates); do not bypass TLS or hash checks.

## Provider Failures

Install the chosen provider separately and make its executable available on PATH.
The app does not elevate itself; some providers/packages require appropriate permissions.
Review the exact confirmation command, exit code and stdout/stderr files shown in Activity.
Unknown failures stay failures rather than being inferred from localized console text.

An operation may wait for an installer or elevation prompt behind another window.
Kapsel does not forcibly time out or terminate it. Closing stays blocked until the provider exits.
Do not start another installer blindly while the first may still be running.

For a failed WinGet removal, check **Event Viewer → Windows Logs → Application** for an
**MsiInstaller** event matching the application and time. MSI error 1603 is generic; error 1730
specifically means administrator privileges are required for removal. Interactive uninstall lets
Windows request approval when supported. If policy blocks removal, contact your administrator.

In 1.6.7, select an Activity output tab to see live bounded snapshots. Pause only freezes preview
refresh; it cannot pause or cancel an installer. Some providers buffer output, so no new text does not
mean no work is happening. Check hidden prompts and the provider's final exit code.

## Favorites

Close the app and back up `preferences.json` before manual recovery. Portable preferences are in
`Data` beside the executable; without the marker they normally use `%LOCALAPPDATA%\Kapsel`.
A damaged/future-format file is not overwritten. Check `KAPSEL_DATA_DIRECTORY` for nonportable builds
when an isolated profile appears empty; the portable marker takes precedence over that override.
Favorite controls are disabled when preferences cannot be loaded safely. Preference repair is not
available. Edits persist only on normal close; retry a failed save rather than terminating the app.

## Checks

Run `npm run check`. For generated catalog drift, regenerate with `npm run docs:catalog`.
Compiler target checks do not prove desktop/DPI behavior; use the interactive matrix in
[Testing](TESTING.md).
