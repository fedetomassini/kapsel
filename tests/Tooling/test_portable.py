"""Critical packaging integrity checks; no providers or user data are touched."""
import hashlib
import importlib.util
from pathlib import Path
import tempfile
import struct
import unittest
import zipfile
import copy
import json
from unittest import mock

ROOT = Path(__file__).resolve().parents[2]
SPEC = importlib.util.spec_from_file_location("portable", ROOT / "scripts/Package-Portable.py")
portable = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(portable)
RESOURCE_SPEC = importlib.util.spec_from_file_location("resources", ROOT / "scripts/windows_resources.py")
resources = importlib.util.module_from_spec(RESOURCE_SPEC)
RESOURCE_SPEC.loader.exec_module(resources)
APPROVAL_SPEC = importlib.util.spec_from_file_location("approval", ROOT / "scripts/Verify-PortableRelease.py")
approval = importlib.util.module_from_spec(APPROVAL_SPEC)
APPROVAL_SPEC.loader.exec_module(approval)
PUBLISH_SPEC = importlib.util.spec_from_file_location("publish", ROOT / "scripts/Publish-PortableRelease.py")
publication = importlib.util.module_from_spec(PUBLISH_SPEC)
PUBLISH_SPEC.loader.exec_module(publication)
NOTES_SPEC = importlib.util.spec_from_file_location("notes", ROOT / "scripts/Release-Notes.py")
notes = importlib.util.module_from_spec(NOTES_SPEC)
NOTES_SPEC.loader.exec_module(notes)


