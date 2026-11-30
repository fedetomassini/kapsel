# Catalog Maintenance

`src/applications.json` is the single source. Never hand-edit generated [CATALOG.md](../.github/CATALOG.md).
The app embeds the source at compile time; rebuild after edits.

Entries use stable keys with `content`, `category`, `description`, `link`, `winget`, `choco` and
boolean `foss`. Use official HTTPS links and exact provider IDs; use `na` when unavailable.
IDs must begin with an ASCII letter/digit and otherwise contain only letters, digits, `.`, `_`,
`+` or `-`. Search for aliases before adding a duplicate ID.

Preserve stable keys to keep favorites attached. Use existing categories unless a new one is justified.
FOSS means an actual free/open-source license, not merely free of charge.

```sh
npm run catalog:lint
npm run docs:catalog
npm run docs:catalog:check
```

The offline linter checks fields/types and normalization, not live provider availability.
Verify identifiers with read-only provider information commands. Automated tests must not install
software. The previous scheduled health audit is not currently available.
