# Development

## Prerequisites

- Windows 10/11 with a recent stable native compiler toolchain and Cargo.
- Recommended Windows target: MSVC, Visual Studio Build Tools with Desktop development with C++,
  and a Windows SDK.
- Node.js 24+ for repository tooling only. No npm dependencies or install step.
- winget or Chocolatey for deliberate manual package testing, not automated tests.

No prerequisite or provider is installed automatically. Compilation creates local ignored output;
it does not create an installer or publish anything.

## Commands

| Command | Purpose |
| --- | --- |
| `npm start`, `npm run dev`, `npm run app` | Open the native desktop app |
| `npm run help`, `npm run version` | CLI information without opening a window |
| `npm test` | Headless deterministic tests |
| `npm run validate` | Check all native targets |
| `npm run analyze` | Clippy, denying warnings in application code |
| `npm run test:tooling` | Documentation tooling regressions |
| `npm run catalog:lint` | Validate catalog authoring fields |
| `npm run docs:catalog` | Generate .github/CATALOG.md |
| `npm run docs:catalog:check` | Check generated catalog drift |
| `npm run docs:check` | Check local links and version agreement |
| `npm run check` | Source and documentation gates |

For selected app proposals, the manual **Catalog candidate review** workflow collects read-only
provider evidence. See [its scope and limits](CATALOG.md#candidate-workflow-scope); it does not run installers.
Its offline regressions are included in `npm run test:portable` alongside the existing Python tooling tests.

Compile/link the desktop app with `cargo build --locked --bin kapsel`.
Build the production executable with `cargo build --locked --release --bin kapsel`.
GPUI's release shader compilation also requires Windows SDK `fxc.exe` on PATH or configured through
`GPUI_FXC_PATH`.
Windows desktop builds embed `assets/kapsel.ico` using `windres` on GNU or Windows SDK `rc.exe`
on MSVC. Put the matching resource compiler on PATH, or set `RC` to its executable path.
No resource compiler is needed for headless tests. The build embeds icon and VERSIONINFO metadata:
product/description/author/version come from Cargo; copyright comes from LICENSE.
This metadata does not sign the executable or establish a verified publisher.
Formatting is checked with `cargo fmt --all -- --check`.
`scripts/Validate-Documentation.mjs` checks local Markdown links, anchors, canonical document
locations and product-version agreement using Node built-ins.

## Workflow

Preserve data compatibility and stable catalog keys. Add tests for critical rules and parsing.
Name working branches only after the target version (`1.6.7`, not `feat/1.6.7` or a task description).
Commit `Cargo.lock` with dependency changes; desktop and headless commands use `--locked`.
Keep generated `target` output and private `.local` notes/captures out of Git.
Do not commit compiler output. Unsigned production executables are allowed under the
[distribution policy](DISTRIBUTION.md); pushing a version tag publishes the release.
See [Testing](TESTING.md) for desktop limitations and simulated-provider checks.

## Assets

`assets/branding/original.png` is the approved source. `assets/logo.png` is the transparent mark
embedded in the app; `assets/kapsel.ico` supplies native Windows icon sizes. Regenerate them only
when needed with `python scripts/Prepare-Brand.py` (optional Pillow tooling, not an app dependency).
Keep the original and bundled third-party assets/notices. Shortcuts to the executable use its icon;
shortcuts to `kapsel.cmd` require selecting the ICO explicitly.
JetBrains Mono is used only if already installed; no font is downloaded automatically.
Interface icons live in `assets/ui`: a small pinned Lucide SVG selection with its upstream license
and provenance. `rust/src/brand/icons.rs` supplies typed paths and embedded bytes to the existing
GPUI icon/button renderer. Monochrome masks inherit control colors; text labels remain visible.
These are separate from full-color application logos and require no additional crate or icon font.
The portable packager includes the Lucide notice/license in the plain third-party document.
Kapsel's approved mark remains the original PNG-derived white artwork, not a claimed vector redraw.
Title-bar/sidebar variants are resized on demand to the current device-pixel dimensions with
Lanczos filtering of alpha coverage; white RGB is preserved to avoid dark transparent-edge halos.
GPUI caches each physical-size variant. The `image` crate already used by GPUI is also declared
directly for this desktop-only resizing; no new third-party package is introduced.

Application logos live in `assets/apps` with a pinned SVGL provenance manifest and license/notice.
Mappings use stable catalog keys without changing the catalog or preferences. The executable embeds
the SVGs and renders full-color logos offline; unmatched apps use neutral initials. Current coverage
is 67/255 applications (61 distinct SVGs). Shared product-family artwork is explicit in the manifest.
For rendering, the asset source adjusts each SVG viewport to its device-pixel size using the window's
current DPI. It compensates for GPUI 0.2.2's 2× SVG rasterization before decoding, rather than reducing
a fixed large bitmap. GPUI caches the resulting resource by artwork and physical size; a DPI change
selects a matching raster without changing the logo's logical UI size or colors.

- `npm run icons:check`: offline hashes, safe SVGs, mappings and generated Rust consistency.
- `npm run icons:write`: regenerate `rust/src/brand/apps.rs` from reviewed local assets/manifest.
- `npm run icons:fetch`: explicitly re-download from the pinned upstream commit, verify source
  hashes, normalize the viewport and regenerate the Rust table. Not part of normal builds/checks.

Review source/brand guidance and update source/bundled hashes when adding artwork. Do not infer
logos from domains or fuzzy names. See the [logo notice](../assets/apps/NOTICE.md).

No reproducible native performance baseline is established. Measure startup, filtering, rendering
and background work separately with compiler/profile, hardware, DPI and dataset context before
making performance claims.

## Layout Dependency Security Patch

GPUI 0.2.2 pins Taffy to exactly 0.9.0. The Cargo override in `vendor/taffy` retains its upstream
implementation but selects fixed `grid 1.0.1`, following the dependency change available in Taffy 0.9.2.
See [patch provenance](../vendor/taffy/NOTICE-KAPSEL.md); the license and patch notice are collected by
the portable packager. Do not restore vulnerable grid 0.17.0 through 1.0.0 to avoid this override.
Remove the override once a supported GPUI upgrade permits a corrected upstream dependency.
