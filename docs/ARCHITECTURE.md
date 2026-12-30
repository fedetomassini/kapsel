# Architecture

Kapsel has one native executable and a separate headless catalog maintenance command.
The app embeds `src/applications.json` at compile time; rebuild after catalog edits.

## Ownership

- Catalog and preference parsers own validation and deterministic normalization.
- Package commands own exact provider argument arrays and numeric result classification.
- The process adapter resolves an absolute executable from PATH and invokes it without a shell.
- Presentation owns controls, focus, filters, selection and operation state.
- Startup composes the concrete executor; interactive fixtures inject a simulator.

The package worker never accesses controls. A queued result is consumed on the UI thread;
elapsed-time updates do not imply download percentage. Only one provider may run at a time.
Closing is refused while it runs. Kapsel never kills the active installer.

## Kapsel Self-Update

Kapsel's own release checks and portable updater are separate from package-provider inventory and
execution (`rust/src/self_update`, `rust/src/ui/self_update.rs`). GitHub HTTPS metadata supplies the
exact stable-release URL/size/digest; explicit CDN redirects, response/ZIP limits, non-linked paths and
a file allowlist bound the external inputs. The native helper waits on the original parent process
handle, and cannot replace anything without the permit written after a successful preference save.
Only managed application files, including the consolidated notice text, are transacted, with
reverse-order rollback and startup acknowledgement; legacy notice directories are not managed.
`Data` and unrelated top-level paths are never enumerated for replacement. No running app/provider is
forcibly killed. This is not an independently signed update channel or power-loss recovery.

## Package Safety

Package IDs allow ASCII letters, digits, dots, underscores, plus and hyphen, starting with a letter
or digit. Arguments are passed separately, not concatenated into a shell command.
The confirmation captures the selected application and command before execution.
Install, Update and Uninstall share the same guard and confirmation path from toolbar and context menu.
Uninstall requires a fresh exact installed-provider observation, rechecked on confirmation; it does
not depend on the available-update result or request dependency removal. Destructive confirmation
warns that the target application's data may be removed by its uninstaller.
Unknown nonzero codes fail; documented unchanged/already-installed/restart codes stay distinct.

stdout and stderr redirect to separate unique local files. The worker reports both already-created
paths before starting the provider, then sends its terminal result through the same bounded two-event
channel. Failures after log creation retain these paths; numeric outcomes remain authoritative.
The UI polls lifecycle events without reading disk on the UI thread or piping output through UI memory.
During an operation the 250 ms event poll requests a redraw only for a provider event or a
change in the displayed whole second. The log reader separately notifies the view when the initial
read finishes or content, truncation or error state changes. GPUI shares preview text across renders.

Activity reads a snapshot of the latest 64 KiB plus up to three encoding-prefix bytes on a background
executor. UTF-16 tails retain the original BOM byte order and align code units/surrogates; UTF-8 tails
skip a partial leading character. Growing files cannot extend a read beyond its captured length.
Only a visible output tab refreshes every 500 ms while running; pause, Overview and hidden Activity
disable periodic reads. Explicit reads and a final completion snapshot remain available.
At most one read is in flight, including across tab/new-operation changes. A request generation rejects
stale snapshots and schedules the current selection afterward; only the UI thread applies text.
Scroll follows new output only when already at the bottom. Preview never changes logs, terminates
installers or infers outcomes from text. Logs may contain private provider output; never upload automatically.
Activity presentation/preview state lives in `rust/src/ui/activity.rs`, separate from execution and
confirmation. The operation snapshot retains its original app, action, provider and command. Preview
text, read failures and truncation are separate fields; only nonempty loaded text is copyable.
Color/labels derive from numeric outcomes, never from stderr contents. Maintenance notices remain
separate from the package result; dismissing a notice does not change logs or task state.

Log cleanup is separate from package execution. A bounded background scan builds a reviewed snapshot
of native filenames and age/metadata. Confirmation consumes that plan; changed files are skipped.
Windows deletion revalidates an opened non-reparse file handle which denies concurrent writers and
path replacement, then deletes by that handle rather than racing a path-based remove.
Cleanup does not recurse, run at startup or overlap a package operation. Non-Windows hosts may
inspect plans but cannot execute cleanup. Fixtures inject an isolated log directory.

## Preferences

Existing favorites-only, schema 1 and schema 2 documents are accepted. Favorite keys match
case-insensitively after resolving retired catalog keys. Missing files yield an empty favorites
view; malformed or future files show an error.
Reads never repair, upgrade or rewrite files. Provider/window state and favorite edits are saved on
normal close. Favorite edits change only matching entries; unrelated entries and unknown JSON fields
remain intact. Window-bound observation keeps an in-memory snapshot; no filesystem writes run on
resize, provider selection or favorite toggles. Toggles are blocked while saving.

The save adapter bounds input size, rejects linked/ambiguous files, holds an exclusive sidecar lock
and rechecks the original source before replacing it. A synced temporary file is atomically installed
with Windows replacement (preserving existing target permissions) or no-replace rename for a new file.
The UI awaits the background save before removing the window, and exposes retry/unsaved-exit on
failure. Package operations and log cleanup cannot start while saving.

Inventory rules parse provider observations and match exact case-insensitive IDs, never names or
identifier prefixes. Duplicate/truncated identifiers are excluded. Version ordering is provider-owned;
Kapsel checks consistency and validates explicit target arguments without inventing a comparator.
Snapshots are per provider, memory-only and expire after five minutes. Failure preserves previous
data for review but disables upgrades/uninstalls. Package execution invalidates all provider snapshots.
The GUI starts background discovery for the restored provider on creation. Provider/tab changes
refresh only absent, failed or expired snapshots; fresh cached snapshots are reused. The explicit
Check for updates action always refreshes. CLI help/version do not create the GUI or start discovery.

Discovery runs through a separate injected read-only adapter: winget list/upgrade listing and
Chocolatey 2+ list/outdated. Output goes into an isolated temporary directory and is bounded on read;
polling checks cancel/90-second timeouts and output growth. Only these enumeration children may be
terminated. No discovery command includes agreement acceptance, elevation or an upgrade target.
The UI worker never installs while discovering; the existing install worker is not given a timeout.
winget tables are a deliberately conservative EN/ES fallback, not a structured API or complete
Windows inventory. Provider-side cache/feed freshness is not certified by a successful local query.

`ui/operations.rs` prepares single and batch jobs from the same provider inventory.
Each job keeps its catalog index, provider ID and reviewed versions separately from
the display label. Confirmation rechecks these values before launching the worker.
An individual install can proceed without a scan; a batch install requires fresh inventory.

`ui/batch.rs` builds a session-only queue from visible catalog indices, deduplicating
provider IDs before confirmation. Each job uses the single-package worker. After each
result, the inventory callback rechecks visibility, provider, installed version and update
target before dispatching the next job. Cancellation affects waiting jobs only. A restart
request or worker loss cancels pending jobs. Retrying failures requires a new review.