class PortableArchiveTests(unittest.TestCase):
    def test_release_notes_select_only_the_requested_dated_version_and_refuse_ambiguity(self):
        changelog = ("# Changelog\n\n## 1.6.5 - 2026-12-03\n\n### Activity\n\nNew activity.\n\n"
                     "## 1.6.1 - 2026-12-02\n\nOld packaging.\n")
        entry = notes.changelog_entry(changelog, "1.6.5")
        self.assertIn("New activity.", entry)
        self.assertNotIn("Old packaging.", entry)
        self.assertNotIn("1.6.1", entry)
        for text, version in [(changelog, "1.6.4"), (changelog + changelog, "1.6.5"),
                              (changelog.replace(" - 2026-12-03", ""), "1.6.5")]:
            with self.subTest(version=version), self.assertRaises(ValueError):
                notes.changelog_entry(text, version)

    def test_publication_requires_approval_matching_remote_bytes_and_unpublished_source(self):
        with tempfile.TemporaryDirectory(prefix="kapsel-publication-") as directory:
            base = Path(directory)
            (base / "candidate.zip").write_bytes(b"archive fixture")
            (base / "candidate.zip.sha256").write_bytes(b"checksum fixture")
            record = base / "approval.json"
            record.write_bytes(b"approval fixture")
            release_notes = base / "notes.md"
            release_notes.write_text("Versioned changelog fixture.\n", encoding="utf-8")
            files = {"candidate.zip": b"archive fixture",
                     "candidate.zip.sha256": b"checksum fixture",
                     "RELEASE-APPROVAL.json": b"approval fixture"}
            original = {"databaseId": 17, "isDraft": True, "tagName": "v1.6.1",
                        "body": "Versioned changelog fixture.\r\n",
                        "targetCommitish": "c" * 40,
                        "assets": [{"name": name, "state": "uploaded"} for name in files]}
            for scenario in ["valid", "valid-annotated-tag", "approval-failed", "published", "wrong-source", "wrong-tag",
                             "missing-asset", "extra-asset", "incomplete-upload",
                             "wrong-existing-tag", "wrong-bytes", "wrong-checksum", "wrong-approval", "missing-download",
                             "wrong-notes"]:
                release = copy.deepcopy(original)
                calls = []
                if scenario == "published":
                    release["isDraft"] = False
                if scenario == "wrong-notes":
                    release["body"] = "Changelog from a different release."
                if scenario == "wrong-source":
                    release["targetCommitish"] = "d" * 40
                if scenario == "wrong-tag":
                    release["tagName"] = "v1.6.2"
                if scenario == "missing-asset":
                    release["assets"].pop()
                if scenario == "extra-asset":
                    release["assets"].append({"name": "unreviewed.exe", "state": "uploaded"})
                if scenario == "incomplete-upload":
                    release["assets"][0]["state"] = "new"

                def remote(*command):
                    calls.append(command)
                    if "Verify-PortableRelease.py" in command[1]:
                        if scenario == "approval-failed":
                            raise ValueError("Approval refused")
                        return ""
                    if command[:3] == ("gh", "release", "view"):
                        return json.dumps(release)
                    if command[:2] == ("git", "ls-remote"):
                        if scenario == "valid-annotated-tag":
                            return f"{'a' * 40}\trefs/tags/v1.6.1\n{'c' * 40}\trefs/tags/v1.6.1^{{}}\n"
                        return f"{'d' * 40}\trefs/tags/v1.6.1\n" if scenario == "wrong-existing-tag" else ""
                    if command[:3] == ("gh", "release", "download"):
                        destination = Path(command[command.index("--dir") + 1])
                        for name, data in files.items():
                            if scenario == "missing-download" and name == "RELEASE-APPROVAL.json":
                                continue
                            altered = {"wrong-bytes": "candidate.zip",
                                       "wrong-checksum": "candidate.zip.sha256",
                                       "wrong-approval": "RELEASE-APPROVAL.json"}.get(scenario)
                            (destination / name).write_bytes(b"tampered" if name == altered else data)
                        return ""
                    self.assertEqual(command[:4], ("gh", "api", "--method", "PATCH"))
                    self.assertIn("repos/owner/project/releases/17", command)
                    self.assertIn("draft=false", command)
                    return json.dumps({"draft": False, "tag_name": "v1.6.1",
                                       "html_url": "https://example.invalid/release"})

                with self.subTest(scenario=scenario), mock.patch.object(publication, "run", side_effect=remote):
                    if scenario in {"valid", "valid-annotated-tag"}:
                        publication.publish(base, record, "1.6.1", "c" * 40, "owner/project", release_notes)
                        self.assertEqual(sum(command[:2] == ("gh", "api") for command in calls), 1)
                    else:
                        with self.assertRaises(ValueError):
                            publication.publish(base, record, "1.6.1", "c" * 40, "owner/project", release_notes)
                        self.assertFalse(any(command[:2] == ("gh", "api") for command in calls),
                                         "A rejected draft must never be published")

    def test_manifest_preserves_required_settings_and_rejects_admin_or_duplicates(self):
        manifest = (ROOT / "packaging/kapsel.manifest").read_bytes()
        resources.validate_manifest([(24, 1, 1033, manifest)])
        for altered in [manifest.replace(b'asInvoker', b'requireAdministrator'),
                        manifest.replace(b'PerMonitorV2', b'System'),
                        manifest.replace(b'<longPathAware ', b'<wrongSetting ').replace(b'</longPathAware>', b'</wrongSetting>')]:
            with self.assertRaises(ValueError):
                resources.validate_manifest([(24, 1, 1033, altered)])
        with self.assertRaises(ValueError):
            resources.validate_manifest([(24, 1, 1033, manifest), (24, 1, 1033, manifest)])

    def test_supplements_are_checksum_verified_and_cannot_escape_the_license_directory(self):
        original_root = portable.ROOT
        with tempfile.TemporaryDirectory(prefix="kapsel-supplements-") as directory:
            portable.ROOT = Path(directory)
            base = portable.ROOT / "packaging/licenses"
            base.mkdir(parents=True)
            (base / "license.txt").write_bytes(b"license fixture")
            metadata = {"resolve": {"root": "kapsel"}, "packages": []}
            supplement = {"files": [{"file": "license.txt", "sha256": "0" * 64, "packages": []}]}
            try:
                with self.assertRaises(ValueError):
                    portable.collect_notices(metadata, supplement)
                supplement["files"][0]["file"] = "../../outside.txt"
                with self.assertRaises(ValueError):
                    portable.collect_notices(metadata, supplement)
            finally:
                portable.ROOT = original_root

    def test_release_gate_requires_exact_clean_machine_evidence_and_every_review(self):
        audit = {
            "version": "1.6.1", "source_commit": "c" * 40, "source_dirty": False,
            "target": "x86_64-pc-windows-msvc", "executable_sha256": "e" * 64,
            "missing_crate_notice_files": [], "license_reviews": [{"packages": ["example-1.0.0"]}],
            "unknown_license_expressions": [],
            "manifest": {"manifest_count": 1, "execution_level": "asInvoker",
                         "dpi_awareness": "PerMonitorV2", "long_paths": True},
        }
        evidence = {
            "schema": 1, "passed": True, "zip_sha256": "a" * 64,
            "executable_sha256": "e" * 64, "version": "1.6.1",
            "elevated": False, "clean_machine_declared": True, "windows_build": 26100,
            "architecture": "x64", "product_type": 1,
            "environment_description": "Fresh disposable Windows 11 VM test fixture",
            "checks": ["checksum", "metadata", "CLI-no-writes", "system-only-PATH", "GUI-startup",
                       "normal-close-save", "restart", "relocation", "portable-isolation"],
            "loaded_modules": ["%WINDOWS%\\System32\\kernel32.dll"],
        }
        approved = {
            "schema": 1, "version": "1.6.1", "source_commit": "c" * 40,
            "zip_sha256": "a" * 64, "executable_sha256": "e" * 64,
            "review": {"native_runtime": True, "artwork_redistribution": True,
                       "compiler_runtime_licenses": True, "dependency_license_policy": True,
                       "supplemental_license_packages": ["example-1.0.0"],
                       "supplemental_license_evidence": {"example-1.0.0": {
                           "source": "https://example.invalid/license",
                           "decision": "Test fixture reviewed declaration, not a real release approval."
                       }}},
            "clean_machine_report": evidence,
        }
        approval.validate_approval(audit, approved, "a" * 64, "1.6.1")
        invalid = []
        for key, value in [("zip_sha256", "b" * 64), ("passed", False), ("elevated", True),
                           ("elevated", 0), ("clean_machine_declared", False), ("checks", [])]:
            candidate = copy.deepcopy(approved)
            candidate["clean_machine_report"][key] = value
            invalid.append(candidate)
        candidate = copy.deepcopy(approved)
        candidate["review"]["supplemental_license_packages"] = []
        invalid.append(candidate)
        candidate = copy.deepcopy(approved)
        candidate["review"]["native_runtime"] = False
        invalid.append(candidate)
        for candidate in invalid:
            with self.assertRaises(ValueError):
                approval.validate_approval(audit, candidate, "a" * 64, "1.6.1")
        for key, value in [("source_dirty", True), ("target", "x86_64-pc-windows-gnu"),
                           ("missing_crate_notice_files", ["missing"]), ("manifest", {}),
                           ("unknown_license_expressions", ["GPL-3.0-only"])]:
            candidate = copy.deepcopy(audit)
            candidate[key] = value
            with self.assertRaises(ValueError):
                approval.validate_approval(candidate, approved, "a" * 64, "1.6.1")

    def test_pe_imports_use_section_addresses_and_reject_wrong_architecture(self):
        data = bytearray(0x400)
        data[:2] = b"MZ"
        struct.pack_into("<I", data, 0x3c, 0x80)
        data[0x80:0x84] = b"PE\0\0"
        struct.pack_into("<HH", data, 0x84, 0x8664, 1)
        struct.pack_into("<H", data, 0x94, 240)
        struct.pack_into("<H", data, 0x98, 0x20b)
        struct.pack_into("<II", data, 0x98 + 120, 0x1000, 40)
        struct.pack_into("<IIII", data, 0x188 + 8, 0x200, 0x1000, 0x200, 0x200)
        struct.pack_into("<IIIII", data, 0x200, 0, 0, 0, 0x1050, 0)
        data[0x250:0x25d] = b"KERNEL32.dll\0"
        with tempfile.TemporaryDirectory(prefix="kapsel-pe-") as directory:
            binary = Path(directory) / "fixture.exe"
            binary.write_bytes(data)
            self.assertEqual(portable.pe_imports(binary), ["kernel32.dll"])
            struct.pack_into("<H", data, 0x84, 0x14c)
            binary.write_bytes(data)
            with self.assertRaises(ValueError):
                portable.pe_imports(binary)

    def test_archive_is_allowlisted_verified_and_never_overwrites(self):
        with tempfile.TemporaryDirectory(prefix="kapsel-package-") as directory:
            root = Path(directory)
            (root / "preferences.json").write_text("private fixture")
            output = root / "candidate.zip"
            files = {"kapsel.exe": b"test-only fixture", "kapsel.portable": b"", "LICENSE.txt": b"license"}
            digest = portable.write_archive(output, "kapsel-test", files)
            with zipfile.ZipFile(output) as archive:
                self.assertEqual(set(archive.namelist()), {f"kapsel-test/{name}" for name in files})
                self.assertNotIn("Data/preferences.json", archive.namelist())
                self.assertEqual(archive.read("kapsel-test/kapsel.portable"), b"")
            self.assertEqual(digest, hashlib.sha256(output.read_bytes()).hexdigest())
            self.assertEqual(output.with_suffix(".zip.sha256").read_text(), f"{digest}  candidate.zip\n")
            before = output.read_bytes()
            with self.assertRaises(ValueError):
                portable.write_archive(output, "kapsel-test", files)
            self.assertEqual(before, output.read_bytes())

    def test_archive_rejects_unsafe_paths_before_writing(self):
        with tempfile.TemporaryDirectory(prefix="kapsel-package-") as directory:
            for path in ["../secret", "/absolute", "C:/secret", "a/../../secret", "a\\secret"]:
                output = Path(directory) / "unsafe.zip"
                with self.assertRaises(ValueError):
                    portable.write_archive(output, "kapsel-test", {path: b"bad"})
                self.assertFalse(output.exists())

    def test_notice_inventory_keeps_text_and_reports_missing_without_local_paths(self):
        with tempfile.TemporaryDirectory(prefix="kapsel-notices-") as directory:
            root = Path(directory)
            source = root / "example"
            source.mkdir()
            (source / "LICENSE-MIT").write_text("license fixture")
            (source / "private.rs").write_text("not a notice")
            missing = root / "missing"
            missing.mkdir()
            metadata = {"resolve": {"root": "kapsel"}, "packages": [
                {"id": "kapsel", "name": "kapsel", "version": "1.0.0"},
                {"id": "example", "name": "example", "version": "1.0.0",
                 "manifest_path": str(source / "Cargo.toml"), "license": "MIT",
                 "source": "registry", "repository": None},
                {"id": "missing", "name": "missing", "version": "1.0.0",
                 "manifest_path": str(missing / "Cargo.toml"), "license": "MIT",
                 "source": "registry", "repository": None},
            ]}
            files, unresolved = portable.collect_notices(metadata)
            self.assertEqual(unresolved, ["missing-1.0.0"])
            self.assertEqual(set(files), {"licenses/crates/example-1.0.0/LICENSE-MIT", "licenses/dependencies.json"})
            self.assertNotIn(str(root), files["licenses/dependencies.json"].decode())


if __name__ == "__main__":
    unittest.main()
