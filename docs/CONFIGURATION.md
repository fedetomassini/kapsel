# Configuration and User Data

The application invokes winget/Chocolatey directly. Provider sources, credentials, proxy settings,
agreements and elevation belong to the provider; Kapsel has no separate provider configuration file.
Only absolute PATH directories are searched for provider executables.

## Preferences

Favorites are read from `%LOCALAPPDATA%\Kapsel\preferences.json`.
A nonblank `KAPSEL_DATA_DIRECTORY` overrides the preference directory only, not logs.
Prefer an absolute local directory when isolating test data.

Legacy favorites-only files and schemas 1/2 are accepted. `FavoriteKeys` must be an array of strings.
Unknown keys are ignored in the current view but preserved on disk. Missing files produce an empty
view; malformed/future files disable favorites and show an error. No preference writes or window/
provider restoration are currently performed.

Example:

```json
{"SchemaVersion":2,"FavoriteKeys":["7zip","firefox"],"Provider":"winget"}
```

## Logs

Each confirmed operation writes unique stdout/stderr files to `%LOCALAPPDATA%\Kapsel\Logs`.
Activity displays the paths and offers bounded on-demand previews after completion.
Logs are not uploaded or automatically pruned; review them for personal
information before sharing. Keep adequate disk space and remove only logs you have identified.

No current command edits PATH, registers a launcher, changes execution policy or installs a provider.
