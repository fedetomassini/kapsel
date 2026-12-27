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
import sys
import tomllib
from unittest import mock

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts"))
SPEC = importlib.util.spec_from_file_location("portable", ROOT / "scripts/Package-Portable.py")
portable = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(portable)
RESOURCE_SPEC = importlib.util.spec_from_file_location("resources", ROOT / "scripts/windows_resources.py")
resources = importlib.util.module_from_spec(RESOURCE_SPEC)
RESOURCE_SPEC.loader.exec_module(resources)
VERIFY_SPEC = importlib.util.spec_from_file_location("verification", ROOT / "scripts/Verify-PortableRelease.py")
verification = importlib.util.module_from_spec(VERIFY_SPEC)
VERIFY_SPEC.loader.exec_module(verification)
PUBLISH_SPEC = importlib.util.spec_from_file_location("publish", ROOT / "scripts/Publish-PortableRelease.py")
publication = importlib.util.module_from_spec(PUBLISH_SPEC)
PUBLISH_SPEC.loader.exec_module(publication)
NOTES_SPEC = importlib.util.spec_from_file_location("notes", ROOT / "scripts/Release-Notes.py")
notes = importlib.util.module_from_spec(NOTES_SPEC)
NOTES_SPEC.loader.exec_module(notes)


