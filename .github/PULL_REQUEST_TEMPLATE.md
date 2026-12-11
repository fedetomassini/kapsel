# Pull Request

## Summary

Describe the user-visible outcome and why the change is needed.

## Scope

- [ ] Bug fix
- [ ] Feature
- [ ] Interface
- [ ] Catalog
- [ ] Architecture or refactor
- [ ] Documentation

## Architecture

Identify the owning layer and explain any dependency-boundary change. Use `Not applicable` for a
catalog-only or documentation-only pull request.

## Validation

- [ ] `npm run check`
- [ ] `cargo build --locked --bin kapsel --example package-ui`
- [ ] `npm run validate`
- [ ] `npm test`
- [ ] `npm run test:tooling`
- [ ] `npm run docs:check`
- [ ] `npm run docs:catalog:check`
- [ ] UI smoke test, when presentation changed

## Catalog Checklist

Complete for catalog changes:

- [ ] New entries link an Ideas discussion selected by a maintainer and its candidate-review run (or not applicable)
- [ ] Independent adoption, publisher/release history and affiliation documented (for new entries)
- [ ] At least one published WinGet community or approved Chocolatey package verified (for new entries)
- [ ] Relevant validation/scan warnings investigated; no claim of guaranteed software safety
- [ ] Official link verified
- [ ] Exact winget identifier verified or set to `na`
- [ ] Exact Chocolatey identifier verified or set to `na`
- [ ] FOSS value verified
- [ ] Duplicate key and application check completed

## Screenshots

Include before/after screenshots for interface changes only when explicitly approved for publication.
Otherwise describe the local visual checks and remaining limitations.

## Documentation

List updated documents or explain why no documentation change is required.

## Acceptance and Compatibility

Describe acceptance evidence. Note any impact
on stable catalog keys, preferences/schema versions or provider contracts.

## Related Issue

Closes #

For an app addition, link the suggestion discussion and metadata-review run instead of inventing an issue.
Record unresolved warnings and the human review decision; a green metadata job is not security approval.
