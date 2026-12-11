# Third-party attribution sources

These files supplement notices collected from Cargo dependencies. `supplements.json` records
their upstream sources, exact package versions and SHA-256 values. Keep these texts and provenance:
removing the old licensing workflow does not remove redistribution obligations.

The portable packager joins dependency notices, these supplements, artwork/font attribution and
Rust toolchain copyright/license texts into a plain `THIRD-PARTY-NOTICES.txt`.
There is no separate license checker, section manifest, reversible encoding or approval form.
Open the document beside `kapsel.exe` with a text viewer; the app generates nothing at startup.

## Known limitations

- `convert_case 0.4.0` and `seahash 4.1.0` declare MIT, but their exact upstream
  copyright/permission notices have not been located. Included declarations/standard texts do not
  resolve this missing evidence or invent upstream permission.
- Some supplements come from a workspace root or published package rather than the crate archive;
  their actual provenance is retained in `supplements.json`.
- Native/bundled code notices are collected conservatively. This is not an exhaustive legal review.
- Font Awesome's OFL terms, SVGL's MIT license and Lucide's ISC/inherited Feather MIT notices remain
  included. A source-code license does not grant trademark permission from individual brand owners.
- Rust notices describe the installed toolchain, not arbitrary external MinGW/linker distributions.

The ZIP checksum protects package integrity, not publisher identity or legal compliance.
