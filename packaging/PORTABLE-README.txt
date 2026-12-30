Kapsel - Windows x64 portable (unsigned)
====================================================================

Extract the ENTIRE ZIP into a private, writable folder before running kapsel.exe.
Prefer a short path; the archive contains one kapsel-<version> folder.
Do not run it from inside the ZIP. Initial validation targets Windows 11 x64;
clean-machine compatibility has not yet been certified.
No Node.js, Python or Rust toolchain should be needed to run the application.

Keep the empty kapsel.portable marker beside kapsel.exe. Its presence selects:
  Data/preferences.json
  Data/update-settings.json
  Data/Logs/
These paths are relative to the executable, never the working directory.
Data is created as needed and is NOT included in a fresh package.
Portable mode takes precedence over KAPSEL_DATA_DIRECTORY. Existing LOCALAPPDATA
preferences/logs are not copied, migrated, deleted or used in this mode.
If Data cannot be written, saving fails visibly; no fallback directory is used.
Keep your folder private and do not run an untrusted copy as administrator.

Without the marker, Kapsel uses its normal per-user LOCALAPPDATA storage.
Back up Data before replacing/updating the application; extract a new version
to a separate folder and copy your backed-up Data deliberately. Never share
a ZIP containing your own Data. Closing normally saves favorites/settings;
forced termination or Close without saving discards pending edits.

Portable applies to Kapsel, NOT to the applications managed by winget/Chocolatey.
Providers must already be installed/configured separately. Kapsel does not
bundle them or install them automatically. Provider downloads, caches, installed
applications, elevation and temporary system files are outside this Data folder.

This build is unsigned. Windows SmartScreen or enterprise policy may block
execution. Do not disable Defender, SmartScreen or enterprise protections.
The adjacent ZIP SHA-256 file verifies integrity against a trusted reference,
not publisher identity or absence of malware.

PACKAGE-AUDIT.json records checks and unresolved reviews at build time. License
texts and provenance are consolidated in THIRD-PARTY-NOTICES.txt, including
exceptional published declarations. Open it with a text viewer.
No license directory is generated at startup. This is a plain attribution
document, not a separate archive or licensing approval system.
Download the complete ZIP from the official GitHub Releases page.
Settings > Updates controls Kapsel release checks: every launch (default),
daily, weekly or manual. Downloads and applying an update require confirmation.
Settings > General controls the separate startup scan for installed packages.
No silent installation, shortcuts, PATH registration or installer is provided.

Documentation and support: https://github.com/fedetomassini/kapsel
