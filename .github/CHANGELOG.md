# Kapsel Changelog

Changes are grouped by product version, not by implementation task or pull request.
Dates identify source milestones in UTC; they do not announce a downloadable binary release.

## 1.6.5 - 2026-12-03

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

- Extend the main-only portable release workflow with opt-in public publication, exact-tag
  confirmation and same-version concurrency control; draft creation remains the default.
- Recheck approval, draft source, existing tag and complete remote asset set. Download and hash-check
  the uploaded ZIP, checksum and approval record before publishing the verified release by ID.
- Allow resuming a matching draft without overwriting assets or already-published releases.
- Add publication regressions for rejected approvals, changed remote bytes, incomplete uploads/
  downloads and mismatched tags/source. Document the candidate/review/publication procedure.
- Generate GitHub Release notes from the exact candidate source's versioned changelog entry,
  followed by portable-use instructions; reject missing or ambiguous version entries.
- Add `npm run clean:dist` to remove generated distribution files without an extra dependency.

Versions in Cargo/npm are synchronized at **1.6.5**; the Windows numeric file version is **1.6.5.0**.
No preference schema, catalog key or provider execution policy changes. Activity still shows the latest
operation in the current session, not persistent history or live output. Signing remains optional.
Publication automation does not constitute release approval: exact-artifact licensing/runtime/artwork
reviews and clean Windows evidence are still required. This entry does not announce a published binary.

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

**Tag compatibility:** the existing `v1.4.0` tag points to the earlier PowerShell source at
[`f316e57`](https://github.com/fedetomassini/kapsel/commit/f316e57a71f4521de2f07ca75a07d9673ef39159),
not this native version. That historical tag has not been moved or replaced. Use the Rust migration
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
- Source reference: [v1.3.0](https://github.com/fedetomassini/kapsel/tree/v1.3.0).

### 1.2.6 - 2026-09-12

- Improved background package operations, provider inventory/update views and Activity feedback.
- Added operation/close guards, simulated package checks and readability fixes.
- Source reference: [v1.2.6](https://github.com/fedetomassini/kapsel/tree/v1.2.6).

### 1.2.1 - 2026-08-27

- Updated legacy release/CI preparation and pinned Pester installation.
- Source reference: [v1.2.1](https://github.com/fedetomassini/kapsel/tree/v1.2.1).

### 1.2.0 - 2026-08-27

- Reorganized the PowerShell layers, rebuilt the desktop shell and added deterministic validation,
  package-execution injection, catalog documentation and repository tooling.
- Source reference: [v1.2.0](https://github.com/fedetomassini/kapsel/tree/v1.2.0).

### 1.1.5 - 2026-08-04

- Expanded the curated catalog and the early Windows Forms application.
- Source reference: [v1.1.5](https://github.com/fedetomassini/kapsel/tree/v1.1.5).

### Earlier Work

- Introduced the local JSON catalog, Windows Forms browsing/filtering and provider install/update
  commands, followed by legacy PowerShell executable/ZIP tooling.
- See [Git history](https://github.com/fedetomassini/kapsel/commits/main/) for source records.
