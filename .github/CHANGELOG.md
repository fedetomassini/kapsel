# Kapsel Changelog

Changes are grouped by product version, not by implementation task or pull request.
Dates identify source milestones in UTC; they do not announce a downloadable binary release.

## 1.7.1 - 2026-12-30

Kapsel 1.7.1 brings the catalog down to 247 distinct applications, keeps existing
favorites and makes installed status visible by default. You can now choose where
Kapsel opens, customize the catalog and control how often it checks for new releases.

### Catalog cleanup

- Merged eight duplicate listings across nine categories: Element, Go, GOG Galaxy,
  Heroic Games Launcher, JetBrains Toolbox, Notepad++, Process Explorer and VirtualBox.
  All 242 WinGet IDs, 233 Chocolatey IDs and 164 SVG files remain available.
- Favorites saved under either key resolve to one application. Find Notepad++ in Utilities
  and VirtualBox in Pro Tools.

### Installation safeguards

- Install stays unavailable when the provider lists the same package ID more than
  once or reports an update without a matching installed record. The catalog now
  flags these cases for review instead of showing “Not detected”.
- Previously detected packages stay blocked from installation when inventory
  expires or a refresh fails. Refresh after removing software outside Kapsel.
  The same checks apply to individual actions, batch selection and retries.

### Startup preferences

- Choose All, Favorites, Installed or Updates as the opening page in Settings → General.
  Installed and Updates always check the saved provider. All and Favorites let you
  skip the startup scan independently of Kapsel release checks.
- Optionally restore the last category and search when opening All. Remembered
  searches are stored locally in plain text.
- Start with keyboard focus in search or the application list and choose whether to show
  Details. Existing configurations keep the full catalog, search focus and visible details.
  These preferences are saved on normal close and apply on the next launch.

### Catalog preferences

- Choose Compact, Default or Comfortable row spacing in Settings → Catalog.
  Hide application icons in the list, Details and quick search with one switch.
- Optionally group favorites first without changing the reviewed execution order.
  Selection and quick search follow the application through changes in display order.
- Limit the catalog, quick search and category counts to applications with an ID for
  the selected provider. Hidden rows leave the checked selection; favorites are retained.
- Installed and Update labels appear by default when provider inventory is fresh.
  Settings → Catalog respects an existing choice to hide them.
- Sort each group A–Z or Z–A, show package IDs, narrow searches by
  excluding descriptions and optionally start with the FOSS filter enabled.

### Catalog shortcuts

- Clear the main or floating search with one click while keeping other filters intact.
- Use Page Up and Page Down in quick search (`Ctrl+K`) to move by the number of
  rows that fit in the window. The counter tracks the selected result.
- Copy the selected provider's package ID from the application's context menu.
  Copy buttons in Details now identify their field in tooltips and accessible labels.
- With the list focused, refresh inventory with `F5`, toggle a favorite with `Ctrl+D`
  and copy a provider ID with `Ctrl+Shift+C`. Double-click a row to show Details.
  The context menu also offers a shortcut to the official website.
- See inventory age, catalog counts and stale or unavailable results in the sidebar.

### Settings and local data

- Search Settings by name to jump directly to the matching page.
- Adjust sidebar width, category counts, the FOSS label and reduced motion.
- About now shows storage usage, portable status, folder shortcuts and project links.
  Copy the version or preview and copy local system information.
- Check for Kapsel releases at every launch, daily, weekly or manually. See the last
  attempt in UTC and open official release notes. Existing startup preferences carry
  over. Downloads and restarts still require confirmation.

### Activity and maintenance

- Optionally reopen Activity on failures and restart requests, control auto-scroll and
  display UTC observation times without modifying logs or copied output.
- Inspect log count and size, open the logs folder and review logs older than 7, 14,
  30, 60 or 90 days. The default remains 30 days. Deletion always requires confirmation.
- Fixed duplicate desktop manifests in x64 MinGW builds and updated `zbus` to 6.10.0
  for non-Windows targets. The website now opens the latest published changelog entry.

