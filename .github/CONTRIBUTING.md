# Contributing

Read [Development](../docs/DEVELOPMENT.md), [Architecture](../docs/ARCHITECTURE.md) and
[Testing](../docs/TESTING.md) before changing behavior.

Keep changes scoped and use conventional commits. Propose provider, persistent-schema and major UI
changes before implementation. Keep stable catalog keys and existing preference files compatible.
Branch names must be only the target product version, for example `1.6.7`, without prefixes or descriptions.
Contributions are MIT licensed; preserve third-party notices and follow the
[Code of Conduct](CODE_OF_CONDUCT.md).

## Verification

Run `npm run check`, then compile/link the desktop application. Verify changed UI on an unlocked
Windows desktop, including minimum sizing, keyboard focus and failure states.
Automated tests must never install, update or remove real software. Inject simulated execution.
Never remove a test merely to hide a regression.

Keep filesystem/process operations out of deterministic rules, and blocking work off the UI thread.
Do not introduce a provider framework or new dependency without a concrete requirement.

## Catalog and Documentation

For catalog data, edit `src/applications.json`, then run `npm run docs:catalog`;
never hand-edit the generated table.
Use exact provider IDs, official HTTPS links, boolean FOSS values and existing categories.
Use `na` for an unavailable provider. Check aliases before adding duplicate package identifiers.
Suggest new apps in [Discussions / Ideas](https://github.com/fedetomassini/kapsel/discussions/new?category=ideas),
not in issues. Include independent adoption, publisher/release history and a supported published provider
package; disclose any publisher or paid relationship. Maintainers select candidates, run read-only
metadata checks and review a linked PR before inclusion. `new-app` is a review label, not acceptance.
Use the public catalog form only for existing-entry corrections or removal requests.
See [Catalog selection and maintenance](../docs/CATALOG.md#new-application-selection).

Update the owning guide and the relevant dated version entry when commands or behavior change. Do not describe
planned behavior as available. Project documents, including README, changelog and generated catalog,
are canonical in `.github`; do not keep duplicate copies in the repository root.
Product guides live in `docs`.
Never commit generated binaries, credentials or unrelated formatting.

Report vulnerabilities privately through [Security](SECURITY.md), not public issues.
