"""Critical packaging integrity checks; no providers or user data are touched."""
import hashlib
import importlib.util
from pathlib import Path
import tempfile
import struct
import unittest
import zipfile

ROOT = Path(__file__).resolve().parents[2]
SPEC = importlib.util.spec_from_file_location("portable", ROOT / "scripts/Package-Portable.py")
portable = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(portable)


class PortableArchiveTests(unittest.TestCase):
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