## 1.7.0 - 2026-12-27

Kapsel 1.7.0 brings sequential installs and updates to the portable Windows app.
The catalog keeps all 255 applications and their existing keys. Your favorites,
provider choice and saved appearance carry over without a migration step.

### Install and update several applications

- Check individual rows or use the header checkbox to select all visible applications.
  Filtering removes hidden selections. Switching between WinGet and Chocolatey clears the selection.
- Choose Install or Update to see the provider, package names, exact commands and update
  versions before confirming. The review reports how many selections were excluded.
  Applications sharing a provider ID run once. Uninstall remains a single-app action.
- Install from the catalog or Favorites. Installed and Updates only offer verified updates
  for batch processing. Kapsel checks the inventory between packages and skips hidden
  applications, changed versions and targets it can no longer verify.
- Refresh inventory before starting a batch. Single installs remain available without
  a scan. Switching filters never adds a hidden application back to your selection.

### Follow the queue and recover from failures

- Run one package at a time. The progress bar counts resolved items, including skipped
  and cancelled packages. Expand Queue for individual results and provider exit codes.
  The active package shows elapsed time; Activity shows its output.
- Cancel pending items without interrupting the active installer. A required restart or
  a worker error cancels the remaining queue. Kapsel never restarts Windows automatically.
- After a provider failure with an exit code, Kapsel checks the inventory before continuing.
  Retry failed opens a new review for eligible, visible failures on the original provider.
  Starting another queue replaces the summary. Queues do not resume after closing Kapsel.

### Desktop, keyboard and appearance

- Use bundled Inter for interface text across all themes. Keep the existing text sizes
  and monospace fonts for technical output.
- Soften inactive labels and use semibold text for selected rows, active navigation,
  settings headings and package confirmation titles.
- Add Lagoon, Orchid, Nord and Solarized to Settings → Appearance. All 15 themes
  support Light, Dark and System modes, with five rows of three equally sized previews.
- Use Kapsel as the Windows process description, product name and internal name.
  Keep the longer description, license and repository URL in the executable's Comments field.
- Focus the catalog with Ctrl+L. Press Space to toggle the current row, Ctrl+A to select
  visible rows or Ctrl+Shift+A to clear the selection. Esc dismisses the review and
  Ctrl+Enter confirms it.
- Add accessible names to checkboxes, icon buttons, navigation, theme choices and the main
  menu. Keep compact, left-aligned navigation and the existing light and dark palettes.

### Application logos

- Add 93 embedded SVGs for 100 more catalog entries. Kapsel now displays artwork for
  180 of 255 applications using 164 distinct files. All browsers and self-hosted tools
  have artwork. Entries without verified artwork keep their initials.
- New utility and development logos include 7-Zip, KeePassXC, ShareX, Notepad++,
  Windows Terminal, Docker Desktop, CMake, DBeaver, GoLand, RustRover and WezTerm.
- Other additions include Audacity, VLC, Inkscape, Krita, Kdenlive, Plex, Jellyfin,
  Signal, Thunderbird, Discord Canary, Playnite, Heroic Games Launcher and Prism Launcher.
- Load logos locally. Verify the original and bundled SHA-256 hashes, include source
  credits in portable notices and use light backgrounds behind low-contrast dark symbols.

### Portable updater and resource use

- Limit the download to the size reported for the release. Check the six expected ZIP
  entries and reject oversized audit metadata or a nonempty portable marker before
  decompressing those entries.
- Hash the installed executable and update helper in chunks instead of reading each
  entire file into memory for verification. Keep SHA-256 checks, explicit restart
  authorization, backup and rollback.
- Calculate selection counts without building command arguments for each redraw.
  Retry checks use the failed jobs and look up their visibility in the sorted catalog.
- Share package validation between single actions and queues. Check both installed and
  available versions again before an update starts. Refresh and review again if either
  version changed while the confirmation was open.

### Dependencies and repository

