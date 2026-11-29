# Distribution

Kapsel is source-only while signed distribution is unavailable.
Run from a checkout using `npm start` or `kapsel.cmd`; local compilation is required.

There is no executable/ZIP/installer packaging workflow, release builder, checksum publication,
self-update or per-user PATH installer. Local ignored compiler output is not a distributed product.
Do not publish unsigned development binaries.

Keep versions in `package.json` and `Cargo.toml` equal; documentation checks reject drift.
Before introducing distribution, define signing, verification, third-party notices and clean-machine
testing together. Signing does not replace provider safety checks or user confirmation.
