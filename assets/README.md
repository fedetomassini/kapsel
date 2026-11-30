# Assets

- `branding/original.png`: approved white-on-black source, preserved without modification.
- `logo.png`: transparent white symbol derived from the approved source, cropped and centered.
- `kapsel.ico`: white symbol on a rounded charcoal plate for light/dark desktops, with
  16, 20, 24, 32, 40, 48, 64, 128 and 256 px representations.
- `fonts`: local icon font and accompanying asset files.

JetBrains Mono is preferred if already installed and is not bundled. Font loading has no network
dependency. Historical repository screenshots are under `.github/assets`; they do not establish
the current appearance.

The app embeds the PNG; the native build embeds ICO resource 1 for Explorer, window/taskbar and
shortcuts targeting the executable. A shortcut to `kapsel.cmd` needs its icon selected explicitly.
Asset regeneration is optional via `python scripts/Prepare-Brand.py` with Pillow; Pillow is not an app/build
dependency. The source is not a vector; no redrawn SVG is claimed.

Record new asset sources/licenses alongside the asset, preserve
the applicable notices and verify release inclusion. Do not replace binary assets during an unrelated
documentation or code change.