- Move to GPUI and GPUI Platform 0.3.0, GPUI Component 1.1.0 and Rust 1.101.0.
  Use upstream Taffy 0.16.1, remove the local patch and refresh dependency notices.
- Recognize Windows COM, GDI+ and UI Automation runtime imports during portable
  packaging. Windows supplies these libraries; the ZIP still contains six files.
- Update serde_json to 1.0.157 to address RUSTSEC-2026-0649, RUSTSEC-2026-0650 and
  RUSTSEC-2026-0659. Reject Chocolatey's reserved `all` target for every package action.
- Align the Windows build workflows with the pinned toolchain and route new public
  issue forms to triage. Keep vulnerability reports private.
- Refresh the README screenshot and the guides for multi-selection, queue recovery
  and appearance settings.

### Download verification

- Compare the portable ZIP with the published `.sha256` file. After extraction,
  compare `kapsel.exe` with `executable_sha256` in `PACKAGE-AUDIT.json`.
  The release workflow prints the executable digest and a VirusTotal lookup link.
  The link alone does not indicate that a scan has run.
- The portable build remains unsigned. Windows SmartScreen or enterprise policy may
  display a warning or block execution.

## 1.6.12 - 2026-12-26

### Activity

- Review all Kapsel logs for deletion in Settings → Activity, or keep the 30-day filter.
  View the search cache size and clear it without changing the current search.
- Name new logs with the `kapsel-` prefix, timestamp, process ID, provider, operation
  and package ID. Keep older `rust-` logs eligible for reviewed cleanup.

### Portable updates

- Stage downloads only when applying an update. Remove temporary files and the previous
  managed files after a confirmed successful restart. Keep recovery files on failure.

## 1.6.11 - 2026-12-25

### Interface and catalog

- Switch themes with Left/Right in Appearance and see which mode Windows is using in System mode.
- Keep the last update result visible when changing the startup check preference.
- Add offline logos for OneDrive, Teams, Node.js LTS and three Python entries.
- Reuse normalized search fields in catalog and quick search after the first query.

### Maintenance

- Reject duplicate JSON properties before catalog entries or package IDs can be overwritten.
- Run automated Windows desktop checks in a hidden window and request native redraws.
  Report the scenario, frame number and window state on timeout.

## 1.6.10 - 2026-12-25

### Interface

- Add logos for Floorp, Helium, LibreWolf, Mullvad Browser, Opera GX, Ungoogled Chromium
  and Waterfox. All 19 browsers now have offline logos.
- Preserve internal SVG shapes when scaling logos and improve logo contrast on light backgrounds.
- Simplify the main menu with text-only entries, retaining shortcuts and the version number.
- Choose from 11 themes in Settings → Appearance. Preview light and dark palettes,
  follow Windows with System mode or restore the original Kapsel Dark appearance.

### Release tooling

- Read GitHub CLI output as UTF-8 so Windows can verify release notes and announcements
  containing accents and symbols such as `×` against the tagged changelog.

## 1.6.9 - 2026-12-24

### Package targeting and diagnostics

- Correct the Chocolatey target for SysInternals Process Monitor to `procmon`. Earlier versions
  could install, update or remove Process Explorer (`procexp`) instead. Check installed applications
  if you previously used Chocolatey for Process Monitor.
- Use the published WinGet IDs for Mumble Client and Sysinternals Suite. Switch UniGetUI
  from the deprecated Chocolatey package `wingetui` to `unigetui`. Existing installations
  recorded only under the old ID may no longer appear in Chocolatey's installed view.
- Check for new duplicate provider IDs and entries without a package during catalog linting.
- Limit WinGet installs to the `winget` source and prevent implicit upgrades when a package
  is already installed. Use Update to review and confirm a specific version.
- Explain known provider errors in Activity, including download failures, hash mismatches,
  insufficient permissions and policy blocks. Recognize WinGet installer restart codes.

### Interface

- Open Settings with `Ctrl+,` or the main menu. Choose a provider, manage window restoration
  and word wrap, review old logs and find keyboard shortcuts. About and Kapsel updates now
  have separate pages. A title-bar indicator appears when a newer release is available.
