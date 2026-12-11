# Taffy compatibility patch and provenance

Upstream: `taffy 0.9.0`, https://crates.io/crates/taffy/0.9.0
The published archive's `.cargo_vcs_info.json` records its upstream source revision.
Source and examples are unchanged. The only dependency change in both Cargo manifests is
`grid 0.18.0` → exact `grid 1.0.1`, which fixes CVE-2026-42199 / GHSA-38c5-483c-4qqp.

GPUI 0.2.2 requires exactly Taffy 0.9.0, preventing use of Taffy 0.9.2's equivalent grid
dependency upgrade without changing GPUI. Kapsel's Cargo patch supplies this local copy;
`Cargo.lock` must resolve grid 1.0.1 from crates.io, not a locally relabeled vulnerable version.
Remove the override when the supported GPUI dependency permits a corrected upstream Taffy.

The included MIT license is the existing pinned upstream supplement in
`packaging/licenses/upstream/DioxusLabs-taffy-599b1b7d7410-LICENSE.md`.
The original published crate omitted this file; Kapsel's packager retains its attribution.
The crate's generated Cargo lockfile/cache markers are not vendored.