class PortableArchiveTests(unittest.TestCase):
    def test_layout_dependency_excludes_vulnerable_grid_versions(self):
        packages = tomllib.loads((ROOT / "Cargo.lock").read_text(encoding="utf-8"))["package"]
        grids = [package for package in packages if package["name"] == "grid"]
        # GPUI 0.3 uses a Taffy release without a separate grid crate.
        self.assertTrue({"gpui", "gpui_platform_windows", "taffy"} <= {p["name"] for p in packages})
        for package in grids:
            version = tuple(map(int, package["version"].split(".")))
            self.assertFalse((0, 17, 0) <= version <= (1, 0, 0), "CVE-2026-42199 must not return")
            self.assertTrue(package["source"].startswith("registry+"))
            self.assertRegex(package["checksum"], r"^[a-f0-9]{64}$")

    def test_notice_text_keeps_attribution_from_all_sources_and_encodings(self):
        sources = {
            "licenses/a/LICENSE": b"Copyright fixture\r\nPermission is hereby granted.\r\n",
            "licenses/b/LICENSE": "\ufeffCopyright \u00a9 fixture\n".encode(),
            "licenses/c/LICENSE": "Copyright \u00e1 fixture".encode("utf-16"),
            "licenses/c/LICENSE-BE": b"\xfe\xff" + "Copyright \u00e1 fixture".encode("utf-16-be"),
            "licenses/d/LICENSE": b"\x80\xffbinary-encoded fixture",
            "licenses/rust/COPYRIGHT.html": b"<html><body>Full attribution and permission text</body></html>",
        }
        data = portable.notice_text(sources)
        self.assertEqual(portable.notice_text(dict(reversed(list(sources.items())))), data)
        text = data.decode("utf-8")
        for name in sources:
            self.assertIn(name, text)
        self.assertIn("Copyright fixture\r\nPermission is hereby granted.", text)
        self.assertEqual(text.count("Copyright á fixture"), 2)
        self.assertIn("\x80ÿbinary-encoded fixture", text)
        self.assertIn("<html><body>Full attribution and permission text</body></html>", text)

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

    def test_publication_reads_utf8_notes_on_windows(self):
        body = "940 × 480 · Actualización"
        payload = json.dumps({"body": body}, ensure_ascii=False).encode("utf-8")
        with mock.patch("locale.getencoding", return_value="cp1252"):
            output = publication.run(sys.executable, "-c",
                                     f"import sys; sys.stdout.buffer.write({payload!r})")
        self.assertEqual(json.loads(output)["body"], body)

    def test_publication_requires_verified_remote_bytes_and_unpublished_source(self):
        with tempfile.TemporaryDirectory(prefix="kapsel-publication-") as directory:
            base = Path(directory)
            (base / "candidate.zip").write_bytes(b"archive fixture")
            (base / "candidate.zip.sha256").write_bytes(b"checksum fixture")
            release_notes = base / "notes.md"
            release_notes.write_text("Versioned changelog fixture.\n", encoding="utf-8")
            files = {"candidate.zip": b"archive fixture",
                      "candidate.zip.sha256": b"checksum fixture"}
            original = {"databaseId": 17, "isDraft": True, "tagName": "v1.6.1",
                        "body": "Versioned changelog fixture.\r\n",
                        "targetCommitish": "c" * 40,
                        "assets": [{"name": name, "state": "uploaded"} for name in files]}
            for scenario in ["valid", "valid-annotated-tag", "verification-failed", "published", "wrong-source", "wrong-tag",
                             "missing-asset", "extra-asset", "incomplete-upload",
                             "wrong-existing-tag", "missing-tag", "wrong-bytes", "wrong-checksum", "missing-download",
                             "wrong-notes", "missing-discussion", "wrong-discussion-origin",
                             "wrong-category", "wrong-discussion-notes"]:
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
                        if scenario == "verification-failed":
                            raise ValueError("Verification failed")
                        return ""
                    if command[:3] == ("gh", "release", "view"):
                        return json.dumps(release)
                    if command[:2] == ("git", "ls-remote"):
                        if scenario == "valid-annotated-tag":
                            return f"{'a' * 40}\trefs/tags/v1.6.1\n{'c' * 40}\trefs/tags/v1.6.1^{{}}\n"
                        if scenario == "missing-tag":
                            return ""
                        return f"{'d' * 40 if scenario == 'wrong-existing-tag' else 'c' * 40}\trefs/tags/v1.6.1\n"
                    if command[:3] == ("gh", "release", "download"):
                        destination = Path(command[command.index("--dir") + 1])
                        for name, data in files.items():
                            if scenario == "missing-download" and name == "candidate.zip":
                                continue
                            altered = {"wrong-bytes": "candidate.zip",
                                        "wrong-checksum": "candidate.zip.sha256"}.get(scenario)
                            (destination / name).write_bytes(b"tampered" if name == altered else data)
                        return ""
                    if command[:3] == ("gh", "api", "graphql"):
                        return json.dumps({"data": {"repository": {"discussion": {
                            "url": "https://github.com/owner/project/discussions/12",
                            "body": "Unrelated notes" if scenario == "wrong-discussion-notes" else
                                    "Versioned changelog fixture.\r\n",
                            "category": {"name": "General" if scenario == "wrong-category" else "Announcements"},
                        }}}})
                    self.assertEqual(command[:4], ("gh", "api", "--method", "PATCH"))
                    self.assertIn("repos/owner/project/releases/17", command)
                    self.assertIn("draft=false", command)
                    self.assertIn("discussion_category_name=Announcements", command)
                    return json.dumps({"draft": False, "tag_name": "v1.6.1",
                                       "html_url": "https://example.invalid/release",
                                       "discussion_url": "" if scenario == "missing-discussion" else
                                       "https://evil.test/discussions/12" if scenario == "wrong-discussion-origin" else
                                       "https://github.com/owner/project/discussions/12"})

                with self.subTest(scenario=scenario), mock.patch.object(publication, "run", side_effect=remote):
                    if scenario in {"valid", "valid-annotated-tag"}:
                        publication.publish(base, "1.6.1", "c" * 40, "owner/project", release_notes)
                        self.assertEqual(sum(command[:2] == ("gh", "api") for command in calls), 2)
                    else:
                        with self.assertRaises(ValueError):
                            publication.publish(base, "1.6.1", "c" * 40, "owner/project", release_notes)
                        if scenario in {"missing-discussion", "wrong-discussion-origin",
                                        "wrong-category", "wrong-discussion-notes"}:
                            self.assertEqual(sum(command[:4] == ("gh", "api", "--method", "PATCH")
                                                 for command in calls), 1,
                                             "Partial publication must not trigger another publish")
                        else:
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

    def test_release_checks_source_and_integrity_without_manual_approval_records(self):
        audit = {
            "version": "1.6.1", "source_commit": "c" * 40, "source_dirty": False,
            "target": "x86_64-pc-windows-msvc", "executable_sha256": "e" * 64,
            "manifest": {"manifest_count": 1, "execution_level": "asInvoker",
                         "dpi_awareness": "PerMonitorV2", "long_paths": True},
        }
        verification.validate_audit(audit, "1.6.1", "c" * 40)
        for key, value in [("source_commit", "d" * 40), ("version", "1.6.2"),
                           ("source_dirty", True), ("target", "x86_64-pc-windows-gnu"),
                           ("manifest", {})]:
            candidate = copy.deepcopy(audit)
            candidate[key] = value
            with self.assertRaises(ValueError):
                verification.validate_audit(candidate, "1.6.1", "c" * 40)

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

    def test_notice_collection_keeps_attribution_and_reports_missing_without_local_paths(self):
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
            self.assertEqual(set(files), {"licenses/crates/example-1.0.0/LICENSE-MIT",
                                         "licenses/crates/example-1.0.0/package.txt",
                                         "licenses/crates/missing-1.0.0/package.txt"})
            self.assertIn(b"Declared license: MIT", files["licenses/crates/example-1.0.0/package.txt"])
            self.assertNotIn(str(root), portable.notice_text(files).decode())


if __name__ == "__main__":
    unittest.main()
