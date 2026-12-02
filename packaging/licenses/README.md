# Portable license evidence

`supplements.json` pins bundled supplementary texts by SHA-256 and records their sources and
affected **exact package versions**. Ordinary packaging verifies these local bytes without fetching
from the network. Cargo's own package checksums remain in `Cargo.lock`.

Most supplements are workspace-root licenses from the package's published VCS revision. The
rust-i18n subcrates use their workspace-root license from the published 3.1.5 root package, with its
separate revision/archive checksum explicitly recorded. This is not represented as the same commit.

Six packages publish a license declaration but omit complete license texts from their Cargo
archive and/or accessible source revision. We include their published declaration/author metadata
and the standard text of the selected license:

| Package | Selected license | Review status |
| --- | --- | --- |
| mac 0.1.1 | Apache-2.0 | Published MIT/Apache-2.0 alternative; standard text included |
| winapi-x86_64-pc-windows-gnu 0.4.0 | Apache-2.0 | Published MIT/Apache-2.0 alternative; GNU candidates only |
| hexf-parse 0.2.1 | CC0-1.0 | Published declaration; standard legal text included |
| workspace-hack 0.1.0 | CC0-1.0 | Published declaration; this is an empty placeholder crate |
| convert_case 0.4.0 | MIT | **Needs explicit copyright/permission-notice review** |
| seahash 4.1.0 | MIT | **Needs explicit copyright/permission-notice review** |

Attribution from package metadata is labeled as such. No copyright dates, upstream notices,
permissions or endorsements have been invented. Standard texts do not purport to be missing
upstream copyright notices. The last two cases remain explicit release-review gates.

## Native and compiler scope

The dependency inventory records an explicit selected license for each known expression. Choices
prefer MIT where available, except the exact `mac`/GNU import-library versions above, where the
published Apache alternative is selected. AND expressions retain both obligations; Unicode,
BSD, ISC, Zlib, CC0, 0BSD and LLVM-exception terms remain distinct. Unknown expressions block
release promotion. Full collected texts/attributions and upstream NOTICE files are retained even
when an alternative is not selected: MIT/BSD/ISC notices, Apache license/NOTICE/patent terms,
Unicode attribution, and Zlib origin/modification requirements must not be removed.

The Windows native-code dependencies include ring (with its bundled crypto/assembly notices),
tree-sitter/tree-sitter-json and stack-support/compiler helper code. Their packaged/nested notices
and exact Cargo versions are collected conservatively, including build-time crates. License
expression alternatives and platform relevance must be considered during maintainer review; merely
finding a file named LICENSE is not a legal approval.

The packager copies the **actual installed Rust toolchain's** `COPYRIGHT-library.html`,
`COPYRIGHT.html`, license directory and version identity. It does not redistribute compiler binaries.
These texts do not claim to cover an arbitrary external GNU linker/MinGW distribution.

Production automation targets pinned Rust/MSVC with `+crt-static`; unresolved non-system direct
DLL imports fail packaging. GNU builds remain local candidates until their external compiler/runtime
provenance is separately reviewed. Clean-machine validation is still necessary for delayed/native
dependencies; static CRT configuration and a direct-import scan do not establish that by themselves.

Application-logo provenance/brand references and SVGL's license are included separately. A
repository's MIT license is not a trademark license. The unmodified Font Awesome font retains its
OFL notice and reserved-name terms. Artwork redistribution needs explicit maintainer review; this
file does not invent permission from individual brand owners.
