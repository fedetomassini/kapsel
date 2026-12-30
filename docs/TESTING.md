# Testing

## Batch operations

Use injected providers and isolated preferences for the following manual checks:

- Focus the list, toggle a row with Space, select all with Ctrl+A and clear with Ctrl+Shift+A.
  Confirm that Ctrl+A still selects text in search. Check accessible names and the partially
  selected header with a screen reader. Filter the catalog and change providers.
- Load favorites containing both `matrix` and `element`. Verify one Element row and one
  queue target. Remove the favorite and reopen to confirm neither key restores it.
- Review missing IDs, pinned updates and mixed installed/uninstalled rows. Check
  counts, exclusions and exact commands. Esc must leave the provider idle.
- Confirm once and check that only one package runs. Change a target or hide a row between
  scans. Verify skipped results, elapsed time, Activity and pending cancellation during
  execution and refresh.
- Compare a numeric failure, worker loss and a restart request. Verify the summary, retry
  confirmation and close protection. Relaunching must not resume any queue.

## Appearance and logos

Run `cargo test --locked --bin kapsel` to check text contrast across 22 palettes and SVG
scaling. The `--check-self-update` fixture also cycles through the themes and color modes.
For a visual check, open Settings → Appearance at 940 × 480, select a palette, close normally
and reopen with the same isolated preferences. Check the browser logos on both light and dark
backgrounds. In System mode, check that changing the Windows app mode updates the open window.

## Kapsel Self-Update

Portable Python tests check that attribution texts survive collection and joining into a plain
document, and verify package source identity, manifest and hashes without manual approval records.

Headless tests cover stable numeric version selection, trusted URLs/digests, unsafe/duplicate/linked
ZIP entries, modified executables, separate startup-check settings, managed-file replacement/rollback,
preservation of private Data/unrelated files and locked executables. Use Rust 1.101.0
for local checks and the Windows MSVC release workflow.

With an isolated absolute `KAPSEL_DATA_DIRECTORY`, run the injected native fixture with
`--check-self-update` to check Settings navigation, modal operation guards and newer/current/offline transitions.
`--self-update-scenario=available|current|offline` opens the corresponding simulated panel for visual
inspection; it does not contact GitHub or apply a package. Other fixtures keep updater networking off.
Inspect at the minimum window size, including Escape/focus, disabled apply and plain-text release notes.

Real helper handoff validation must use disposable ordinary-user portable fixtures, not a real
installation: cover no permit (failed save), successful acknowledgement, restart failure/rollback,
locked target and tampered ZIP. Neither a developer-machine run nor a fixture declaring MSVC proves
clean-Windows compatibility. Public releases containing the updater are available, but a genuine
production-release-to-newer-release download/apply/restart remains unverified.

`npm run check` runs format checking, headless tests, native target checking, Clippy, documentation
tooling tests, catalog lint, generated catalog checks and local documentation validation.
Compilation does not establish interactive UI correctness.

## Repository Scope

`npm run test:portable` also discovers the offline candidate-review Python tests.
They inject provider metadata and check input rejection before networking, duplicate IDs, pinned
WinGet source evidence, Chocolatey identity/approval, XML entity refusal, origin/redirect/size limits
and token isolation. They never contact providers or execute installers.
The candidate-review workflow itself must be exercised separately after merge to `main`;
unit tests do not establish live-provider compatibility or installer safety.

Portable tooling tests also reject vulnerable grid versions in the full lockfile and exercise
release/discussion linkage, missing or foreign URLs, wrong categories and mismatched notes.
No live announcement/release is published by tests. Actual linked publication needs verification
on an authorized version tag; a partial publish is not automatically retried.

Keep reproducible test sources in Git: `tests/Tooling` validates documentation and logo tooling;
`tests/Fixtures/package_ui.rs` is the simulated desktop target built by CI. These files are not
private QA output and must remain available in a clean checkout.

Keep machine-specific QA scripts, screenshots, captured provider output, personal preference files
and test results under ignored `.local/`, not `tests/`. Retired provider-output fixtures are removed
when their consumers no longer exist. Do not include tests or QA material in portable binary packages.

## Safety