- Keep package actions and details on a visible application after filtering. Clear the selection
  when no results remain and distinguish failed provider checks from empty results.
- Fit smaller workspaces down to 940 × 480 logical pixels, adapt quick search and Activity to
  the window height, and simplify provider labels and update controls.

### Performance

- Avoid redundant Activity redraws and repeated copies of the log preview while preserving
  live refresh, pause and the final snapshot.
- Skip inventory lookups when filtering the full catalog and reuse the filtered list.

### Maintenance

- Replace five withdrawn Cargo versions with `serde`, `serde_core` and `serde_derive` 1.0.230,
  `pin-project-lite` 0.2.19 and transitive `sha2` 0.11.3.

## 1.6.8 - 2026-12-18

### Activity and interface

- Open Activity from the status bar. Overview shows the package, timing and operation status,
  with expandable technical details for the command, exit code and log paths.
- Give live output more room with compact controls, word wrap and a jump to the latest output.
  The options menu groups copying, reloading and reviewing old logs.
- Show package actions based on installed and update status. When Update is available,
  Uninstall is in the adjacent menu. Use the star in Details to manage favorites.
- Show Federico Tomassini's copyright in About / Updates.

### Uninstall

- Request interactive WinGet removal so supported uninstallers can display confirmation
  and Windows permission prompts. Kapsel still requires confirmation and does not elevate itself.

## 1.6.7 - 2026-12-11

### Security

- Resolve CVE-2026-42199 / GHSA-38c5-483c-4qqp by replacing transitive `grid 0.18.0` with
  `grid 1.0.1`. Keep GPUI's exact Taffy requirement through a documented local manifest-only
  compatibility patch; preserve upstream source and attribution.

### Live Activity Output

- Make stdout/stderr available while a confirmed provider operation runs. Refresh only the visible
  stream every 500 ms, with one background read at a time and no installer interruption.
- Show the latest 64 KiB instead of the beginning of a long log, with an explicit truncation notice.
  Preserve UTF-8/UTF-16 boundaries and keep the full log unchanged.
- Add Pause/Resume for preview refresh, follow new output only while scrolled to the bottom,
  stop periodic reads when hidden, and refresh the final snapshot even when paused.
- Preserve original operation metadata, numeric outcomes, stale-read guards and readable created
  logs after launch failure. Live text is not a download-progress estimate.

### Maintenance and Documentation

- Align startup, installed-app discovery, uninstall, portable download/update and support guidance
  with the shipped native application. Distinguish published releases from source preparation.
- Refresh catalog maintenance and contribution guidance.
- Organize community proposals in Discussions and retain issues for actionable reports.
  Add a manually triggered, read-only provider-metadata evidence workflow for selected candidates;
  no installer execution or automatic catalog changes.
- Link each verified release to an Announcements discussion with the same changelog.
  Verify the discussion URL, category and notes after publication; report partial publication
  instead of silently succeeding or overwriting an existing release.

Source preparation only; no 1.6.7 binary has been published.

## 1.6.6 - 2026-12-06

### Uninstall Applications

- Add Uninstall to the selected application's toolbar and context menu for winget and Chocolatey.
- Require a fresh, exact installed-provider match and a separate destructive confirmation showing
  application, observed version, provider and command. Recheck the observation before execution.
- Run the provider's uninstaller without a shell, forced termination, automatic retries or dependency
  removal flags. Preserve Kapsel favorites/settings; the provider may remove the target app's data.
- Reuse Activity output/exit-code reporting and refresh inventory after completion.

### Installed Application Detection

- Detect installed applications in the background when Kapsel opens, without requiring a manual
  Check for updates click. Use the remembered provider; scan an unchecked provider when selected.
- Refresh missing, failed or expired results on provider/tab changes and reuse fresh cached
  snapshots. Keep Check for updates as an explicit refresh. Discovery never installs or removes software.
- Add Installed and Updates to the sidebar. All applications returns to the catalog
  and Favorites opens catalog favorites instead of accidentally retaining the installed-only view.

