# Catalog Maintenance

`src/applications.json` is the single source. Never hand-edit generated [CATALOG.md](../.github/CATALOG.md).
The app embeds the source at compile time; rebuild after edits.

## New Application Selection

Kapsel prioritizes widely used, established Windows applications that fill a practical gap in the
curated catalog. It is not a submission directory, advertising channel or software-safety certification.
Community suggestions belong in [Discussions / Ideas](https://github.com/fedetomassini/kapsel/discussions/new?category=ideas),
using its application suggestion form. This keeps proposals separate from accepted work.
Maintainers select candidates from those discussions; an unsolicited implementation PR or an issue
used to bypass review may be closed. Public catalog issues are for corrections/removal of existing entries.

For a selected candidate, maintainers must review:

- **Independent adoption:** sustained use outside the publisher's own marketing, with traceable
  evidence such as independent community use, established project history or reputable coverage.
  Stars, download counts, a new domain, or one store listing alone are not sufficient.
- **Provenance and maintenance:** an identifiable official project/publisher, a credible release and
  maintenance history, official HTTPS links, licensing/trial terms and relevant privacy information.
  Disclose publisher, employee, sponsor or paid-representative relationships; account age or a
  checkbox does not establish trust. Do not request identity documents from contributors.
- **Supported distribution:** at least one exact, published WinGet community or approved Chocolatey
  identifier with an inspectable package definition and a traceable official download. Packages still
  in moderation, raw download links and Microsoft Store-only listings do not satisfy this requirement.
  A missing second provider remains `na`; never invent an identifier.
- **Security evidence and limits:** inspect available provider validation/scans, installer origin and
  hash information, and investigate warnings. A passing scan, package approval, signature or popular
  name is not proof of safety; missing evidence is not proof of malware. Do not execute an installer
  just to review a request. Unresolved provenance or suspicious behavior is grounds to defer.
- **Explicit decision:** a maintainer reviews the evidence and proposed diff before merge. No issue
  text, label, scan result or automated workflow may add an application or authorize installer execution.

### Suggestion to Catalog

1. A contributor proposes an app in **Ideas**, including official links, independent adoption,
   exact published provider IDs/versions, license/privacy details and affiliation.
2. A maintainer evaluates usefulness and evidence. A discussion is not an accepted backlog item.
3. For a selected candidate, a maintainer launches **Catalog candidate review** on `main`, with
   the discussion number and explicit provider IDs/versions. No text or URLs from the discussion
   are executed or fetched automatically.
4. Review the JSON artifact, warnings and remaining evidence. A successful job only means metadata
   was collected, not that the application is safe or approved.
5. Submit a focused PR linked to the discussion. Repository quality checks and human review
   precede merge. Close the discussion manually with the PR/release outcome; no automatic merge,
   catalog write or discussion closure is performed by the review workflow.

The `new-app` label is reserved for maintainer-selected review issues/PRs, not admission or approval.
Existing entries can also be re-evaluated under these criteria. Removing an entry does not uninstall
software, delete stored favorite keys or edit user preferences.

### Candidate Workflow Scope

`.github/workflows/catalog-review.yml` is manually dispatched by a repository user with the write
access required by GitHub, and refuses to run its job outside `main`. It checks duplicate provider IDs,
pins the WinGet upstream revision and retains the exact version's manifest text/hashes, and checks
Chocolatey's exact version/approval metadata, retaining scan statuses as evidence for manual review.
At least one provider and its exact version are required; use `na` with an empty version for the other.

The script uses HTTPS only to `api.github.com` and `community.chocolatey.org`, refuses redirects and
bounds requests by time/size. Its token is read-only and sent only to GitHub. Checkout does not persist
credentials; there are no issue/comment triggers, write permissions, publisher code execution or
installer downloads. Inputs are validated before network access. JSON avoids rendering remote manifest
text as executable commands or unescaped Markdown. Reports, including check failures, are retained
for 14 days in Actions; attach/link the run when recording the maintainer decision.

This initial workflow does **not** check installer hashes/signatures/antivirus, semantically validate
installer YAML, prove adoption, or install/uninstall software. Those remain explicit manual review
items or future separately isolated work. Re-run when the selected package/version changes.
The recorded discussion URL is a reference, not an immutable approval of the discussion's editable text.
The workflow becomes available only after merge to the default branch.

### Issue Controls and Limits

The public catalog issue form only offers corrections/reclassification/removal and asks for an existing
key, primary-source evidence and affiliation. Blank issues are disabled in the issue chooser.
Forms and required checkboxes are intake guidance, **not access control**: API/direct submissions
can bypass them, and a public repository cannot restrict just one issue category to selected authors.
Maintainers must triage bypasses manually; do not auto-trust or execute links/attachments.
For repeated abuse, maintainers can use GitHub's account blocking, reporting or temporary repository-wide
interaction limits. Those broader controls affect legitimate contributors too and are separate decisions,
not automatically enabled by this repository configuration.

## Editing and Verification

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

The offline linter checks fields, normalization and case-insensitive provider ID collisions.
It preserves eight legacy key pairs for existing favorites, allowing only their known shared
targets. WhatsApp is the sole legacy entry without a provider. New entries must have at least
one provider. Passing lint does not establish live package availability.

When checking WinGet, verify `PackageIdentifier` and `PackageVersion` in an actual manifest.
A directory can contain several products without being a package itself. For Chocolatey, check
the exact package title, project URL, stable version and approval status. A deprecated package
may still appear in the feed. An HTTP 403, 405 or timeout alone does not establish a dead link.

Verify identifiers with read-only provider information commands. Automated tests must not install
software. Candidate metadata review is separate from a scheduled catalog-wide health audit;
the latter is not currently available.
