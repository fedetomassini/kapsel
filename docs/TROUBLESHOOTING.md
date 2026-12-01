# Troubleshooting

## Startup

Run `npm run help` to check compilation and CLI dispatch. Install compiler prerequisites manually
as described in [Development](DEVELOPMENT.md). No packaged executable is distributed.

## Provider Failures

Install the chosen provider separately and make its executable available on PATH.
The app does not elevate itself; some providers/packages require appropriate permissions.
Review the exact confirmation command, exit code and stdout/stderr files shown in Activity.
Unknown failures stay failures rather than being inferred from localized console text.

An operation may wait for an installer or elevation prompt behind another window.
Kapsel does not forcibly time out or terminate it. Closing stays blocked until the provider exits.
Do not start another installer blindly while the first may still be running.

## Favorites

Close the app and back up `preferences.json` before manual recovery. A damaged/future-format file
is not overwritten. Check `KAPSEL_DATA_DIRECTORY` when an isolated profile appears empty.
Favorite controls are disabled when preferences cannot be loaded safely. Preference repair is not
available. Edits persist only on normal close; retry a failed save rather than terminating the app.

## Checks

Run `npm run check`. For generated catalog drift, regenerate with `npm run docs:catalog`.
Compiler target checks do not prove desktop/DPI behavior; use the interactive matrix in
[Testing](TESTING.md).
