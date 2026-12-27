# Application Logos

The catalog includes artwork from [SVGL](https://svgl.app/), maintained by
[pheralb/svgl](https://github.com/pheralb/svgl), under its [MIT license](LICENSE-SVGL.txt).
Logos and trademarks belong to their respective owners. SVGL's repository license does not grant
trademark rights or imply endorsement. Follow the relevant brand guidelines when redistributing.

Additional artwork, used for product identification:

- Floorp, LibreWolf, Mullvad Browser and 46 additional SVGs including 7-Zip, Audacity,
  JetBrains Toolbox, Signal and VirtualBox: [Dashboard Icons](https://github.com/homarr-labs/dashboard-icons)
  ([Apache 2.0](../../packaging/licenses/standard/Apache-2.0.txt)). See the manifest for each source.
- Opera GX: [Browser Logos](https://github.com/alrra/browser-logos)
  ([repository license](LICENSE-BROWSER-LOGOS.txt)).
- Helium and Waterfox: the browsers' respective [Helium](https://github.com/imputnet/helium)
  and [Waterfox](https://github.com/WaterfoxCo/Waterfox) branding directories.
- Ungoogled Chromium: the [Flathub package](https://github.com/flathub/io.github.ungoogled_software.ungoogled_chromium)
  product logo.
- CMake, DBeaver, FileZilla, GoLand, Inkscape and Insomnia: [Devicon](https://github.com/devicons/devicon) (MIT).
- LocalSend and Notepad++: [selfh.st/icons](https://github.com/selfhst/icons) by selfh.st
  ([CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)).
- AutoHotkey, itch.io, iTunes, Krita and Wireshark: [Simple Icons](https://github.com/simple-icons/simple-icons)
  (CC0 collection). The monochrome paths use the corresponding hex values from
  [the pinned color data](https://github.com/simple-icons/simple-icons/blob/a338307deef6e0736d05b83bc93573210a267ba7/data/simple-icons.json).
- Rustup uses the Rust logo displayed on [rustup.rs](https://rustup.rs/), credited to
  [the Rust Project](https://github.com/rust-lang/rust-artwork/blob/7b54b6689dc310db2f301d7bcda847f016bd447c/logo/README.md)
  under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
- NanaZip: artwork by Shomnipotence ([CC BY-ND 4.0](https://creativecommons.org/licenses/by-nd/4.0/)).
  RustRover is a JetBrains s.r.o. trademark. Betterbird artwork is from the Betterbird Project.
- VLC: [VectorLogoZone](https://www.vectorlogo.zone/logos/videolan_vlc/). Discord Canary:
  [Flathub](https://github.com/flathub/com.discordapp.DiscordCanary). Other project graphics
  are credited through their exact repository or publisher URLs in the manifest.

See [additional notices](ADDITIONAL-NOTICES.txt) for the repository terms and individual credits.
The portable notices include the manifest and editable SVG sources for the GPL, LGPL and MPL
projects listed there. The originating projects retain their own licenses.

`manifest.json` records exact catalog-key mappings, pinned upstream URLs, upstream and bundled
SHA-256 hashes, and brand-guideline links where SVGL supplies them. Nilesoft Shell and System
Informer use exact publisher URLs pinned by content hash. Product families share artwork
only where appropriate (Firefox/ESR, Node.js/LTS, Python versions, .NET runtimes and Visual Studio versions).
Unmatched products use a neutral initial rather than a different product's or publisher's logo.

The original paths, colors and proportions are retained. Mullvad Browser's 48 × 48 intrinsic
dimensions supply its missing viewBox. The SVG root viewport is normalized to
256 × 256 with centered aspect-ratio preservation; obsolete external DTD declarations are removed.
At runtime, the asset source replaces that default viewport for each requested size/DPI so GPUI
rasterizes directly to the display's physical pixels. The bundled 256px viewport is not a fixed
runtime texture resolution.
For the 2026-12-26 additions, the GlazeWM viewport selects the symbol to the left of its
wordmark. Local editor paths and WezTerm selection metadata are omitted. The upstream
PowerToys and QuickLook SVGs contain raster elements. The System Informer and mRemoteNG
SVGs embed the publishers' 128px and 256px PNGs, respectively.

Assets are embedded in the executable. App startup, rendering and ordinary builds make no logo
requests. See [development commands](../../docs/DEVELOPMENT.md) for offline validation and explicit
re-fetching from pinned sources. Include these notices and licenses in future binary packages.
