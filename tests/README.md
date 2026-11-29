# Tests

Headless native tests cover catalog/preferences, safe command descriptions, numeric outcomes and
read-only process redirection. `Tooling/Documentation.test.mjs` covers the documentation validator.
The retired implementation's suites are removed with their production code, not treated as
equivalent coverage. Inventory, batches and diagnostics still need implementation and tests.

See [Testing](../docs/TESTING.md). Automated checks must never modify installed software.