### Navigation and Actions

- Add embedded Lucide SVG icons to library navigation, package actions, refresh/search, Activity
  and title-bar controls. Keep text labels, inherited state colors and existing application logos;
  no icon font, runtime download or new dependency.
- Remove the duplicate Catalog / Installed / Updates toolbar controls. Separate provider selection
  and update checking from the selected application's action card.
- Show the application name and detected status above Install / Update / Uninstall.
  Keep Uninstall visually subdued until destructive confirmation; disable Install for freshly
  detected installed packages in both the card and context menu.
- Move Activity beside the view heading and retain spacing between the sidebar library entries.

### Catalog

- Add Klakk under Utilities with WinGet ID `Klakk.Klakk` and Chocolatey ID `klakk`.
  Mark it as proprietary software with a 3-day trial and a paid license required for continued use.

Real-provider installation/removal and clean-Windows validation were not performed for this version.

## 1.6.5 - 2026-12-03

### Kapsel Updates

- Add **About / Updates** with current version, stable-release checking, plain-text changelog,
  an update-available indicator and startup checking (on by default, can be disabled), separate from provider package updates.
- Download only the official Windows x64 MSVC portable ZIP over validated GitHub HTTPS origins.
  Check the API-provided SHA-256/size, bounded archive contents, audit/executable identity and safe paths.
- Add confirmed ordinary-user portable apply/restart. Save preferences before issuing a helper permit;
  wait for the original process to exit, replace only managed files and retain a previous-version backup.
- Roll back partial replacements and early restart failures. Never replace `Data`, force locked files,
  kill a provider/other running app or elevate. Preserve normal legacy preferences and unknown data.
- Keep startup-check settings in a separate, bounded sidecar. Fail closed on unsupported/damaged settings,
  missing public releases/digests, unsupported installations and active-operation/save guards.
- Add archive/settings/rollback regressions and injected newer/current/offline About scenarios.
  Use patched ZIP decoding with Rust 1.89+; Windows HTTPS uses WinHTTP's certificate validation.

### Activity

- Redesign the Activity panel with labeled semantic colors for running, completed, no changes,
  already installed, restart required and failed outcomes. stderr contents alone never determine failure.
- Retain the original application, action, provider and command independently of catalog selection;
  show elapsed time and the numeric exit code separately from the result explanation.
- Add expandable/compact layouts that keep the catalog toolbar accessible, including at minimum size.
- Separate Summary, Output (stdout) and Diagnostics (stderr), with monospace text and scrolling
  on both axes. Explicitly distinguish loading, empty output, unreadable logs and truncated previews.
- Add Reload, Copy command, Copy preview and Copy log path actions. Copy only loaded log text,
  never empty/error/truncation messages; preserve the read-only 64 KiB limit and stale-read protection.
- Color log-cleanup notices and destructive confirmation, and allow dismissing inactive notices
  without deleting files or changing the package operation result.
- Extend injected-provider regression checks for original-provider metadata, obsolete reads,
  long/missing output and runner failures. Real providers are not invoked during these checks.

### Release Automation and Tooling

- Consolidate third-party texts, attribution and provenance into one `THIRD-PARTY-NOTICES.txt`,
  included beside the executable. Join the collected texts under source labels; no notice
  directory is generated at startup and legacy notice directories are never silently removed.
- Remove manual license approvals and custom notice inventories, section hashes, reversible
  encodings and license-expression policy gates. Retain attribution texts and source supplements;
  known missing upstream notices remain documented, not fictitiously resolved.
- Publish from a version tag in one workflow: build the MSVC/static-CRT ZIP, verify it, upload the
  ZIP/checksum and publish with versioned changelog. No candidate-run IDs or approval forms.
- Remove the separate candidate workflow and packaging mode; local and CI builds use the same
  portable package layout and filename.
- Verify uploaded bytes before publication; never overwrite existing releases/assets. An internal
  draft is only automatic staging within the same run, not a manual approval step.
