# User Guide

## Start

From the checkout, run `npm start` or open `kapsel.cmd`. See [Development](DEVELOPMENT.md) for
compiler prerequisites. There is no app installer or PATH-wrapper installer.

## Browse

Search by name, description, stable key or provider identifier. Combine category and FOSS filters.
Select an app to inspect details. Use **Add favorite** / **Remove favorite** in Details or the row's
right-click menu. **Favorites** filters immediately and combines with the other filters.

`Ctrl+K` opens floating search across the whole catalog. Arrows select, Enter reveals the app,
and Escape or clicking outside cancels. Accepting resets workspace filters to reveal the result.
`Ctrl+F` focuses workspace search, or the floating search while it is open, without changing either
query. `Ctrl+K` also closes floating search and restores the previous focus.
`Ctrl+L` focuses the list, `Ctrl+I` toggles details.

## Remembered Settings

Kapsel remembers your provider selection and window size/position/maximized state when you close
normally. It restores safe bounds on a connected display; minimize does not replace the restore
position. Favorite edits are also saved on normal close; the status bar marks pending changes.
Forced termination or **Close without saving** discards pending changes. Unknown favorite keys are
preserved even when they do not appear in this catalog.

If preferences cannot be read safely, the app shows a warning and does not overwrite the file.
If saving fails, retry or choose **Close without saving**. A change made by another instance/editor
is not silently replaced when detected. See [Configuration](CONFIGURATION.md) for storage and limits.

## Install or Update

### Installed Applications and Available Updates

Choose winget or Chocolatey, then **Check for updates**. This visible primary button checks both
installed packages and available updates; it also appears in an empty Updates view.
Selecting the **Updates** tab alone does not start a query: it shows the last report, or an unchecked
empty state. There are no automatic startup/tab-selection queries.
**Installed** and **Updates** filter the
catalog using that provider's verified identifiers; search, category and FOSS filters still apply.
The counts in the check summary refer to provider rows, not all software installed in Windows.
Nothing is checked automatically at startup. Queries can access configured provider sources.

Rows/details show installed and available versions. The summary shows provider, UTC check time,
age, query errors and omitted output. **No update reported** is not a guarantee of being current;
**Not detected** is not proof that software is absent. Unsupported or failed queries remain unknown.
Old results are retained after a failed refresh but cannot enable an update.

Results expire five minutes after a check starts. Update requires a fresh matching installed version
and a verified unpinned target. The confirmation names both versions and pins the command to that
target; Kapsel checks validity again when you confirm. It never requests all upgrades, ignores pins
or enables unknown-version upgrades. After any package operation, results are invalidated and the
selected provider is checked again. Provider applicability/policy checks still apply at execution.

**Cancel check** stops only the read-only query. Query processes have a 90-second limit per command
and bounded output; installers are never subject to this cancellation/timeout. Close, install/update,
provider switching and log cleanup are blocked during a check.

Current limits: winget's default `winget` source only, English/Spanish table headers, and no use of
later pinned/secondary output tables. Truncated/ambiguous identifiers cannot enable updates.
Chocolatey 2+ is required and uses configured feeds; pinned rows are shown but cannot update.
Unsupported formats/encodings fail explicitly. Package versions with unsupported target syntax
remain review-only. Kapsel does not accept source agreements during discovery; complete required
source setup separately in the provider.

Select an application and provider in the persistent toolbar. Choose Install or Update, or
right-click an application and choose the corresponding action. Unavailable IDs and busy actions
are disabled. The menu acts on the clicked app, not a previously inspected row.

Review the confirmation, including exact command, agreement flags and elevation implications.
Cancel with Escape, or deliberately confirm. The provider downloads files and manages its installer.
Kapsel does not elevate itself, bypass enterprise controls or automatically retry.

## Activity

Activity is available from the toolbar or context menu. It opens automatically when an operation
starts, reports elapsed time and the result, and shows stdout/stderr log paths.
After completion, select **stdout** or **stderr** to preview that file inside Activity; **Summary**
returns to the result. Preview reads the first 64 KiB on demand, never edits the log, and reports
empty, missing or unreadable files. UTF-8 and BOM-marked UTF-16 are supported; invalid/other encoded
bytes may appear as replacement characters. Logs may contain private information; nothing is uploaded.
There is no live output stream or download percentage yet.
Do not close Kapsel during an operation; closing is blocked until the provider exits.
Check hidden installer/UAC windows if an operation takes a long time. The app never kills installers.

### Review Old Logs

In Activity, choose **Review old logs** to inspect eligible native stdout/stderr logs older than
30 days. Nothing is deleted during inspection. Confirm the displayed file count, size and directory
with **Delete reviewed logs** (Ctrl+Enter), or cancel with Escape.

Only native `rust-<pid>-<timestamp>.stdout.log` / `.stderr.log` files whose timestamp and last
modification are both older than the cutoff qualify. No subdirectories are traversed. Recent,
changed, linked and unrelated files are excluded; files open for writing cannot be deleted.
Results report deleted, skipped and failed counts. Cleanup is unavailable during package execution,
and package operations are blocked while cleanup is being reviewed or running.
No automatic cleanup runs at startup or on a schedule. Deleted logs cannot be restored by Kapsel.

Batches, favorite editing and standalone downloads are not available.
See [Configuration](CONFIGURATION.md) and [Troubleshooting](TROUBLESHOOTING.md).
