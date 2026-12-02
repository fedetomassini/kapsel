"""Read PE resources and normalize the manifest on a temporary unsigned packaging copy."""
import ctypes
from pathlib import Path
import struct
import xml.etree.ElementTree as ET


def resources(path):
    data = Path(path).read_bytes()
    pe = struct.unpack_from("<I", data, 0x3c)[0]
    if data[:2] != b"MZ" or data[pe:pe + 4] != b"PE\0\0":
        raise ValueError("Invalid PE")
    machine, count = struct.unpack_from("<HH", data, pe + 4)
    optional = pe + 24
    size = struct.unpack_from("<H", data, pe + 20)[0]
    if machine != 0x8664 or struct.unpack_from("<H", data, optional)[0] != 0x20b:
        raise ValueError("Expected x64 PE32+")
    certificate, certificate_size = struct.unpack_from("<II", data, optional + 144)
    if certificate or certificate_size:
        raise ValueError("Refusing to modify a signed executable")

    def offset(rva):
        for index in range(count):
            section = optional + size + index * 40
            virtual_size, address, raw_size, raw = struct.unpack_from("<IIII", data, section + 8)
            if address <= rva < address + max(virtual_size, raw_size):
                result = raw + rva - address
                if result < len(data):
                    return result
        raise ValueError("Resource RVA outside PE sections")

    rva, resource_size = struct.unpack_from("<II", data, optional + 128)
    if not rva or not resource_size:
        raise ValueError("Executable has no resources")
    base = offset(rva)
    result = []

    def walk(relative, keys):
        if len(keys) > 3 or relative + 16 > resource_size:
            raise ValueError("Malformed resource tree")
        named, ids = struct.unpack_from("<HH", data, base + relative + 12)
        if named:
            raise ValueError("Named PE resources require explicit packaging support")
        for index in range(ids):
            entry = relative + 16 + index * 8
            if entry + 8 > resource_size:
                raise ValueError("Resource entry outside table")
            name, value = struct.unpack_from("<II", data, base + entry)
            if name & 0x80000000:
                raise ValueError("Unexpected named resource")
            key = (*keys, name)
            if value & 0x80000000:
                walk(value & 0x7fffffff, key)
            else:
                if len(key) != 3 or value + 16 > resource_size:
                    raise ValueError("Invalid resource leaf")
                address, length = struct.unpack_from("<II", data, base + value)
                start = offset(address)
                if start + length > len(data):
                    raise ValueError("Truncated resource")
                result.append((*key, data[start:start + length]))
    walk(0, ())
    return result


def validate_manifest(entries):
    manifests = [content for kind, name, language, content in entries if kind == 24]
    if len(manifests) != 1:
        raise ValueError("Exactly one application manifest is required")
    root = ET.fromstring(manifests[0])
    namespace = "{http://schemas.microsoft.com/SMI/2016/WindowsSettings}"
    dpi = root.find(f".//{namespace}dpiAwareness")
    if dpi is None or dpi.text != "PerMonitorV2":
        raise ValueError("Per-monitor DPI awareness is required")
    paths = root.find(f".//{namespace}longPathAware")
    if paths is None or paths.text != "true":
        raise ValueError("Long-path awareness is required")
    level = root.find(".//{urn:schemas-microsoft-com:asm.v3}requestedExecutionLevel")
    if level is None or level.attrib != {"level": "asInvoker", "uiAccess": "false"}:
        raise ValueError("The executable must not request administrator privileges")
    if not any(node.get("name") == "Microsoft.Windows.Common-Controls" and node.get("version") == "6.0.0.0"
               for node in root.iter("{urn:schemas-microsoft-com:asm.v1}assemblyIdentity")):
        raise ValueError("Common Controls v6 is required")


def normalize_manifest(path, manifest):
    original = resources(path)
    preserved = [entry for entry in original if entry[0] != 24]
    keys = [entry[:3] for entry in preserved]
    if len(set(keys)) != len(keys):
        raise ValueError("Duplicate non-manifest resources")
    expected = preserved + [(24, 1, 1033, manifest)]
    validate_manifest(expected)
    kernel = ctypes.WinDLL("kernel32", use_last_error=True)
    kernel.BeginUpdateResourceW.argtypes = [ctypes.c_wchar_p, ctypes.c_int]
    kernel.BeginUpdateResourceW.restype = ctypes.c_void_p
    kernel.UpdateResourceW.argtypes = [ctypes.c_void_p, ctypes.c_void_p, ctypes.c_void_p,
                                     ctypes.c_ushort, ctypes.c_void_p, ctypes.c_uint]
    kernel.UpdateResourceW.restype = ctypes.c_int
    kernel.EndUpdateResourceW.argtypes = [ctypes.c_void_p, ctypes.c_int]
    kernel.EndUpdateResourceW.restype = ctypes.c_int
    handle = kernel.BeginUpdateResourceW(str(Path(path).resolve()), True)
    if not handle:
        raise ctypes.WinError(ctypes.get_last_error())
    committed = False
    try:
        for kind, name, language, content in expected:
            buffer = ctypes.create_string_buffer(content)
            if not kernel.UpdateResourceW(handle, kind, name, language, buffer, len(content)):
                raise ctypes.WinError(ctypes.get_last_error())
        if not kernel.EndUpdateResourceW(handle, False):
            raise ctypes.WinError(ctypes.get_last_error())
        committed = True
    finally:
        if not committed:
            kernel.EndUpdateResourceW(handle, True)
    actual = resources(path)
    if sorted(actual) != sorted(expected):
        raise ValueError("Resource round-trip changed icons, version or manifest")
    validate_manifest(actual)
    return {"manifest_count": 1, "preserved_resources": len(preserved),
            "execution_level": "asInvoker", "dpi_awareness": "PerMonitorV2", "long_paths": True}