Never install, update or remove real software in automated tests. Process-adapter tests execute
the test binary's read-only listing command; GUI fixtures inject simulated results.
Temporary preference fixtures are isolated and must remain byte-for-byte unchanged.

## Critical Checks

On Windows, automated `package-ui --check-*` scenarios run with a hidden window.
The fixture requests native paint events and waits for GPUI frame callbacks.
Run `package-ui` without a check flag for visible, interactive inspection.

The injected `--check-icons` renderer also decodes every embedded interface SVG and checks for
visible pixels. Inspect the actual monochrome buttons/sidebar at minimum window size; application
logos retain their existing device-size/cache regressions. No icon downloads occur during normal builds.

The injected `--check-inventory` suite checks installed-app detection at startup without pressing
Check for updates, automatic discovery for an unchecked provider and reuse of fresh provider results.
Other native suites wait for their injected startup scan before exercising package actions.
It also covers uninstall confirmation/cancellation, unchecked,
failed and expired observations, provider isolation, pins/update-source failure, invalidated
confirmation, simulated failure and a fresh confirmed retry, then success/inventory refresh.
Only the injected runner is used. Command tests cover exact uninstall arguments and reject
Chocolatey's special `all` target; no real uninstall is part of automated verification.

`npm run test:portable` runs Python 3.11+ archive allowlist, checksum, unsafe-path, overwrite-refusal
and plain-notice coverage checks, manifest requirements, pinned supplement checksums and rejection
of mismatched source or remote asset bytes. Rust tests also cover executable-relative portable path resolution and
invalid marker/data rejection. Extract local packages to a private directory for GUI save/restart
tests; verify that a separate working directory and preference override cannot redirect portable data.
No clean-machine or license certification is implied by a successful local package build.
The packaging step also verifies preservation of all non-manifest resource bytes on the normalized
executable. `scripts/Test-Portable.ps1` requires a truthful clean-machine declaration and standard-user
Windows 11 x64 execution; do not run it on a development workstation and present the report as clean.
Tag-triggered release publication and its internal draft staging require separate CI execution.

- Catalog validation, literal matching, stable keys and combined filters.
- Legacy/current preferences, malformed/future data and read-only behavior.
- Preference persistence: unknown/favorite preservation, supported schemas, concurrent-edit refusal,
  locking, failed atomic replacement, targeted favorite edits preserving unrelated entries, and bounds
  recovery on connected/disconnected displays.
- Separate safe command arguments and numeric provider outcomes.
- Process output redirection without executing a real provider.
- Bounded read-only log previews, empty/missing logs and Unicode decoding.
- Live Activity snapshots before provider completion, Pause/Resume, hidden-panel suspension,
  stream switching, final refresh while paused and retained logs on a post-creation launch failure.
  Headless cases cover latest-window bounds, split UTF-8 characters, UTF-16 endian/surrogate boundaries,
  append and truncation/replacement without modifying the log.
- Cleanup name/age eligibility, inspection without deletion, preservation of changed/recent/unrelated
  files and refusal to delete a log held open for writing.
- Confirmation cancellation, duplicate-operation prevention and blocked close while busy.

The versioned `tests/Fixtures/package_ui.rs` example injects a simulated provider instead of real
execution. Build it with `cargo build --locked --example package-ui`. On an unlocked Windows desktop,
run `target/debug/examples/package-ui.exe --check-shortcuts` to check Ctrl+F/Ctrl+K query and focus
isolation with GPUI events. This is not a physical-keyboard or accessibility certification.
Without that flag, set `KAPSEL_DATA_DIRECTORY` to an isolated writable fixture directory before
manually exercising simulated confirmation and Activity. Never use real preferences as test data.
With an isolated writable directory set, `--check-logs` runs simulated operations and checks
stdout/empty-stderr preview and returning to Overview during a read. It never invokes a real provider.
This scenario also checks original-provider metadata, stale-read invalidation on a new operation,
bounded/truncated raw previews, copy eligibility, missing-log errors and runner-failure state.
For manual Activity inspection, `--activity-scenario=restart`, `completed`, `failed`, `unchanged`,
`already-installed`, `runner-error`, `long-output`, `missing-log` or `live` configures the injected package
runner. Use an isolated absolute `KAPSEL_DATA_DIRECTORY`; confirm an Install in the fixture only.
Check semantic colors/labels, Overview/Output/Diagnostics, technical details, the overflow menu, expand/compact at minimum size, scrollbars,
copy actions and maintenance warnings. Check live/paused labels, final refresh, scroll-up inspection
and provider-buffering/empty-output guidance. Diagnostic text alone must never turn a successful result red.
`--check-retention` creates its own temporary subdirectory under that isolated directory and checks
review/cancellation, explicit confirmation, duplicate prevention, busy/close guards and preservation
of an unrelated fixture. It never uses the real log directory or invokes a package provider.
`--check-favorites` creates its own preference subdirectory under the isolated directory and checks
add/remove, immediate filtering, clearing a hidden selection, save-time guards and restart preservation of
unknown keys/fields. Only this opt-in fixture enables preference writes; no real provider is invoked.