- Retain regressions for changed remote bytes, incomplete uploads/downloads and mismatched tags/source.
- Generate GitHub Release notes from the exact tagged source's versioned changelog entry,
  followed by portable-use instructions; reject missing or ambiguous version entries.
- Add `npm run clean:dist` to remove generated distribution files without an extra dependency.

Versions in Cargo/npm are synchronized at **1.6.5**; the Windows numeric file version is **1.6.5.0**.
No preference schema, catalog key or provider execution policy changes. Activity still shows the latest
operation in the current session, not persistent history or live output. Signing remains optional.
Unperformed clean-Windows/native-runtime tests remain documented limitations, not manual publication
gates. This entry does not announce a published binary.

## 1.6.1 - 2026-12-02

### Portable Candidate Packaging

- Add an explicit portable mode using an empty `kapsel.portable` marker beside the executable.
  Preferences and logs stay in executable-relative `Data`, without migrating existing user data
  or silently falling back to per-user storage. Normal execution retains its existing paths.
- Add local Windows x64 candidate ZIP creation from a locked optimized build, executable-version
  and direct DLL-import checks, an explicit file allowlist, archive verification and SHA-256 output.
- Include portable instructions, collected third-party notices, dependency provenance and an audit
  report recording unresolved licensing, native runtime and clean-machine verification.
- Add Rust path-isolation and Python packaging regressions, and document local candidate testing.
- Normalize the packaged unsigned executable to one application manifest while preserving icon and
  version resources, normal-user execution, DPI awareness, Common Controls and long-path support.
- Include hash-pinned supplementary license evidence and the actual Rust toolchain notices, with
  exceptional declarations and unknown license expressions kept behind explicit review gates.
- Prepare manual MSVC/static-CRT candidate and approval-gated draft-release workflows. Verify the
  exact ZIP/source hashes and clean-machine evidence; never publish or overwrite releases automatically.
- Add a standard-user Windows 11 x64 smoke-test script, short archive roots and additional packaging,
  manifest and release-approval regressions.

Candidates remain unsigned and are not approved for public redistribution. Exceptional license
notices, native/compiler/artwork review and clean Windows validation remain pending. The original GNU
linker warning is not suppressed; the packaged manifest is independently normalized and verified.
The MSVC candidate workflow subsequently ran successfully on GitHub; a negative draft-release test
correctly refused missing approval. Positive release publication remained untested and unapproved.
No installer, downloadable binary release or package publication is announced here.

## 1.6.0 - 2026-12-01

### Editable Favorites

- Add or remove favorites from application Details and row context menus, with immediate filtering
  and an indication of pending changes. Save edits with provider/window preferences on normal close.
- Preserve legacy favorites-only files, schemas 1/2, unknown favorite keys and unknown JSON fields.
  Change only matching array entries, retaining unrelated spelling, order and duplicates.
- Retain locking, external-change detection and atomic persistence, with retry or explicit unsaved
  exit on failure. Disable editing for unsafe preferences and while a save is in progress.
- Add isolated persistence and native UI regressions; validate without invoking real providers.
- Add an application screenshot to the README.

No preference schema or catalog key changes, binary release or portable package is announced here.
Existing real-provider, hardware/accessibility and unsigned-distribution limitations remain.

## 1.5.0 - 2026-12-01

### Installed Inventory and Available Updates

- Add Installed and Updates catalog views based on exact provider identifiers, combining existing
  search/category/FOSS/favorites filters without changing catalog keys or preference schemas.
- Add a prominent **Check for updates** button, including in empty Updates views. Queries check
  installed packages and available versions; selecting a tab alone does not access providers.
- Show installed → available versions, provider, UTC check time, age, errors and unverified output.
  Missing records never establish absence, and an empty update list never certifies every app current.
- Keep provider snapshots separate and memory-only. Results expire five minutes after a check starts;
  failed refreshes retain previous data for review without enabling updates.
- Require fresh, consistent, unpinned update evidence. Confirm an explicit target version and check
  validity again before execution; invalidate snapshots and recheck after package operations.
