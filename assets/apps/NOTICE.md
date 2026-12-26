# Application Logos

Most artwork comes from [SVGL](https://svgl.app/), maintained by
[pheralb/svgl](https://github.com/pheralb/svgl), under its [MIT license](LICENSE-SVGL.txt).
Logos and trademarks belong to their respective owners. SVGL's repository license does not grant
trademark rights or imply endorsement. Follow the relevant brand guidelines when redistributing.

Additional browser artwork, used for product identification:

- Floorp, LibreWolf and Mullvad Browser: [Dashboard Icons](https://github.com/homarr-labs/dashboard-icons)
  ([Apache 2.0](../../packaging/licenses/standard/Apache-2.0.txt)).
- Opera GX: [Browser Logos](https://github.com/alrra/browser-logos)
  ([repository license](LICENSE-BROWSER-LOGOS.txt)).
- Helium and Waterfox: the browsers' respective [Helium](https://github.com/imputnet/helium)
  and [Waterfox](https://github.com/WaterfoxCo/Waterfox) branding directories.
- Ungoogled Chromium: the [Flathub package](https://github.com/flathub/io.github.ungoogled_software.ungoogled_chromium)
  product logo.

`manifest.json` records exact catalog-key mappings, pinned upstream URLs, upstream and bundled
SHA-256 hashes, and brand-guideline links where SVGL supplies them. Product families share artwork
only where appropriate (Firefox/ESR, Node.js/LTS, Python versions, .NET runtimes and Visual Studio versions).
Unmatched products use a neutral initial rather than a different product's or publisher's logo.

The original paths, colors and proportions are retained. Mullvad Browser's 48 × 48 intrinsic
dimensions supply its missing viewBox. The SVG root viewport is normalized to
256 × 256 with centered aspect-ratio preservation; obsolete external DTD declarations are removed.
At runtime, the asset source replaces that default viewport for each requested size/DPI so GPUI
rasterizes directly to the display's physical pixels. The bundled 256px viewport is not a fixed
runtime texture resolution.
PowerToys' upstream SVG includes embedded raster effects; it is not entirely vector artwork.

Assets are embedded in the executable. App startup, rendering and ordinary builds make no logo
requests. See [development commands](../../docs/DEVELOPMENT.md) for offline validation and explicit
re-fetching from the pinned revision. Include this notice and license in future binary packages.
