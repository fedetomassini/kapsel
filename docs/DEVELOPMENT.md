# Development

## Prerequisites

- Windows 10/11 with a recent stable native compiler toolchain and Cargo.
- Recommended Windows target: MSVC, Visual Studio Build Tools with Desktop development with C++,
  and a Windows SDK.
- Node.js 24+ for repository tooling only. No npm dependencies or install step.
- winget or Chocolatey for deliberate manual package testing, not automated tests.

No prerequisite or provider is installed automatically. Source-only compilation creates local
ignored output; it does not build a distributable installer.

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

Compile/link the desktop app with `cargo build --locked --bin kapsel`.
Windows desktop builds embed `assets/kapsel.ico` using `windres` on GNU or Windows SDK `rc.exe`
on MSVC. Put the matching resource compiler on PATH, or set `RC` to its executable path.
No resource compiler is needed for headless tests.
Formatting is checked with `cargo fmt --all -- --check`.
`scripts/Validate-Documentation.mjs` checks local Markdown links, anchors, canonical document
locations and product-version agreement using Node built-ins.

## Workflow

Preserve data compatibility and stable catalog keys. Add tests for critical rules and parsing.
Commit `Cargo.lock` with dependency changes; desktop and headless commands use `--locked`.
Keep generated `target` output and private `.local` notes/captures out of Git.
Never upload unsigned artifacts.
See [Testing](TESTING.md) for desktop limitations and simulated-provider checks.