- Run discovery off the UI thread with cancellation, 90-second limits per query, bounded output and
  isolated temporary files. Only read-only query children may be terminated; installers are unchanged.
- Give shared action controls filled backgrounds with distinct selected/disabled states.

### Compatibility and Verification

- Use conservative English/Spanish winget table parsing scoped to the default winget source.
  Exclude truncated/duplicate identifiers, unsafe versions, source warnings and secondary/pinned
  tables from actionable results. Require Chocolatey 2+ and honor its delimited records/pin flags.
- Add deterministic parsing/process tests and injected native scenarios covering failed-refresh
  recovery, stale/pinned records, cancellation, provider isolation and invalidated confirmations.
- Validate the UI at minimum size using simulated fresh, offline, stale, pinned and update-source
  failure scenarios. Real winget/Chocolatey compatibility remains unverified: this version's
  interactive validation intentionally uses only the simulator.

No batch operations, automatic upgrades, new installer, portable package or binary release is
announced here. Existing signing/distribution and hardware/accessibility validation limits remain.

## 1.4.1 - 2026-11-30

### Branding and Rendering

- Embed 61 full-color SVG logos from SVGL for 67 catalog applications, displayed in catalog rows,
  application details and Ctrl+K search. Unmatched products use neutral initials.
- Rasterize application logos at their actual display size and current Windows DPI, with cached
  variants instead of downscaling a fixed large texture that can introduce jagged edges.
- Resize Kapsel's approved white mark for the title bar/sidebar using filtered alpha coverage,
  preserving the original design and avoiding dark fringes at transparent edges.
- Keep logo rendering offline, with explicit catalog-key mappings, pinned upstream revisions,
  checksums, license notices and source/brand-guideline references.

### Executable and Verification

- Embed Windows product/description/author/copyright metadata, product version **1.4.1** and numeric
  file version **1.4.1.0**. These fields do not sign the executable or establish a verified publisher.
- Add offline logo validation, explicit pinned re-fetching, desktop rendering regressions and CI
  checks for DPI-aware asset requests. Verify 1,295 native-loader size/scale cases, including cache
  reuse and white antialiased Kapsel edges.
- Remove unused provider-output fixtures; retain reproducible tests and the provider-free desktop
  simulator. Keep private QA scripts, captures and results excluded from Git and binary packages.

No catalog keys, provider identifiers, favorites or preference schemas change in this version.
Portable packaging and clean-machine validation remain pending; no binary release is announced here.

## 1.4.0 - 2026-11-30

