# User Guide

## Start

Download the complete portable ZIP and checksum from
[official Releases](https://github.com/fedetomassini/kapsel/releases/latest), verify and extract it,
then open `kapsel.exe`. Keep `kapsel.portable` beside it for executable-relative `Data` storage.
The portable app does not require a compiler or Node.js. See [Distribution](DISTRIBUTION.md)
for unsigned-build and compatibility limitations. There is no app installer or PATH-wrapper installer.

From a source checkout, run `npm start`; see [Development](DEVELOPMENT.md)
for compiler prerequisites.

## Browse

Search by name, description, stable key or provider identifier. Combine category and FOSS filters.
Use the × in either search field to clear only its text. Right-click an application to copy its
WinGet or Chocolatey ID when the selected provider has a catalog entry for it.
Select an app to inspect details. Use the star in Details or the row's
right-click menu. **Favorites** filters immediately and combines with the other filters.
**Installed** in the sidebar opens the selected provider's detected catalog applications, clearing
the previous category/favorites selection. Search and FOSS filters still apply. **All applications**
returns to the catalog; **Favorites** returns to the catalog's favorite applications.
**Updates** in the sidebar shows available updates reported by the selected provider.
Filtering keeps the selected application if it remains visible. Otherwise the first result is
selected. With no matches, the details and package actions clear. To install an application,
use the catalog or Favorites; Installed and Updates are for managing detected applications.

`Ctrl+K` opens floating search across the catalog, respecting **Hide unsupported applications**
and **Favorites first** in Settings. The counter shows the selected result's
position. Up and Down move one row, `PgUp` and `PgDn` move one visible page, Enter reveals the app,
and Escape or clicking outside cancels. Accepting resets workspace filters to reveal the result.
`Ctrl+F` focuses workspace search, or the floating search while it is open, without changing either
query. `Ctrl+K` also closes floating search and restores the previous focus.
`Ctrl+L` focuses the list, `Ctrl+I` toggles details.
With the list focused, `F5` refreshes provider inventory, `Ctrl+D` toggles the selected
favorite and `Ctrl+Shift+C` copies its provider ID when available. Double-click a row to
show Details. The context menu can open the official website in your browser.

## Remembered Settings

In **Settings → General**, choose **All**, **Favorites**, **Installed** or **Updates** as the
startup page. Installed and Updates use the regular startup inventory check for the saved
provider. Turn off **Focus search on startup** to start in the application list, or turn off
**Show details on startup** to start with more room for the catalog. These choices take effect
on the next launch after a normal close. Navigating or pressing `Ctrl+I` during a session
leaves your startup choices unchanged.

With **All**, you can opt in to remembering the last category and search independently.
The search is stored in plain text. Turn the option off and close normally to remove it.
You can skip the initial provider scan for All and Favorites. Installed and Updates still
request inventory. Sidebar counts cover matching catalog rows before search filters;
the provider totals also include software outside the catalog. `*` marks previous results,
`!` a failed scan without results, `–` an unchecked provider and `n/a` unavailable updates.
Hover over a count for the age or error.

Kapsel saves your provider, theme, color mode and Activity word wrap on normal close.
With **Remember window position** enabled, Kapsel also saves the window size, position and
maximized state. It restores safe bounds on a connected display; minimize does not replace the restore
position. Favorite edits are also saved on normal close; the status bar marks pending changes.
Forced termination or **Close without saving** discards pending changes. Unknown favorite keys are
preserved even when they do not appear in this catalog.

If preferences cannot be read safely, the app shows a warning and does not overwrite the file.
If saving fails, retry or choose **Close without saving**. A change made by another instance/editor
is not silently replaced when detected. See [Configuration](CONFIGURATION.md) for storage and limits.

## Install, Update or Uninstall

### Installed Applications and Available Updates

By default, Kapsel checks the remembered provider in the background when the window opens, so installed
applications are detected without pressing **Check for updates**. Switching to an unchecked provider
or opening a library view with missing, failed or expired results starts a read-only
refresh. Fresh results are reused rather than queried again on every click.
The **Check for updates** refresh icon beside the provider forces a refresh of installed packages and available updates.
**Installed** and **Updates** in the sidebar filter the
catalog using that provider's verified identifiers; search, category and FOSS filters still apply.
The counts in the check summary refer to provider rows, not all software installed in Windows.
Queries can access configured provider sources but never install, update or uninstall software.

Rows/details show installed and available versions. The summary shows provider, UTC check time,
age, query errors and omitted output. **No update reported** is not a guarantee of being current;
**Not detected** is not proof that software is absent. Unsupported or failed queries remain unknown.
Old results are retained after a failed refresh but cannot enable an update or uninstall.
If the provider previously detected an installation, that record continues to block Install
until a successful refresh clears it. **Installation unclear** means the provider returned
duplicate installed or update IDs, or an update without a matching installed record. Check the package
in the provider and refresh before trying again. Other packages remain available.

Results expire five minutes after a check starts. Update requires a fresh matching installed version
and a verified unpinned target. The confirmation names both versions and pins the command to that
target; Kapsel checks validity again when you confirm. It never requests all upgrades, ignores pins
or enables unknown-version upgrades. After any package operation, results are invalidated and the
selected provider is checked again. Provider applicability/policy checks still apply at execution.

**Cancel check** stops only the read-only query. Query processes have a 90-second limit per command
and bounded output; installers are never subject to this cancellation/timeout. Close, install/update/uninstall,
provider switching and log cleanup are blocked during a check.

Current limits: winget's default `winget` source only, English/Spanish table headers, and no use of
later pinned/secondary output tables. Truncated/ambiguous identifiers cannot enable updates.
Chocolatey 2+ is required and uses configured feeds; pinned rows are shown but cannot update.
Unsupported formats/encodings fail explicitly. Package versions with unsupported target syntax
remain review-only. Kapsel does not accept source agreements during discovery; complete required
source setup separately in the provider.

Select an application and choose a provider below search. Choose Install, Update or Uninstall
in its action card, or right-click an application and choose the corresponding action. Unavailable IDs and busy actions
are disabled. The menu acts on the clicked app, not a previously inspected row.
Provider selection and Check for updates sit below search. The selected application's actions
appear alongside its name and detected status. When **Update** is available, use **…** for
**Uninstall**. Install is hidden for a fresh installed match with the chosen provider.
Open **Activity** from the bottom status bar.

WinGet Install uses `--source winget --no-upgrade` so that an existing installation
cannot silently turn an Install request into an upgrade. Refresh the inventory and choose Update
to review a newer version. If WinGet reports a hash mismatch, leave verification enabled.

**Provider differences:** the Chocolatey `microsoft-teams` package describes Teams Classic.
For current Teams, select WinGet. Chocolatey may only offer prerelease versions of `zen-browser`;
Kapsel does not enable prereleases. If UniGetUI was installed under the old Chocolatey ID
`wingetui`, verify your installation before using the new `unigetui` entry. Kapsel does not
migrate installed packages.

Review the confirmation, including exact command, agreement flags and elevation implications.
Cancel with Escape, or deliberately confirm. The provider downloads files and manages its installer.
Kapsel does not elevate itself, bypass enterprise controls or automatically retry.

### Batch operations

1. Choose a provider and wait for a fresh inventory. Check individual rows or use the header
   checkbox to select all visible apps. Clicking a row still opens its details. Changing filters
   removes hidden selections; changing providers clears the selection.
   With the list focused (`Ctrl+L`), use `Space` to toggle the current row, `Ctrl+A` to
   select all visible rows and `Ctrl+Shift+A` to clear the checkboxes.
2. Choose **Install** or **Update**. Each count includes only eligible, distinct provider IDs.
   Install is available in the catalog and Favorites. Updates require a verified, unpinned
   version. Uninstall remains a single-app action.
3. Review the exact package list and commands. **Start queue** or **Ctrl+Enter** confirms
   the displayed list; **Esc** cancels the review. Unlisted selections do not run.
4. **Queue** expands the per-app results. The bar counts resolved items, including skipped
   and cancelled ones. The running app shows elapsed time. Open **Activity** for its output.
   Kapsel refreshes inventory between apps. Keep the targets visible: hidden, changed or
   unverified targets are skipped.
5. **Cancel pending** leaves the active installer running. A required restart or worker error
   cancels remaining items. A provider failure with an exit code allows the queue to continue.
6. Clear any new selection and choose **Retry failed** to review eligible failures again.
   Restore the original provider, filters and fresh inventory if needed. A new queue replaces
   the previous summary. Queues are session-only and never resume automatically.

### Uninstall

After automatic detection (or **Check for updates**), select a detected application and choose
**Uninstall** in its action card or its right-click menu. A fresh, exact installed match from the chosen provider is required.
Update-source failures and update pins do not prevent removal if installed inventory is still valid.
Review the app, observed version, provider and exact command, then explicitly confirm or cancel.
Expired, invalidated or changed observations require another check and confirmation.

WinGet removals use `--interactive`. Watch for a separate uninstaller window and a Windows
administrator prompt. Review any restart options before continuing. Kapsel itself stays unelevated
when launched normally.

Uninstall removes the selected catalog application, not Kapsel itself. It uses `winget uninstall`
or `choco uninstall`; Kapsel does not request dependency/all-package removal, kill the uninstaller
or restart Windows. The provider/uninstaller may remove the application's settings or data;
Kapsel cannot undo that. Your Kapsel favorites and preferences are not deleted.
Closing and overlapping operations stay blocked until the provider finishes. Activity records
its result/logs and inventory refreshes afterward; success means provider-reported success,
not an independent verification that all application files were removed.

## Settings and Kapsel Updates

Open the main menu at the top left or press `Ctrl+,` for **Settings**. Use Up/Down to change
pages and Escape to close. **General** shares the catalog provider, lets you turn window
restoration on or off and opens Favorites. **Activity** controls word wrap and opens log review.
Search Settings by name to jump to a matching page. **Keyboard shortcuts** lists commands.
**About Kapsel** shows the version, license, website, release history, storage usage and
portable status. Open the data or executable location, copy the version or review the local
system summary before copying it. It includes Kapsel, Windows build, architecture and
available provider versions queried with `--version`. Kapsel never uploads this summary.

**Settings → Catalog** saves changes on normal close:

- **Row density** changes the main list spacing: Compact, Default or Comfortable.
- **Show application icons** controls logos in the list, Details and quick search.
- **Favorites first** groups favorites above other results, keeping both groups alphabetical.
  This changes display order only. Review the execution order in the batch confirmation.
- **Hide unsupported applications** limits the catalog, quick search and sidebar counts to apps
  with an ID for the selected provider. It does not verify availability from the provider.
  Hidden apps are unchecked but stay in your favorites. Reset filters keeps this preference.
- **Installed indicators** is on by default. Rows show **Installed** or **Update** when
  the selected provider has fresh inventory. Turn this option off to hide the labels.
- Pick A–Z or Z–A within groups. Optionally show provider IDs.
  Turn off description matching to search names, keys, categories and both IDs.
- The FOSS-only startup filter applies next launch. Other catalog settings apply immediately.

**Settings → Appearance** lets you choose Kapsel, Cobalt, OLED, Gruvbox, Linear, Absolutely,
GitHub, Evernight, Everforest, Catppuccin, Hub, Lagoon, Orchid, Nord or Solarized.
Select **Light** or **Dark** to preview
the corresponding palettes, or **System** to follow Windows app colors. The mode label
shows the current Windows setting. Select a card or use Left/Right in Appearance to
apply a theme immediately. **Restore default** returns to Kapsel in Dark mode. Changes are
saved on normal close when preferences are available.
You can also adjust sidebar width, hide category counts or the FOSS label and reduce motion.

**Settings → Updates** checks Kapsel's own releases,
separately from the catalog's **Check for updates** (which queries winget/Chocolatey packages).
Checks run in the background against the official GitHub repository's latest stable release.
Unpublished releases, offline/rate-limit errors and missing/unsupported assets do not mean “up to date.”
If a newer release is found, an arrow appears in the title bar. Select it to see release notes
as plain text. Expand **Technical details** to inspect the SHA-256 digest.

Startup checking is **on by default**. Choose every launch, daily, weekly or manual.
Daily and weekly checks run on the first launch at least 24 or 168 hours after the last
completed attempt, including failed or manual checks. **Last check** shows UTC. Choose
Manual or disable automatic checks to skip startup requests. An available update also
appears in the main menu and Settings sidebar. **Official release notes** opens GitHub.
Downloads and installation require confirmation. GitHub receives the ordinary HTTPS request,
including IP address and a versioned Kapsel User-Agent; no favorites, logs, credentials or telemetry
payload are sent. Manual checks remain available.

Open the bundled `THIRD-PARTY-NOTICES.txt` beside `kapsel.exe` with a text viewer.
The package contains one plain notice document, not an extracted `licenses/` tree.
Opening Kapsel does not generate notice files/directories; development builds
may not include the bundled document. Kapsel's own `LICENSE.txt` remains separate.

For an ordinary-user, writable **portable** installation named `kapsel.exe`:

1. Choose **Download update**. Kapsel verifies the complete MSVC ZIP against the size/SHA-256
   digest provided by GitHub's HTTPS API, and validates package paths, audit metadata and executable.
2. Choose **Apply and restart**, then confirm **Save, apply and restart**.
3. Kapsel saves preferences and closes normally. An ordinary-user copy of the existing executable
   waits for that process to exit, replaces only managed application files, and starts the new build.

Application `Data`, the existing portable marker and unrelated top-level files are not replaced.
Applying is blocked while provider, inventory, log-maintenance or preference-save work is active.
Failed preference saves authorize no replacement. Locked files are never forced; no installer or
other Kapsel instance is killed and no automatic elevation is attempted.
If replacement fails, changed managed files are rolled back. If the new process exits before
acknowledging GUI startup, the old managed files are restored and the old application is restarted.
A new process that remains running without acknowledgement is **not** forcibly terminated or
overwritten: inspect its helper log and backup manually.

Applying an update temporarily creates `.kapsel-update-<id>` beside Kapsel. After a confirmed
restart, Kapsel removes the temporary files and rollback copy. Failed or interrupted updates
and locked files can leave recovery folders. Inspect these before removing anything.
Older update folders are left alone. Legacy `licenses/` directories are left
untouched, including any user-created files inside them; they are never silently deleted.
This is not crash/power-loss recovery or a guarantee that a later application failure will roll back.
If a recovery file itself is locked, rollback continues for other managed files (the executable first);
the helper reports incomplete recovery and keeps the remaining backup for manual restoration.
Nonportable, elevated, development and simulator installations cannot apply updates in place;
use **GitHub Releases** to obtain the complete ZIP instead.

HTTPS authenticates the GitHub origin and the API digest detects changed bytes; it is **not an
independent publisher signature** and does not protect against compromise of the repository/account.
Unsigned-build/SmartScreen limitations still apply. A first manual replacement is required for
older Kapsel builds that do not contain this updater. Only published stable releases are discoverable;
source branches, tags still building and unpublished drafts are not downloadable updates.

## Activity

Activity is available from the bottom status bar or context menu. It opens automatically when an individual operation
starts and shows the **latest operation in this session**, not a persistent history. Its header keeps
the original application/action/provider and elapsed time even if catalog selection changes.
Labeled color states distinguish running (blue), completed (green), restart required (amber), failures
(red) and no changes (neutral); an already-installed result is informational, not an error.
**Expand** / **Compact** adjusts the panel while leaving the catalog toolbar accessible; **Hide**
does not cancel the provider. In **Overview**, expand **Technical details** for the exit code,
command and log paths. In the **…** menu, **Copy command** copies text only and never executes it.
Enable **Reopen Activity on failure** in Settings to show the panel after failures or restart
requests, including in queues, without moving keyboard focus.

Select **Output** (stdout) or **Diagnostics** (stderr)
as soon as the operation's log files have been created, including while the provider runs.
**Overview** returns to the operation metadata. The visible stream refreshes every 500 ms while running,
with at most one disk read in progress. **Pause** / **Resume** controls preview refresh only, never the provider.
An already-started read may finish after Pause or Hide.
Switching tabs or **Reload** still reads a snapshot while paused. Hiding Activity or selecting Overview
stops periodic reads; completion requests one final snapshot even if paused or hidden.

Preview reads the **latest 64 KiB** of source bytes, never edits the log, and reports empty, missing or
unreadable files. Earlier output remains in the full local log. UTF-8 and BOM-marked UTF-16 are supported;
partial characters at the tail's left edge are skipped. Invalid/other encodings or an incomplete character
still being written can temporarily appear as replacement characters. Logs may contain private information;
nothing is uploaded. Providers may buffer output or show an external prompt, so an empty/unchanged preview
is not proof that an operation is stalled.

The log viewport uses monospace text with scrolling. New output follows the bottom only if you were
already there; scroll upward to inspect text without being pulled back, or Pause to freeze a snapshot.
Use the down arrow to jump to the latest output. The **…** menu offers **Word wrap** and,
while paused or after completion, **Reload** to reread the selected log.
Turn off **Auto-scroll output** to keep your position. **Observed timestamps** shows when
Kapsel saw live lines in UTC. Times may reset when the preview rolls over; `[earlier]` marks
lines without a live observation. Raw logs and **Copy preview** omit these prefixes. A truncated
preview is clearly marked, and copying it does not copy the rest of the file. **Copy log path**
copies the selected stream's path. stderr can contain informational diagnostics: its presence alone
does not determine failure. The provider's numeric result classification remains authoritative.
This is a bounded live file preview, not an interactive terminal or a download-percentage estimate.
Do not close Kapsel during an operation; closing is blocked until the provider exits.
Check hidden installer/UAC windows if an operation takes a long time. The app never kills installers.

### Review Old Logs

In **Settings → Activity**, **Search cache** shows the memory allocated for the search index.
**Clear cache** releases it immediately. The next search rebuilds it. Your filters, favorites,
preferences and downloaded updates are unaffected.

Under **Log cleanup**, choose **Review all…** to include recent logs, even those of the latest
operation. Choose **Review old logs…** here or in the Activity menu to inspect only logs older than
the selected threshold (7, 14, 30, 60 or 90 days; default 30). The log summary shows file
count and size and provides a folder shortcut. Nothing is deleted during inspection.
Confirm the displayed file count, size and directory
with **Delete reviewed logs** (Ctrl+Enter), or cancel with Escape.

New logs use `kapsel-<timestamp>-<pid>-<provider>-<action>-<package>.stdout.log` and
`.stderr.log`. The timestamp is Unix time in nanoseconds. The package ID is limited to
64 characters in filenames. Cleanup also recognizes legacy `rust-<pid>-<timestamp>` logs.
Only native logs whose timestamp and last
modification are both older than the chosen cutoff qualify. No subdirectories are traversed.
changed, linked and unrelated files are excluded; files open for writing cannot be deleted.
Results report deleted, skipped and failed counts. Cleanup is unavailable during package execution,
and package operations are blocked while cleanup is being reviewed or running.
Colored maintenance notices distinguish active work, warnings and failures; **Dismiss** only hides
an inactive notice. It never deletes files or clears a running task.
No automatic cleanup runs at startup or on a schedule. Deleted logs cannot be restored by Kapsel.

Standalone installer downloads are unavailable.
See [Configuration](CONFIGURATION.md) and [Troubleshooting](TROUBLESHOOTING.md).
