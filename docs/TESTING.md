# Testing

`npm run check` runs format checking, headless tests, native target checking, Clippy, documentation
tooling tests, catalog lint, generated catalog checks and local documentation validation.
Compilation does not establish interactive UI correctness.

## Safety

Never install, update or remove real software in automated tests. Process-adapter tests execute
the test binary's read-only listing command; GUI fixtures inject simulated results.
Temporary preference fixtures are isolated and must remain byte-for-byte unchanged.

## Critical Checks

- Catalog validation, literal matching, stable keys and combined filters.
- Legacy/current preferences, malformed/future data and read-only behavior.
- Preference persistence: unknown/favorite preservation, supported schemas, concurrent-edit refusal,
  locking, failed atomic replacement, and bounds recovery on connected/disconnected displays.
- Separate safe command arguments and numeric provider outcomes.
- Process output redirection without executing a real provider.
- Bounded read-only log previews, empty/missing logs and Unicode decoding.
- Cleanup name/age eligibility, inspection without deletion, preservation of changed/recent/unrelated
  files and refusal to delete a log held open for writing.
- Confirmation cancellation, duplicate-operation prevention and blocked close while busy.

The versioned `tests/Fixtures/package_ui.rs` example injects a simulated provider instead of real
execution. Build it with `cargo build --locked --example package-ui`. On an unlocked Windows desktop,
run `target/debug/examples/package-ui.exe --check-shortcuts` to check Ctrl+F/Ctrl+K query and focus
isolation with GPUI events. This is not a physical-keyboard or accessibility certification.
Without that flag, set `KAPSEL_DATA_DIRECTORY` to an isolated writable fixture directory before
manually exercising simulated confirmation and Activity. Never use real preferences as test data.
With an isolated writable directory set, `--check-logs` runs one simulated operation and checks
stdout/empty-stderr preview and returning to Summary during a read. It never invokes a real provider.
`--check-retention` creates its own temporary subdirectory under that isolated directory and checks
review/cancellation, explicit confirmation, duplicate prevention, busy/close guards and preservation
of an unrelated fixture. It never uses the real log directory or invokes a package provider.

CI requires **Native source and linking** and **Documentation and catalog**. It builds the
simulator but does not run interactive windows or real package operations on hosted runners.

## Desktop Matrix

On an unlocked Windows desktop, check minimum 1180 x 700 sizing, resize edges, maximize/restore,
caption controls, focus visibility, keyboard search/navigation, empty states, favorites, details,
toolbar/context-menu targeting and Activity visibility.

Real hardware checks are still needed for IME, screen readers, high contrast and 125/150/200% DPI.
Use isolated `KAPSEL_DATA_DIRECTORY` fixtures for native save/restart tests; never real preferences.
Check provider/geometry restoration, maximize/minimize/close, disconnected saved bounds, failed-save
retry/unsaved exit and unchanged corrupt/future files. The package simulator disables preference
persistence so package/cleanup fixtures cannot write the user's settings.
Real-provider execution/elevation requires a separately scoped manual test and explicit confirmation.
No complete Windows-version or accessibility certification is claimed.