`cargo test --locked --bin kapsel` checks device-pixel logo requests and rejects invalid asset paths.
`target/debug/examples/package-ui.exe --check-icons` runs the real GPUI full-color loader for every
bundled SVG at the 28/32/48 logical-pixel UI sizes and 100/110/125/150/175/200/300% scale inputs.
It verifies exact physical texture dimensions, nonempty pixels and cache reuse. It opens no app
window, reads/writes no preference or log files and invokes no provider. This is a renderer/input
matrix, not evidence from physical displays at all those DPI settings.
The same check covers Kapsel's 24/34px title-bar/sidebar mark at those scales, including white RGB,
partially transparent antialiased edges and cache reuse. Its original PNG is not converted to SVG.

CI requires **Native source and linking** and **Documentation and catalog**. It builds the
simulator but does not run interactive windows or real package operations on hosted runners.

### Logo Rendering

`cargo test --locked --bin kapsel` checks device-pixel sizing and bounded embedded asset requests.
`target/debug/examples/package-ui.exe --check-icons` exercises the real GPUI full-color image
loader/cache for every bundled logo at 28/32/48 logical pixels and 100/110/125/150/175/200/300% scale.
It checks exact physical dimensions, nonempty pixels and cache reuse without opening a test window,
reading personal preferences or invoking a provider. This is a raster-pipeline check, not evidence
of physical multi-monitor/DPI behavior. Inspect native rows, details and quick search on real displays
for antialiasing, colors, transparency and clarity; do not infer visual quality from dimensions alone.

## Desktop Matrix

On an unlocked Windows desktop, check minimum 940 x 480 logical sizing, 1180 x 700 and larger windows, resize edges, maximize/restore,
caption controls, focus visibility, keyboard search/navigation, empty states, favorites, details,
toolbar/context-menu targeting and Activity visibility.

Real hardware checks are still needed for IME, screen readers, high contrast and 125/150/200% DPI.
Use isolated `KAPSEL_DATA_DIRECTORY` fixtures for native save/restart tests; never real preferences.
Check provider/geometry restoration, maximize/minimize/close, disconnected saved bounds, failed-save
retry/unsaved exit and unchanged corrupt/future files. Except for the explicit `--check-favorites`
child fixture, the package simulator disables preference persistence.
Real-provider execution/elevation requires a separately scoped manual test and explicit confirmation.
`--check-inventory` on the injected desktop simulator exercises fresh candidates, update confirmation,
query/close/operation guards, failed-refresh retention and cancellation without real provider calls.
It also checks expired/pinned candidates, inventory retention after an update-source failure,
provider isolation and refusal to execute a confirmation invalidated before it is accepted.
Run it only with an isolated `KAPSEL_DATA_DIRECTORY`, like the other interactive scenarios.
For visual review, launch the simulator with `--inventory-scenario=fresh`, `offline`, `stale`,
`pinned` or `updates-error`; the startup scan uses that injected scenario.
Choose **Check for updates** for an explicit repeat. These are injected scenarios, not
provider access; the production executable does not expose these options.
Headless tests cover EN/ES winget columns, Unicode display widths, truncated/duplicate IDs, pins,
source warnings/secondary tables, strict Chocolatey records, freshness/version conflicts, bounded
read-only process capture and cancellation-before-spawn. Actual winget/Chocolatey discovery and
feed/version/localization compatibility still need separately authorized machine validation.
No complete Windows-version or accessibility certification is claimed.
