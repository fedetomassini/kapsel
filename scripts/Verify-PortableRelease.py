"""Verify portable release integrity, source and executable resources."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import zipfile
import tempfile


def validate_audit(audit, version, source_commit):
    if audit.get("version") != version or audit.get("source_commit") != source_commit:
        raise ValueError("Artifact version/source mismatch")
    if audit.get("source_dirty") is not False:
        raise ValueError("Release artifacts must come from clean committed source")
    if audit.get("target") != "x86_64-pc-windows-msvc":
        raise ValueError("Public releases support MSVC builds only")
    manifest = audit.get("manifest", {})
    if (manifest.get("manifest_count") != 1 or manifest.get("execution_level") != "asInvoker"
            or manifest.get("dpi_awareness") != "PerMonitorV2" or manifest.get("long_paths") is not True):
        raise ValueError("Unverified executable manifest")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--directory", type=Path, required=True)
    parser.add_argument("--version", required=True)
    parser.add_argument("--source-commit", required=True)
    args = parser.parse_args()
    if not re.fullmatch(r"\d+\.\d+\.\d+", args.version):
        raise ValueError("Expected a stable semantic product version")
    files = list(args.directory.glob("*.zip"))
    if len(files) != 1:
        raise ValueError("Expected exactly one candidate ZIP")
    archive_path = files[0]
    zip_hash = hashlib.sha256(archive_path.read_bytes()).hexdigest()
    checksum = archive_path.with_suffix(".zip.sha256").read_text(encoding="ascii").strip()
    if checksum != f"{zip_hash}  {archive_path.name}":
        raise ValueError("ZIP checksum mismatch")
    with zipfile.ZipFile(archive_path) as archive:
        names = archive.namelist()
        if len(names) != len({name.casefold() for name in names}) or any(
            "\\" in name or ":" in name or ".." in name.split("/") for name in names
        ):
            raise ValueError("Unsafe or duplicate archive paths")
        roots = {name.split("/")[0] for name in names}
        if len(roots) != 1 or "" in roots or any(name.startswith("/") for name in names):
            raise ValueError("Expected one safe package root")
        root = roots.pop()
        expected = {f"{root}/{name}" for name in (
            "kapsel.exe", "kapsel.portable", "LICENSE.txt", "README.txt", "PACKAGE-AUDIT.json", "THIRD-PARTY-NOTICES.txt")}
        if set(names) != expected:
            raise ValueError("Expected six flat portable files without user data or a license tree; rebuild legacy candidates")
        if archive.testzip() is not None:
            raise ValueError("Corrupt ZIP")
        audit = json.loads(archive.read(f"{root}/PACKAGE-AUDIT.json"))
        validate_audit(audit, args.version, args.source_commit)
        if not archive.read(f"{root}/THIRD-PARTY-NOTICES.txt").strip():
            raise ValueError("Empty third-party notices")
        executable = archive.read(f"{root}/kapsel.exe")
        exe_hash = hashlib.sha256(executable).hexdigest()
        if exe_hash != audit["executable_sha256"]:
            raise ValueError("Executable checksum mismatch")
        if archive.read(f"{root}/kapsel.portable") != b"":
            raise ValueError("Invalid portable marker")
        from windows_resources import resources, validate_manifest
        with tempfile.TemporaryDirectory(prefix="kapsel-release-verify-") as directory:
            binary = Path(directory) / "kapsel.exe"
            binary.write_bytes(executable)
            entries = resources(binary)
            validate_manifest(entries)
            if not {3, 14, 16}.issubset({entry[0] for entry in entries}):
                raise ValueError("Missing icon or version resources")
    for limitation in audit.get("unverified", []):
        print(f"UNVERIFIED: {limitation}")
    print(f"EXE_SHA256: kapsel.exe {exe_hash}")
    # A lookup URL does not imply a report exists. Verification stays offline.
    print(f"VIRUSTOTAL_LOOKUP: https://www.virustotal.com/gui/file/{exe_hash}")
    print(f"RELEASE_VERIFIED: {archive_path.name} {zip_hash}")


if __name__ == "__main__":
    main()
