"""Verify a candidate against explicit, maintainer-reviewed approval before release preparation."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import zipfile
import tempfile


def validate_approval(audit, approval, zip_hash, version):
    if approval.get("schema") != 1 or audit.get("version") != version or approval.get("version") != version:
        raise ValueError("Approval schema/product version mismatch")
    for key, expected in [("zip_sha256", zip_hash), ("executable_sha256", audit["executable_sha256"]),
                          ("source_commit", audit["source_commit"])]:
        if approval.get(key) != expected:
            raise ValueError(f"Approval does not match {key}")
    if audit.get("source_dirty") is not False:
        raise ValueError("Release artifacts must come from clean committed source")
    if audit.get("target") != "x86_64-pc-windows-msvc":
        raise ValueError("Public release approval currently supports MSVC builds only")
    if not isinstance(audit.get("missing_crate_notice_files"), list) or audit["missing_crate_notice_files"]:
        raise ValueError("Missing third-party notice files")
    if not isinstance(audit.get("unknown_license_expressions"), list) or audit["unknown_license_expressions"]:
        raise ValueError("Dependency license expressions outside the reviewed policy")
    manifest = audit.get("manifest", {})
    if (manifest.get("manifest_count") != 1 or manifest.get("execution_level") != "asInvoker"
            or manifest.get("dpi_awareness") != "PerMonitorV2" or manifest.get("long_paths") is not True):
        raise ValueError("Unverified executable manifest")
    review = approval.get("review", {})
    for key in ["native_runtime", "artwork_redistribution", "compiler_runtime_licenses", "dependency_license_policy"]:
        if review.get(key) is not True:
            raise ValueError(f"Maintainer review required: {key}")
    pending = {key for item in audit.get("license_reviews", []) for key in item["packages"]}
    if set(review.get("supplemental_license_packages", [])) != pending:
        raise ValueError("Every exceptional license declaration needs explicit review")
    evidence = review.get("supplemental_license_evidence", {})
    for package in pending:
        item = evidence.get(package, {})
        if (not isinstance(item.get("source"), str) or not item["source"].startswith("https://")
                or not isinstance(item.get("decision"), str) or len(item["decision"].strip()) < 30):
            raise ValueError(f"Source and reasoned license resolution required: {package}")
    report = approval.get("clean_machine_report", {})
    for key, expected in [("schema", 1), ("passed", True), ("zip_sha256", zip_hash),
                          ("executable_sha256", audit["executable_sha256"]), ("version", version),
                          ("architecture", "x64"), ("product_type", 1),
                          ("elevated", False), ("clean_machine_declared", True)]:
        if type(report.get(key)) is not type(expected) or report.get(key) != expected:
            raise ValueError(f"Clean-machine evidence mismatch: {key}")
    if type(report.get("windows_build")) is not int or report["windows_build"] < 22000:
        raise ValueError("Windows 11 evidence is required")
    if not isinstance(report.get("environment_description"), str) or len(report["environment_description"].strip()) < 10:
        raise ValueError("Clean OS image provenance must be described without personal identifiers")
    required = {"checksum", "metadata", "CLI-no-writes", "system-only-PATH", "GUI-startup",
                "normal-close-save", "restart", "relocation", "portable-isolation"}
    if not required.issubset(set(report.get("checks", []))) or not report.get("loaded_modules"):
        raise ValueError("Clean-machine report is incomplete")
    if not all(isinstance(path, str) and path.startswith(("%WINDOWS%\\", "%PACKAGE%\\"))
               for path in report["loaded_modules"]):
        raise ValueError("Unexpected runtime module location in clean-machine evidence")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--directory", type=Path, required=True)
    parser.add_argument("--approval", type=Path, required=True)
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
        if any(name.startswith(f"{root}/Data/") for name in names):
            raise ValueError("A release must not contain user data")
        if archive.testzip() is not None:
            raise ValueError("Corrupt ZIP")
        audit = json.loads(archive.read(f"{root}/PACKAGE-AUDIT.json"))
        if audit["source_commit"] != args.source_commit:
            raise ValueError("Artifact source differs from the trusted workflow run")
        executable = archive.read(f"{root}/kapsel.exe")
        if hashlib.sha256(executable).hexdigest() != audit["executable_sha256"]:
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
    approval = json.loads(args.approval.read_text(encoding="utf-8"))
    validate_approval(audit, approval, zip_hash, args.version)
    print(f"RELEASE_APPROVAL_VERIFIED: {archive_path.name} {zip_hash}")


if __name__ == "__main__":
    main()
