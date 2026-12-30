# Configuration and User Data

The application invokes winget/Chocolatey directly. Provider sources, credentials, proxy settings,
agreements and elevation belong to the provider; Kapsel has no separate provider configuration file.
Only absolute PATH directories are searched for provider executables.

## Preferences

**Appearance** stores `ColorTheme` (default `Kapsel`) and `ColorMode` (`Light`, `Dark`
or `System`, default `Dark`) on normal close. Missing or unknown names fall back to
the corresponding default. System mode follows the Windows app appearance.

In **Settings** (`Ctrl+,`), **General** controls `RememberWindow` (default true) and **Activity**
controls `ActivityWordWrap` (default false). Both are optional booleans saved on normal close.
Disabling window restoration skips reading back the position on launch and leaves the last
saved bounds and any additional window fields intact.

**General** also saves these startup preferences on normal close:

- `StartupPage`: `All` (default), `Favorites`, `Installed` or `Updates`. Unknown names open `All`.
- `FocusSearchOnStartup`: true by default; false focuses the application list.
- `ShowDetailsOnStartup`: true by default; false starts with the details panel hidden.
- `RememberLastCategory` and `RememberLastSearch` default to false. When enabled, the
  corresponding `LastCategory` and `LastSearch` strings are saved locally in plain text.
  Only `All` restores them. Turning either switch off removes its value on normal close.
- `CheckProviderOnStartup` defaults to true. Installed and Updates always request inventory.

**Appearance** accepts `SidebarWidth` (`Compact`, `Default` or `Wide`), `ShowCategoryCounts`
and `ShowFossLabel` (both true by default), and `ReducedMotion` (false).

**Catalog** saves `CatalogDensity` (`Compact`, `Default` or `Comfortable`, with `Default`
as the fallback), `ShowApplicationIcons` (true), `FavoritesFirst` (false) and
`HideUnsupported` (false). `CatalogSort` is `Ascending` by default or `Descending`.
`ShowInstalledIndicator` and `SearchDescriptions` default to true.
`ShowPackageIds` and `StartupFossOnly` default to false. These settings apply to both providers and leave
the bundled catalog and stored favorite keys intact.

An empty, regular `kapsel.portable` file beside the executable selects portable mode at startup.
Preferences use `Data/preferences.json` and logs use `Data/Logs/` beside that executable, independent
of the working directory. This mode takes precedence over `KAPSEL_DATA_DIRECTORY`. No existing
per-user data is migrated or deleted. Restart after adding/removing the marker.
Invalid markers or linked data directories are refused; unavailable/unwritable portable storage does
not silently fall back to per-user storage. Keep the extracted folder private and writable.

Without that marker:

Preferences are read from `%LOCALAPPDATA%\Kapsel\preferences.json`.
A nonblank `KAPSEL_DATA_DIRECTORY` overrides the preference directory only, not logs.
An absolute directory is required. Keep it private, especially when using the override; temporary
save files inherit the directory's permissions.

Legacy favorites-only files and schemas 1/2 are accepted. `FavoriteKeys` must be an array of strings.
Unknown favorite keys are ignored in the current view but preserved on disk. Add/remove favorites
from Details or the row context menu; filtering changes immediately, with persistence on normal close.
Retired keys for merged applications resolve to the current entry. For example, `matrix` and
`element` show one Element favorite. Removing it clears both spellings. Untouched favorites
keep their original keys on disk.

The selected provider and normal window bounds/maximized state are saved on **normal close** and
restored at startup. Invalid or disconnected/off-screen bounds fall back to a visible placement;
partially visible bounds are clamped to a current display and the native minimum size. Minimized
coordinates are not saved. Saved providers remain selected even when not installed; package
execution reports a missing provider rather than silently switching providers.

Missing files use defaults and are created on normal close. Existing schemas are not upgraded;
unrelated favorite entries, unknown root properties and unknown window properties are preserved as
JSON values. Removing a key removes all its case-insensitive, whitespace-trimmed matches; adding a
key does not duplicate an existing match. Unrelated entries retain their spelling, order and duplicates.
JSON formatting/BOM may change when saving. Invalid optional geometry is ignored.

Malformed, duplicate/ambiguous, unreadable, linked or future-schema files remain unchanged and show a
read-only warning. Files larger than 1 MiB are refused. On save, the app rechecks the file against the
startup snapshot; a detected external change causes an error instead of overwriting it.
Kapsel instances serialize writes with `.preferences.lock` (an empty sidecar, retained after exit).
Writes use a synced same-directory temporary file and atomic Windows replacement; existing target
permissions are preserved. No settings are written by CLI help/version commands.

If saving fails, the window stays open with **Retry save and close** and **Close without saving**.
Closing during package/log work remains blocked; forced process termination can lose unsaved UI
settings. Non-Windows hosts can read preferences, but persistence is supported only on Windows.

Example:

```json
{"SchemaVersion":2,"FavoriteKeys":["7zip","firefox"],"Provider":"winget",
 "Window":{"Left":100,"Top":80,"Width":1280,"Height":800,"Maximized":false}}
```

## Kapsel Update Checks

**Settings → Updates** stores the release check schedule in `update-settings.json` beside
`preferences.json` (portable: `Data/update-settings.json`; otherwise the normal/overridden
preferences directory). Legacy preference documents and their schema/unknown fields are untouched.
Example: `{"schema":2,"check_on_startup":true,"check_frequency":"daily","last_check":1780000000}`.
`check_frequency` accepts `launch` (default), `daily`, `weekly` or `manual`. The optional
`last_check` is Unix time in seconds. Completed checks, including manual checks and failed
attempts, update it. Daily and weekly checks run at launch after 24 or 168 hours respectively.
Schema 1 remains readable with launch frequency and migrates on the next successful write.
A missing file enables checks at launch; `false` or `manual` disables them. Damaged, ambiguous,
linked, oversized, unknown-field or unsupported settings cause no startup network request;
unsupported/damaged existing documents are preserved.
Each save writes a synced same-directory temporary file and replaces only this sidecar,
after rechecking for external changes. Help/version do not read or write update settings.

There is no mirror URL, token or “skip TLS/checksum” setting. Only stable releases from
`fedetomassini/kapsel` and an explicit GitHub HTTPS/CDN allowlist are accepted. Enterprise proxies
requiring integrated authentication may prevent checking/downloading; Kapsel does not send automatic
Windows credentials or bypass certificate errors.

## Logs

Each confirmed operation writes unique stdout/stderr files to portable `Data/Logs` beside the
executable, or `%LOCALAPPDATA%\Kapsel\Logs` without the portable marker.
Activity displays the paths. Starting with 1.6.7, its visible output tab refreshes while the provider
runs; Pause/Resume and scroll position are session-only, not persisted preferences.
Previews retain the latest 64 KiB of source bytes, not an unbounded transcript.
Logs are not uploaded or automatically pruned; review them for personal information before sharing.
`ActivityAutoScroll` defaults to true. `ActivityTimestamps` and `ReopenActivityOnFailure`
default to false. UTC observation times appear only in the preview.
`LogRetentionDays` sets the threshold for manual review to 7, 14, 30 (default), 60 or 90 days. Both filename
timestamp and last-modified time must be older than the cutoff. Changed/recent/linked/unrelated files
are preserved; cleanup does not recurse or remove legacy logs with other naming formats.
No setting enables automatic deletion.

No current command edits PATH, registers a launcher, changes execution policy or installs a provider.
