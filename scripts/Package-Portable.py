"""Build an explicitly local portable candidate. Uses only Python's standard library and Cargo."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import struct
import subprocess
import tomllib
import zipfile

ROOT = Path(__file__).resolve().parent.parent
SYSTEM_DLLS = {
    "kernel32.dll", "ntdll.dll", "advapi32.dll", "user32.dll", "userenv.dll",
    "ws2_32.dll", "bcrypt.dll", "bcryptprimitives.dll", "comctl32.dll", "d3d11.dll",
    "dcomp.dll", "dwmapi.dll", "dwrite.dll", "dxgi.dll", "gdi32.dll", "icuuc.dll",
    "imm32.dll", "ole32.dll", "oleaut32.dll", "propsys.dll", "shell32.dll",
    "ktmw32.dll", "crypt32.dll", "ncrypt.dll", "secur32.dll", "msvcrt.dll",
    "ucrtbase.dll", "shcore.dll", "shlwapi.dll", "version.dll", "winmm.dll",
}
NOTICE_NAME = re.compile(r"^(licen[cs]e|copying|notice|copyright)(?:[._-].*)?$", re.I)


def command(*args):
    return subprocess.check_output(args, cwd=ROOT, encoding="utf-8")


def pe_imports(binary):
    """Read direct PE imports without loading DLLs or trusting developer PATH resolution."""
    data = binary.read_bytes()
    if data[:2] != b"MZ":
        raise ValueError("Not a Windows executable")
    pe = struct.unpack_from("<I", data, 0x3c)[0]
    if data[pe:pe + 4] != b"PE\0\0":
        raise ValueError("Invalid PE signature")
    machine, sections = struct.unpack_from("<HH", data, pe + 4)
    optional_size = struct.unpack_from("<H", data, pe + 20)[0]
    optional = pe + 24
    if machine != 0x8664 or struct.unpack_from("<H", data, optional)[0] != 0x20b:
        raise ValueError("Only Windows x64 PE32+ executables are supported")
    table = optional + optional_size

    def offset(rva):
        for i in range(sections):
            entry = table + i * 40
            size, address, raw_size, raw = struct.unpack_from("<IIII", data, entry + 8)
            if address <= rva < address + max(size, raw_size):
                result = raw + rva - address
                if result >= len(data):
                    break
                return result
        raise ValueError("Invalid PE import address")

    imports, size = struct.unpack_from("<II", data, optional + 120)
    if not imports:
        return []
    names = set()
    start = offset(imports)
    for position in range(start, start + size, 20):
        descriptor = struct.unpack_from("<IIIII", data, position)
        if not any(descriptor):
            break
        name = offset(descriptor[3])
        end = data.find(b"\0", name, name + 256)
        if end < 0:
            raise ValueError("Invalid PE import name")
        names.add(data[name:end].decode("ascii").lower())
    else:
        raise ValueError("Unterminated PE import table")
    return sorted(names)


def write_archive(output, name, files):
    """Allowlisted bytes only: no recursive repository, target or user-directory copies."""
    if not re.fullmatch(r"[A-Za-z0-9_+-][A-Za-z0-9_.+-]*", name):
        raise ValueError("Unsafe archive root name")
    if output.exists() or output.with_suffix(".zip.sha256").exists():
        raise ValueError("Output already exists; choose a new output directory")
    for path in files:
        if not re.fullmatch(r"[A-Za-z0-9_./+ -]+", path) or any(
            part in ("", ".", "..") for part in path.split("/")
        ):
            raise ValueError(f"Unsafe archive path: {path}")
    output.parent.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(output, "x", compression=zipfile.ZIP_DEFLATED, compresslevel=9) as archive:
        for path, content in sorted(files.items()):
            info = zipfile.ZipInfo(f"{name}/{path}", date_time=(2026, 1, 1, 0, 0, 0))
            info.compress_type = zipfile.ZIP_DEFLATED
            info.external_attr = 0o100644 << 16
            archive.writestr(info, content)
    with zipfile.ZipFile(output) as archive:
        if archive.testzip() is not None:
            raise ValueError("Archive CRC verification failed")
        for path, content in files.items():
            if archive.read(f"{name}/{path}") != content:
                raise ValueError("Archive content verification failed")
    digest = hashlib.sha256(output.read_bytes()).hexdigest()
    checksum = output.with_suffix(".zip.sha256")
    with checksum.open("x", encoding="ascii", newline="\n") as file:
        file.write(f"{digest}  {output.name}\n")
    return digest


def collect_notices(metadata):
    files = {}
    inventory = []
    missing = []
    root_id = metadata["resolve"]["root"]
    for package in sorted(metadata["packages"], key=lambda p: (p["name"], p["version"])):
        if package["id"] == root_id:
            continue
        identity = f'{package["name"]}-{package["version"]}'
        source = Path(package["manifest_path"]).parent
        notices = []
        # Conservatively include nested license/notice texts, including bundled native libraries.
        for candidate in sorted(source.rglob("*")):
            if not candidate.is_file() or candidate.is_symlink() or not NOTICE_NAME.fullmatch(candidate.name):
                continue
            relative = candidate.relative_to(source).as_posix()
            destination = f"licenses/crates/{identity}/{relative}"
            content = candidate.read_bytes()
            if len(content) > 4 * 1024 * 1024:
                raise ValueError(f"Oversized notice: {identity}/{relative}")
            files[destination] = content
            notices.append(relative)
        if not notices:
            missing.append(identity)
        inventory.append({
            "name": package["name"], "version": package["version"],
            "license": package["license"], "source": package["source"],
            "repository": package["repository"], "notice_files": notices,
        })
    files["licenses/dependencies.json"] = (json.dumps(inventory, indent=2) + "\n").encode()
    return files, missing


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--candidate", action="store_true", help="Required: not a certified public release")
    parser.add_argument("--output", type=Path, default=ROOT / "dist")
    args = parser.parse_args()
    if not args.candidate:
        parser.error("Only --candidate packaging is available until license and clean-machine review")
    if os.name != "nt":
        parser.error("Build portable candidates on Windows")
    host = next(line.removeprefix("host: ") for line in command("rustc", "-vV").splitlines() if line.startswith("host: "))
    if host not in ("x86_64-pc-windows-gnu", "x86_64-pc-windows-msvc"):
        parser.error("Only native Windows x64 builds are currently supported")
    version = tomllib.loads((ROOT / "Cargo.toml").read_text())["package"]["version"]
    if json.loads((ROOT / "package.json").read_text())["version"] != version:
        raise ValueError("Cargo/npm version mismatch")
    if os.environ.get("CARGO_BUILD_TARGET", host) != host:
        parser.error("Cross-compilation is not supported by this candidate packager")
    messages = command("cargo", "build", "--locked", "--release", "--bin", "kapsel",
                       "--message-format=json-render-diagnostics")
    artifacts = [json.loads(line) for line in messages.splitlines() if line.startswith("{")]
    binaries = [entry for entry in artifacts
                if entry.get("reason") == "compiler-artifact" and entry.get("executable")
                and entry["target"]["name"] == "kapsel" and "bin" in entry["target"]["kind"]]
    if len(binaries) != 1:
        raise ValueError("Cargo did not report exactly one product executable")
    artifact = binaries[0]
    if artifact["profile"]["debug_assertions"] or artifact["profile"]["opt_level"] == "0":
        raise ValueError("Refusing a non-optimized/debug-assertion product executable")
    binary = Path(artifact["executable"])
    reported_version = command(str(binary), "--version").strip()
    if reported_version != f"Kapsel {version}":
        raise ValueError("Compiled executable version does not match the source version")
    imports = pe_imports(binary)
    unknown = [name for name in imports if name not in SYSTEM_DLLS and not name.startswith(("api-ms-win-", "ext-ms-win-"))]
    if unknown:
        raise ValueError(f"Unresolved non-system DLLs (never copy from arbitrary PATH directories): {unknown}")
    metadata = json.loads(command("cargo", "metadata", "--locked", "--offline", "--format-version", "1", "--filter-platform", host))
    files, missing = collect_notices(metadata)
    files.update({
        "kapsel.exe": binary.read_bytes(),
        "kapsel.portable": b"",
        "LICENSE.txt": (ROOT / "LICENSE").read_bytes(),
        "README.txt": (ROOT / "packaging/PORTABLE-README.txt").read_bytes(),
        "licenses/apps/NOTICE.md": (ROOT / "assets/apps/NOTICE.md").read_bytes(),
        "licenses/apps/LICENSE-SVGL.txt": (ROOT / "assets/apps/LICENSE-SVGL.txt").read_bytes(),
        "licenses/apps/manifest.json": (ROOT / "assets/apps/manifest.json").read_bytes(),
        "licenses/fonts/LICENSE-Font-Awesome.txt": (ROOT / "assets/fonts/LICENSE-Font-Awesome.txt").read_bytes(),
    })
    report = {
        "version": version, "target": host, "status": "LOCAL CANDIDATE - NOT RELEASE APPROVED",
        "source_commit": command("git", "rev-parse", "HEAD").strip(),
        "source_dirty": bool(command("git", "status", "--porcelain").strip()),
        "executable_sha256": hashlib.sha256(files["kapsel.exe"]).hexdigest(),
        "direct_imports": imports,
        "missing_crate_notice_files": missing,
        "unverified": [
            "Clean Windows 11 x64 startup without a development toolchain",
            "Transitive and dynamically loaded native DLL requirements",
            "Dependency license obligations, native bundled components and artwork redistribution review",
            "Rust standard library and compiler runtime notices",
            "Windows application manifest/resource validation (existing duplicate-manifest linker warning)",
            "Authenticode is not applied; SmartScreen/enterprise policy may block execution",
        ],
    }
    files["PACKAGE-AUDIT.json"] = (json.dumps(report, indent=2) + "\n").encode()
    name = f"kapsel-{version}-windows-x64-{host.rsplit('-', 1)[1]}-portable-candidate"
    output = args.output.resolve() / f"{name}.zip"
    digest = write_archive(output, name, files)
    print(json.dumps({"zip": str(output), "sha256": digest, "entries": len(files),
                      "missing_crate_notices": len(missing), "status": report["status"]}, indent=2))


if __name__ == "__main__":
    main()