**Native Rust + GPUI application.** Replaces the PowerShell/WinForms implementation.
The Rust port was integrated through [PR #5](https://github.com/fedetomassini/kapsel/pull/5).

### Desktop and Catalog

- One native application with virtualized catalog rows, dark styling, integrated window controls,
  category counts, visible focus, scrollbars and collapsible application details.
- Literal search over names, descriptions, stable keys and provider identifiers, combined with
  category, FOSS and existing-favorites filters.
- Whole-catalog floating search with Ctrl+K, arrow navigation, Enter selection and Escape dismissal.
  Ctrl+F focuses the active search surface without mixing workspace and floating queries.
- Persistent Install, Update and Activity controls, plus right-click actions targeting the clicked app.
- Approved geometric branding inside the app and a multiresolution Windows executable icon.
- Preserve the canonical catalog, its 254 stable application keys and existing provider IDs.

### Package Operations and Logs

- Explicitly confirmed single-application install/update through winget or Chocolatey.
- Direct executable invocation with validated identifiers and separate arguments, without a
  PowerShell backend, automatic elevation, forced installer termination or automatic retry.
- Background execution with elapsed time, numeric exit outcomes and separate stdout/stderr logs.
  Overlapping operations and closing during execution are blocked.
- On-demand, bounded stdout/stderr previews in Activity
  ([PR #7](https://github.com/fedetomassini/kapsel/pull/7)).
- Reviewed cleanup of native logs older than 30 days, requiring confirmation and preserving recent,
  changed, linked, unrelated or actively written files. No automatic cleanup
  ([PR #8](https://github.com/fedetomassini/kapsel/pull/8)).

### Preferences

- Read existing favorites-only files and schemas 1/2 without editing favorite keys.
- Remember provider choice and normal/maximized window placement on normal close; recover
  disconnected or off-screen positions safely
  ([PR #9](https://github.com/fedetomassini/kapsel/pull/9)).
- Preserve existing schema versions, favorite arrays and unknown JSON fields when saving.
- Atomic Windows saves with locking and external-change checks. Invalid, ambiguous, linked and
  future-schema files are protected; failed saves offer retry or an explicit unsaved exit.

### Builds and Repository

- Native startup through Cargo, npm aliases and `kapsel.cmd`; headless CLI help/version.
- Native catalog lint/generation and Rust format/test/check/Clippy gates, with documentation checks
  and an injected desktop simulator. Retire the old production scripts and Pester/analyzer tooling.
- Consolidate project documents in `.github` and retain focused operating/development guides.
- Permit unsigned production executable builds without requiring a signing certificate.

### Replacement Scope

This version is not feature-equivalent to the retired application. Installed/update inventory,
batches, favorite editing, full diagnostics, live output, standalone downloads and the scheduled
catalog-health audit are not implemented in the native app. Portable packaging/release automation
and clean-machine distribution validation remain pending.

**Tag compatibility:** the historical `v1.4.0` tag referred to the earlier PowerShell source at
[`f316e57`](https://github.com/fedetomassini/kapsel/commit/f316e57a71f4521de2f07ca75a07d9673ef39159),
not this native version. Use the Rust migration
and follow-up PRs above to identify the native source; this entry does not create a new GitHub release.

## Legacy PowerShell/WinForms History

The milestones below describe the retired implementation, not features promised by the Rust app.
Dates are supported by source tags; earlier undated entries are not assigned invented release dates.

### Maintenance after 1.3.0

- Added legacy batch recovery, inventory freshness, diagnostics export, automatic log retention,
  preference/window persistence and expanded desktop validation.
- Added repository/security policies, catalog maintenance, performance tooling and release checks.
- These source changes belonged to PowerShell, including the historical tag discussed above.
  Their presence in Git history does not establish native feature parity.

### 1.3.0 - 2026-09-17

- Added persistent favorites and a dedicated favorites filter.
- Stored preferences under the user's Windows profile.
- Source reference: [v1.3.0](https://github.com/fedetomassini/kapsel/commit/dde0cdd9c24ab17bc5a9057445913a90b9bd8036).

### 1.2.6 - 2026-09-12

- Improved background package operations, provider inventory/update views and Activity feedback.
- Added operation/close guards, simulated package checks and readability fixes.
- Source reference: [v1.2.6](https://github.com/fedetomassini/kapsel/commit/371fa213189a4d60720370c9603da3255df8c37c).

### 1.2.1 - 2026-08-27

- Updated legacy release/CI preparation and pinned Pester installation.
- Source reference: [v1.2.1](https://github.com/fedetomassini/kapsel/commit/e687e03eb3d720df146db2412dfb53c68dffe597).

### 1.2.0 - 2026-08-27

- Reorganized the PowerShell layers, rebuilt the desktop shell and added deterministic validation,
  package-execution injection, catalog documentation and repository tooling.
- Source reference: [v1.2.0](https://github.com/fedetomassini/kapsel/commit/14b7e446b83cb879addf57006b4e329fab864ce6).

### 1.1.5 - 2026-08-04

- Expanded the curated catalog and the early Windows Forms application.
- Source reference: [v1.1.5](https://github.com/fedetomassini/kapsel/commit/68b767ecb1131d4813fe18235803f72c44c809f6).

### Earlier Work

- Introduced the local JSON catalog, Windows Forms browsing/filtering and provider install/update
  commands, followed by legacy PowerShell executable/ZIP tooling.
- See [Git history](https://github.com/fedetomassini/kapsel/commits/main/) for source records.
